//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod cover;
mod crop;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod marks;
mod overlay;
mod photo;
mod rhythm;
mod runs;
mod structure;

pub use crop::{ClueCells, PATCH_SIZE, crop_clue_cells, mosaic};
pub use detect::{DebugImages, NoPuzzleFound, detect};
pub use lattice::{Lattice, Orientation, Point};
pub use marks::{draw_marks, read_marks};
pub use overlay::{fill_cells, outline_cell};
pub use photo::{ImageDecodeError, load_photo};
pub use structure::Reason;
