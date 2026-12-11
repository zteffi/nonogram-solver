use std::{fs, path::Path, process::ExitCode};

use image::RgbImage;
use nonogram_vision::load_photo;

use crate::EXIT_BAD_INPUT;

/// Reads and decodes a photo, printing the error and returning exit code 1 on failure.
pub fn load(path: &Path) -> Result<RgbImage, ExitCode> {
    let bytes = fs::read(path).map_err(|err| {
        eprintln!("error: can't read {}: {err}", path.display());
        ExitCode::from(EXIT_BAD_INPUT)
    })?;
    load_photo(&bytes).map_err(|err| {
        eprintln!("error: {}: {err}", path.display());
        ExitCode::from(EXIT_BAD_INPUT)
    })
}
