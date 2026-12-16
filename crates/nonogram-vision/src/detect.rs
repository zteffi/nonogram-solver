use image::{GrayImage, Rgb, RgbImage, imageops};
use imageproc::drawing::draw_line_segment_mut;

use crate::candidates::{Candidate, candidates};
use crate::cover::{CoverSettings, find_cover};
use crate::ink::{INK, flatten, threshold};
use crate::lattice::{Lattice, Point};
use crate::lines::{Line, TraceSettings, trace_lines};
use crate::photo::darkest_channel;
use crate::rhythm::RhythmSettings;
use crate::runs::{Direction, keep_lines};
use crate::structure::{Reason, StructureSettings, find_lattice};

// Detection runs on a copy whose long side is WORKING_SIZE pixels. Every
// pixel setting below is tuned for that size against the fixture photos.
const WORKING_SIZE: u32 = 2000;
/// Shadows and gray backgrounds wider than this radius flatten out.
const FLATTEN_RADIUS: u32 = 40;
/// Ink is darker than THRESHOLD_RATIO times the mean of this radius, about half a small cell.
const THRESHOLD_RADIUS: u32 = 12;
const THRESHOLD_RATIO: f32 = 0.85;
/// Gaps up to this long close along a line, so faint spots don't split it.
const MAX_GAP: u32 = 3;
/// Runs shorter than this are digits or text, not lines.
const MIN_RUN: u32 = 24;
/// Lines are looked for at these angles from the image's axes, in degrees,
/// so a puzzle turned up to about 15° keeps its thin lines.
const TILTS: [f64; 7] = [-15.0, -10.0, -5.0, 0.0, 5.0, 10.0, 15.0];
const TRACE: TraceSettings = TraceSettings {
    min_segment: 30.0,
    // A close-up's thick lines reach about 11 pixels.
    max_thickness: 14.0,
    max_gap: 30.0,
    // A fill may hide a whole row of 25 cells of 40 pixels.
    max_covered_gap: 1000.0,
    max_rms_error: 1.0,
    min_line: 150.0,
};
pub(crate) const COVER: CoverSettings = CoverSettings {
    // Several cells of 25 to 50 pixels, so a large fill's middle still sees paper.
    paper_radius: 160,
    // Paper brightness changes slowly, so an eighth of the size shows it.
    paper_scale: 8,
    // Pen and print are well under half as bright as paper; shadows aren't.
    dark_ratio: 0.5,
    // Hatched pen strokes lie up to about 4 pixels apart.
    close: 2,
    // A 17-pixel square is wider than the thickest line, TRACE.max_thickness.
    open: 8,
    // A fill's ragged edge and spill reach a few pixels past it.
    margin: 4,
};
/// Line ends this close count as crossing.
const CROSSING_TOLERANCE: f64 = 8.0;
pub(crate) const RHYTHM: RhythmSettings = RhythmSettings {
    crossing_tolerance: CROSSING_TOLERANCE,
    thick_ratio: 1.6,
};
pub(crate) const STRUCTURE: StructureSettings = StructureSettings {
    rhythm: RHYTHM,
    edge_margin: 3.0,
};
/// Lines that cross fewer lines than this aren't grid lines.
const MIN_CROSSINGS: usize = 5;
/// Candidates with fewer lines than this in either direction aren't grids.
const MIN_LINES: usize = 6;

/// No puzzle in the photo passed the structure checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("no puzzle found: {0}")]
pub struct NoPuzzleFound(pub Reason);

/// Intermediate images from each detection step, for `--debug-dir`.
#[derive(Debug, Default)]
pub struct DebugImages {
    /// Each image's name, numbered in step order, and the image.
    pub images: Vec<(String, RgbImage)>,
}

impl DebugImages {
    /// Adds an image, numbering its name after the ones before it.
    pub fn add(&mut self, name: &str, image: RgbImage) {
        let number = self.images.len() + 1;
        self.images.push((format!("{number}-{name}"), image));
    }
}

/// What steps 1 to 3 of detection found in a working image.
pub(crate) struct Traced {
    pub flat: GrayImage,
    pub ink: GrayImage,
    /// Horizontal and vertical line masks, without covered ground.
    pub masks: [GrayImage; 2],
    /// Covered ground, such as cells filled in pen.
    pub cover: GrayImage,
    pub candidates: Vec<Candidate>,
}

