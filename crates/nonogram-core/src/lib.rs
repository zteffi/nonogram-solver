//! Clues, solutions, the clues file format, clue checks and the solver.

mod checks;
mod clue_file;
mod clues;
mod marks;
mod solution;
mod solve;

pub use checks::{CheckFailure, check};
pub use clue_file::{ClueFile, ClueFileError};
pub use clues::{Axis, ClueRef, Clues};
pub use marks::{Mark, Marks, MarksError};
pub use solution::Solution;
pub use solve::{SolveOutcome, solve};
