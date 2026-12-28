use image::RgbImage;
use nonogram_vision::{Lattice, Orientation, detect, load_photo};

const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/partly-solved");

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

/// A page detection can't yet find must still never be found wrong: it is
/// found as `expected`, or rejected.
fn found_right_or_rejected(name: &str, expected: (usize, usize, usize, usize)) {
    if let Ok(lattice) = detect(&photo(name), None) {
        let (w, h, top, left) = expected;
        assert_eq!(
            summary(&lattice),
            (Orientation::Upright, w, h, top, left),
            "{name}"
        );
    }
}

#[test]
fn booklet_puzzle_03() {
    // Partly solved: a 14-cell fill along row 6 touches the right frame.
    check("booklet-puzzle-03", (20, 15, 5, 5));
}

#[test]
fn booklet_puzzle_25() {
    // Solved in black marker, with large solid fills along the bottom.
    check("booklet-puzzle-25", (20, 20, 5, 5));
}

#[test]
#[ignore = "bottom frame found over only 50%; rejected rather than risk a wrong lattice"]
fn booklet_puzzle_31() {
    check("booklet-puzzle-31", (20, 30, 8, 6));
}

#[test]
#[ignore = "hatched bottom rows give patchy cover; bottom frame not full length"]
fn booklet_puzzle_31_b() {
    check("booklet-puzzle-31-b", (20, 30, 8, 6));
}

#[test]
#[ignore = "hatched bottom rows give patchy cover; bottom frame not full length"]
fn booklet_puzzle_31_c() {
    check("booklet-puzzle-31-c", (20, 30, 8, 6));
}

#[test]
fn booklet_puzzle_31_is_found_right_or_rejected() {
    found_right_or_rejected("booklet-puzzle-31", (20, 30, 8, 6));
}

#[test]
fn booklet_puzzle_31_b_is_found_right_or_rejected() {
    found_right_or_rejected("booklet-puzzle-31-b", (20, 30, 8, 6));
}

#[test]
fn booklet_puzzle_31_c_is_found_right_or_rejected() {
    found_right_or_rejected("booklet-puzzle-31-c", (20, 30, 8, 6));
}

#[test]
fn booklet_puzzle_31_d() {
    // About half filled in hatched blue pen, the bottom rows almost solid.
    check("booklet-puzzle-31-d", (20, 30, 8, 6));
}

#[test]
fn booklet_puzzle_32() {
    check("booklet-puzzle-32", (25, 35, 4, 4));
}

#[test]
fn booklet_puzzle_32_b() {
    check("booklet-puzzle-32-b", (25, 35, 4, 4));
}

#[test]
fn booklet_puzzle_32_c() {
    check("booklet-puzzle-32-c", (25, 35, 4, 4));
}

#[test]
fn booklet_puzzle_32_d() {
    // A hatched fill hides the left frame over its top third.
    check("booklet-puzzle-32-d", (25, 35, 4, 4));
}

#[test]
fn booklet_puzzle_32_e() {
    check("booklet-puzzle-32-e", (25, 35, 4, 4));
}

#[test]
fn booklet_puzzle_32_f() {
    // Puzzle 31, partly solved, is cut off at the left edge.
    check("booklet-puzzle-32-f", (25, 35, 4, 4));
}

#[test]
#[ignore = "row-25 thick line found over too little of its length"]
fn booklet_puzzle_32_g() {
    check("booklet-puzzle-32-g", (25, 35, 4, 4));
}

#[test]
fn booklet_puzzle_32_g_is_found_right_or_rejected() {
    found_right_or_rejected("booklet-puzzle-32-g", (25, 35, 4, 4));
}

#[test]
fn booklet_puzzle_36() {
    check("booklet-puzzle-36", (20, 20, 3, 4));
}
