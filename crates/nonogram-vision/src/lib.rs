//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod curve;
mod ink;
mod photo;
mod runs;

pub use photo::{ImageDecodeError, load_photo};
