use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use image::GenericImageView;
use nonogram_core::ClueFile;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .arg("solve")
        .args(args)
        .output()
        .expect("the nonogram binary runs")
}

fn photo(name: &str) -> String {
    format!("{FIXTURES}/photos/{name}.jpg")
}

fn clues(name: &str) -> String {
    format!("{FIXTURES}/clues/{name}.txt")
}

fn fresh_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn path_str(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn solution(name: &str) -> String {
    fs::read_to_string(format!("{FIXTURES}/clues/{name}.solution.txt")).unwrap()
}

#[test]
fn prints_the_grid_and_writes_the_draft_and_the_overlay() {
    let out = fresh_dir("solve-writes-both");
    let output = run(&[&photo("magazine-puzzle-31"), "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        solution("magazine-puzzle-31")
    );
    let draft = fs::read_to_string(out.join("magazine-puzzle-31.clues.txt")).unwrap();
    assert!(draft.starts_with("# Drafted from "), "{draft}");
    let header = draft.lines().next().unwrap();
    assert!(
        header.contains(&format!("--out {}", path_str(&out))),
        "{header}"
    );
    let expected = fs::read_to_string(clues("magazine-puzzle-31")).unwrap();
    assert_eq!(
        ClueFile::parse(&draft).unwrap().clues,
        ClueFile::parse(&expected).unwrap().clues
    );
    let overlay = image::open(out.join("magazine-puzzle-31.solved.jpg")).unwrap();
    let original = image::open(photo("magazine-puzzle-31")).unwrap();
    assert_eq!(overlay.dimensions(), original.dimensions());
}

#[test]
fn never_overwrites_a_draft() {
    let out = fresh_dir("solve-keeps-draft");
    fs::create_dir_all(&out).unwrap();
    let draft = out.join("magazine-puzzle-31.clues.txt");
    fs::write(&draft, "# my corrections\n").unwrap();
    let output = run(&[&photo("magazine-puzzle-31"), "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("--clues"), "{}", stderr(&output));
    assert!(
        stderr(&output).contains(&format!("--out {}", path_str(&out))),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read_to_string(&draft).unwrap(), "# my corrections\n");
    assert!(!out.join("magazine-puzzle-31.solved.jpg").exists());
}

#[test]
fn solves_corrected_clues_without_writing_a_draft() {
    let out = fresh_dir("solve-with-clues");
    let output = run(&[
        &photo("magazine-puzzle-31"),
        "--clues",
        &clues("magazine-puzzle-31"),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        solution("magazine-puzzle-31")
    );
    assert!(out.join("magazine-puzzle-31.solved.jpg").exists());
    assert!(!out.join("magazine-puzzle-31.clues.txt").exists());
}

#[test]
fn exits_3_and_still_writes_the_overlay_when_a_check_fails() {
    let out = fresh_dir("solve-check-fails");
    fs::create_dir_all(&out).unwrap();
    let fixed = out.join("fixed.txt");
    let text = fs::read_to_string(clues("magazine-puzzle-31")).unwrap();
    fs::write(&fixed, text.replacen("rows\n6 3\n", "rows\n7? 3\n", 1)).unwrap();
    let output = run(&[
        &photo("magazine-puzzle-31"),
        "--clues",
        path_str(&fixed),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(3));
    assert!(
        stderr(&output).contains("check failed"),
        "{}",
        stderr(&output)
    );
    assert!(out.join("magazine-puzzle-31.solved.jpg").exists());
}

#[test]
fn exits_1_and_writes_nothing_for_clues_of_another_size() {
    let out = fresh_dir("solve-wrong-size");
    let output = run(&[
        &photo("magazine-puzzle-31"),
        "--clues",
        &clues("booklet-puzzle-01"),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let message = stderr(&output);
    assert!(
        message.contains("20x20") && message.contains("30x15"),
        "{message}"
    );
    assert!(!out.exists());
}

#[test]
fn exits_1_for_a_file_that_is_not_a_photo() {
    let out = fresh_dir("solve-not-a-photo");
    let output = run(&[&clues("magazine-puzzle-31"), "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn reports_a_bad_clues_file_under_its_own_path() {
    let out = fresh_dir("solve-bad-clues");
    fs::create_dir_all(&out).unwrap();
    let bad = out.join("bad.txt");
    fs::write(&bad, "rows\nx\n").unwrap();
    let output = run(&[
        &photo("magazine-puzzle-31"),
        "--clues",
        path_str(&bad),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let message = stderr(&output);
    assert!(
        message.starts_with(&format!("error: {}: ", path_str(&bad))),
        "{message}"
    );
}
