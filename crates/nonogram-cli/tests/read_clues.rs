use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .arg("read-clues")
        .args(args)
        .output()
        .expect("the nonogram binary runs")
}

fn photo(name: &str) -> String {
    format!("{FIXTURES}/photos/{name}.jpg")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn prints_a_draft_clues_file() {
    let output = run(&[&photo("magazine-puzzle-09")]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("# Drafted from "), "{stdout}");
    let file = nonogram_core::ClueFile::parse(&stdout).unwrap();
    assert_eq!((file.clues.width(), file.clues.height()), (30, 20));
}

#[test]
fn a_higher_threshold_marks_more_numbers_doubtful() {
    let doubtful = |threshold: &str| {
        let output = run(&[&photo("magazine-puzzle-31"), "--threshold", threshold]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let file =
            nonogram_core::ClueFile::parse(&String::from_utf8(output.stdout).unwrap()).unwrap();
        file.doubtful.len()
    };
    let (low, high) = (doubtful("0.0"), doubtful("1.0"));
    assert!(high > 0 && high >= low, "{low} at 0.0, {high} at 1.0");
}

#[test]
fn a_threshold_outside_zero_to_one_is_a_usage_error() {
    for threshold in ["NaN", "1.5", "-0.1"] {
        let output = run(&[&photo("magazine-puzzle-31"), "--threshold", threshold]);
        assert_eq!(output.status.code(), Some(2), "{threshold}");
    }
}
