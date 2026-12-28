//! `check_photo` for Kotlin, through BoltFFI.
//!
//! These types mirror the `nonogram` facade's, so the facade needs no BoltFFI
//! attributes. Every field is named, and every error carries `message`, which
//! becomes Kotlin's `Exception.message`.

use std::sync::{Mutex, MutexGuard, PoisonError};

use boltffi::*;

boltffi::scaffolding!();

#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Row,
    Column,
}

#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    Fill,
    Dot,
}

/// 0-based.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridCell {
    pub row: u32,
    pub column: u32,
}

/// A row or column, 0-based, and its clue numbers: none when it has no filled cells.
#[data]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLine {
    pub axis: Axis,
    pub index: u32,
    pub numbers: Vec<u32>,
}

/// A clue number and where it is: its line, 0-based, and its index in the line.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clue {
    pub axis: Axis,
    pub line: u32,
    pub index: u32,
    pub value: u32,
}

#[data]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageVerdict {
    /// Every wrong cell, row by row.
    Correction {
        cells: Vec<GridCell>,
    },
    /// `line` is `None` when no single row or column proves the cell.
    Hint {
        cell: GridCell,
        kind: HintKind,
        line: Option<GridLine>,
    },
    Solved,
    /// The whole solution, drawn on request. `wrong` lists the cells the page
    /// fills by mistake, row by row; they're crossed.
    Solution {
        wrong: Vec<GridCell>,
    },
    /// The doubtful clues, when the clues as read don't have a single solution.
    Unreadable {
        clues: Vec<Clue>,
    },
    NoSingleSolution,
}

/// What `check_photo` found, ready to show.
#[data]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageCheck {
    pub verdict: PageVerdict,
    /// What the verdict says, in English.
    pub caption: String,
    /// The upright photo with the verdict drawn on it, as a JPEG.
    pub overlay: Vec<u8>,
}

/// Why no puzzle was found.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// `message` is the facade error's `Display`, in English.
#[data]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhotoError {
    #[error("{message}")]
    ImageDecode { message: String },
    #[error("{message}")]
    NoPuzzleFound { reason: Reason, message: String },
    #[error("{message}")]
    ModelLoad { message: String },
    #[error("{message}")]
    BadClues { message: String },
    #[error("{message}")]
    CluesDontFit { message: String },
    /// A panic in the Rust code, caught before it reaches JNI.
    #[error("{message}")]
    Internal { message: String },
}

/// Finds the puzzle in a JPEG or PNG of a partly solved page and picks one
/// step, as `nonogram::check_photo` does.
#[export]
pub fn check_photo(photo: Vec<u8>) -> Result<PageCheck, PhotoError> {
    guarded(|| nonogram::check_photo(&photo)).map(PageCheck::from)
}

/// The photo without its metadata, as `nonogram::without_metadata` returns it.
#[export]
pub fn without_metadata(photo: Vec<u8>) -> Result<Vec<u8>, PhotoError> {
    guarded(|| nonogram::without_metadata(&photo))
}

/// A checked photo that gives the step after each hint, as `nonogram::Page` does.
/// BoltFFI classes are shared across threads, so the page sits behind a lock.
#[export]
pub struct Page {
    inner: Mutex<nonogram::Page>,
}

#[export]
impl Page {
    pub fn new(photo: Vec<u8>) -> Result<Page, PhotoError> {
        guarded(|| nonogram::Page::check(&photo)).map(|page| Page {
            inner: Mutex::new(page),
        })
    }

    pub fn current(&self) -> PageCheck {
        self.page().current().clone().into()
    }

    /// Follows the current hint and returns the next step.
    pub fn next_hint(&self) -> Result<PageCheck, PhotoError> {
        guarded(|| self.page().next_hint().cloned()).map(PageCheck::from)
    }

    /// Shows the whole solution, when it's known.
    pub fn solve(&self) -> Result<PageCheck, PhotoError> {
        guarded(|| self.page().solve().cloned()).map(PageCheck::from)
    }
}

impl Page {
    /// The page, even after a panic poisoned the lock. Such a panic is already
    /// reported as `PhotoError::Internal`; the page may be partway through a step.
    fn page(&self) -> MutexGuard<'_, nonogram::Page> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl From<nonogram::PageCheck> for PageCheck {
    fn from(check: nonogram::PageCheck) -> PageCheck {
        PageCheck {
            verdict: check.verdict.into(),
            caption: check.caption,
            overlay: check.overlay,
        }
    }
}

