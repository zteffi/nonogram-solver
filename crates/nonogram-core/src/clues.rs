use std::fmt;

/// The set of lines a clue belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    Row,
    Column,
}

impl fmt::Display for Axis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Axis::Row => "row",
            Axis::Column => "column",
        })
    }
}

/// Position of one clue number. `line` and `index` are 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClueRef {
    pub axis: Axis,
    pub line: usize,
    pub index: usize,
}

/// Row clues top to bottom, each read left to right, and column clues left
/// to right, each read top to bottom. A line with no filled cells has an
/// empty clue list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clues {
    pub rows: Vec<Vec<u32>>,
    pub columns: Vec<Vec<u32>>,
}

impl Clues {
    pub fn width(&self) -> usize {
        self.columns.len()
    }

    pub fn height(&self) -> usize {
        self.rows.len()
    }

    pub fn lines(&self, axis: Axis) -> &[Vec<u32>] {
        match axis {
            Axis::Row => &self.rows,
            Axis::Column => &self.columns,
        }
    }

    /// Number of cells in each line of `axis`: a row spans the full width.
    pub fn line_length(&self, axis: Axis) -> usize {
        match axis {
            Axis::Row => self.width(),
            Axis::Column => self.height(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_and_line_lengths_follow_the_clue_lists() {
        let clues = Clues {
            rows: vec![vec![1], vec![], vec![2]],
            columns: vec![vec![1], vec![2]],
        };
        assert_eq!(clues.width(), 2);
        assert_eq!(clues.height(), 3);
        assert_eq!(clues.line_length(Axis::Row), 2);
        assert_eq!(clues.line_length(Axis::Column), 3);
        assert_eq!(clues.lines(Axis::Column), &[vec![1], vec![2]]);
    }

    #[test]
    fn axis_displays_in_lowercase() {
        assert_eq!(Axis::Row.to_string(), "row");
        assert_eq!(Axis::Column.to_string(), "column");
    }
}
