use std::fmt;

use image::GrayImage;

use crate::candidates::{Candidate, intersection};
use crate::curve::Curve;
use crate::lattice::{Lattice, Orientation, Point};
use crate::lines::Line;
use crate::rhythm::{Chain, RhythmSettings, chains, median};
use crate::runs::Direction;

/// Why no puzzle was accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// Nothing in the photo looks like a grid.
    NoGrid,
    /// A grid line runs into the edge of the photo.
    CutOffAtEdge,
    /// No run of thick lines every 5th cell.
    NoFiveCellRhythm,
    /// The grid's lines don't continue into clue strips on exactly two adjacent sides.
    NoClueStrips,
    /// Lines run through the corner where the clue strips meet.
    CornerNotEmpty,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Reason::NoGrid => "nothing in the photo looks like a grid",
            Reason::CutOffAtEdge => "the puzzle is cut off at the edge of the photo",
            Reason::NoFiveCellRhythm => "the grid has no thick line every 5th cell",
            Reason::NoClueStrips => "the grid has no clue strips on two adjacent sides",
            Reason::CornerNotEmpty => "lines cross the corner where the clue strips meet",
        })
    }
}

/// Settings for [`find_lattice`], in working-image pixels.
#[derive(Debug, Clone, Copy)]
pub struct StructureSettings {
    pub rhythm: RhythmSettings,
    /// A line ending this close to the image's edge is cut off.
    pub edge_margin: f64,
}

/// Finds the puzzle's lattice among a candidate's lines, in the coordinates
/// of `flat`, the flattened working image. `cover` marks covered ground.
pub fn find_lattice(
    candidate: &Candidate,
    flat: &GrayImage,
    cover: &GrayImage,
    settings: StructureSettings,
) -> Result<Lattice, Reason> {
    let (w, h) = (f64::from(flat.width()), f64::from(flat.height()));
    let m = settings.edge_margin;
    let near_edge = |p: Point| p.x < m || p.y < m || p.x > w - 1.0 - m || p.y > h - 1.0 - m;
    let mut lines = candidate.horizontal.iter().chain(&candidate.vertical);
    if lines.any(|l| near_edge(l.point_at(l.start)) || near_edge(l.point_at(l.end))) {
        return Err(Reason::CutOffAtEdge);
    }

    let row_chains = chains(
        &candidate.horizontal,
        &candidate.vertical,
        flat,
        cover,
        settings.rhythm,
    );
    let column_chains = chains(
        &candidate.vertical,
        &candidate.horizontal,
        flat,
        cover,
        settings.rhythm,
    );
    // Try the largest grids first. If none passes, the largest one's failure explains why.
    let mut grids: Vec<Grid> = row_chains
        .iter()
        .flat_map(|rows| {
            column_chains
                .iter()
                .map(move |columns| Grid { rows, columns })
        })
        .collect();
    grids.sort_by_key(|g| std::cmp::Reverse(g.rows.total() * g.columns.total()));
    let mut first_failure = None;
    for grid in &grids {
        match build(candidate, grid, flat) {
            Ok(lattice) => return Ok(lattice),
            Err(reason) => {
                first_failure.get_or_insert(reason);
            }
        }
    }
    Err(first_failure.unwrap_or(Reason::NoFiveCellRhythm))
}

/// One side of the grid, as seen in the photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

const SIDES: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

/// A guess at the grid: one chain of block borders per direction.
struct Grid<'a> {
    rows: &'a Chain,
    columns: &'a Chain,
}

impl Grid<'_> {
    fn border(&self, side: Side) -> &Line {
        let borders = match side {
            Side::Top | Side::Bottom => &self.rows.borders,
            Side::Left | Side::Right => &self.columns.borders,
        };
        match side {
            Side::Top | Side::Left => &borders[0],
            Side::Bottom | Side::Right => &borders[borders.len() - 1],
        }
    }

    /// Pixels per cell in the block next to `side`.
    fn pitch(&self, side: Side) -> f64 {
        let pitches = match side {
            Side::Top | Side::Bottom => &self.rows.pitches,
            Side::Left | Side::Right => &self.columns.pitches,
        };
        match side {
            Side::Top | Side::Left => pitches[0],
            Side::Bottom | Side::Right => pitches[pitches.len() - 1],
        }
    }

    /// How many cells `p` lies beyond the grid's border on `side`; negative inside.
    fn beyond(&self, side: Side, p: Point) -> f64 {
        let border = self.border(side).curve.at(match side {
            Side::Top | Side::Bottom => p.x,
            Side::Left | Side::Right => p.y,
        });
        let outward = match side {
            Side::Top => border - p.y,
            Side::Bottom => p.y - border,
            Side::Left => border - p.x,
            Side::Right => p.x - border,
        };
        outward / self.pitch(side)
    }

    /// Whether `p` lies between the two borders that run toward `side`.
    fn between(&self, side: Side, p: Point) -> bool {
        let (a, b) = match side {
            Side::Top | Side::Bottom => (Side::Left, Side::Right),
            Side::Left | Side::Right => (Side::Top, Side::Bottom),
        };
        self.beyond(a, p) < 0.5 && self.beyond(b, p) < 0.5
    }
}

