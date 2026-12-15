/// A point in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// How the puzzle is turned in the photo. `Clockwise90` means the photo
/// shows the puzzle turned a quarter turn clockwise, so its clue corner is
/// at the top right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Orientation {
    Upright,
    Clockwise90,
    Rotated180,
    CounterClockwise90,
}

/// The puzzle's cell lattice: the solving grid plus the two clue strips, in
/// the puzzle's own orientation, with every line crossing's position in the
/// photo.
///
/// Lines are numbered from the top-left of the whole lattice: horizontal
/// lines `0..=top_depth + grid_height`, vertical lines
/// `0..=left_depth + grid_width`. The corner block above the row clues and
/// left of the column clues has no cells, but its points are still filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct Lattice {
    pub orientation: Orientation,
    pub grid_width: usize,
    pub grid_height: usize,
    /// Clue cells above each column, that is, the column clue strip's depth.
    pub top_depth: usize,
    /// Clue cells left of each row, that is, the row clue strip's depth.
    pub left_depth: usize,
    points: Vec<Point>,
}

impl Lattice {
    /// `points` holds `top_depth + grid_height + 1` rows of
    /// `left_depth + grid_width + 1` points each.
    pub fn new(
        orientation: Orientation,
        (grid_width, grid_height): (usize, usize),
        (top_depth, left_depth): (usize, usize),
        points: Vec<Point>,
    ) -> Lattice {
        assert_eq!(
            points.len(),
            (top_depth + grid_height + 1) * (left_depth + grid_width + 1),
            "one point per line crossing"
        );
        Lattice {
            orientation,
            grid_width,
            grid_height,
            top_depth,
            left_depth,
            points,
        }
    }

    /// Every line crossing, row by row, as `Lattice::new` takes them.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Where horizontal line `row` crosses vertical line `column`.
    pub fn point(&self, row: usize, column: usize) -> Point {
        let columns = self.left_depth + self.grid_width + 1;
        assert!(column < columns, "column {column} is outside the lattice");
        self.points[row * columns + column]
    }

    /// Corners of the cell below horizontal line `row` and right of vertical
    /// line `column`: top left, top right, bottom right, bottom left.
    pub fn cell(&self, row: usize, column: usize) -> [Point; 4] {
        [
            self.point(row, column),
            self.point(row, column + 1),
            self.point(row + 1, column + 1),
            self.point(row + 1, column),
        ]
    }

    /// The solving grid's cell in grid row `row` and grid column `column`.
    pub fn grid_cell(&self, row: usize, column: usize) -> [Point; 4] {
        self.cell(self.top_depth + row, self.left_depth + column)
    }

    /// The `slot`-th clue cell above grid column `column`, counted from the top.
    pub fn column_clue_cell(&self, column: usize, slot: usize) -> [Point; 4] {
        assert!(
            slot < self.top_depth,
            "slot {slot} is outside the column clues"
        );
        self.cell(slot, self.left_depth + column)
    }

    /// The `slot`-th clue cell left of grid row `row`, counted from the left.
    pub fn row_clue_cell(&self, row: usize, slot: usize) -> [Point; 4] {
        assert!(
            slot < self.left_depth,
            "slot {slot} is outside the row clues"
        );
        self.cell(self.top_depth + row, slot)
    }

    /// Median width and height of the clue cells, in the lattice's pixels.
    pub fn clue_cell_size(&self) -> (f64, f64) {
        let cells = (0..self.grid_width)
            .flat_map(|c| (0..self.top_depth).map(move |k| self.column_clue_cell(c, k)))
            .chain(
                (0..self.grid_height)
                    .flat_map(|r| (0..self.left_depth).map(move |k| self.row_clue_cell(r, k))),
            );
        let distance = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y);
        let (mut widths, mut heights): (Vec<f64>, Vec<f64>) = cells
            .map(|[tl, tr, _, bl]| (distance(tl, tr), distance(tl, bl)))
            .unzip();
        let median = |values: &mut Vec<f64>| {
            values.sort_by(f64::total_cmp);
            values.get(values.len() / 2).copied().unwrap_or(0.0)
        };
        (median(&mut widths), median(&mut heights))
    }

    /// The same lattice with every point multiplied by `factor`.
    pub fn scaled(&self, factor: f64) -> Lattice {
        Lattice {
            points: self
                .points
                .iter()
                .map(|p| Point {
                    x: p.x * factor,
                    y: p.y * factor,
                })
                .collect(),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2x1 grid with one clue row above and one clue column to the left,
    /// on a 10-pixel square lattice.
    fn small() -> Lattice {
        let points = (0..3)
            .flat_map(|row| {
                (0..4).map(move |column| Point {
                    x: f64::from(column) * 10.0,
                    y: f64::from(row) * 10.0,
                })
            })
            .collect();
        Lattice::new(Orientation::Upright, (2, 1), (1, 1), points)
    }

    #[test]
    fn points_are_listed_row_by_row() {
        let points = (0..3)
            .flat_map(|r| {
                (0..3).map(move |c| Point {
                    x: c as f64,
                    y: r as f64,
                })
            })
            .collect();
        let lattice = Lattice::new(Orientation::Upright, (1, 1), (1, 1), points);
        assert_eq!(lattice.points().len(), 9);
        assert_eq!(lattice.points()[5], lattice.point(1, 2));
    }

    #[test]
    fn cells_run_clockwise_from_the_top_left() {
        let p = |x, y| Point { x, y };
        assert_eq!(
            small().cell(0, 1),
            [p(10.0, 0.0), p(20.0, 0.0), p(20.0, 10.0), p(10.0, 10.0)]
        );
    }

    #[test]
    fn clue_and_grid_cells_skip_the_strips() {
        let lattice = small();
        assert_eq!(lattice.grid_cell(0, 1)[0], Point { x: 20.0, y: 10.0 });
        assert_eq!(lattice.column_clue_cell(1, 0)[0], Point { x: 20.0, y: 0.0 });
        assert_eq!(lattice.row_clue_cell(0, 0)[0], Point { x: 0.0, y: 10.0 });
    }

    #[test]
    fn clue_cells_measure_10_pixels() {
        assert_eq!(small().clue_cell_size(), (10.0, 10.0));
    }

    #[test]
    fn scaled_multiplies_every_point() {
        assert_eq!(small().scaled(2.0).point(2, 3), Point { x: 60.0, y: 40.0 });
    }

    #[test]
    #[should_panic(expected = "one point per line crossing")]
    fn new_checks_the_point_count() {
        Lattice::new(Orientation::Upright, (2, 1), (1, 1), vec![]);
    }
}
