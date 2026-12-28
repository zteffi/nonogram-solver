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
pub use overlay::{
    cross_cell, dot_cell, faint_dot_cell, fill_cells, fill_cells_faint, outline_cell, tint_line,
};
pub use photo::{ImageDecodeError, load_photo, without_metadata};
pub use structure::Reason;
