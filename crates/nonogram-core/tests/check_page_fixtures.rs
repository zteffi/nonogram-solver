//! `check_page` on the marks read off the partly solved photos.

use nonogram_core::{Axis, ClueFile, HintKind, Mark, Marks, Solution, Verdict, check_page};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn run(name: &str) -> (Verdict, Marks, Solution) {
    let puzzle = name
        .rsplit_once('-')
        .filter(|(_, s)| s.len() == 1)
        .map_or(name, |(p, _)| p);
    let read = |path: String| std::fs::read_to_string(path).expect("fixture file");
    let clues = ClueFile::parse(&read(format!("{FIXTURES}/clues/{puzzle}.txt")))
        .expect("clues file")
        .clues;
    let rows: Vec<String> = read(format!("{FIXTURES}/clues/{puzzle}.solution.txt"))
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    let filled: Vec<bool> = rows
        .iter()
        .flat_map(|r| r.chars().map(|c| c == '#'))
        .collect();
    let solution = Solution::new(rows[0].chars().count(), rows.len(), filled);
    let marks = Marks::parse(&read(format!("{FIXTURES}/partly-solved/{name}.marks.txt")))
        .expect("marks file");
    (check_page(&clues, &solution, &marks), marks, solution)
}

fn assert_correction(name: &str, expected: &[(usize, usize)]) {
    let (verdict, ..) = run(name);
    assert_eq!(
        verdict,
        Verdict::Correction {
            cells: expected.to_vec()
        },
        "{name}"
    );
}

fn assert_hint(name: &str) {
    let (verdict, marks, solution) = run(name);
    let Verdict::Hint(hint) = verdict else {
        panic!("{name}: expected a hint, got {verdict:?}");
    };
    assert_eq!(marks.get(hint.row, hint.column), Mark::Blank, "{name}");
    let filled = solution.is_filled(hint.row, hint.column);
    assert_eq!(filled, hint.kind == HintKind::Fill, "{name}: {hint:?}");
    if let Some((axis, line)) = hint.line {
        let own = if axis == Axis::Row {
            hint.row
        } else {
            hint.column
        };
        assert_eq!(own, line, "{name}: the line must contain the cell");
    }
}

const MISTAKES_32: [(usize, usize); 7] = [(4, 2), (6, 3), (7, 4), (8, 4), (9, 5), (10, 5), (11, 6)];

#[test]
fn checks_booklet_puzzle_31_d() {
    assert_correction(
        "booklet-puzzle-31-d",
        &[
            (4, 9),
            (4, 10),
            (26, 17),
            (26, 18),
            (26, 19),
            (28, 16),
            (28, 17),
            (28, 18),
        ],
    );
}

#[test]
fn checks_booklet_puzzle_32_d() {
    assert_correction("booklet-puzzle-32-d", &MISTAKES_32);
}

#[test]
fn checks_booklet_puzzle_32_e() {
    assert_correction("booklet-puzzle-32-e", &MISTAKES_32);
}

#[test]
fn checks_booklet_puzzle_32_f() {
    let mut cells = MISTAKES_32.to_vec();
    cells.push((20, 2));
    assert_correction("booklet-puzzle-32-f", &cells);
}

#[test]
fn checks_booklet_puzzle_03() {
    assert_hint("booklet-puzzle-03");
}

#[test]
fn checks_booklet_puzzle_32() {
    assert_hint("booklet-puzzle-32");
}

#[test]
fn checks_booklet_puzzle_32_b() {
    assert_hint("booklet-puzzle-32-b");
}

#[test]
fn checks_booklet_puzzle_32_c() {
    assert_hint("booklet-puzzle-32-c");
}

#[test]
fn checks_booklet_puzzle_36() {
    assert_hint("booklet-puzzle-36");
}
