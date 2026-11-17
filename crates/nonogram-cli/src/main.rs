use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use nonogram_core::{ClueFile, SolveOutcome, check, solve};

/// Exit codes, so scripts can tell failures apart. clap uses 2 for usage errors.
const EXIT_BAD_INPUT: u8 = 1;
const EXIT_CHECK_FAILED: u8 = 3;
const EXIT_NO_SOLUTION: u8 = 4;
const EXIT_MULTIPLE: u8 = 5;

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
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::SolveClues { path } => solve_clues(&path),
    }
}

fn solve_clues(path: &Path) -> ExitCode {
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
            print!("{}", solution.to_ascii());
            ExitCode::SUCCESS
        }
        SolveOutcome::NoSolution => {
            eprintln!("no solution: at least one clue is wrong");
            ExitCode::from(EXIT_NO_SOLUTION)
        }
        SolveOutcome::Multiple(first, second) => {
            eprintln!("more than one solution: at least one clue is wrong");
            print!("{}\n{}", first.to_ascii(), second.to_ascii());
            ExitCode::from(EXIT_MULTIPLE)
        }
    }
}
