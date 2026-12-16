use std::{fs, io::Write, path::Path, process::ExitCode};

use nonogram::{Outcome, PhotoError, Report, clue_file_text, render_overlay, solve_photo};
use nonogram_core::Solution;

use crate::{EXIT_BAD_INPUT, EXIT_CHECK_FAILED, EXIT_MULTIPLE, EXIT_NO_SOLUTION, grid_text};

/// Solves the puzzle in `photo`, writing a draft clues file and the solved overlay into `out`.
pub fn solve(photo: &Path, clues: Option<&Path>, out: &Path, wide: bool) -> ExitCode {
    let stem = photo.file_stem().unwrap_or(photo.as_os_str());
    let named = |suffix: &str| {
        let mut name = stem.to_os_string();
        name.push(suffix);
        out.join(name)
    };
    let draft = named(".clues.txt");
    // Keeps a non-default --out in the commands we suggest.
    let out_flag = if out == Path::new(".") {
        String::new()
    } else {
        format!(" --out {}", out.display())
    };
    let overlay = named(".solved.jpg");

    if clues.is_none() && draft.exists() {
        eprintln!(
            "error: {} already exists and may hold your corrections; solve with it: nonogram solve {} --clues {}{out_flag}",
            draft.display(),
            photo.display(),
            draft.display()
        );
        return ExitCode::from(EXIT_BAD_INPUT);
    }

    let Ok(bytes) = read(fs::read(photo), photo) else {
        return ExitCode::from(EXIT_BAD_INPUT);
    };
    let text = match clues {
        Some(path) => match read(fs::read_to_string(path), path) {
            Ok(text) => Some(text),
            Err(()) => return ExitCode::from(EXIT_BAD_INPUT),
        },
        None => None,
    };

    let report = match solve_photo(&bytes, text.as_deref()) {
        Ok(report) => report,
        Err(PhotoError::BadClues(message)) => {
            let path = clues.unwrap_or(photo);
            eprintln!("error: {}: {message}", path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
        Err(err) => {
            eprintln!("error: {}: {err}", photo.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    let jpeg = match render_overlay(&bytes, &report) {
        Ok(jpeg) => jpeg,
        Err(err) => {
            eprintln!("error: {}: {err}", photo.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };

    if let Err(err) = fs::create_dir_all(out) {
        eprintln!("error: can't write {}: {err}", out.display());
        return ExitCode::from(EXIT_BAD_INPUT);
    }
    if clues.is_none() {
        let header = format!(
            "# Drafted from {}. Check every number marked ?, then solve again with --clues {}{out_flag}.\n",
            photo.display(),
            draft.display()
        );
        if !write_new(&draft, (header + &clue_file_text(&report)).as_bytes()) {
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    }
    if !write(&overlay, &jpeg) {
        return ExitCode::from(EXIT_BAD_INPUT);
    }

    finish(&report, wide)
}

fn read<T>(result: std::io::Result<T>, path: &Path) -> Result<T, ()> {
    result.map_err(|err| eprintln!("error: can't read {}: {err}", path.display()))
}

/// Writes a file and reports it on stderr; false when the write failed.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> bool {
    report_write(fs::write(path, bytes), path)
}

/// Like `write`, but fails rather than overwrite an existing file.
fn write_new(path: &Path, bytes: &[u8]) -> bool {
    let result = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(bytes));
    report_write(result, path)
}

fn report_write(result: std::io::Result<()>, path: &Path) -> bool {
    match result {
        Ok(()) => {
            eprintln!("wrote {}", path.display());
            true
        }
        Err(err) => {
            eprintln!("error: can't write {}: {err}", path.display());
            false
        }
    }
}

/// Reports the outcome the way `solve-clues` does.
fn finish(report: &Report, wide: bool) -> ExitCode {
    let doubtful = report.clues.iter().filter(|clue| clue.doubtful).count();
    if doubtful > 0 {
        eprintln!("warning: {doubtful} clue(s) still marked with `?`");
    }
    if !report.check_failures.is_empty() {
        for failure in &report.check_failures {
            eprintln!("check failed: {failure}");
        }
        return ExitCode::from(EXIT_CHECK_FAILED);
    }
    let grid = |filled: &[bool]| {
        let solution = Solution::new(
            report.puzzle.grid_width as usize,
            report.puzzle.grid_height as usize,
            filled.to_vec(),
        );
        grid_text(&solution, wide)
    };
    match &report.outcome {
        Outcome::Unique { filled } => {
            print!("{}", grid(filled));
            ExitCode::SUCCESS
        }
        Outcome::NoSolution => {
            eprintln!("no solution: at least one clue is wrong");
            ExitCode::from(EXIT_NO_SOLUTION)
        }
        Outcome::Multiple { first, second } => {
            eprintln!("more than one solution: at least one clue is wrong");
            print!("{}\n{}", grid(first), grid(second));
            ExitCode::from(EXIT_MULTIPLE)
        }
    }
}
