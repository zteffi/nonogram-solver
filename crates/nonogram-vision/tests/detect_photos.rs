use image::{Rgb, RgbImage, imageops};
use imageproc::geometric_transformations::{Border, Interpolation, rotate_about_center};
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
fn booklet_puzzle_07() {
    // A close-up: its thick lines are about 11 pixels wide in the working image.
    check("booklet-puzzle-07", (25, 20, 5, 5));
}

#[test]
fn booklet_puzzle_08() {
    check("booklet-puzzle-08", (20, 20, 4, 4));
}

#[test]
fn booklet_puzzle_14() {
    check("booklet-puzzle-14", (30, 30, 7, 8));
}

#[test]
fn booklet_puzzle_15() {
    // Turned about 10° on a curved page: its lines run 4° to 16° off the photo's axes.
    check("booklet-puzzle-15", (20, 30, 8, 5));
}

#[test]
fn booklet_puzzle_27() {
    // Puzzle 26, a smaller one, sits just above it; one column line of each
    // lines up across the gap between them.
    check("booklet-puzzle-27", (25, 25, 6, 7));
}

#[test]
fn booklet_puzzle_30() {
    check("booklet-puzzle-30", (30, 30, 8, 8));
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
fn booklet_puzzle_42() {
    // On a curved page: near the spine its thin lines slant up to 1 pixel in 3.
    check("booklet-puzzle-42", (25, 25, 4, 7));
}

#[test]
fn booklet_puzzle_36() {
    // Another puzzle's bottom rows are cut off along the photo's top edge.
    check("booklet-puzzle-36", (20, 20, 3, 4));
}

#[test]
fn booklet_puzzle_41_beside_the_spine() {
    // Puzzle 41 sits above 42, against the spine, where the page curves most.
    let full = photo("booklet-puzzle-42");
    let top = imageops::crop_imm(&full, 0, 0, 3000, 1790).to_image();
    let lattice = detect(&top, None).unwrap();
    assert_eq!(summary(&lattice), (Orientation::Upright, 25, 15, 5, 6));
}

#[test]
fn booklet_puzzle_44() {
    // Puzzle 43, cut off at the top, sits above it on a page that curves at the spine.
    check("booklet-puzzle-44", (25, 20, 5, 5));
}

#[test]
fn booklet_puzzle_48() {
    // The page curves away at the spine, so the outer row clue cells look narrower.
    check("booklet-puzzle-48", (30, 20, 7, 9));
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
fn turned_photo() {
    let turned = imageops::rotate270(&photo("booklet-puzzle-01"));
    let lattice = detect(&turned, None).unwrap();
    assert_eq!(
        summary(&lattice),
        (Orientation::CounterClockwise90, 20, 20, 6, 5)
    );
}

#[test]
fn photo_turned_10_degrees() {
    // Counter-clockwise, about the center; the corners that leave the photo are cut off.
    let turned = rotate_about_center(
        &photo("booklet-puzzle-31"),
        (-10.0f32).to_radians(),
        Interpolation::Bilinear,
        Border::Constant(Rgb([110, 80, 60])),
    );
    let lattice = detect(&turned, None).unwrap();
    assert_eq!(summary(&lattice), (Orientation::Upright, 20, 30, 8, 6));
}

#[test]
fn booklet_puzzle_14_turned_gives_no_wrong_grid() {
    // Turned, the last block of rows loses some of its faint thin lines and
    // would read as 3 cells. Not finding the puzzle is fine; a wrong size isn't.
    let turned = rotate_about_center(
        &photo("booklet-puzzle-14"),
        (-10.0f32).to_radians(),
        Interpolation::Bilinear,
        Border::Constant(Rgb([110, 80, 60])),
    );
    if let Ok(lattice) = detect(&turned, None) {
        assert_eq!(summary(&lattice), (Orientation::Upright, 30, 30, 7, 8));
    }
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
