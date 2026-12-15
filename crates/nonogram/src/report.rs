use nonogram_core::{Axis, ClueFile, ClueRef, Clues};
use nonogram_vision::{Lattice, Orientation, Point, Reason};
use thiserror::Error;

/// Everything `solve_photo` found out about a photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub puzzle: Puzzle,
    /// Every clue number: rows top to bottom, then columns left to right,
    /// each line in reading order. A line with no filled cells has one clue, 0.
    pub clues: Vec<Clue>,
    /// One message per failed check, from `CheckFailure`'s `Display`. Empty when every check passes.
    pub check_failures: Vec<String>,
    pub outcome: Outcome,
}

/// The puzzle's lattice in the photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Puzzle {
    pub orientation: Orientation,
    pub grid_width: u32,
    pub grid_height: u32,
    pub top_depth: u32,
    pub left_depth: u32,
    /// Every lattice line crossing, in the upright photo's pixels, as `Lattice::points` lists them.
    pub points: Vec<Point>,
}

impl Puzzle {
    pub(crate) fn from_lattice(lattice: &Lattice) -> Puzzle {
        Puzzle {
            orientation: lattice.orientation,
            grid_width: lattice.grid_width as u32,
            grid_height: lattice.grid_height as u32,
            top_depth: lattice.top_depth as u32,
            left_depth: lattice.left_depth as u32,
            points: lattice.points().to_vec(),
        }
    }

    /// The lattice these fields describe.
    pub fn lattice(&self) -> Lattice {
        Lattice::new(
            self.orientation,
            (self.grid_width as usize, self.grid_height as usize),
            (self.top_depth as usize, self.left_depth as usize),
            self.points.clone(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clue {
    pub axis: Axis,
    /// 0-based, like `ClueRef`.
    pub line: u32,
    pub index: u32,
    pub value: u32,
    /// The reader's confidence; 1.0 for clues from an override file.
    pub confidence: f32,
    pub doubtful: bool,
    /// The clue cell that holds it, as `Lattice::column_clue_cell` and
    /// `row_clue_cell` count slots. `None` when the line has more clues than its strip has cells.
    pub slot: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Grid cells row by row, `true` when filled.
    Unique {
        filled: Vec<bool>,
    },
    NoSolution,
    Multiple {
        first: Vec<bool>,
        second: Vec<bool>,
    },
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum PhotoError {
    /// `ImageDecodeError`'s message.
    #[error("{0}")]
    ImageDecode(String),
    #[error("no puzzle found: {0}")]
    NoPuzzleFound(Reason),
    /// `ModelLoadError`'s message.
    #[error("{0}")]
    ModelLoad(String),
    #[error("the clues file: {0}")]
    BadClues(String),
    #[error(
        "the clues describe a {clues_width}x{clues_height} puzzle, but the photo shows {grid_width}x{grid_height}"
    )]
    CluesDontFit {
        clues_width: u32,
        clues_height: u32,
        grid_width: u32,
        grid_height: u32,
    },
}

/// The report's clues as a clues file, with `?` marks on the doubtful ones.
pub fn clue_file_text(report: &Report) -> String {
    let mut clues = Clues {
        rows: vec![Vec::new(); report.puzzle.grid_height as usize],
        columns: vec![Vec::new(); report.puzzle.grid_width as usize],
    };
    let mut doubtful = Vec::new();
    for clue in &report.clues {
        let line = clue.line as usize;
        let lines = match clue.axis {
            Axis::Row => &mut clues.rows,
            Axis::Column => &mut clues.columns,
        };
        // A lone 0 is an empty line.
        if clue.value != 0 {
            lines[line].push(clue.value);
        }
        if clue.doubtful {
            doubtful.push(ClueRef {
                axis: clue.axis,
                line,
                index: clue.index as usize,
            });
        }
    }
    ClueFile { clues, doubtful }.to_text()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clue(axis: Axis, value: u32) -> Clue {
        Clue {
            axis,
            line: 0,
            index: 0,
            value,
            confidence: 1.0,
            doubtful: false,
            slot: Some(0),
        }
    }

    #[test]
    fn an_empty_line_is_written_as_0() {
        let report = Report {
            puzzle: Puzzle {
                orientation: Orientation::Upright,
                grid_width: 1,
                grid_height: 1,
                top_depth: 1,
                left_depth: 1,
                points: Vec::new(),
            },
            clues: vec![clue(Axis::Row, 0), clue(Axis::Column, 0)],
            check_failures: Vec::new(),
            outcome: Outcome::NoSolution,
        };
        let file = ClueFile::parse(&clue_file_text(&report)).unwrap();
        assert_eq!(file.clues.rows, vec![Vec::<u32>::new()]);
        assert_eq!(file.clues.columns, vec![Vec::<u32>::new()]);
    }
}