/// The lines that run toward `side`, each with its end on that side.
fn ends_toward(candidate: &Candidate, side: Side) -> Vec<(&Line, Point)> {
    let lines = match side {
        Side::Top | Side::Bottom => &candidate.vertical,
        Side::Left | Side::Right => &candidate.horizontal,
    };
    let far = matches!(side, Side::Bottom | Side::Right);
    lines
        .iter()
        .map(|l| (l, l.point_at(if far { l.end } else { l.start })))
        .collect()
}

fn midpoint(line: &Line) -> Point {
    line.point_at((line.start + line.end) / 2.0)
}

/// How much bigger or smaller a short end block's cells may be than its neighbor's.
const MAX_SHORT_PITCH_RATIO: f64 = 1.4;

/// Least share of the grid's width or height over which each outer border
/// must be found. The lattice relies on the borders everywhere, and past the
/// part found they're only continued from the lines beside them.
const MIN_BORDER_FOUND: f64 = 0.6;

/// Whether each of the grid's outer borders was found over most of the grid.
fn borders_found(grid: &Grid) -> bool {
    let found = |chain: &Chain, across: &Chain| {
        let (first, last) = (
            &across.borders[0],
            &across.borders[across.borders.len() - 1],
        );
        [&chain.borders[0], &chain.borders[chain.borders.len() - 1]]
            .into_iter()
            .all(|line| {
                let at = |other: &Line| match line.direction {
                    Direction::Horizontal => intersection(line, other).x,
                    Direction::Vertical => intersection(other, line).y,
                };
                let (a, b) = (at(first), at(last));
                let (from, to) = (a.min(b), a.max(b));
                let share = (line.end.min(to) - line.start.max(from)) / (to - from);
                share >= MIN_BORDER_FOUND
            })
    };
    found(grid.rows, grid.columns) && found(grid.columns, grid.rows)
}

