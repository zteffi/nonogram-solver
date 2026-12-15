//! The nonogram solver behind one FFI-friendly API: byte buffers in,
//! plain structs out.

mod overlay;
mod report;
mod solve;

pub use nonogram_core::Axis;
pub use nonogram_vision::{Orientation, Point, Reason};
pub use overlay::render_overlay;
pub use report::{Clue, Outcome, PhotoError, Puzzle, Report, clue_file_text};
pub use solve::solve_photo;