/// Runs `check`, turning a panic into `PhotoError::Internal`. BoltFFI's
/// exports don't catch panics, and one unwinding into JNI aborts the app.
fn guarded<T>(check: impl FnOnce() -> Result<T, nonogram::PhotoError>) -> Result<T, PhotoError> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)) {
        Ok(result) => result.map_err(PhotoError::from),
        Err(payload) => {
            let what = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic".into());
            Err(PhotoError::Internal {
                message: format!("internal error: {what}"),
            })
        }
    }
}

impl From<nonogram::Axis> for Axis {
    fn from(axis: nonogram::Axis) -> Axis {
        match axis {
            nonogram::Axis::Row => Axis::Row,
            nonogram::Axis::Column => Axis::Column,
        }
    }
}

impl From<nonogram::HintKind> for HintKind {
    fn from(kind: nonogram::HintKind) -> HintKind {
        match kind {
            nonogram::HintKind::Fill => HintKind::Fill,
            nonogram::HintKind::Dot => HintKind::Dot,
        }
    }
}

impl From<nonogram::GridCell> for GridCell {
    fn from(cell: nonogram::GridCell) -> GridCell {
        GridCell {
            row: cell.row,
            column: cell.column,
        }
    }
}

impl From<nonogram::GridLine> for GridLine {
    fn from(line: nonogram::GridLine) -> GridLine {
        GridLine {
            axis: line.axis.into(),
            index: line.index,
            numbers: line.numbers,
        }
    }
}

impl From<nonogram::Clue> for Clue {
    fn from(clue: nonogram::Clue) -> Clue {
        Clue {
            axis: clue.axis.into(),
            line: clue.line,
            index: clue.index,
            value: clue.value,
        }
    }
}

impl From<nonogram::PageVerdict> for PageVerdict {
    fn from(verdict: nonogram::PageVerdict) -> PageVerdict {
        match verdict {
            nonogram::PageVerdict::Correction { cells } => PageVerdict::Correction {
                cells: cells.into_iter().map(GridCell::from).collect(),
            },
            nonogram::PageVerdict::Hint { cell, kind, line } => PageVerdict::Hint {
                cell: cell.into(),
                kind: kind.into(),
                line: line.map(GridLine::from),
            },
            nonogram::PageVerdict::Solved => PageVerdict::Solved,
            nonogram::PageVerdict::Solution { wrong } => PageVerdict::Solution {
                wrong: wrong.into_iter().map(GridCell::from).collect(),
            },
            nonogram::PageVerdict::Unreadable { clues } => PageVerdict::Unreadable {
                clues: clues.into_iter().map(Clue::from).collect(),
            },
            nonogram::PageVerdict::NoSingleSolution => PageVerdict::NoSingleSolution,
        }
    }
}

impl From<nonogram::Reason> for Reason {
    fn from(reason: nonogram::Reason) -> Reason {
        match reason {
            nonogram::Reason::NoGrid => Reason::NoGrid,
            nonogram::Reason::CutOffAtEdge => Reason::CutOffAtEdge,
            nonogram::Reason::NoFiveCellRhythm => Reason::NoFiveCellRhythm,
            nonogram::Reason::NoClueStrips => Reason::NoClueStrips,
            nonogram::Reason::CornerNotEmpty => Reason::CornerNotEmpty,
        }
    }
}