/// Checks the clue strips and the empty corner, then fills in every crossing.
fn build(candidate: &Candidate, grid: &Grid, flat: &GrayImage) -> Result<Lattice, Reason> {
    // A border hidden for most of its length is no thick line to rely on.
    if !borders_found(grid) {
        return Err(Reason::NoFiveCellRhythm);
    }
    // How far the grid's lines run past each border, in grid cells, and the
    // curve through their ends: the strip's outer edge.
    let mut width = [0.0f64; 4];
    let mut edge: [Option<Curve>; 4] = [None, None, None, None];
    for (s, &side) in SIDES.iter().enumerate() {
        let ends: Vec<(Point, f64)> = ends_toward(candidate, side)
            .into_iter()
            .filter(|(line, _)| grid.between(side, midpoint(line)))
            .map(|(_, end)| (end, grid.beyond(side, end)))
            .collect();
        let beyond = median(&ends.iter().map(|e| e.1).collect::<Vec<_>>());
        if (0.5..0.75).contains(&beyond) {
            return Err(Reason::NoClueStrips);
        }
        if beyond >= 0.75 {
            width[s] = beyond;
            edge[s] = Some(strip_edge(grid, side, beyond, &ends));
        }
    }
    let [top, bottom, left, right] = width.map(|w| w > 0.0);
    let orientation = match (top, bottom, left, right) {
        (true, false, true, false) => Orientation::Upright,
        (true, false, false, true) => Orientation::Clockwise90,
        (false, true, false, true) => Orientation::Rotated180,
        (false, true, true, false) => Orientation::CounterClockwise90,
        _ => return Err(Reason::NoClueStrips),
    };

    // Blocks are counted from the clues, so a short block can only sit on the far side.
    let short_first = |chain: &Chain| chain.cells.len() > 1 && chain.cells[0] < 5;
    let short_last =
        |chain: &Chain| chain.cells.len() > 1 && chain.cells[chain.cells.len() - 1] < 5;
    if (top && short_first(grid.rows))
        || (bottom && short_last(grid.rows))
        || (left && short_first(grid.columns))
        || (right && short_last(grid.columns))
    {
        return Err(Reason::NoFiveCellRhythm);
    }
    // The short block on the far side must have cells about as big as its
    // neighbor's; otherwise lines inside it were missed and it was miscounted.
    let off_pitch = |chain: &Chain, last: bool| {
        let n = chain.cells.len();
        if n < 2 {
            return false;
        }
        let (end, next) = if last { (n - 1, n - 2) } else { (0, 1) };
        let ratio = chain.pitches[end] / chain.pitches[next];
        chain.cells[end] < 5
            && !(1.0 / MAX_SHORT_PITCH_RATIO..=MAX_SHORT_PITCH_RATIO).contains(&ratio)
    };
    if (top && off_pitch(grid.rows, true))
        || (bottom && off_pitch(grid.rows, false))
        || (left && off_pitch(grid.columns, true))
        || (right && off_pitch(grid.columns, false))
    {
        return Err(Reason::NoFiveCellRhythm);
    }

    // Lines inside one strip must stop at the grid's edge, not run on into
    // the corner beside the other strip.
    let strips: Vec<(usize, Side)> = (0..4)
        .filter(|&s| width[s] > 0.0)
        .map(|s| (s, SIDES[s]))
        .collect();
    for &(s, side) in &strips {
        let (_, other) = strips
            .iter()
            .copied()
            .find(|&(_, o)| o != side)
            .expect("two strips");
        for (line, end) in ends_toward(candidate, other) {
            let into = grid.beyond(side, midpoint(line));
            let inside_strip = into > 0.5 && into < width[s] - 0.5;
            if inside_strip && grid.beyond(other, end) > 0.5 {
                return Err(Reason::CornerNotEmpty);
            }
        }
    }

    // Clue cells can be narrower than grid cells, so count them in the strip itself.
    let mut depth = [0usize; 4];
    let mut ruled: [Option<Strip>; 4] = [None, None, None, None];
    for &(s, side) in &strips {
        let edge = edge[s].take().expect("a strip has an edge");
        let ink = straighten(grid, side, &edge, flat);
        depth[s] = strip_cells(&ink.rows, width[s]).unwrap_or(width[s].round() as usize);
        ruled[s] = Some(Strip {
            depth: depth[s],
            bend: strip_bend(&ink, depth[s]),
            edge,
        });
    }

    let [top_strip, bottom_strip, left_strip, right_strip] = ruled;
    let rows = Ruler {
        chain: grid.rows,
        before: top_strip,
        after: bottom_strip,
    };
    let columns = Ruler {
        chain: grid.columns,
        before: left_strip,
        after: right_strip,
    };
    let (nh, nv) = (rows.count() + 1, columns.count() + 1);
    let photo: Vec<Point> = (0..nh)
        .flat_map(|i| (0..nv).map(move |j| (i, j)))
        .map(|(i, j)| crossing(&rows, i, &columns, j))
        .collect();
    let at = |i: usize, j: usize| photo[i * nv + j];

    // Renumber the photo's lines from the puzzle's own top-left corner.
    let (height, width) = (grid.rows.total(), grid.columns.total());
    let [d_top, d_bottom, d_left, d_right] = depth;
    let (size, depths, out_rows, out_columns) = match orientation {
        Orientation::Upright => ((width, height), (d_top, d_left), nh, nv),
        Orientation::Clockwise90 => ((height, width), (d_right, d_top), nv, nh),
        Orientation::Rotated180 => ((width, height), (d_bottom, d_right), nh, nv),
        Orientation::CounterClockwise90 => ((height, width), (d_left, d_bottom), nv, nh),
    };
    let points = (0..out_rows)
        .flat_map(|r| (0..out_columns).map(move |c| (r, c)))
        .map(|(r, c)| match orientation {
            Orientation::Upright => at(r, c),
            Orientation::Clockwise90 => at(c, nv - 1 - r),
            Orientation::Rotated180 => at(nh - 1 - r, nv - 1 - c),
            Orientation::CounterClockwise90 => at(nh - 1 - c, r),
        })
        .collect();
    Ok(Lattice::new(orientation, size, depths, points))
}

/// The curve along a strip's outer edge, through the ends of the lines
/// that reach it. With too few ends, it steps out from the grid's border.
/// `width` is the strip's median width in grid cells.
fn strip_edge(grid: &Grid, side: Side, width: f64, ends: &[(Point, f64)]) -> Curve {
    let as_sample = |p: Point| match side {
        Side::Top | Side::Bottom => (p.x, p.y),
        Side::Left | Side::Right => (p.y, p.x),
    };
    let samples: Vec<(f64, f64)> = ends
        .iter()
        .filter(|(_, beyond)| (beyond - width).abs() < 0.5)
        .map(|&(p, _)| as_sample(p))
        .collect();
    Curve::fit(&samples).unwrap_or_else(|| {
        let border = grid.border(side);
        let step = width * grid.pitch(side);
        let outward = if matches!(side, Side::Top | Side::Left) {
            -step
        } else {
            step
        };
        let samples: Vec<(f64, f64)> = (0..=10)
            .map(|k| border.start + (border.end - border.start) * f64::from(k) / 10.0)
            .map(|p| (p, border.curve.at(p) + outward))
            .collect();
        Curve::fit(&samples).expect("11 distinct positions")
    })
}

/// Clue cell sizes searched, as fractions of the grid's cell size.
const CLUE_PITCH_RANGE: (f64, f64) = (0.6, 1.15);
/// Ink this far from the grid's border or the strip's edge, in grid cells, is left out.
const STRIP_MARGIN: f64 = 0.15;
/// Ink counts when it's darker than the ink this many grid cells to either
/// side, which keeps thin lines and digit strokes but drops wide marks.
const RIDGE_REACH: f64 = 0.1;

