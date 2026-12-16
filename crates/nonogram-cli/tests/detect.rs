use std::path::Path;
use std::process::{Command, Output};

const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/photos");

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .arg("detect")
        .args(args)
        .output()
        .expect("the nonogram binary runs")
}

#[test]
fn prints_the_lattice_of_a_photo() {
    let output = run(&[&format!("{PHOTOS}/booklet-puzzle-01.jpg")]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[0], "grid 20x20, upright");
    assert_eq!(
        lines[1],
        "clue cells: 6 above each column, 5 left of each row"
    );
    assert!(lines[2].starts_with("clue cell size: "), "{stdout}");
}

#[test]
fn writes_debug_images() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("detect-debug");
    let _ = std::fs::remove_dir_all(&dir);
    let output = run(&[
        &format!("{PHOTOS}/magazine-puzzle-31.jpg"),
        "--debug-dir",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(0));
    for name in [
        "1-flattened",
        "2-ink",
        "3-lines",
        "4-covered",
        "5-candidates",
        "6-lattice",
        "7-clue-cells",
    ] {
        assert!(
            dir.join(format!("{name}.png")).exists(),
            "{name}.png is missing"
        );
    }
}

#[test]
fn exits_1_for_a_file_that_is_not_a_photo() {
    let clues = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/clues/letter-a-5x5.txt"
    );
    let output = run(&[clues]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("can't decode the photo")
    );
}