fn is_grid_sized(c: &Candidate) -> bool {
    c.horizontal.len() >= MIN_LINES && c.vertical.len() >= MIN_LINES
}

/// Steps 1 to 3: normalize, keep only lines, trace them, and group them into candidates.
pub(crate) fn trace(working: &RgbImage) -> Traced {
    let gray = darkest_channel(working);
    let flat = flatten(&gray, FLATTEN_RADIUS);
    let ink = threshold(&flat, THRESHOLD_RADIUS, THRESHOLD_RATIO);
    let cover = find_cover(&gray, COVER);
    let slopes = TILTS.map(|degrees: f64| degrees.to_radians().tan());
    let masks = [Direction::Horizontal, Direction::Vertical].map(|d| {
        let mut mask = keep_lines(&ink, d, &slopes, MAX_GAP, MIN_RUN);
        for (m, c) in mask.pixels_mut().zip(cover.pixels()) {
            if c.0[0] == INK {
                m.0[0] = 0;
            }
        }
        mask
    });
    let horizontal = trace_lines(&masks[0], Direction::Horizontal, TRACE, &cover);
    let vertical = trace_lines(&masks[1], Direction::Vertical, TRACE, &cover);
    let candidates = candidates(&horizontal, &vertical, CROSSING_TOLERANCE, MIN_CROSSINGS)
        .into_iter()
        .map(|mut c| {
            c.parts.retain(is_grid_sized);
            // A lone part is a fragment of the candidate, not another puzzle.
            if c.parts.len() < 2 {
                c.parts.clear();
            }
            c
        })
        .filter(is_grid_sized)
        .collect();
    Traced {
        flat,
        ink,
        masks,
        cover,
        candidates,
    }
}

/// Finds the largest puzzle in an upright photo. The lattice's points are in
/// the photo's pixels. With `debug`, adds an image for each step.
pub fn detect(
    photo: &RgbImage,
    mut debug: Option<&mut DebugImages>,
) -> Result<Lattice, NoPuzzleFound> {
    let long_side = photo.width().max(photo.height());
    let scale = (f64::from(WORKING_SIZE) / f64::from(long_side)).min(1.0);
    let size = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    let working = imageops::resize(
        photo,
        size(photo.width()),
        size(photo.height()),
        imageops::FilterType::Triangle,
    );
    let traced = trace(&working);
    // Step 4: check each candidate's structure. A candidate that fails is
    // replaced by its parts, if any of them passes (unless it is cut off).
    let mut results: Vec<(&Candidate, Result<Lattice, Reason>)> = Vec::new();
    for c in &traced.candidates {
        let whole = find_lattice(c, &traced.flat, &traced.cover, STRUCTURE);
        // A cut-off puzzle is reported as such, not replaced by the part of it
        // that stops short of the edge.
        if whole.is_ok() || whole == Err(Reason::CutOffAtEdge) {
            results.push((c, whole));
            continue;
        }
        let parts: Vec<_> = c
            .parts
            .iter()
            .map(|p| (p, find_lattice(p, &traced.flat, &traced.cover, STRUCTURE)))
            .collect();
        if parts.iter().any(|(_, r)| r.is_ok()) {
            results.extend(parts);
        } else {
            results.push((c, whole));
        }
    }

    if let Some(debug) = debug.as_deref_mut() {
        debug.add("flattened", gray_to_rgb(&traced.flat));
        debug.add("ink", gray_to_rgb(&traced.ink));
        debug.add("lines", masks_to_rgb(&traced.masks));
        debug.add("covered", draw_cover(&working, &traced.cover));
        debug.add("candidates", draw_candidates(&working, &traced.candidates));
    }

    // The largest lattice wins. With none, the largest candidate's failure explains why.
    let best = results
        .iter()
        .filter_map(|(_, r)| r.as_ref().ok())
        .max_by_key(|l| l.grid_width * l.grid_height);
    let Some(best) = best else {
        let reason = results
            .iter()
            .max_by_key(|(c, _)| c.horizontal.len() + c.vertical.len())
            .map_or(Reason::NoGrid, |(_, r)| {
                *r.as_ref().expect_err("no lattice passed")
            });
        return Err(NoPuzzleFound(reason));
    };
    if let Some(debug) = debug {
        debug.add("lattice", draw_lattice(&working, best));
    }
    Ok(best.scaled(1.0 / scale))
}