/// How many clue cells lie across a strip `width` grid cells wide.
///
/// `rows` is the strip straightened, so its own lines run straight across it.
/// Finds the spacing at which its thin ink repeats best: printed strip lines,
/// dotted or thin, and digits centered in their cells all repeat once per
/// clue cell. `None` when nothing repeats.
fn strip_cells(rows: &[Vec<f64>], width: f64) -> Option<usize> {
    let bins = rows.first()?.len();
    let bins_per_cell = (bins - 1) as f64 / width;
    let margin = (STRIP_MARGIN * bins_per_cell).round() as usize;
    let reach = (RIDGE_REACH * bins_per_cell).round().max(2.0) as usize;
    let span = bins.checked_sub(2 * margin)?;
    let min_lag = (CLUE_PITCH_RANGE.0 * bins_per_cell).floor().max(2.0) as usize;
    let max_lag = ((CLUE_PITCH_RANGE.1 * bins_per_cell).ceil() as usize).min(span / 2);
    if max_lag < min_lag + 2 {
        return None;
    }
    // Each row's ridges, less their mean, so unrelated ink correlates to zero.
    let filtered: Vec<Vec<f64>> = rows
        .iter()
        .map(|row| {
            let mut kept = ridges(row, reach)[margin..bins - margin].to_vec();
            let mean = kept.iter().sum::<f64>() / span as f64;
            kept.iter_mut().for_each(|v| *v -= mean);
            kept
        })
        .collect();
    let correlation: Vec<f64> = (min_lag - 1..=max_lag + 1)
        .map(|lag| {
            let sum: f64 = filtered
                .iter()
                .map(|r| r.iter().zip(&r[lag..]).map(|(a, b)| a * b).sum::<f64>())
                .sum();
            sum / (filtered.len() * (span - lag)) as f64
        })
        .collect();
    // The strongest repeat strictly inside the searched range, refined between lags.
    let k =
        (1..correlation.len() - 1).max_by(|&a, &b| correlation[a].total_cmp(&correlation[b]))?;
    let (before, peak, after) = (correlation[k - 1], correlation[k], correlation[k + 1]);
    if peak <= 0.0 || peak < before || peak < after {
        return None;
    }
    let curvature = before - 2.0 * peak + after;
    let shift = if curvature < 0.0 {
        0.5 * (before - after) / curvature
    } else {
        0.0
    };
    let period = (min_lag - 1 + k) as f64 + shift;
    let cells = ((bins - 1) as f64 / period).round() as usize;
    (cells > 0).then_some(cells)
}

/// The strongest bend searched. At 0.2, the middle line of an 8-cell strip is 0.4 cells off even spacing.
const MAX_BEND: f64 = 0.2;
const BEND_STEP: f64 = 0.01;
/// Least darkness that shows a printed line, on `darkness`'s scale.
const STRIP_LINE_INK: f64 = 0.01;
/// Least share of a strip's inner lines that must show for its bend to count.
const MIN_LINES_SHOWN: f64 = 0.75;

/// Where a strip line lies between the grid's border (0) and the strip's
/// outer edge (1), when evenly spaced lines would put it at `t`. A page that
/// curves away beside the grid shows the outer cells narrower, which is a
/// positive bend.
fn bent(t: f64, bend: f64) -> f64 {
    t + bend * t * (1.0 - t)
}

/// A strip's bend along the grid's border, changing evenly from `first` at
/// position `from` to `last` at `to`: a page often curves more at one end.
#[derive(Debug, Clone, Copy)]
struct Bend {
    from: f64,
    to: f64,
    first: f64,
    last: f64,
}

impl Bend {
    fn at(&self, position: f64) -> f64 {
        let t = (position - self.from) / (self.to - self.from).max(1.0);
        self.first + (self.last - self.first) * t.clamp(0.0, 1.0)
    }
}

/// The bend that puts a strip's `cells` on its printed lines, fitted on each
/// half of the strip. 0 where too few lines show.
fn strip_bend(strip: &Straightened, cells: usize) -> Bend {
    let rows = &strip.rows;
    let whole = fit_bend(rows, cells).unwrap_or(0.0);
    let (first, last) = rows.split_at(rows.len() / 2);
    let [a, b] = [first, last].map(|half| fit_bend(half, cells).unwrap_or(whole));
    // Each half's bend is the one at its middle, a quarter in from the strip's end.
    let slope = (b - a) / 2.0;
    Bend {
        from: strip.from,
        to: strip.to,
        first: (a - slope).clamp(-MAX_BEND, MAX_BEND),
        last: (b + slope).clamp(-MAX_BEND, MAX_BEND),
    }
}

