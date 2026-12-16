use image::{GrayImage, Luma};
use imageproc::region_labelling::{Connectivity, connected_components};

use crate::curve::Curve;
use crate::ink::INK;
use crate::lattice::Point;
use crate::runs::Direction;

/// A grid line traced in the working image.
#[derive(Debug, Clone)]
pub struct Line {
    pub direction: Direction,
    pub curve: Curve,
    /// First and last position the line covers, along its direction.
    pub start: f64,
    pub end: f64,
    /// Stretches without ink that the tracer bridged to join the line's
    /// pieces: where the ink stops and where it starts again, along the line.
    pub gaps: Vec<(f64, f64)>,
}

impl Line {
    pub fn length(&self) -> f64 {
        self.end - self.start
    }

    /// The point on the line at `position` along its direction.
    pub fn point_at(&self, position: f64) -> Point {
        let offset = self.curve.at(position);
        match self.direction {
            Direction::Horizontal => Point {
                x: position,
                y: offset,
            },
            Direction::Vertical => Point {
                x: offset,
                y: position,
            },
        }
    }
}

/// One connected piece of a line: its center at each position it covers.
#[derive(Debug, Clone)]
struct Segment {
    samples: Vec<(f64, f64)>,
    widths: Vec<u32>,
}

impl Segment {
    fn start(&self) -> f64 {
        self.samples[0].0
    }

    fn end(&self) -> f64 {
        self.samples[self.samples.len() - 1].0
    }

    /// The offset of the sample closest to `position`.
    fn offset_near(&self, position: f64) -> f64 {
        let i = self.samples.partition_point(|&(p, _)| p < position);
        let candidates = [i.saturating_sub(1), i.min(self.samples.len() - 1)];
        let nearest = candidates
            .into_iter()
            .min_by(|&a, &b| {
                (self.samples[a].0 - position)
                    .abs()
                    .total_cmp(&(self.samples[b].0 - position).abs())
            })
            .expect("two candidates");
        self.samples[nearest].1
    }

    /// The offset at `position`, continued past the piece's ends along its
    /// average slope, so a turned line's next piece lines up across a gap.
    fn offset_along(&self, position: f64) -> f64 {
        let near = position.clamp(self.start(), self.end());
        let (first, last) = (self.samples[0], self.samples[self.samples.len() - 1]);
        let slope = if last.0 > first.0 {
            (last.1 - first.1) / (last.0 - first.0)
        } else {
            0.0
        };
        self.offset_near(near) + slope * (position - near)
    }
}

/// Settings for [`trace_lines`], in working-image pixels.
#[derive(Debug, Clone, Copy)]
pub struct TraceSettings {
    /// Shortest connected piece worth keeping.
    pub min_segment: f64,
    /// Widest ink a line may have; wider pieces are blobs, not lines.
    pub max_thickness: f64,
    /// Longest gap bridged between two pieces of one line, such as where a
    /// thin line fades next to a thick one.
    pub max_gap: f64,
    /// Longest gap bridged where it lies mostly in covered ground, such as
    /// under cells filled in pen.
    pub max_covered_gap: f64,
    /// How far a piece may stray from the curve through the rest of its line.
    pub max_rms_error: f64,
    /// Shortest line worth keeping.
    pub min_line: f64,
}

/// Least share of a long gap that must lie in cover for the gap to be bridged.
const MIN_COVERED: f64 = 0.5;
/// How far to either side of a long gap's path the line's own ink may show.
const INK_REACH: i64 = 2;
/// How far a line continued across a long gap may stray from its slope,
/// per pixel of gap, as the page curves.
const MAX_DRIFT: f64 = 0.01;