/// Turns a grayscale image into RGB, for debug images.
fn gray_to_rgb(image: &GrayImage) -> RgbImage {
    RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let v = image.get_pixel(x, y).0[0];
        Rgb([v, v, v])
    })
}

/// Horizontal lines in red, vertical lines in blue.
fn masks_to_rgb([horizontal, vertical]: &[GrayImage; 2]) -> RgbImage {
    RgbImage::from_fn(horizontal.width(), horizontal.height(), |x, y| {
        Rgb([
            horizontal.get_pixel(x, y).0[0],
            0,
            vertical.get_pixel(x, y).0[0],
        ])
    })
}

/// The working image, faded, to draw on.
fn faded(working: &RgbImage) -> RgbImage {
    let mut image = working.clone();
    for p in image.pixels_mut() {
        p.0 = p.0.map(|c| c / 2 + 127);
    }
    image
}

/// Covered ground in orange.
fn draw_cover(working: &RgbImage, cover: &GrayImage) -> RgbImage {
    let mut image = faded(working);
    for (p, c) in image.pixels_mut().zip(cover.pixels()) {
        if c.0[0] == INK {
            *p = Rgb([240, 140, 0]);
        }
    }
    image
}

const PALETTE: [Rgb<u8>; 6] = [
    Rgb([220, 30, 30]),
    Rgb([30, 90, 230]),
    Rgb([20, 150, 60]),
    Rgb([200, 120, 0]),
    Rgb([150, 40, 180]),
    Rgb([0, 150, 160]),
];

/// Each candidate's lines in its own color.
fn draw_candidates(working: &RgbImage, candidates: &[Candidate]) -> RgbImage {
    let mut image = faded(working);
    for (k, candidate) in candidates.iter().enumerate() {
        for line in candidate.horizontal.iter().chain(&candidate.vertical) {
            draw_curve(&mut image, line, PALETTE[k % PALETTE.len()]);
        }
    }
    image
}

fn draw_curve(image: &mut RgbImage, line: &Line, color: Rgb<u8>) {
    let mut position = line.start;
    while position < line.end {
        let next = (position + 4.0).min(line.end);
        draw_segment(image, line.point_at(position), line.point_at(next), color);
        position = next;
    }
}

fn draw_segment(image: &mut RgbImage, a: Point, b: Point, color: Rgb<u8>) {
    draw_line_segment_mut(
        image,
        (a.x as f32, a.y as f32),
        (b.x as f32, b.y as f32),
        color,
    );
}