/// The one bend that puts `cells` best on the lines printed across `rows`,
/// or `None` when too few lines show.
///
/// A printed line runs along the whole strip and a digit doesn't, so the
/// median over the rows keeps the lines and drops even a column of 1s.
fn fit_bend(rows: &[Vec<f64>], cells: usize) -> Option<f64> {
    let bins = rows.first().map_or(0, Vec::len);
    if cells < 2 || bins < 2 * cells {
        return None;
    }
    let reach = (RIDGE_REACH * (bins - 1) as f64 / cells as f64)
        .round()
        .max(2.0) as usize;
    // Allow a line to wander by a bin between rows.
    let inked: Vec<Vec<f64>> = rows
        .iter()
        .map(|row| {
            let ridges = ridges(row, reach);
            (0..bins)
                .map(|b| {
                    ridges[b.saturating_sub(1)..(b + 2).min(bins)]
                        .iter()
                        .copied()
                        .fold(0.0, f64::max)
                })
                .collect()
        })
        .collect();
    let lines: Vec<f64> = (0..bins)
        .map(|b| median(&inked.iter().map(|row| row[b]).collect::<Vec<_>>()))
        .collect();
    let ink_under = |bend: f64| -> Vec<f64> {
        (1..cells)
            .map(|k| {
                let at = bent(k as f64 / cells as f64, bend) * (bins - 1) as f64;
                let (b, f) = (at.floor() as usize, at.fract());
                (1.0 - f) * lines[b] + f * lines[(b + 1).min(bins - 1)]
            })
            .collect()
    };
    // Smallest bends first, so a stronger one must show more ink to win.
    let steps = (MAX_BEND / BEND_STEP).round() as i32;
    let (mut best, mut most) = (0.0, ink_under(0.0).iter().sum::<f64>());
    for bend in (1..=steps).flat_map(|k| [k, -k]) {
        let bend = f64::from(bend) * BEND_STEP;
        let ink = ink_under(bend).iter().sum::<f64>();
        if ink > most {
            (best, most) = (bend, ink);
        }
    }
    let shown = ink_under(best)
        .iter()
        .filter(|&&ink| ink >= STRIP_LINE_INK)
        .count();
    (shown as f64 >= MIN_LINES_SHOWN * (cells - 1) as f64).then_some(best)
}

/// A strip's darkness straightened into rows, one per pixel along the grid's
/// border from `from` to `to`.
struct Straightened {
    from: f64,
    to: f64,
    rows: Vec<Vec<f64>>,
}

/// Straightens a strip. Each row runs from the border (first bin) to the strip's outer
/// edge (last bin), with one bin per pixel of the strip's median width.
fn straighten(grid: &Grid, side: Side, edge: &Curve, flat: &GrayImage) -> Straightened {
    let border = grid.border(side);
    let point = |position: f64, offset: f64| match side {
        Side::Top | Side::Bottom => Point {
            x: position,
            y: offset,
        },
        Side::Left | Side::Right => Point {
            x: offset,
            y: position,
        },
    };
    // Only rows between the two borders that run toward the strip.
    let (a, b) = match side {
        Side::Top | Side::Bottom => (Side::Left, Side::Right),
        Side::Left | Side::Right => (Side::Top, Side::Bottom),
    };
    let positions: Vec<f64> = (border.start.ceil() as i64..=border.end.floor() as i64)
        .map(|p| p as f64)
        .filter(|&p| {
            let on_border = point(p, border.curve.at(p));
            grid.beyond(a, on_border) < 0.0 && grid.beyond(b, on_border) < 0.0
        })
        .collect();
    let widths: Vec<f64> = positions
        .iter()
        .map(|&p| (edge.at(p) - border.curve.at(p)).abs())
        .collect();
    let bins = median(&widths).round() as usize;
    let (Some(&from), Some(&to), true) = (positions.first(), positions.last(), bins >= 2) else {
        return Straightened {
            from: 0.0,
            to: 0.0,
            rows: Vec::new(),
        };
    };
    // Each row follows the grid's lines that cross the border, so in a turned
    // photo it stays inside one column of clue cells instead of cutting across them.
    let across = match side {
        Side::Top | Side::Bottom => &grid.columns.known,
        Side::Left | Side::Right => &grid.rows.known,
    };
    let across = spread_out(across.iter().map(|(_, line)| {
        let at_border = match side {
            Side::Top | Side::Bottom => intersection(border, line).x,
            Side::Left | Side::Right => intersection(line, border).y,
        };
        (at_border, &line.curve)
    }));
    let rows = positions
        .iter()
        .map(|&p| {
            // The lines either side of `p` at the border, and how far between them it lies.
            let between = (across.len() >= 2).then(|| {
                let k = across
                    .partition_point(|&(b, _)| b < p)
                    .clamp(1, across.len() - 1);
                let ((b0, l0), (b1, l1)) = (across[k - 1], across[k]);
                (l0, l1, (p - b0) / (b1 - b0))
            });
            // The row's position along the border at `offset` across it.
            let row = |offset: f64| match between {
                Some((l0, l1, s)) => (1.0 - s) * l0.at(offset) + s * l1.at(offset),
                None => p,
            };
            let meet = |curve: &Curve| {
                let mut offset = curve.at(p);
                for _ in 0..10 {
                    offset = curve.at(row(offset));
                }
                offset
            };
            let (from, to) = (meet(&border.curve), meet(edge));
            (0..bins)
                .map(|k| {
                    let t = k as f64 / (bins - 1) as f64;
                    let offset = from + (to - from) * t;
                    darkness(flat, point(row(offset), offset))
                })
                .collect()
        })
        .collect();
    Straightened { from, to, rows }
}