/// Traces every line in `mask`, which must hold only lines along `direction`.
/// Pieces that line up are joined into one line, so gaps don't split it.
/// Gaps longer than `max_gap` are bridged only through `cover`, where [`INK`]
/// marks covered ground.
pub fn trace_lines(
    mask: &GrayImage,
    direction: Direction,
    settings: TraceSettings,
    cover: &GrayImage,
) -> Vec<Line> {
    let mut segments: Vec<Segment> = segments(mask, direction)
        .into_iter()
        .filter(|s| s.end() - s.start() >= settings.min_segment)
        .filter(|s| median(&s.widths) <= settings.max_thickness)
        .collect();
    // A joined line can reach pieces its parts couldn't, such as across a
    // fill that split it in three, so join again until nothing changes.
    let groups = loop {
        let count = segments.len();
        let groups = join_pieces(segments, direction, settings, [mask, cover]);
        if groups.len() == count {
            break groups;
        }
        segments = groups.into_iter().map(|(segment, _)| segment).collect();
    };

    groups
        .into_iter()
        .map(|(segment, curve)| Line {
            direction,
            curve,
            start: segment.start(),
            end: segment.end(),
            gaps: segment
                .samples
                .windows(2)
                .filter(|w| w[1].0 - w[0].0 > 1.0)
                .map(|w| (w[0].0, w[1].0))
                .collect(),
        })
        .filter(|line| line.length() >= settings.min_line)
        .map(|mut line| {
            // A line that runs into cover runs on under it, such as under
            // a fill that reaches the grid's frame.
            line.start -= run_into_cover(&line, -1.0, cover, settings.max_gap);
            line.end += run_into_cover(&line, 1.0, cover, settings.max_gap);
            line
        })
        .collect()
}

/// How far `line` runs on into cover past its end, or its start when `step`
/// is negative, up to `limit`. Cover must start right at the line's end.
fn run_into_cover(line: &Line, step: f64, cover: &GrayImage, limit: f64) -> f64 {
    let covered = |distance: f64| {
        let from = if step > 0.0 { line.end } else { line.start };
        let p = line.point_at(from + step * distance);
        let (x, y) = (p.x.round() as i64, p.y.round() as i64);
        (0..i64::from(cover.width())).contains(&x)
            && (0..i64::from(cover.height())).contains(&y)
            && cover.get_pixel(x as u32, y as u32).0[0] == INK
    };
    if !(1..=2).any(|d| covered(f64::from(d))) {
        return 0.0;
    }
    let mut distance = 1.0;
    while distance < limit && (covered(distance) || covered(distance + 1.0)) {
        distance += 1.0;
    }
    distance - 1.0
}

/// Joins pieces that line up, longest first: each later piece joins the
/// line it fits best. Gives each line's samples and fitted curve.
fn join_pieces(
    mut segments: Vec<Segment>,
    direction: Direction,
    settings: TraceSettings,
    images: [&GrayImage; 2],
) -> Vec<(Segment, Curve)> {
    segments.sort_by(|a, b| (b.end() - b.start()).total_cmp(&(a.end() - a.start())));
    let mut groups: Vec<(Segment, Curve)> = Vec::new();
    for segment in segments {
        let best = groups
            .iter()
            .enumerate()
            .filter(|(_, (group, _))| {
                // Cheap check before fitting: the pieces must meet at about the same
                // offset, with the group continued along its slope across a gap.
                // Continued far, the slope drifts with the page's curve.
                let gap = gap(group, &segment);
                let p = segment
                    .start()
                    .clamp(group.start(), group.end())
                    .clamp(segment.start(), segment.end());
                let mut tolerance = 3.0 * settings.max_rms_error;
                if gap > settings.max_gap {
                    tolerance += MAX_DRIFT * gap;
                }
                (group.offset_along(p) - segment.offset_near(p)).abs() <= tolerance
                    && (gap <= settings.max_gap
                        || (gap <= settings.max_covered_gap
                            && bridges_cover(group, &segment, direction, images, settings)))
            })
            .filter_map(|(i, (group, _))| {
                let joined = join(group, &segment);
                let curve = Curve::fit(&joined.samples)?;
                Some((i, curve.rms_error(&joined.samples), joined, curve))
            })
            .filter(|(_, error, _, _)| *error <= settings.max_rms_error)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((i, _, joined, curve)) => groups[i] = (joined, curve),
            None => {
                if let Some(curve) = Curve::fit(&segment.samples) {
                    groups.push((segment, curve));
                }
            }
        }
    }
    groups
}

