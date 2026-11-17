/// A solved grid. Cells are stored row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solution {
    width: usize,
    height: usize,
    filled: Vec<bool>,
}

impl Solution {
    /// Panics if `filled` doesn't hold exactly `width * height` cells.
    pub fn new(width: usize, height: usize, filled: Vec<bool>) -> Self {
        assert_eq!(
            filled.len(),
            width * height,
            "a {width}x{height} solution needs {} cells",
            width * height
        );
        Self {
            width,
            height,
            filled,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn is_filled(&self, row: usize, column: usize) -> bool {
        self.filled[row * self.width + column]
    }

    /// One text line per row: `#` for a filled cell, `.` for an empty one.
    pub fn to_ascii(&self) -> String {
        let mut out = String::with_capacity((self.width + 1) * self.height);
        for row in 0..self.height {
            for column in 0..self.width {
                out.push(if self.is_filled(row, column) {
                    '#'
                } else {
                    '.'
                });
            }
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_stored_row_by_row() {
        let solution = Solution::new(3, 2, vec![true, false, false, false, false, true]);
        assert!(solution.is_filled(0, 0));
        assert!(solution.is_filled(1, 2));
        assert!(!solution.is_filled(0, 2));
    }

    #[test]
    fn ascii_marks_filled_cells_with_hash() {
        let solution = Solution::new(3, 2, vec![true, false, false, false, false, true]);
        assert_eq!(solution.to_ascii(), "#..\n..#\n");
    }

    #[test]
    #[should_panic(expected = "a 2x2 solution needs 4 cells")]
    fn rejects_wrong_cell_count() {
        let _ = Solution::new(2, 2, vec![true]);
    }
}