/// The grid's cells in green and the clue cells in blue.
fn draw_lattice(working: &RgbImage, lattice: &Lattice) -> RgbImage {
    let mut image = faded(working);
    let (green, blue) = (Rgb([20, 160, 60]), Rgb([30, 90, 230]));
    let mut outline = |cell: [Point; 4], color| {
        for k in 0..4 {
            draw_segment(&mut image, cell[k], cell[(k + 1) % 4], color);
        }
    };
    for row in 0..lattice.grid_height {
        for column in 0..lattice.grid_width {
            outline(lattice.grid_cell(row, column), green);
        }
        for slot in 0..lattice.left_depth {
            outline(lattice.row_clue_cell(row, slot), blue);
        }
    }
    for column in 0..lattice.grid_width {
        for slot in 0..lattice.top_depth {
            outline(lattice.column_clue_cell(column, slot), blue);
        }
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Sketch;
    use crate::lattice::Orientation;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    #[test]
    fn trace_groups_a_drawn_puzzle_into_one_candidate() {
        let traced = trace(&PUZZLE.draw());
        assert_eq!(traced.candidates.len(), 1);
        // 4 + 10 + 1 horizontal lines and 3 + 15 + 1 vertical ones.
        assert_eq!(traced.candidates[0].horizontal.len(), 15);
        assert_eq!(traced.candidates[0].vertical.len(), 19);
    }

    #[test]
    fn returns_points_in_photo_pixels() {
        // Twice the working size, so detection runs on a half-size copy.
        let sketch = Sketch {
            canvas: (4000, 3200),
            origin: (240, 200),
            cell: 96,
            ..PUZZLE
        };
        let lattice = detect(&sketch.draw(), None).unwrap();
        assert_eq!((lattice.grid_width, lattice.grid_height), (15, 10));
        assert_eq!(lattice.orientation, Orientation::Upright);
        let p = lattice.point(4, 3);
        let (x, y) = sketch.at(4, 3);
        assert!(
            (p.x - f64::from(x)).abs() < 4.0 && (p.y - f64::from(y)).abs() < 4.0,
            "{p:?}"
        );
    }

    /// Two puzzles stacked on one page, as in a booklet: a smaller one above a
    /// larger one, so close that the column lines they share across the gap
    /// trace as single lines: every 6th upper column lines up with every 5th
    /// lower one. The upper puzzle starts further left, like puzzle 26 above 27.
    fn stacked_puzzles() -> (RgbImage, Sketch, Sketch) {
        let upper = Sketch {
            canvas: (720, 840),
            origin: (72, 40),
            cell: 20,
            ..Sketch::new((20, 10), (3, 3))
        };
        let lower = Sketch {
            origin: (40, 320),
            ..Sketch::new((20, 15), (6, 3))
        };
        let mut page = upper.draw();
        lower.draw_on(&mut page);
        (page, upper, lower)
    }

    #[test]
    fn splits_stacked_puzzles_joined_across_the_gap() {
        let (page, _, _) = stacked_puzzles();
        let traced = trace(&page);
        // Both puzzles traced as one candidate, which has each one on its own
        // as parts: 3 + 10 + 1 and 6 + 15 + 1 horizontal lines, 3 + 20 + 1
        // vertical ones each.
        let sizes = |cs: &[Candidate]| -> Vec<(usize, usize)> {
            cs.iter()
                .map(|c| (c.horizontal.len(), c.vertical.len()))
                .collect()
        };
        assert_eq!(traced.candidates.len(), 1);
        let whole = &traced.candidates[0];
        assert_eq!((whole.horizontal.len(), whole.vertical.len()), (36, 44));
        let parts = sizes(&whole.parts);
        assert!(parts.contains(&(14, 24)), "{parts:?}");
        assert!(parts.contains(&(22, 24)), "{parts:?}");
    }

    /// One puzzle with a full-width band of background color across the
    /// `row`-th line's row of cells, like a crease or glare that breaks
    /// every column line there. The tracer bridges it.
    fn puzzle_with_a_band(row: usize, canvas_height: u32) -> RgbImage {
        let sketch = Sketch {
            canvas: (1000, canvas_height),
            ..Sketch::new((20, 15), (6, 3))
        };
        let mut image = sketch.draw();
        let (x0, y) = sketch.at(row, 0);
        let (x1, _) = sketch.at(row, 3 + 20);
        for y in y + 4..y + 12 {
            for x in x0 - 5..x1 + 5 {
                image.put_pixel(x as u32, y as u32, Rgb([245, 245, 240]));
            }
        }
        image
    }

    #[test]
    fn keeps_a_puzzle_whole_when_a_band_breaks_its_lines() {
        // Just below a thick line, and inside a row of cells.
        for row in [11, 8] {
            let lattice = detect(&puzzle_with_a_band(row, 800), None).unwrap();
            assert_eq!(lattice.orientation, Orientation::Upright, "row {row}");
            assert_eq!(
                (lattice.grid_width, lattice.grid_height),
                (20, 15),
                "row {row}"
            );
            assert_eq!((lattice.top_depth, lattice.left_depth), (6, 3), "row {row}");
        }
    }

    #[test]
    fn reports_a_cut_off_puzzle_with_a_band_across_it() {
        // The puzzle runs into the bottom edge: the part above the band
        // doesn't, but it is no puzzle of its own.
        for height in [450, 520] {
            assert_eq!(
                detect(&puzzle_with_a_band(11, height), None),
                Err(NoPuzzleFound(Reason::CutOffAtEdge)),
                "canvas height {height}"
            );
        }
    }

    #[test]
    fn gives_no_parts_when_only_one_would_be_a_grid() {
        // Below the lower of the puzzle's thick lines, the band leaves a
        // fragment too small to be a grid and one that is large enough.
        let traced = trace(&puzzle_with_a_band(16, 800));
        assert_eq!(traced.candidates.len(), 1);
        assert!(traced.candidates[0].parts.is_empty());
    }

    #[test]
    fn finds_the_larger_of_two_stacked_puzzles() {
        let (page, _, lower) = stacked_puzzles();
        let lattice = detect(&page, None).unwrap();
        assert_eq!((lattice.grid_width, lattice.grid_height), (20, 15));
        assert_eq!((lattice.top_depth, lattice.left_depth), (6, 3));
        let p = lattice.point(6, 3);
        let (x, y) = lower.at(6, 3);
        assert!(
            (p.x - f64::from(x)).abs() < 1.5 && (p.y - f64::from(y)).abs() < 1.5,
            "{p:?}"
        );
    }

    #[test]
    fn finds_a_puzzle_turned_up_to_15_degrees() {
        use imageproc::geometric_transformations::{Border, Interpolation, rotate_about_center};
        // Centered on the canvas, so the turned puzzle stays inside it.
        let (cx, cy) = (450.0, 400.0);
        let square = Sketch {
            canvas: (900, 800),
            origin: (234, 232),
            ..PUZZLE
        };
        // Clue cells narrower than grid cells, so the strips' depths come from counting them.
        let narrow = Sketch {
            clue_cell: Some(18),
            origin: (252, 250),
            ..square
        };
        for (sketch, degrees) in [-15.0f64, -10.0, -5.0, 5.0, 10.0, 15.0]
            .into_iter()
            .flat_map(|d| [(square, d), (narrow, d)])
        {
            let turned = rotate_about_center(
                &sketch.draw(),
                degrees.to_radians() as f32,
                Interpolation::Bilinear,
                Border::Constant(Rgb([245, 245, 240])),
            );
            let lattice =
                detect(&turned, None).unwrap_or_else(|e| panic!("turned {degrees}°: {e}"));
            assert_eq!(
                (
                    lattice.orientation,
                    lattice.grid_width,
                    lattice.grid_height,
                    lattice.top_depth,
                    lattice.left_depth
                ),
                (Orientation::Upright, 15, 10, 4, 3),
                "turned {degrees}°"
            );
            // Turning is clockwise about the canvas center. Point (0, 3), on the
            // strip's outer edge, comes from line ends, which turned lines blur by
            // up to 2 pixels.
            let (sin, cos) = degrees.to_radians().sin_cos();
            for (row, column) in [(0, 3), (4, 3), (14, 18), (9, 10)] {
                let (x, y) = sketch.at(row, column);
                let (dx, dy) = (f64::from(x) - cx, f64::from(y) - cy);
                let (ex, ey) = (cx + cos * dx - sin * dy, cy + sin * dx + cos * dy);
                let p = lattice.point(row, column);
                assert!(
                    (p.x - ex).abs() < 2.5 && (p.y - ey).abs() < 2.5,
                    "turned {degrees}°: point ({row}, {column}) at {p:?}, expected ({ex:.1}, {ey:.1})"
                );
            }
        }
    }

    /// `sketch` with these thin row lines of the grid painted over between the
    /// column lines, as if they were too faint to find. Rows count from the grid's top.
    fn without_rows(sketch: Sketch, rows: &[usize]) -> RgbImage {
        let mut image = sketch.draw();
        let (top, left) = sketch.depths;
        for &row in rows {
            for column in 0..left + sketch.grid.0 {
                let (x0, y) = sketch.at(top + row, column);
                let x1 = sketch.at(top + row, column + 1).0;
                for x in x0 + 4..x1 - 4 {
                    for y in y - 2..y + 2 {
                        image.put_pixel(x as u32, y as u32, Rgb([245, 245, 240]));
                    }
                }
            }
        }
        image
    }

    #[test]
    fn rejects_a_last_block_that_reads_short_because_lines_are_missing() {
        let sketch = Sketch {
            canvas: (1000, 900),
            ..Sketch::new((15, 15), (4, 3))
        };
        // With rows 11 and 13 gone, the last block's gaps span 2, 2 and 1 cells,
        // so it reads as 3 cells of 40 pixels next to blocks of 24-pixel cells.
        let found = detect(&without_rows(sketch, &[11, 13]), None);
        assert_eq!(
            found.map(|l| (l.grid_width, l.grid_height)),
            Err(NoPuzzleFound(Reason::NoFiveCellRhythm))
        );
        // A last block printed short keeps its pitch, and is found.
        let short = Sketch {
            grid: (15, 13),
            ..sketch
        };
        let lattice = detect(&short.draw(), None).unwrap();
        assert_eq!((lattice.grid_width, lattice.grid_height), (15, 13));
    }

    #[test]
    fn finds_a_grid_with_filled_cells() {
        let mut image = PUZZLE.draw();
        let filled = (0..5)
            .map(|column| (0, column))
            .chain([(4, 4), (4, 5), (5, 4), (5, 5)])
            .chain((3..8).map(|row| (row, 14)));
        for (row, column) in filled {
            PUZZLE.fill_cell(&mut image, row, column);
        }
        let lattice = detect(&image, None).unwrap();
        assert_eq!(
            (
                lattice.orientation,
                lattice.grid_width,
                lattice.grid_height,
                lattice.top_depth,
                lattice.left_depth
            ),
            (Orientation::Upright, 15, 10, 4, 3)
        );
    }

    #[test]
    fn places_a_border_hidden_in_part() {
        let mut image = PUZZLE.draw();
        for column in 0..5 {
            PUZZLE.fill_cell(&mut image, 9, column);
        }
        let lattice = detect(&image, None).unwrap();
        for column in 3..=18 {
            let (x, y) = PUZZLE.at(14, column);
            let p = lattice.point(14, column);
            assert!(
                (p.x - f64::from(x)).abs() < 1.5 && (p.y - f64::from(y)).abs() < 1.5,
                "point (14, {column}) at {p:?}, expected ({x}, {y})"
            );
        }
    }

    #[test]
    fn a_mostly_filled_grid_is_found_or_rejected() {
        let mut image = PUZZLE.draw();
        let (width, height) = PUZZLE.grid;
        for row in 0..height {
            for column in 0..width {
                if (row + 2 * column) % 10 != 0 {
                    PUZZLE.fill_cell(&mut image, row, column);
                }
            }
        }
        if let Ok(lattice) = detect(&image, None) {
            assert_eq!(
                (
                    lattice.grid_width,
                    lattice.grid_height,
                    lattice.top_depth,
                    lattice.left_depth
                ),
                (15, 10, 4, 3)
            );
        }
    }

    /// `PUZZLE` with these cells filled must be found with every lattice point
    /// where it's drawn, or rejected: never found wrong.
    fn found_right_or_rejected(filled: impl Iterator<Item = (usize, usize)>) {
        let mut image = PUZZLE.draw();
        for (row, column) in filled {
            PUZZLE.fill_cell(&mut image, row, column);
        }
        let Ok(lattice) = detect(&image, None) else {
            return;
        };
        assert_eq!(
            (
                lattice.orientation,
                lattice.grid_width,
                lattice.grid_height,
                lattice.top_depth,
                lattice.left_depth
            ),
            (Orientation::Upright, 15, 10, 4, 3)
        );
        for row in 0..=4 + 10 {
            for column in 0..=3 + 15 {
                let (x, y) = PUZZLE.at(row, column);
                let p = lattice.point(row, column);
                assert!(
                    (p.x - f64::from(x)).abs() < 1.5 && (p.y - f64::from(y)).abs() < 1.5,
                    "point ({row}, {column}) at {p:?}, expected ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn a_filled_bottom_row_is_found_right_or_rejected() {
        found_right_or_rejected((0..15).map(|column| (9, column)));
    }

    #[test]
    fn a_filled_right_column_is_found_right_or_rejected() {
        found_right_or_rejected((0..10).map(|row| (row, 14)));
    }

    #[test]
    fn a_full_width_fill_over_a_thick_line_is_found_right_or_rejected() {
        // Rows 4 and 5 hide the thick line between them.
        found_right_or_rejected((4..6).flat_map(|row| (0..15).map(move |column| (row, column))));
    }

    #[test]
    fn rejects_a_blank_page() {
        let blank = RgbImage::from_pixel(800, 600, Rgb([240, 240, 240]));
        assert_eq!(detect(&blank, None), Err(NoPuzzleFound(Reason::NoGrid)));
    }

    #[test]
    fn explains_why_the_largest_candidate_failed() {
        let sketch = Sketch {
            rhythm: false,
            ..PUZZLE
        };
        assert_eq!(
            detect(&sketch.draw(), None),
            Err(NoPuzzleFound(Reason::NoFiveCellRhythm))
        );
    }

    #[test]
    fn adds_a_debug_image_for_each_step() {
        let mut debug = DebugImages::default();
        detect(&PUZZLE.draw(), Some(&mut debug)).unwrap();
        let names: Vec<&str> = debug.images.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "1-flattened",
                "2-ink",
                "3-lines",
                "4-covered",
                "5-candidates",
                "6-lattice"
            ]
        );
    }
}
