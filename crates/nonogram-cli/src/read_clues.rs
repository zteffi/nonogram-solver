use std::{path::Path, process::ExitCode};

use nonogram_reader::ClueReader;
use nonogram_vision::{crop_clue_cells, detect};

use crate::{EXIT_BAD_INPUT, photo_file};

static MODEL: &[u8] = include_bytes!("../../../models/clue-reader.onnx");

/// Prints a draft clues file read from `photo_path`, marking numbers below `threshold` with `?`.
pub fn read_clues(photo_path: &Path, threshold: f32) -> ExitCode {
    let photo = match photo_file::load(photo_path) {
        Ok(photo) => photo,
        Err(code) => return code,
    };
    let lattice = match detect(&photo, None) {
        Ok(lattice) => lattice,
        Err(err) => {
            eprintln!("error: {}: {err}", photo_path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    let reader = match ClueReader::new(MODEL) {
        Ok(reader) => reader,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    let cells = crop_clue_cells(&photo, &lattice);
    let file = reader.read_clues(&cells.columns, &cells.rows, threshold);
    println!(
        "# Drafted from {}. Check every number marked ?, then run solve-clues.",
        photo_path.display()
    );
    print!("{}", file.to_text());
    ExitCode::SUCCESS
}
