//! Reads clue-cell patches into numbers and assembles them into clues.

mod assemble;
mod layout;
mod reader;

pub use assemble::{CellReading, assemble_clues, assemble_line, number_slots};
pub use layout::{TooManyClues, place_clues};
pub use reader::{ClueReader, DEFAULT_THRESHOLD, ModelLoadError, decode};
