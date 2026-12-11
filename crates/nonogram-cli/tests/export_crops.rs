use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .arg("export-crops")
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

/// Copies puzzle 9's clues to a temp file with the first row's line (`7`) replaced.
fn clues_with_first_row(text: &str) -> PathBuf {
    let original = fs::read_to_string(clues("magazine-puzzle-09")).unwrap();
    let edited = original.replacen("rows\n7\n", &format!("rows\n{text}\n"), 1);
    assert_ne!(original, edited);
    let dir = fresh_dir(&format!("clues-{}", text.replace([' ', '?'], "_")));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("clues.txt");
    fs::write(&file, edited).unwrap();
    file
}

#[test]
fn exports_labeled_crops() {
    let out = fresh_dir("export-09");
    let output = run(&[
        &photo("magazine-puzzle-09"),
        &clues("magazine-puzzle-09"),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let folder = out.join("magazine-puzzle-09");
    let labels = fs::read_to_string(folder.join("labels.csv")).unwrap();
    let lines: Vec<&str> = labels.lines().collect();
    assert_eq!(lines[0], "path,label");
    assert_eq!(lines.len(), 1 + 220);
    assert_eq!(
        lines.iter().skip(1).filter(|l| !l.ends_with(",-")).count(),
        107
    );
    assert!(lines.contains(&"column-00-3.png,2"));
    assert!(lines.contains(&"row-00-4.png,7"));
    let patch = image::open(folder.join("column-00-3.png")).unwrap();
    assert_eq!((patch.width(), patch.height()), (32, 32));
}

#[test]
fn rerunning_removes_stale_crops() {
    let out = fresh_dir("export-rerun");
    let (photo, clues) = (photo("magazine-puzzle-31"), clues("magazine-puzzle-31"));
    let args = [photo.as_str(), clues.as_str(), "--out", path_str(&out)];
    assert_eq!(run(&args).status.code(), Some(0));
    let stale = out.join("magazine-puzzle-31/stale.png");
    fs::write(&stale, b"old").unwrap();
    assert_eq!(run(&args).status.code(), Some(0));
    assert!(!stale.exists());
}

#[test]
fn refuses_clues_for_another_puzzle() {
    let out = fresh_dir("export-mismatch");
    let output = run(&[
        &photo("magazine-puzzle-09"),
        &clues("magazine-puzzle-31"),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("but the photo's grid is 30x20"),
        "{}",
        stderr(&output)
    );
    assert!(!out.join("magazine-puzzle-09").exists());
}

#[test]
fn refuses_a_line_with_too_many_clues() {
    let out = fresh_dir("export-too-many");
    let file = clues_with_first_row("1 1 1 1 1 1");
    let output = run(&[
        &photo("magazine-puzzle-09"),
        path_str(&file),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("row 1: 6 clues don't fit in 5 cells"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn refuses_unchecked_clues() {
    let out = fresh_dir("export-doubtful");
    let file = clues_with_first_row("7?");
    let output = run(&[
        &photo("magazine-puzzle-09"),
        path_str(&file),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("still marked with `?`"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn refuses_to_overwrite_a_folder_that_is_not_an_export() {
    let out = fresh_dir("export-keep");
    let folder = out.join("magazine-puzzle-09");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("keep.txt"), "mine").unwrap();
    let output = run(&[
        &photo("magazine-puzzle-09"),
        &clues("magazine-puzzle-09"),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(&format!(
            "error: {} exists and isn't an export-crops folder; move it or choose another --out",
            folder.display()
        )),
        "{}",
        stderr(&output)
    );
    assert!(folder.join("keep.txt").exists());
}
