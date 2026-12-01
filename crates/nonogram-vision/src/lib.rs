//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod ink;
mod photo;

pub use photo::{ImageDecodeError, load_photo};
