//! Clues, solutions, the clues file format, clue checks and the solver.

mod check_page;
mod checks;
mod clue_file;
mod clues;
mod line_solver;
mod marks;
mod solution;
mod solve;

pub use check_page::{Hint, HintKind, Verdict, check_page};
pub use checks::{CheckFailure, check};
pub use clue_file::{ClueFile, ClueFileError};
pub use clues::{Axis, ClueRef, Clues};
pub use line_solver::{LineCell, solve_line};
pub use marks::{Mark, Marks, MarksError};
pub use solution::Solution;
pub use solve::{SolveOutcome, solve};