impl From<nonogram::PhotoError> for PhotoError {
    fn from(error: nonogram::PhotoError) -> PhotoError {
        let message = error.to_string();
        match error {
            nonogram::PhotoError::ImageDecode(_) => PhotoError::ImageDecode { message },
            nonogram::PhotoError::NoPuzzleFound(reason) => PhotoError::NoPuzzleFound {
                reason: reason.into(),
                message,
            },
            nonogram::PhotoError::ModelLoad(_) => PhotoError::ModelLoad { message },
            nonogram::PhotoError::BadClues(_) => PhotoError::BadClues { message },
            nonogram::PhotoError::CluesDontFit { .. } => PhotoError::CluesDontFit { message },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_correction_keeps_its_cells_in_order() {
        let verdict = nonogram::PageVerdict::Correction {
            cells: vec![
                nonogram::GridCell { row: 0, column: 3 },
                nonogram::GridCell { row: 2, column: 1 },
            ],
        };

        assert_eq!(
            PageVerdict::from(verdict),
            PageVerdict::Correction {
                cells: vec![
                    GridCell { row: 0, column: 3 },
                    GridCell { row: 2, column: 1 }
                ],
            }
        );
    }

    #[test]
    fn a_hint_keeps_its_cell_kind_and_line() {
        let verdict = nonogram::PageVerdict::Hint {
            cell: nonogram::GridCell { row: 4, column: 7 },
            kind: nonogram::HintKind::Dot,
            line: Some(nonogram::GridLine {
                axis: nonogram::Axis::Column,
                index: 7,
                numbers: vec![2, 1],
            }),
        };

        assert_eq!(
            PageVerdict::from(verdict),
            PageVerdict::Hint {
                cell: GridCell { row: 4, column: 7 },
                kind: HintKind::Dot,
                line: Some(GridLine {
                    axis: Axis::Column,
                    index: 7,
                    numbers: vec![2, 1],
                }),
            }
        );
    }

    #[test]
    fn a_hint_that_isnt_a_logical_step_has_no_line() {
        let verdict = nonogram::PageVerdict::Hint {
            cell: nonogram::GridCell { row: 1, column: 0 },
            kind: nonogram::HintKind::Fill,
            line: None,
        };

        assert_eq!(
            PageVerdict::from(verdict),
            PageVerdict::Hint {
                cell: GridCell { row: 1, column: 0 },
                kind: HintKind::Fill,
                line: None
            }
        );
    }

    #[test]
    fn solved_and_no_single_solution_carry_over() {
        assert_eq!(
            PageVerdict::from(nonogram::PageVerdict::Solved),
            PageVerdict::Solved
        );
        assert_eq!(
            PageVerdict::from(nonogram::PageVerdict::NoSingleSolution),
            PageVerdict::NoSingleSolution
        );
    }

    #[test]
    fn a_solution_keeps_the_wrongly_filled_cells() {
        let verdict = nonogram::PageVerdict::Solution {
            wrong: vec![nonogram::GridCell { row: 2, column: 1 }],
        };

        assert_eq!(
            PageVerdict::from(verdict),
            PageVerdict::Solution {
                wrong: vec![GridCell { row: 2, column: 1 }]
            }
        );
    }

    #[test]
    fn unreadable_keeps_where_each_doubtful_clue_is_and_its_value() {
        let verdict = nonogram::PageVerdict::Unreadable {
            clues: vec![nonogram::Clue {
                axis: nonogram::Axis::Row,
                line: 5,
                index: 1,
                value: 13,
                confidence: 0.4,
                doubtful: true,
                slot: Some(2),
            }],
        };

        assert_eq!(
            PageVerdict::from(verdict),
            PageVerdict::Unreadable {
                clues: vec![Clue {
                    axis: Axis::Row,
                    line: 5,
                    index: 1,
                    value: 13
                }],
            }
        );
    }

    #[test]
    fn every_error_keeps_the_facades_message() {
        let cases = [
            (
                nonogram::PhotoError::ImageDecode("bad JPEG".into()),
                PhotoError::ImageDecode {
                    message: "bad JPEG".into(),
                },
            ),
            (
                nonogram::PhotoError::NoPuzzleFound(nonogram::Reason::NoGrid),
                PhotoError::NoPuzzleFound {
                    reason: Reason::NoGrid,
                    message: "no puzzle found: nothing in the photo looks like a grid".into(),
                },
            ),
            (
                nonogram::PhotoError::ModelLoad("no model".into()),
                PhotoError::ModelLoad {
                    message: "no model".into(),
                },
            ),
            (
                nonogram::PhotoError::BadClues("line 3".into()),
                PhotoError::BadClues {
                    message: "the clues file: line 3".into(),
                },
            ),
            (
                nonogram::PhotoError::CluesDontFit {
                    clues_width: 10,
                    clues_height: 15,
                    grid_width: 15,
                    grid_height: 15,
                },
                PhotoError::CluesDontFit {
                    message: "the clues describe a 10x15 puzzle, but the photo shows 15x15".into(),
                },
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(PhotoError::from(error), expected);
        }
    }

    #[test]
    fn a_panic_becomes_an_internal_error_with_its_message() {
        let result: Result<(), PhotoError> = guarded(|| panic!("index out of bounds: 7"));

        assert_eq!(
            result,
            Err(PhotoError::Internal {
                message: "internal error: index out of bounds: 7".into()
            })
        );
    }

    #[test]
    fn a_facade_error_passes_through_guarded() {
        let result: Result<(), PhotoError> =
            guarded(|| Err(nonogram::PhotoError::ModelLoad("no model".into())));

        assert_eq!(
            result,
            Err(PhotoError::ModelLoad {
                message: "no model".into()
            })
        );
    }

    #[test]
    fn an_errors_display_is_its_message() {
        let error = PhotoError::NoPuzzleFound {
            reason: Reason::NoGrid,
            message: "no puzzle found: x".into(),
        };

        assert_eq!(error.to_string(), "no puzzle found: x");
    }
}