/// Keeps each line that crosses the border at least a pixel past the one
/// kept before it, so rows never interpolate between two lines that cross
/// it at the same point.
fn spread_out<T>(crossings: impl IntoIterator<Item = (f64, T)>) -> Vec<(f64, T)> {
    let mut kept: Vec<(f64, T)> = Vec::new();
    for (at, line) in crossings {
        if kept.last().is_none_or(|&(last, _)| at >= last + 1.0) {
            kept.push((at, line));
        }
    }
    kept
}

/// How far each value stands above both its neighbors `reach` away: thin
/// dark lines and strokes stand out, wide marks and smooth shading don't.
fn ridges(values: &[f64], reach: usize) -> Vec<f64> {
    (0..values.len())
        .map(|i| {
            let below = values[i.saturating_sub(reach)];
            let above = values[(i + reach).min(values.len() - 1)];
            (values[i] - below.max(above)).max(0.0)
        })
        .collect()
}

/// 0 for paper, 1 for full ink, interpolated between pixels.
fn darkness(flat: &GrayImage, p: Point) -> f64 {
    let (w, h) = (i64::from(flat.width()), i64::from(flat.height()));
    let at = |x: i64, y: i64| {
        let (x, y) = (x.clamp(0, w - 1), y.clamp(0, h - 1));
        1.0 - f64::from(flat.get_pixel(x as u32, y as u32).0[0]) / 255.0
    };
    let (x0, y0) = (p.x.floor(), p.y.floor());
    let (fx, fy) = (p.x - x0, p.y - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    (1.0 - fy) * ((1.0 - fx) * at(x0, y0) + fx * at(x0 + 1, y0))
        + fy * ((1.0 - fx) * at(x0, y0 + 1) + fx * at(x0 + 1, y0 + 1))
}

/// Every line of one direction, found or interpolated, numbered from the
/// outer edge of the strip before the grid.
struct Ruler<'a> {
    chain: &'a Chain,
    before: Option<Strip>,
    after: Option<Strip>,
}

/// A clue strip's lines: `depth` cells from the grid's border to `edge`,
/// spaced as `bent` puts them.
struct Strip {
    depth: usize,
    bend: Bend,
    edge: Curve,
}

impl Strip {
    /// The offset at `position` of the line `cells` out from the border, whose own offset is `border`.
    fn offset(&self, cells: usize, position: f64, border: f64) -> f64 {
        let t = bent(cells as f64 / self.depth as f64, self.bend.at(position));
        (1.0 - t) * border + t * self.edge.at(position)
    }
}

impl Ruler<'_> {
    fn before_depth(&self) -> usize {
        self.before.as_ref().map_or(0, |strip| strip.depth)
    }

    /// Cells from the first line to the last.
    fn count(&self) -> usize {
        self.before_depth()
            + self.chain.total()
            + self.after.as_ref().map_or(0, |strip| strip.depth)
    }

    /// The offset of line `index` at `position` along it.
    fn offset(&self, index: usize, position: f64) -> f64 {
        let known = &self.chain.known;
        let before = self.before_depth();
        if index < before {
            let strip = self.before.as_ref().expect("index is in the strip");
            return strip.offset(before - index, position, self.known_at(0, position));
        }
        let cell = index - before;
        let total = self.chain.total();
        if cell > total {
            let strip = self.after.as_ref().expect("index is in the strip");
            let border = self.known_at(known.len() - 1, position);
            return strip.offset(cell - total, position, border);
        }
        // Inside the grid, interpolate between the nearest lines found on either
        // side. A line found only in part, such as beside pen fills, counts
        // only near where it was found; the borders count everywhere.
        let reach = self.chain.pitches.iter().copied().fold(0.0, f64::max);
        let last = known.len() - 1;
        let usable = |k: usize| {
            let line = &known[k].1;
            k == 0 || k == last || (line.start - reach..=line.end + reach).contains(&position)
        };
        let k = known.partition_point(|(n, _)| *n < cell);
        let k1 = (k..=last)
            .find(|&k| usable(k))
            .expect("the last border is usable");
        let n1 = known[k1].0;
        if n1 == cell {
            return self.known_at(k1, position);
        }
        let k0 = (0..k)
            .rev()
            .find(|&k| usable(k))
            .expect("the first border is usable");
        let n0 = known[k0].0;
        let t = (cell - n0) as f64 / (n1 - n0) as f64;
        (1.0 - t) * self.known_at(k0, position) + t * self.known_at(k1, position)
    }

    /// Known line `k`'s offset at `position`. Past the part of an outer
    /// border that was found, the border follows the shape of the nearest
    /// line found there, rather than continuing its own curve.
    fn known_at(&self, k: usize, position: f64) -> f64 {
        let known = &self.chain.known;
        let line = &known[k].1;
        let found = position.clamp(line.start, line.end);
        let outer = k == 0 || k == known.len() - 1;
        if found == position || !outer {
            return line.curve.at(position);
        }
        let spans = |i: &usize| {
            let guide = &known[*i].1;
            guide.start <= found.min(position) && guide.end >= found.max(position)
        };
        let guide = if k == 0 {
            (1..known.len()).find(spans)
        } else {
            (0..k).rev().find(spans)
        };
        match guide {
            Some(i) => {
                let guide = &known[i].1.curve;
                line.curve.at(found) + guide.at(position) - guide.at(found)
            }
            None => line.curve.at(position),
        }
    }
}

