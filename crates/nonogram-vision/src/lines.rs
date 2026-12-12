use image::{GrayImage, Luma};
use imageproc::region_labelling::{Connectivity, connected_components};

use crate::curve::Curve;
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
    /// How far a piece may stray from the curve through the rest of its line.
    pub max_rms_error: f64,
    /// Shortest line worth keeping.
    pub min_line: f64,
}

/// Traces every line in `mask`, which must hold only lines along `direction`.
/// Pieces that line up are joined into one line, so gaps don't split it.
pub fn trace_lines(mask: &GrayImage, direction: Direction, settings: TraceSettings) -> Vec<Line> {
    let mut segments: Vec<Segment> = segments(mask, direction)
        .into_iter()
        .filter(|s| s.end() - s.start() >= settings.min_segment)
        .filter(|s| median(&s.widths) <= settings.max_thickness)
        .collect();
    segments.sort_by(|a, b| (b.end() - b.start()).total_cmp(&(a.end() - a.start())));

    // Longest pieces first: each later piece joins the line it fits best.
    let mut groups: Vec<(Segment, Curve)> = Vec::new();
    for segment in segments {
        let best = groups
            .iter()
            .enumerate()
            .filter(|(_, (group, _))| {
                // Cheap check before fitting: the pieces must meet at about the same
                // offset, with the group continued along its slope across a gap.
                let p = segment
                    .start()
                    .clamp(group.start(), group.end())
                    .clamp(segment.start(), segment.end());
                gap(group, &segment) <= settings.max_gap
                    && (group.offset_along(p) - segment.offset_near(p)).abs()
                        <= 3.0 * settings.max_rms_error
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
        .collect()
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
    use crate::ink::INK;

    const SETTINGS: TraceSettings = TraceSettings {
        min_segment: 10.0,
        max_thickness: 6.0,
        max_gap: 30.0,
        max_rms_error: 1.0,
        min_line: 40.0,
    };

    fn mask(w: u32, h: u32, ink: impl Fn(u32, u32) -> bool) -> GrayImage {
        GrayImage::from_fn(w, h, |x, y| Luma([if ink(x, y) { INK } else { 0 }]))
    }

    #[test]
    fn traces_a_slanted_line_across_a_gap() {
        // y = 20 + x / 10, two pixels thick, with a gap from x = 40 to x = 59.
        let image = mask(100, 40, |x, y| {
            let center = 20 + x / 10;
            (y == center || y == center + 1) && !(40..60).contains(&x)
        });
        let lines = trace_lines(&image, Direction::Horizontal, SETTINGS);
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
        let lines = trace_lines(&image, Direction::Horizontal, SETTINGS);
        assert_eq!(lines.len(), 1);
        assert_eq!((lines[0].start, lines[0].end), (0.0, 119.0));
        assert_eq!(lines[0].gaps, [(39.0, 60.0)]);
    }

    #[test]
    fn keeps_parallel_lines_apart() {
        let image = mask(100, 40, |_, y| y == 10 || y == 20);
        let mut lines = trace_lines(&image, Direction::Horizontal, SETTINGS);
        lines.sort_by(|a, b| a.curve.at(0.0).total_cmp(&b.curve.at(0.0)));
        assert_eq!(lines.len(), 2);
        assert!((lines[0].curve.at(50.0) - 10.0).abs() < 1e-6);
        assert!((lines[1].curve.at(50.0) - 20.0).abs() < 1e-6);
    }

    #[test]
    fn traces_vertical_lines_along_y() {
        let image = mask(40, 100, |x, _| x == 7);
        let lines = trace_lines(&image, Direction::Vertical, SETTINGS);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].direction, Direction::Vertical);
        assert!((lines[0].curve.at(30.0) - 7.0).abs() < 1e-6);
    }

    #[test]
    fn drops_blobs_and_short_lines() {
        let image = mask(100, 40, |x, y| (y < 20 && x < 50) || (y == 30 && x < 20));
        assert!(trace_lines(&image, Direction::Horizontal, SETTINGS).is_empty());
    }
}
