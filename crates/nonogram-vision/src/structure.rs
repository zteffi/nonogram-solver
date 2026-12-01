use std::fmt;

use image::GrayImage;

use crate::candidates::Candidate;
use crate::curve::Curve;
use crate::lattice::{Lattice, Orientation, Point};
use crate::lines::Line;
use crate::rhythm::{Chain, RhythmSettings, chains, median};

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
/// of `flat`, the flattened working image.
pub fn find_lattice(
    candidate: &Candidate,
    flat: &GrayImage,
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
        settings.rhythm,
    );
    let column_chains = chains(
        &candidate.vertical,
        &candidate.horizontal,
        flat,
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
        match build(candidate, grid) {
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

/// Checks the clue strips and the empty corner, then fills in every crossing.
fn build(candidate: &Candidate, grid: &Grid) -> Result<Lattice, Reason> {
    // How far the grid's lines run past each border, in cells, and the curve
    // through their ends: the strip's outer edge.
    let mut depth = [0usize; 4];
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
            depth[s] = beyond.round() as usize;
            edge[s] = Some(strip_edge(grid, side, depth[s], &ends));
        }
    }
    let [top, bottom, left, right] = depth.map(|d| d > 0);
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

    // Lines inside one strip must stop at the grid's edge, not run on into
    // the corner beside the other strip.
    let strips: Vec<(usize, Side)> = (0..4)
        .filter(|&s| depth[s] > 0)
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
            let inside_strip = into > 0.5 && into < depth[s] as f64 - 0.5;
            if inside_strip && grid.beyond(other, end) > 0.5 {
                return Err(Reason::CornerNotEmpty);
            }
        }
    }

    let rows = Ruler::new(grid.rows, (depth[0], &edge[0]), (depth[1], &edge[1]));
    let columns = Ruler::new(grid.columns, (depth[2], &edge[2]), (depth[3], &edge[3]));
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
fn strip_edge(grid: &Grid, side: Side, depth: usize, ends: &[(Point, f64)]) -> Curve {
    let as_sample = |p: Point| match side {
        Side::Top | Side::Bottom => (p.x, p.y),
        Side::Left | Side::Right => (p.y, p.x),
    };
    let samples: Vec<(f64, f64)> = ends
        .iter()
        .filter(|(_, beyond)| (beyond - depth as f64).abs() < 0.5)
        .map(|&(p, _)| as_sample(p))
        .collect();
    Curve::fit(&samples).unwrap_or_else(|| {
        let border = grid.border(side);
        let step = depth as f64 * grid.pitch(side);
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

/// Every line of one direction, found or interpolated, numbered from the
/// outer edge of the strip before the grid.
struct Ruler<'a> {
    chain: &'a Chain,
    before: Option<(usize, &'a Curve)>,
    after: Option<(usize, &'a Curve)>,
}

impl<'a> Ruler<'a> {
    fn new(
        chain: &'a Chain,
        before: (usize, &'a Option<Curve>),
        after: (usize, &'a Option<Curve>),
    ) -> Ruler<'a> {
        let strip = |(depth, edge): (usize, &'a Option<Curve>)| edge.as_ref().map(|e| (depth, e));
        Ruler {
            chain,
            before: strip(before),
            after: strip(after),
        }
    }

    fn before_depth(&self) -> usize {
        self.before.map_or(0, |(depth, _)| depth)
    }

    /// Cells from the first line to the last.
    fn count(&self) -> usize {
        self.before_depth() + self.chain.total() + self.after.map_or(0, |(depth, _)| depth)
    }

    /// The offset of line `index` at `position` along it.
    fn offset(&self, index: usize, position: f64) -> f64 {
        let known = &self.chain.known;
        let before = self.before_depth();
        if index < before {
            // Strip lines are spread evenly between the grid's border and the strip's edge.
            let (depth, edge) = self.before.expect("index is in the strip");
            let t = (before - index) as f64 / depth as f64;
            return (1.0 - t) * known[0].1.curve.at(position) + t * edge.at(position);
        }
        let cell = index - before;
        let total = self.chain.total();
        if cell > total {
            let (depth, edge) = self.after.expect("index is in the strip");
            let t = (cell - total) as f64 / depth as f64;
            return (1.0 - t) * known[known.len() - 1].1.curve.at(position) + t * edge.at(position);
        }
        // Inside the grid, interpolate between the nearest lines found on either side.
        let k = known.partition_point(|(n, _)| *n < cell);
        let (n1, l1) = &known[k];
        if *n1 == cell {
            return l1.curve.at(position);
        }
        let (n0, l0) = &known[k - 1];
        let t = (cell - n0) as f64 / (n1 - n0) as f64;
        (1.0 - t) * l0.curve.at(position) + t * l1.curve.at(position)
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
        find_lattice(&traced.candidates[0], &traced.flat, STRUCTURE)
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