/// Where horizontal ruler line `i` crosses vertical ruler line `j`.
fn crossing(rows: &Ruler, i: usize, columns: &Ruler, j: usize) -> Point {
    let start = midpoint(&rows.chain.borders[0]);
    let mut x = columns.offset(j, start.y);
    let mut y = rows.offset(i, x);
    for _ in 0..20 {
        x = columns.offset(j, y);
        y = rows.offset(i, x);
    }
    Point { x, y }
}

#[cfg(test)]
mod tests {
    use image::{RgbImage, imageops};

    use super::*;
    use crate::detect::{STRUCTURE, trace};
    use crate::drawing::Sketch;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    fn lattice_of(image: &RgbImage) -> Result<Lattice, Reason> {
        let traced = trace(image);
        find_lattice(
            &traced.candidates[0],
            &traced.flat,
            &traced.cover,
            STRUCTURE,
        )
    }

    #[test]
    fn needs_each_border_found_over_most_of_the_grid() {
        let traced = trace(&PUZZLE.draw());
        let candidate = &traced.candidates[0];
        let chain = |lines: &[Line], across: &[Line]| {
            chains(lines, across, &traced.flat, &traced.cover, STRUCTURE.rhythm)
                .into_iter()
                .max_by_key(Chain::total)
                .unwrap()
        };
        let columns = chain(&candidate.vertical, &candidate.horizontal);
        let mut rows = chain(&candidate.horizontal, &candidate.vertical);
        assert!(borders_found(&Grid {
            rows: &rows,
            columns: &columns
        }));
        // Keep only the left third of the bottom border, as beside a long fill.
        let (left, right) = (PUZZLE.at(0, 3).0, PUZZLE.at(0, 18).0);
        let bottom = rows.borders.last_mut().unwrap();
        bottom.end = f64::from(left + (right - left) / 3);
        assert!(!borders_found(&Grid {
            rows: &rows,
            columns: &columns
        }));
    }

    fn summary(lattice: &Lattice) -> (Orientation, usize, usize, usize, usize) {
        let l = lattice;
        (
            l.orientation,
            l.grid_width,
            l.grid_height,
            l.top_depth,
            l.left_depth,
        )
    }

    #[test]
    fn spread_out_drops_lines_crossing_where_the_last_one_did() {
        let kept = spread_out([
            (10.0, 'a'),
            (10.0, 'b'),
            (10.4, 'c'),
            (30.0, 'd'),
            (29.0, 'e'),
        ]);
        assert_eq!(kept, [(10.0, 'a'), (30.0, 'd')]);
    }

    #[test]
    fn finds_the_lattice_of_a_drawn_puzzle() {
        let lattice = lattice_of(&PUZZLE.draw()).unwrap();
        assert_eq!(summary(&lattice), (Orientation::Upright, 15, 10, 4, 3));
    }

    #[test]
    fn lattice_points_sit_on_the_drawn_lines() {
        let lattice = lattice_of(&PUZZLE.draw()).unwrap();
        for (row, column) in [(0, 3), (4, 0), (4, 3), (9, 11), (14, 18)] {
            let p = lattice.point(row, column);
            let (x, y) = PUZZLE.at(row, column);
            assert!(
                (p.x - f64::from(x)).abs() < 1.5 && (p.y - f64::from(y)).abs() < 1.5,
                "point ({row}, {column}) is at {p:?}, drawn at ({x}, {y})"
            );
        }
    }

    #[test]
    fn turns_the_lattice_back_upright() {
        let drawn = PUZZLE.draw();
        let (w, h) = (f64::from(drawn.width()), f64::from(drawn.height()));
        let (x, y) = PUZZLE.at(4, 3);
        let (x, y) = (f64::from(x), f64::from(y));
        let turned = [
            (
                imageops::rotate90(&drawn),
                Orientation::Clockwise90,
                (h - 1.0 - y, x),
            ),
            (
                imageops::rotate180(&drawn),
                Orientation::Rotated180,
                (w - 1.0 - x, h - 1.0 - y),
            ),
            (
                imageops::rotate270(&drawn),
                Orientation::CounterClockwise90,
                (y, w - 1.0 - x),
            ),
        ];
        for (image, orientation, corner) in turned {
            let lattice = lattice_of(&image).unwrap();
            assert_eq!(summary(&lattice), (orientation, 15, 10, 4, 3));
            // The grid's top-left corner, wherever the turn moved it.
            let p = lattice.point(4, 3);
            assert!(
                (p.x - corner.0).abs() < 2.0 && (p.y - corner.1).abs() < 2.0,
                "{orientation:?}: corner at {p:?}, expected {corner:?}"
            );
        }
    }

