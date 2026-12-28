use std::{fs, path::Path, process::ExitCode};

use nonogram::{PageVerdict, check_photo};

use crate::{EXIT_BAD_INPUT, EXIT_CORRECTION, solve::write};

/// Checks the page in `photo`, prints the correction or hint, and writes the photo with it drawn on into `out`.
pub fn hint(photo: &Path, out: &Path) -> ExitCode {
    let bytes = match fs::read(photo) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("error: can't read {}: {err}", photo.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    let check = match check_photo(&bytes) {
        Ok(check) => check,
        Err(err) => {
            eprintln!("error: {}: {err}", photo.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };

    let stem = photo.file_stem().unwrap_or(photo.as_os_str());
    let mut name = stem.to_os_string();
    name.push(".hint.jpg");
    if let Err(err) = fs::create_dir_all(out) {
        eprintln!("error: can't write {}: {err}", out.display());
        return ExitCode::from(EXIT_BAD_INPUT);
    }
    if !write(&out.join(name), &check.overlay) {
        return ExitCode::from(EXIT_BAD_INPUT);
    }

    match check.verdict {
        PageVerdict::Hint { .. } | PageVerdict::Solved | PageVerdict::Solution { .. } => {
            println!("{}", check.caption);
            ExitCode::SUCCESS
        }
        PageVerdict::Correction { .. } => {
            println!("{}", check.caption);
            ExitCode::from(EXIT_CORRECTION)
        }
        PageVerdict::Unreadable { .. } | PageVerdict::NoSingleSolution => {
            eprintln!("error: {}: {}", photo.display(), check.caption);
            ExitCode::from(EXIT_BAD_INPUT)
        }
    }
}
