use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use nonogram_core::{ClueFile, Solution, SolveOutcome, check, solve};
use nonogram_reader::DEFAULT_THRESHOLD;
use nonogram_vision::{DebugImages, Lattice, Orientation, crop_clue_cells, detect, mosaic};

mod export_crops;
mod hint;
mod photo_file;
mod read_clues;
mod read_marks;
mod solve;

/// Exit codes, so scripts can tell failures apart. clap uses 2 for usage errors.
const EXIT_BAD_INPUT: u8 = 1;
const EXIT_CHECK_FAILED: u8 = 3;
const EXIT_NO_SOLUTION: u8 = 4;
const EXIT_MULTIPLE: u8 = 5;
const EXIT_CORRECTION: u8 = 6;

/// A confidence threshold: a finite number from 0 to 1.
fn parse_threshold(text: &str) -> Result<f32, String> {
    let value: f32 = text.parse().map_err(|err| format!("{err}"))?;
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err("must be a number from 0 to 1".into())
    }
}

#[derive(Parser)]
#[command(name = "nonogram", version, about = "Solve nonograms from photos")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Solve a puzzle from a clues file and print the grid.
    SolveClues {
        /// Path to the clues file.
        path: PathBuf,
        /// Print each cell as two characters, so the grid looks square in a terminal.
        #[arg(long)]
        wide: bool,
    },
    /// Solve the puzzle in a photo: print the grid, and write a draft clues file and the photo with the solution drawn on it.
    Solve {
        /// Path to the photo, a JPEG or PNG.
        photo: PathBuf,
        /// Solve this corrected clues file instead of reading the photo's clues.
        #[arg(long)]
        clues: Option<PathBuf>,
        /// Directory to write `<photo name>.clues.txt` and `<photo name>.solved.jpg` into.
        #[arg(long, default_value = ".")]
        out: PathBuf,
        /// Print each cell as two characters, so the grid looks square in a terminal.
        #[arg(long)]
        wide: bool,
    },
    /// Check a partly solved puzzle in a photo: print a correction or one hint, and write the photo with it drawn on.
    Hint {
        /// Path to the photo, a JPEG or PNG.
        photo: PathBuf,
        /// Directory to write `<photo name>.hint.jpg` into.
        #[arg(long, default_value = ".")]
        out: PathBuf,
    },
    /// Find the puzzle in a photo and print its size.
    Detect {
        /// Path to the photo, a JPEG or PNG.
        photo: PathBuf,
        /// Write an image of each detection step into this directory.
        #[arg(long)]
        debug_dir: Option<PathBuf>,
    },
    /// Save labeled clue-cell crops from a photo and its checked clues file, for training.
    ExportCrops {
        /// Path to the photo, a JPEG or PNG.
        photo: PathBuf,
        /// Path to the clues file for that photo, with no `?` marks left.
        clues: PathBuf,
        /// Directory to write the crops into, in a folder named after the photo.
        #[arg(long)]
        out: PathBuf,
    },
    /// Read a photo's clues and print them as a draft clues file.
    ReadClues {
        /// Path to the photo, a JPEG or PNG.
        photo: PathBuf,
        /// Mark a number with `?` when the model's confidence is below this.
        #[arg(long, default_value_t = DEFAULT_THRESHOLD, value_parser = parse_threshold)]
        threshold: f32,
    },
    /// Read what's drawn in each grid cell of a photo and print it as a draft marks file.
    ReadMarks {
        /// Path to the photo, a JPEG or PNG.
        photo: PathBuf,
        /// Write the photo, upright, with the marks drawn on it. A JPEG, or a PNG if the path ends in .png.
        #[arg(long)]
        debug_image: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::SolveClues { path, wide } => solve_clues(&path, wide),
        Command::Solve {
            photo,
            clues,
            out,
            wide,
        } => solve::solve(&photo, clues.as_deref(), &out, wide),
        Command::Hint { photo, out } => hint::hint(&photo, &out),
        Command::Detect { photo, debug_dir } => detect_puzzle(&photo, debug_dir.as_deref()),
        Command::ExportCrops { photo, clues, out } => {
            export_crops::export_crops(&photo, &clues, &out)
        }
        Command::ReadClues { photo, threshold } => read_clues::read_clues(&photo, threshold),
        Command::ReadMarks { photo, debug_image } => {
            read_marks::read_marks(&photo, debug_image.as_deref())
        }
    }
}

