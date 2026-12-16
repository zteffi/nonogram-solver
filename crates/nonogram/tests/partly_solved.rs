use nonogram::{Outcome, solve_photo};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn photo(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/partly-solved/{name}.jpg")).expect("fixture photo")
}

/// The solution of the photo's puzzle (its name without the letter suffix), row by row.
fn solution(name: &str) -> Vec<bool> {
    let puzzle = name
        .rsplit_once('-')
        .filter(|(_, s)| s.len() == 1)
        .map_or(name, |(p, _)| p);
    std::fs::read_to_string(format!("{FIXTURES}/clues/{puzzle}.solution.txt"))
        .expect("solution file")
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c == '#')
        .collect()
}

fn check(name: &str) {
    let report = solve_photo(&photo(name), None).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(
        report.outcome,
        Outcome::Unique {
            filled: solution(name)
        },
        "{name}"
    );
}

#[test]
fn solves_booklet_puzzle_03() {
    check("booklet-puzzle-03");
}

#[test]
#[ignore = "detection doesn't find this page yet (see detect_partly_solved.rs)"]
fn solves_booklet_puzzle_31() {
    check("booklet-puzzle-31");
}

#[test]
#[ignore = "detection doesn't find this page yet (see detect_partly_solved.rs)"]
fn solves_booklet_puzzle_31_b() {
    check("booklet-puzzle-31-b");
}

#[test]
#[ignore = "detection doesn't find this page yet (see detect_partly_solved.rs)"]
fn solves_booklet_puzzle_31_c() {
    check("booklet-puzzle-31-c");
}

#[test]
#[ignore = "the reader misreads the 28th row clue (16 for 15); retrain with this photo"]
fn solves_booklet_puzzle_31_d() {
    check("booklet-puzzle-31-d");
}

#[test]
fn solves_booklet_puzzle_32() {
    check("booklet-puzzle-32");
}

#[test]
fn solves_booklet_puzzle_32_b() {
    check("booklet-puzzle-32-b");
}

#[test]
fn solves_booklet_puzzle_32_c() {
    check("booklet-puzzle-32-c");
}

#[test]
fn solves_booklet_puzzle_32_d() {
    check("booklet-puzzle-32-d");
}

#[test]
fn solves_booklet_puzzle_32_e() {
    check("booklet-puzzle-32-e");
}

#[test]
fn solves_booklet_puzzle_32_f() {
    check("booklet-puzzle-32-f");
}

#[test]
#[ignore = "detection doesn't find this page yet (see detect_partly_solved.rs)"]
fn solves_booklet_puzzle_32_g() {
    check("booklet-puzzle-32-g");
}

#[test]
fn solves_booklet_puzzle_36() {
    check("booklet-puzzle-36");
}
