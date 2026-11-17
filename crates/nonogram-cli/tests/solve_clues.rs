use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/clues");

fn run(fixture: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .args(["solve-clues", &format!("{FIXTURES}/{fixture}")])
        .output()
        .expect("the nonogram binary runs")
}

#[test]
fn prints_the_grid_of_a_unique_puzzle() {
    let output = run("letter-a-5x5.txt");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        ".###.\n#...#\n#####\n#...#\n#...#\n"
    );
}

#[test]
fn exits_5_for_an_ambiguous_puzzle() {
    let output = run("ambiguous-2x2.txt");
    assert_eq!(output.status.code(), Some(5));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("more than one solution")
    );
}

#[test]
fn exits_3_when_checks_fail() {
    let output = run("sum-mismatch.txt");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("row clues fill 2 cells but column clues fill 3")
    );
}

#[test]
fn exits_1_for_a_missing_file() {
    let output = run("does-not-exist.txt");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn solves_a_real_booklet_puzzle() {
    let output = run("booklet-puzzle-01.txt");
    assert_eq!(output.status.code(), Some(0));
    let expected =
        std::fs::read_to_string(format!("{FIXTURES}/booklet-puzzle-01.solution.txt")).unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
