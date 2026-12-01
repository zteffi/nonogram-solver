//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod curve;
mod ink;
mod lattice;
mod lines;
mod photo;
mod runs;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
