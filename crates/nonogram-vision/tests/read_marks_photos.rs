use nonogram_core::Marks;
use nonogram_vision::{detect, load_photo, read_marks};

const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/photos");

/// A clean page has nothing drawn in its grid, so every cell must read blank.
fn check(name: &str) {
    let bytes = std::fs::read(format!("{PHOTOS}/{name}.jpg")).expect("fixture photo exists");
    let photo = load_photo(&bytes).expect("fixture photo decodes");
    let lattice = detect(&photo, None).unwrap_or_else(|e| panic!("{name}: {e}"));
    let blank = Marks::blank(lattice.grid_width, lattice.grid_height);
    let marks = read_marks(&photo, &lattice);
    for row in 0..blank.height {
        for column in 0..blank.width {
            assert_eq!(
                marks.get(row, column),
                blank.get(row, column),
                "{name}: cell ({row}, {column})"
            );
        }
    }
}

#[test]
fn booklet_puzzle_01() {
    check("booklet-puzzle-01");
}

#[test]
fn booklet_puzzle_05() {
    check("booklet-puzzle-05");
}

#[test]
fn booklet_puzzle_07() {
    check("booklet-puzzle-07");
}

#[test]
fn booklet_puzzle_08() {
    check("booklet-puzzle-08");
}

#[test]
fn booklet_puzzle_14() {
    check("booklet-puzzle-14");
}

#[test]
fn booklet_puzzle_15() {
    check("booklet-puzzle-15");
}

#[test]
fn booklet_puzzle_27() {
    check("booklet-puzzle-27");
}

#[test]
fn booklet_puzzle_31() {
    check("booklet-puzzle-31");
}

#[test]
fn booklet_puzzle_32() {
    check("booklet-puzzle-32");
}

#[test]
fn booklet_puzzle_36() {
    check("booklet-puzzle-36");
}

#[test]
fn booklet_puzzle_42() {
    check("booklet-puzzle-42");
}

#[test]
fn magazine_puzzle_09() {
    check("magazine-puzzle-09");
}

#[test]
fn magazine_puzzle_31() {
    check("magazine-puzzle-31");
}
