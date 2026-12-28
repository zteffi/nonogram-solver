//! The nonogram solver behind one FFI-friendly API: byte buffers in,
//! plain structs out.

mod check;
mod metadata;
mod overlay;
mod report;
mod solve;

pub use check::{GridCell, GridLine, Page, PageCheck, PageVerdict, check_photo};
pub use metadata::without_metadata;
pub use nonogram_core::{Axis, HintKind};
pub use nonogram_vision::{Orientation, Point, Reason};
pub use overlay::render_overlay;
pub use report::{Clue, Outcome, PhotoError, Puzzle, Report, clue_file_text};
pub use solve::solve_photo;
