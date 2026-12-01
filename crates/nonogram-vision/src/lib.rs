//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod photo;
mod rhythm;
mod runs;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
