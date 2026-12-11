//! Reads clue-cell patches into numbers and assembles them into clues.

mod assemble;
mod layout;

pub use assemble::{CellReading, assemble_clues, assemble_line};
pub use layout::{TooManyClues, place_clues};