/// Splits a mask into connected pieces and finds each piece's center line.
fn segments(mask: &GrayImage, direction: Direction) -> Vec<Segment> {
    let labels = connected_components(mask, Connectivity::Eight, Luma([0u8]));
    // For each label: (position, sum of offsets, ink count) per position.
    let mut columns: Vec<Vec<(u32, u64, u32)>> = Vec::new();
    let (w, h) = labels.dimensions();
    let (positions, offsets) = match direction {
        Direction::Horizontal => (w, h),
        Direction::Vertical => (h, w),
    };
    for position in 0..positions {
        for offset in 0..offsets {
            let (x, y) = match direction {
                Direction::Horizontal => (position, offset),
                Direction::Vertical => (offset, position),
            };
            let label = labels.get_pixel(x, y).0[0] as usize;
            if label == 0 {
                continue;
            }
            if columns.len() < label {
                columns.resize(label, Vec::new());
            }
            let column = &mut columns[label - 1];
            match column.last_mut() {
                Some(last) if last.0 == position => {
                    last.1 += u64::from(offset);
                    last.2 += 1;
                }
                _ => column.push((position, u64::from(offset), 1)),
            }
        }
    }
    columns
        .into_iter()
        .filter(|c| !c.is_empty())
        .map(|c| Segment {
            samples: c
                .iter()
                .map(|&(p, sum, n)| (f64::from(p), sum as f64 / f64::from(n)))
                .collect(),
            widths: c.iter().map(|&(_, _, n)| n).collect(),
        })
        .collect()
}

/// Whether a long gap between `group` and a piece beyond it lies in cover.
/// Followed along the group, at least [`MIN_COVERED`] of the gap must lie in
/// cover, and the rest, where the line's own ink in `mask` doesn't show
/// either, may break into open stretches no longer than `max_gap`.
fn bridges_cover(
    group: &Segment,
    segment: &Segment,
    direction: Direction,
    [mask, cover]: [&GrayImage; 2],
    settings: TraceSettings,
) -> bool {
    let (from, to) = if segment.start() > group.end() {
        (group.end(), segment.start())
    } else {
        (segment.end(), group.start())
    };
    let (w, h) = (i64::from(cover.width()), i64::from(cover.height()));
    let at = |image: &GrayImage, position: i64, offset: i64| {
        let (x, y) = match direction {
            Direction::Horizontal => (position, offset),
            Direction::Vertical => (offset, position),
        };
        (0..w).contains(&x)
            && (0..h).contains(&y)
            && image.get_pixel(x as u32, y as u32).0[0] == INK
    };
    let (mut covered, mut open, mut longest_open) = (0, 0, 0);
    let positions = from.floor() as i64 + 1..to.ceil() as i64;
    let total = positions.clone().count();
    for position in positions {
        let offset = group.offset_along(position as f64).round() as i64;
        if at(cover, position, offset) {
            covered += 1;
            open = 0;
        } else if (-INK_REACH..=INK_REACH).any(|d| at(mask, position, offset + d)) {
            open = 0;
        } else {
            open += 1;
            longest_open = longest_open.max(open);
        }
    }
    covered as f64 >= MIN_COVERED * total as f64 && f64::from(longest_open) <= settings.max_gap
}

/// Distance along the line between two pieces; 0 when they overlap.
fn gap(a: &Segment, b: &Segment) -> f64 {
    (b.start() - a.end()).max(a.start() - b.end()).max(0.0)
}

fn join(a: &Segment, b: &Segment) -> Segment {
    let mut pairs: Vec<((f64, f64), u32)> = a
        .samples
        .iter()
        .copied()
        .zip(a.widths.iter().copied())
        .chain(b.samples.iter().copied().zip(b.widths.iter().copied()))
        .collect();
    pairs.sort_by(|x, y| x.0.0.total_cmp(&y.0.0));
    Segment {
        samples: pairs.iter().map(|p| p.0).collect(),
        widths: pairs.iter().map(|p| p.1).collect(),
    }
}

