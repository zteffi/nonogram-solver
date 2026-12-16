use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use nonogram::{Axis, Clue, Orientation, Outcome, PhotoError, Reason, clue_file_text, solve_photo};
use nonogram_core::ClueFile;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn photo(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/photos/{name}.jpg")).expect("fixture photo")
}

fn clues(name: &str) -> String {
    std::fs::read_to_string(format!("{FIXTURES}/clues/{name}.txt")).expect("clues file")
}

/// The fixture's solution, row by row.
fn solution(name: &str) -> Vec<bool> {
    std::fs::read_to_string(format!("{FIXTURES}/clues/{name}.solution.txt"))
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
fn solves_booklet_puzzle_01() {
    check("booklet-puzzle-01");
}

#[test]
fn solves_booklet_puzzle_05() {
    check("booklet-puzzle-05");
}

#[test]
fn solves_booklet_puzzle_07() {
    check("booklet-puzzle-07");
}

#[test]
fn solves_booklet_puzzle_08() {
    check("booklet-puzzle-08");
}

#[test]
fn solves_booklet_puzzle_14() {
    check("booklet-puzzle-14");
}

#[test]
fn solves_booklet_puzzle_15() {
    check("booklet-puzzle-15");
}

#[test]
fn solves_booklet_puzzle_27() {
    check("booklet-puzzle-27");
}

#[test]
fn solves_booklet_puzzle_31() {
    check("booklet-puzzle-31");
}

#[test]
fn solves_booklet_puzzle_32() {
    check("booklet-puzzle-32");
}

#[test]
fn solves_booklet_puzzle_36() {
    check("booklet-puzzle-36");
}

#[test]
fn solves_booklet_puzzle_42() {
    check("booklet-puzzle-42");
}

#[test]
fn solves_magazine_puzzle_09() {
    check("magazine-puzzle-09");
}

#[test]
fn solves_magazine_puzzle_31() {
    check("magazine-puzzle-31");
}

/// Puzzle 31's clues with its first row, `6 3`, replaced by `first_row`.
fn puzzle_31_clues_with_first_row(first_row: &str) -> String {
    clues("magazine-puzzle-31").replacen("rows\n6 3\n", &format!("rows\n{first_row}\n"), 1)
}

#[test]
fn reports_the_puzzle_it_found() {
    let p = solve_photo(&photo("magazine-puzzle-31"), None)
        .unwrap()
        .puzzle;
    assert_eq!(
        (
            p.orientation,
            p.grid_width,
            p.grid_height,
            p.top_depth,
            p.left_depth
        ),
        (Orientation::Upright, 30, 15, 3, 5)
    );
    assert_eq!(p.points.len(), (3 + 15 + 1) * (5 + 30 + 1));
}

#[test]
fn every_read_clue_has_its_confidence_and_its_cell() {
    let report = solve_photo(&photo("magazine-puzzle-31"), None).unwrap();
    let first_row: Vec<&Clue> = report
        .clues
        .iter()
        .filter(|c| c.axis == Axis::Row && c.line == 0)
        .collect();
    // Row 1 is `6 3`, right-aligned in a 5-cell strip.
    assert_eq!(
        first_row
            .iter()
            .map(|c| (c.value, c.slot))
            .collect::<Vec<_>>(),
        vec![(6, Some(3)), (3, Some(4))]
    );
    assert!(
        first_row
            .iter()
            .all(|c| c.confidence > 0.0 && c.confidence <= 1.0)
    );
    assert!(report.check_failures.is_empty());
}

#[test]
fn a_turned_photo_solves_to_the_puzzle_s_own_grid() {
    // PNG, so re-encoding loses nothing the reader needs.
    let turned = image::load_from_memory(&photo("booklet-puzzle-01"))
        .unwrap()
        .rotate270();
    let mut png = Vec::new();
    turned
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    let report = solve_photo(&png, None).unwrap();
    assert_eq!(report.puzzle.orientation, Orientation::CounterClockwise90);
    assert_eq!(
        report.outcome,
        Outcome::Unique {
            filled: solution("booklet-puzzle-01")
        }
    );
}

#[test]
fn an_override_skips_the_reader() {
    let report = solve_photo(
        &photo("magazine-puzzle-31"),
        Some(&clues("magazine-puzzle-31")),
    )
    .unwrap();
    assert_eq!(
        report.outcome,
        Outcome::Unique {
            filled: solution("magazine-puzzle-31")
        }
    );
    assert!(
        report
            .clues
            .iter()
            .all(|c| c.confidence == 1.0 && !c.doubtful)
    );
}

#[test]
fn an_override_keeps_its_question_marks_and_fails_its_checks() {
    // 7 instead of 6: the row total no longer matches the columns'.
    let text = puzzle_31_clues_with_first_row("7? 3");
    let report = solve_photo(&photo("magazine-puzzle-31"), Some(&text)).unwrap();
    assert_eq!(report.outcome, Outcome::NoSolution);
    assert_eq!(
        report.check_failures.len(),
        1,
        "{:?}",
        report.check_failures
    );
    assert!(report.check_failures[0].starts_with("row clues fill"));
    let doubtful: Vec<&Clue> = report.clues.iter().filter(|c| c.doubtful).collect();
    assert_eq!(doubtful.len(), 1);
    let c = doubtful[0];
    assert_eq!(
        (c.axis, c.line, c.index, c.value, c.slot),
        (Axis::Row, 0, 0, 7, Some(3))
    );
}

#[test]
fn refuses_clues_for_another_puzzle() {
    let result = solve_photo(
        &photo("magazine-puzzle-31"),
        Some(&clues("booklet-puzzle-01")),
    );
    assert_eq!(
        result.unwrap_err(),
        PhotoError::CluesDontFit {
            clues_width: 20,
            clues_height: 20,
            grid_width: 30,
            grid_height: 15
        }
    );
}

#[test]
fn refuses_a_clues_file_that_does_not_parse() {
    let result = solve_photo(&photo("magazine-puzzle-31"), Some("rows\nx\n"));
    assert!(matches!(result, Err(PhotoError::BadClues(_))), "{result:?}");
}

#[test]
fn refuses_bytes_that_are_not_a_photo() {
    let result = solve_photo(b"not a photo", None);
    assert!(
        matches!(result, Err(PhotoError::ImageDecode(_))),
        "{result:?}"
    );
}

#[test]
fn a_photo_without_a_puzzle_is_no_puzzle_found() {
    let mut png = Vec::new();
    RgbImage::from_pixel(400, 300, Rgb([240, 240, 240]))
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    assert_eq!(
        solve_photo(&png, None).unwrap_err(),
        PhotoError::NoPuzzleFound(Reason::NoGrid)
    );
}

#[test]
fn the_clue_file_text_keeps_question_marks() {
    let text = puzzle_31_clues_with_first_row("6? 3");
    let report = solve_photo(&photo("magazine-puzzle-31"), Some(&text)).unwrap();
    assert_eq!(
        ClueFile::parse(&clue_file_text(&report)).unwrap(),
        ClueFile::parse(&text).unwrap()
    );
}

#[test]
fn the_draft_holds_the_read_clues() {
    let report = solve_photo(&photo("magazine-puzzle-31"), None).unwrap();
    let draft = ClueFile::parse(&clue_file_text(&report)).unwrap();
    assert_eq!(
        draft.clues,
        ClueFile::parse(&clues("magazine-puzzle-31")).unwrap().clues
    );
}

#[test]
fn an_override_line_with_more_clues_than_cells_has_no_slot() {
    let text = puzzle_31_clues_with_first_row("1 1 1 1 1 1");
    let report = solve_photo(&photo("magazine-puzzle-31"), Some(&text)).unwrap();
    let row0: Vec<&Clue> = report
        .clues
        .iter()
        .filter(|c| c.axis == Axis::Row && c.line == 0)
        .collect();
    assert_eq!(row0.len(), 6);
    assert!(row0.iter().all(|c| c.slot.is_none()), "{row0:?}");
}
