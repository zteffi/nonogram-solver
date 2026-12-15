use image::RgbImage;
use nonogram::{Outcome, Report, render_overlay, solve_photo};
use nonogram_vision::{Point, load_photo};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn photo(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/photos/{name}.jpg")).expect("fixture photo")
}

fn clues(name: &str) -> String {
    std::fs::read_to_string(format!("{FIXTURES}/clues/{name}.txt")).expect("clues file")
}

/// Puzzle 31's clues with its first row, `6 3`, replaced by `first_row`.
fn puzzle_31_clues_with_first_row(first_row: &str) -> String {
    clues("magazine-puzzle-31").replacen("rows\n6 3\n", &format!("rows\n{first_row}\n"), 1)
}

fn upright(bytes: &[u8]) -> RgbImage {
    load_photo(bytes).expect("decodes")
}

fn pixel_at(points: &[Point]) -> (u32, u32) {
    let n = points.len() as f64;
    let x = points.iter().map(|p| p.x).sum::<f64>() / n;
    let y = points.iter().map(|p| p.y).sum::<f64>() / n;
    (x.round() as u32, y.round() as u32)
}

/// How much darker the overlay's red channel is than the photo's, at each grid cell's center.
fn red_drops(bytes: &[u8], report: &Report) -> Vec<i32> {
    let (before, after) = (
        upright(bytes),
        upright(&render_overlay(bytes, report).unwrap()),
    );
    let lattice = report.puzzle.lattice();
    let (width, height) = (
        report.puzzle.grid_width as usize,
        report.puzzle.grid_height as usize,
    );
    (0..width * height)
        .map(|i| {
            let (x, y) = pixel_at(&lattice.grid_cell(i / width, i % width));
            i32::from(before[(x, y)][0]) - i32::from(after[(x, y)][0])
        })
        .collect()
}

/// Filled cells lose half their red, at least 30 even on shadowed paper; the
/// others keep it, give or take JPEG noise.
fn assert_fills_the_solution(bytes: &[u8]) {
    let report = solve_photo(bytes, None).unwrap();
    let Outcome::Unique { filled } = &report.outcome else {
        panic!("{:?}", report.outcome)
    };
    for (i, (drop, &is_filled)) in red_drops(bytes, &report).iter().zip(filled).enumerate() {
        if is_filled {
            assert!(*drop > 30, "cell {i}: red dropped by {drop}");
        } else {
            assert!(drop.abs() <= 12, "cell {i}: red changed by {drop}");
        }
    }
}

#[test]
fn the_overlay_is_the_upright_photo_as_a_jpeg() {
    // Puzzle 9's photo is stored sideways with an EXIF rotation.
    let bytes = photo("magazine-puzzle-09");
    let overlay = render_overlay(&bytes, &solve_photo(&bytes, None).unwrap()).unwrap();
    assert_eq!(&overlay[..2], &[0xFF, 0xD8]);
    assert_eq!(upright(&overlay).dimensions(), upright(&bytes).dimensions());
}

#[test]
fn solved_cells_turn_blue() {
    assert_fills_the_solution(&photo("booklet-puzzle-01"));
}

#[test]
fn the_fill_follows_a_turned_puzzle() {
    let turned = image::load_from_memory(&photo("booklet-puzzle-01"))
        .unwrap()
        .rotate270();
    let mut png = Vec::new();
    turned
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    assert_fills_the_solution(&png);
}

#[test]
fn an_unsolved_overlay_fills_nothing_and_outlines_doubtful_clues() {
    let bytes = photo("magazine-puzzle-31");
    let text = puzzle_31_clues_with_first_row("7? 3");
    let report = solve_photo(&bytes, Some(&text)).unwrap();
    assert!(
        red_drops(&bytes, &report)
            .iter()
            .all(|drop| drop.abs() <= 12)
    );
    // Row 1's first clue sits in clue cell 3 of its strip. Sample the middle of that cell's top edge.
    let [top_left, top_right, _, _] = report.puzzle.lattice().row_clue_cell(0, 3);
    let after = upright(&render_overlay(&bytes, &report).unwrap());
    let p = after[pixel_at(&[top_left, top_right])];
    assert!(p[0] > 180 && p[1] < 100 && p[2] < 100, "{p:?}");
}
