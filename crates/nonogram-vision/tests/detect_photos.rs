use image::{RgbImage, imageops};
use nonogram_vision::{Lattice, NoPuzzleFound, Orientation, Reason, detect, load_photo};

const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/photos");

fn photo(name: &str) -> RgbImage {
    let bytes = std::fs::read(format!("{PHOTOS}/{name}.jpg")).expect("fixture photo exists");
    load_photo(&bytes).expect("fixture photo decodes")
}

fn summary(lattice: &Lattice) -> (Orientation, usize, usize, usize, usize) {
    (
        lattice.orientation,
        lattice.grid_width,
        lattice.grid_height,
        lattice.top_depth,
        lattice.left_depth,
    )
}

fn check(name: &str, expected: (usize, usize, usize, usize)) {
    let lattice = detect(&photo(name), None).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (w, h, top, left) = expected;
    assert_eq!(
        summary(&lattice),
        (Orientation::Upright, w, h, top, left),
        "{name}"
    );
}

#[test]
fn booklet_puzzle_01() {
    check("booklet-puzzle-01", (20, 20, 6, 5));
}

#[test]
fn booklet_puzzle_05() {
    check("booklet-puzzle-05", (25, 35, 8, 6));
}

#[test]
fn booklet_puzzle_14() {
    check("booklet-puzzle-14", (30, 30, 7, 8));
}

#[test]
fn booklet_puzzle_27() {
    // Puzzle 26, a smaller one, sits just above it; one column line of each
    // lines up across the gap between them.
    check("booklet-puzzle-27", (25, 25, 6, 7));
}

#[test]
fn booklet_puzzle_31() {
    check("booklet-puzzle-31", (20, 30, 8, 6));
}

#[test]
fn booklet_puzzle_32() {
    check("booklet-puzzle-32", (25, 35, 4, 4));
}

#[test]
fn magazine_puzzle_09() {
    check("magazine-puzzle-09", (30, 20, 4, 5));
}

#[test]
fn magazine_puzzle_31() {
    check("magazine-puzzle-31", (30, 15, 3, 5));
}

#[test]
fn gray_booklet_puzzle_18() {
    check("gray-booklet-puzzle-18", (30, 45, 11, 7));
}

#[test]
fn turned_photo() {
    let turned = imageops::rotate270(&photo("booklet-puzzle-01"));
    let lattice = detect(&turned, None).unwrap();
    assert_eq!(
        summary(&lattice),
        (Orientation::CounterClockwise90, 20, 20, 6, 5)
    );
}

#[test]
fn puzzle_cut_off_at_the_bottom_of_the_photo() {
    // The lower half of the page holds only puzzle 10, which runs off the photo.
    let full = photo("magazine-puzzle-09");
    let (w, h) = full.dimensions();
    let lower = imageops::crop_imm(&full, 0, h * 3 / 4, w, h / 4).to_image();
    assert_eq!(
        detect(&lower, None),
        Err(NoPuzzleFound(Reason::CutOffAtEdge))
    );
}