    #[test]
    fn counts_clue_cells_narrower_than_grid_cells() {
        // 18-pixel clue cells beside 24-pixel grid cells: the top strip is
        // 3 grid cells deep and the left one 3.75, but they hold 4 and 5 clue cells.
        let sketch = Sketch {
            clue_cell: Some(18),
            ..Sketch::new((15, 10), (4, 5))
        };
        let lattice = lattice_of(&sketch.draw()).unwrap();
        assert_eq!(summary(&lattice), (Orientation::Upright, 15, 10, 4, 5));
        for (row, column) in [(0, 5), (2, 7), (4, 0), (6, 2), (14, 20)] {
            let p = lattice.point(row, column);
            let (x, y) = sketch.at(row, column);
            assert!(
                (p.x - f64::from(x)).abs() < 1.5 && (p.y - f64::from(y)).abs() < 1.5,
                "point ({row}, {column}) is at {p:?}, drawn at ({x}, {y})"
            );
        }
    }

    /// A strip 200 pixels long and 270 wide with 9 clue cells, its lines bent
    /// by `first` at one end to `last` at the other, and a stem in every cell, as in a column of 1s.
    fn bent_strip(first: f64, last: f64) -> Straightened {
        let rows = (0..200)
            .map(|r| {
                let bend = first + (last - first) * f64::from(r) / 199.0;
                let mut row = vec![0.0; 271];
                for k in 0..9 {
                    let at = |t: f64| (bent(t, bend) * 270.0).round() as usize;
                    row[at(f64::from(k) / 9.0)] = 0.3;
                    // Digits take up under half of each cell's height.
                    if r % 20 < 9 {
                        row[at((f64::from(k) + 0.45) / 9.0)] = 1.0;
                    }
                }
                row
            })
            .collect();
        Straightened {
            from: 100.0,
            to: 300.0,
            rows,
        }
    }

    #[test]
    fn a_strips_bend_can_change_along_it() {
        for (first, last) in [(0.15, 0.05), (0.0, 0.12), (0.1, 0.1), (0.0, 0.0)] {
            let bend = strip_bend(&bent_strip(first, last), 9);
            for (position, want) in [(100.0, first), (200.0, (first + last) / 2.0), (300.0, last)] {
                let got = bend.at(position);
                assert!(
                    (got - want).abs() < 0.03,
                    "{first} to {last}: {got:.3} at {position}, expected {want:.3}"
                );
            }
        }
    }

    #[test]
    fn a_strip_without_printed_lines_has_no_bend() {
        let mut strip = bent_strip(0.15, 0.05);
        for row in strip.rows.iter_mut().flatten() {
            if *row < 1.0 {
                *row = 0.0;
            }
        }
        assert_eq!(strip_bend(&strip, 9).at(200.0), 0.0);
    }

    /// Beside a spine the page curves away, and the outer clue cells look narrower than the inner ones.
    #[test]
    fn strip_lines_follow_a_curved_page() {
        for bend in [-0.12, 0.06, 0.12] {
            let sketch = Sketch {
                left_bend: bend,
                ..Sketch::new((15, 10), (4, 9))
            };
            let lattice = lattice_of(&sketch.draw()).unwrap();
            assert_eq!(summary(&lattice), (Orientation::Upright, 15, 10, 4, 9));
            for column in 0..=9 {
                let (p, (x, _)) = (lattice.point(9, column), sketch.at(9, column));
                assert!(
                    (p.x - f64::from(x)).abs() < 2.0,
                    "bend {bend}: line {column} is at {:.1}, drawn at {x}",
                    p.x
                );
            }
        }
    }

    #[test]
    fn rejects_a_puzzle_cut_off_at_the_edge() {
        let sketch = Sketch {
            origin: (600, 50),
            ..PUZZLE
        };
        assert_eq!(lattice_of(&sketch.draw()), Err(Reason::CutOffAtEdge));
    }

    #[test]
    fn rejects_a_grid_without_thick_lines() {
        let sketch = Sketch {
            rhythm: false,
            ..PUZZLE
        };
        assert_eq!(lattice_of(&sketch.draw()), Err(Reason::NoFiveCellRhythm));
    }

    #[test]
    fn rejects_a_grid_without_clue_strips() {
        let sketch = Sketch::new((15, 10), (0, 0));
        assert_eq!(lattice_of(&sketch.draw()), Err(Reason::NoClueStrips));
    }

    #[test]
    fn rejects_lines_through_the_corner() {
        let sketch = Sketch {
            fill_corner: true,
            ..PUZZLE
        };
        assert_eq!(lattice_of(&sketch.draw()), Err(Reason::CornerNotEmpty));
    }
}