fn detect_puzzle(path: &Path, debug_dir: Option<&Path>) -> ExitCode {
    let photo = match photo_file::load(path) {
        Ok(photo) => photo,
        Err(code) => return code,
    };
    let mut debug = debug_dir.map(|_| DebugImages::default());
    let result = detect(&photo, debug.as_mut());
    // Write the debug images even when detection fails: they show where it went wrong.
    if let (Some(dir), Some(mut debug)) = (debug_dir, debug) {
        if let Ok(lattice) = &result {
            debug.add("clue-cells", mosaic(&crop_clue_cells(&photo, lattice)));
        }
        if let Err(err) = write_images(dir, &debug) {
            eprintln!(
                "error: can't write debug images to {}: {err}",
                dir.display()
            );
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    }
    match result {
        Ok(lattice) => {
            print!("{}", describe(&lattice));
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {}: {err}", path.display());
            ExitCode::from(EXIT_BAD_INPUT)
        }
    }
}

fn write_images(dir: &Path, debug: &DebugImages) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(dir)?;
    for (name, image) in &debug.images {
        image.save(dir.join(format!("{name}.png")))?;
    }
    Ok(())
}

fn describe(lattice: &Lattice) -> String {
    let turned = match lattice.orientation {
        Orientation::Upright => "upright",
        Orientation::Clockwise90 => "turned clockwise",
        Orientation::Rotated180 => "upside down",
        Orientation::CounterClockwise90 => "turned counterclockwise",
    };
    let (width, height) = lattice.clue_cell_size();
    format!(
        "grid {}x{}, {turned}\nclue cells: {} above each column, {} left of each row\nclue cell size: {:.0}x{:.0} px\n",
        lattice.grid_width,
        lattice.grid_height,
        lattice.top_depth,
        lattice.left_depth,
        width,
        height
    )
}

/// The solution as ASCII, each cell doubled when `wide`.
fn grid_text(solution: &Solution, wide: bool) -> String {
    let ascii = solution.to_ascii();
    if wide {
        ascii
            .chars()
            .flat_map(|c| if c == '\n' { vec![c] } else { vec![c, c] })
            .collect()
    } else {
        ascii
    }
}

fn solve_clues(path: &Path, wide: bool) -> ExitCode {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("error: can't read {}: {err}", path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    let file = match ClueFile::parse(&text) {
        Ok(file) => file,
        Err(err) => {
            eprintln!("error: {}: {err}", path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    if !file.doubtful.is_empty() {
        eprintln!(
            "warning: {} clue(s) still marked with `?`",
            file.doubtful.len()
        );
    }

    let failures = check(&file.clues);
    if !failures.is_empty() {
        for failure in &failures {
            eprintln!("check failed: {failure}");
        }
        return ExitCode::from(EXIT_CHECK_FAILED);
    }

    match solve(&file.clues) {
        SolveOutcome::Unique(solution) => {
            print!("{}", grid_text(&solution, wide));
            ExitCode::SUCCESS
        }
        SolveOutcome::NoSolution => {
            eprintln!("no solution: at least one clue is wrong");
            ExitCode::from(EXIT_NO_SOLUTION)
        }
        SolveOutcome::Multiple(first, second) => {
            eprintln!("more than one solution: at least one clue is wrong");
            print!("{}\n{}", grid_text(&first, wide), grid_text(&second, wide));
            ExitCode::from(EXIT_MULTIPLE)
        }
    }
}