fn median(values: &[u32]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    f64::from(sorted[sorted.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: TraceSettings = TraceSettings {
        min_segment: 10.0,
        max_thickness: 6.0,
        max_gap: 30.0,
        max_covered_gap: 300.0,
        max_rms_error: 1.0,
        min_line: 40.0,
    };

    fn mask(w: u32, h: u32, ink: impl Fn(u32, u32) -> bool) -> GrayImage {
        GrayImage::from_fn(w, h, |x, y| Luma([if ink(x, y) { INK } else { 0 }]))
    }

    fn uncovered(mask: &GrayImage) -> GrayImage {
        GrayImage::new(mask.width(), mask.height())
    }

    fn trace(mask: &GrayImage, direction: Direction) -> Vec<Line> {
        trace_lines(mask, direction, SETTINGS, &uncovered(mask))
    }

    #[test]
    fn traces_a_slanted_line_across_a_gap() {
        // y = 20 + x / 10, two pixels thick, with a gap from x = 40 to x = 59.
        let image = mask(100, 40, |x, y| {
            let center = 20 + x / 10;
            (y == center || y == center + 1) && !(40..60).contains(&x)
        });
        let lines = trace(&image, Direction::Horizontal);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!((line.start, line.end), (0.0, 99.0));
        assert_eq!(line.gaps, [(39.0, 60.0)]);
        assert!((line.curve.at(50.0) - 25.5).abs() < 1.0);
    }

    #[test]
    fn joins_a_steep_line_across_a_gap() {
        // y = 10 + 0.27 x (15°), two pixels thick, with a gap from x = 40 to x = 59.
        let image = mask(120, 60, |x, y| {
            let center = 10.0 + 0.27 * f64::from(x);
            (f64::from(y) - center).abs() < 1.0 && !(40..60).contains(&x)
        });
        let lines = trace(&image, Direction::Horizontal);
        assert_eq!(lines.len(), 1);
        assert_eq!((lines[0].start, lines[0].end), (0.0, 119.0));
        assert_eq!(lines[0].gaps, [(39.0, 60.0)]);
    }

    #[test]
    fn keeps_parallel_lines_apart() {
        let image = mask(100, 40, |_, y| y == 10 || y == 20);
        let mut lines = trace(&image, Direction::Horizontal);
        lines.sort_by(|a, b| a.curve.at(0.0).total_cmp(&b.curve.at(0.0)));
        assert_eq!(lines.len(), 2);
        assert!((lines[0].curve.at(50.0) - 10.0).abs() < 1e-6);
        assert!((lines[1].curve.at(50.0) - 20.0).abs() < 1e-6);
    }

    #[test]
    fn traces_vertical_lines_along_y() {
        let image = mask(40, 100, |x, _| x == 7);
        let lines = trace(&image, Direction::Vertical);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].direction, Direction::Vertical);
        assert!((lines[0].curve.at(30.0) - 7.0).abs() < 1e-6);
    }

    #[test]
    fn drops_blobs_and_short_lines() {
        let image = mask(100, 40, |x, y| (y < 20 && x < 50) || (y == 30 && x < 20));
        assert!(trace(&image, Direction::Horizontal).is_empty());
    }

    /// Two 2-pixel pieces of a horizontal line, from x = 0 to 199 at y = 100
    /// and from x = 400 to 599 at `second`.
    fn two_pieces(second: u32) -> GrayImage {
        mask(700, 200, |x, y| {
            (x < 200 && (y == 100 || y == 101))
                || ((400..600).contains(&x) && (y == second || y == second + 1))
        })
    }

    /// Cover over x = 190..=410, y = 80..=120.
    fn cover_between() -> GrayImage {
        mask(700, 200, |x, y| {
            (190..=410).contains(&x) && (80..=120).contains(&y)
        })
    }

    #[test]
    fn bridges_a_long_gap_only_through_cover() {
        let image = two_pieces(100);
        assert_eq!(trace(&image, Direction::Horizontal).len(), 2);
        let lines = trace_lines(&image, Direction::Horizontal, SETTINGS, &cover_between());
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].gaps, [(199.0, 400.0)]);
    }

    #[test]
    fn doesnt_bridge_to_another_line_through_cover() {
        let image = two_pieces(112);
        let lines = trace_lines(&image, Direction::Horizontal, SETTINGS, &cover_between());
        assert_eq!(lines.len(), 2);
    }
}
