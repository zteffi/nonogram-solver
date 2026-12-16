use std::{
    fs,
    process::{Command, Output},
};

use nonogram_core::{Mark, Marks};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .arg("read-marks")
        .args(args)
        .output()
        .expect("the nonogram binary runs")
}

fn clean_photo() -> String {
    format!("{FIXTURES}/photos/booklet-puzzle-08.jpg")
}

fn partly_solved_photo() -> String {
    format!("{FIXTURES}/partly-solved/booklet-puzzle-03.jpg")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_clean_page_reads_all_blank() {
    let output = run(&[&clean_photo()]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout, format!("{}\n", ".".repeat(20)).repeat(20));
}

#[test]
fn the_output_parses_as_a_marks_file() {
    let output = run(&[&partly_solved_photo()]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let marks = Marks::parse(&String::from_utf8(output.stdout).unwrap()).unwrap();
    assert_eq!((marks.width, marks.height), (20, 15));
    assert!(marks.cells.contains(&Mark::Filled));
}

#[test]
fn writes_the_debug_image() {
    let dir = tempdir("debug-image");
    let path = dir.join("03.png");
    let output = run(&[
        &partly_solved_photo(),
        "--debug-image",
        path.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let photo = nonogram_vision::load_photo(&fs::read(partly_solved_photo()).unwrap()).unwrap();
    let written = image::open(&path).expect("the debug image decodes");
    assert_eq!((written.width(), written.height()), photo.dimensions());
}

#[test]
fn a_file_that_isnt_a_photo_is_bad_input() {
    let dir = tempdir("not-a-photo");
    let path = dir.join("notes.txt");
    fs::write(&path, "not a photo").unwrap();
    let output = run(&[path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("error: "),
        "{}",
        stderr(&output)
    );
}

fn tempdir(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("nonogram-read-marks-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}
