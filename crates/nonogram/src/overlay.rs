use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use nonogram_core::Axis;
use nonogram_vision::{fill_cells, load_photo, outline_cell};

use crate::report::{Outcome, PhotoError, Report};

const JPEG_QUALITY: u8 = 90;

/// Draws the solution (when unique) and the doubtful clue cells onto the
/// upright photo and returns it as a JPEG. `report` must come from
/// `solve_photo` on the same photo.
pub fn render_overlay(photo: &[u8], report: &Report) -> Result<Vec<u8>, PhotoError> {
    let mut image = load_photo(photo).map_err(|err| PhotoError::ImageDecode(err.to_string()))?;
    let lattice = report.puzzle.lattice();
    if let Outcome::Unique { filled } = &report.outcome {
        fill_cells(&mut image, &lattice, filled);
    }
    for clue in report.clues.iter().filter(|clue| clue.doubtful) {
        let Some(slot) = clue.slot else { continue };
        let (line, slot) = (clue.line as usize, slot as usize);
        let corners = match clue.axis {
            Axis::Row => lattice.row_clue_cell(line, slot),
            Axis::Column => lattice.column_clue_cell(line, slot),
        };
        outline_cell(&mut image, &lattice, corners);
    }
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(Cursor::new(&mut bytes), JPEG_QUALITY)
        .encode_image(&image)
        .map_err(|err| PhotoError::ImageDecode(err.to_string()))?;
    Ok(bytes)
}
