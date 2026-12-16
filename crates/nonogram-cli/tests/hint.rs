use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use image::GenericImageView;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .arg("hint")
        .args(args)
        .output()
        .expect("the nonogram binary runs")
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

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_clean_page_prints_a_hint() {
    let photo = format!("{FIXTURES}/photos/booklet-puzzle-01.jpg");
    let out = fresh_dir("hint-clean");
    let output = run(&[&photo, "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.ends_with('\n') && text.matches('\n').count() == 1,
        "{text}"
    );
    assert!(
        ["Row ", "Column ", "No single row"]
            .iter()
            .any(|start| text.starts_with(start)),
        "{text}"
    );
    let overlay = image::open(out.join("booklet-puzzle-01.hint.jpg")).unwrap();
    let original = image::open(&photo).unwrap();
    assert_eq!(overlay.dimensions(), original.dimensions());
}

#[test]
fn a_mistake_prints_the_correction_and_exits_6() {
    let photo = format!("{FIXTURES}/partly-solved/booklet-puzzle-32-e.jpg");
    let out = fresh_dir("hint-mistake");
    let output = run(&[&photo, "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(6), "{}", stderr(&output));
    assert_eq!(stdout(&output), "Erase the marked cells.\n");
    assert!(out.join("booklet-puzzle-32-e.hint.jpg").exists());
}

#[test]
fn unreadable_clues_are_an_error_with_an_image() {
    let photo = format!("{FIXTURES}/partly-solved/booklet-puzzle-31-d.jpg");
    let out = fresh_dir("hint-unreadable");
    let output = run(&[&photo, "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("Couldn't read the outlined clues. Retake the photo."),
        "{}",
        stderr(&output)
    );
    assert!(out.join("booklet-puzzle-31-d.hint.jpg").exists());
}

#[test]
fn a_file_that_isnt_a_photo_is_bad_input() {
    let out = fresh_dir("hint-bad");
    fs::create_dir_all(&out).unwrap();
    let text = out.join("notes.txt");
    fs::write(&text, "not a photo").unwrap();
    let output = run(&[path_str(&text), "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("error: "),
        "{}",
        stderr(&output)
    );
    assert!(!out.join("notes.hint.jpg").exists());
}
