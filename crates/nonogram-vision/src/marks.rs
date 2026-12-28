//! Reads what the owner has drawn in each grid cell.

use image::{GrayImage, RgbImage};
use nonogram_core::{Mark, Marks};

use crate::crop::{PATCH_SIZE, warp_cell};
use crate::lattice::Lattice;
use crate::overlay::{fill_cells, outline_cell};
use crate::photo::darkest_channel;

/// A pixel is ink when darker than this share of the cell's paper; a pencil smudge or a soft shadow stays above it.
const INK_SHARE_OF_PAPER: f64 = 0.7;
/// Share of each side dropped from the patch, so borders and spill from neighbors don't count.
const EDGE_MARGIN: f64 = 0.2;
/// A middle at least this inked is filled, whatever the shape of its ink.
const FILLED_SURE_INK: f64 = 0.5;
/// A middle at least this inked is filled when its ink is spread out; loose hatching leaves much paper between its strokes.
const FILLED_MIN_INK: f64 = 0.3;
/// Below sure ink, each half of the middle holds at least this share of a fill's ink; a spill or printed line keeps to one side.
const FILLED_MIN_HALF_SHARE: f64 = 0.15;
/// Below sure ink, a fill's ink off the diagonals is at least this share of an even spread's; a cross keeps to its diagonals.
const FILLED_MIN_OFF_DIAGONAL: f64 = 0.5;
/// Half width of each diagonal's band, as a share of the middle's half side.
const DIAGONAL_HALF_WIDTH: f64 = 0.2;
/// Radius of the middle's center, left out of the diagonal arms so a dot isn't a cross.
const CENTER_RADIUS: f64 = 0.3;
/// A cross has less ink off the diagonals than this share of an even spread's.
const CROSS_MAX_OFF_DIAGONAL: f64 = 0.3;
/// Each diagonal of a cross holds at least this share of the ink outside the center; a single stroke has one.
const CROSS_MIN_ARM_SHARE: f64 = 0.15;
/// A middle less inked than this is blank; it is only noise or a speck.
const MARK_MIN_INK: f64 = 0.02;
/// A middle more inked than this but less than filled is neither a dot nor a cross, so blank.
const DOTTED_MAX_INK: f64 = 0.2;
/// A dot spans at most this share of the middle's side; a longer stroke is a tail or a hair.
const DOTTED_MAX_EXTENT: f64 = 0.75;
/// Share of each side, inside the border lines, where a stroke running in from a neighbor shows.
const TAIL_BAND_MARGIN: f64 = 0.125;
/// Ink pixels on the middle's edge that still allow an off-center dot.
const TAIL_MAX_EDGE_PIXELS: u32 = 1;
/// Ink pixels between the band and the middle that still allow a dot touching the middle's edge.
const TAIL_MAX_BAND_PIXELS: u32 = 4;
/// Cells to each side whose brightness sets the paper level; the paper is the bright end of these.
const PAPER_REACH: usize = 2;
/// Which brightness of a cell's neighborhood counts as its paper, so some filled neighbors don't matter.
const PAPER_QUANTILE: f64 = 0.75;
/// Which brightness of a patch stands for it; a filled cell stays dark, a blank one reads as paper despite its borders.
const PATCH_QUANTILE: f64 = 0.9;
/// The paper is never taken darker than this share of the page's paper, so a region of filled cells keeps its contrast.
const MIN_PAPER_SHARE_OF_PAGE: f64 = 0.85;
/// Which brightness of a patch stands for its printed borders, the darkest thing in a blank cell.
const BORDER_QUANTILE: f64 = 0.05;
/// A cell shows paper in its own light when its middle lies at least this share of the way from its borders'
/// brightness up to its own; a fill keeps the middle dark, a shadow darkens middle and borders alike.
const OWN_PAPER_MIN_MIDDLE: f64 = 0.75;
/// A cell darker than this share of the page's paper shows no paper: it is filled, however streaked. Marker stays
/// under a third, and paper in a deep shadow above it.
const OWN_PAPER_MIN_SHARE_OF_PAGE: f64 = 0.35;
/// Cells to each side whose own paper also counts, so a cell that a shadow's edge crosses is judged in the shadow's light.
const OWN_PAPER_REACH: usize = 1;
/// Paper shown darker than this share of the paper around is in shadow, and becomes the cell's paper; the page's
/// slight unevenness is ignored, since it stays far above ink and would only make faint dots harder to see.
const SHADED_PAPER_SHARE: f64 = 0.9;

/// Reads every grid cell as filled, as dotted (a dot or a cross), or as blank.
/// A cell that is neither clearly one nor clearly blank reads blank, never a
/// false mark.
///
/// Ink is judged against the paper around the cell or, in a shadow, against
/// the darkest paper that the cell or a neighbor shows in its own light, so
/// a shadow over blank cells never reads as a mark.
pub fn read_marks(photo: &RgbImage, lattice: &Lattice) -> Marks {
    let gray = darkest_channel(photo);
    let (width, height) = (lattice.grid_width, lattice.grid_height);
    let patches: Vec<GrayImage> = (0..width * height)
        .map(|i| warp_cell(&gray, lattice.grid_cell(i / width, i % width)))
        .collect();
    let brightness: Vec<f64> = patches
        .iter()
        .map(|p| {
            quantile(
                p.pixels().map(|v| f64::from(v.0[0])).collect(),
                PATCH_QUANTILE,
            )
        })
        .collect();
    let page_paper = quantile(brightness.clone(), PAPER_QUANTILE);
    let own: Vec<Option<f64>> = patches
        .iter()
        .zip(&brightness)
        .map(|(patch, &bright)| {
            (bright >= OWN_PAPER_MIN_SHARE_OF_PAGE * page_paper)
                .then(|| own_paper(patch, bright))
                .flatten()
        })
        .collect();
    let cells = patches
        .iter()
        .enumerate()
        .map(|(i, patch)| {
            let (row, column) = (i / width, i % width);
            // Cells within `reach` of this one, itself included.
            let block = |reach: usize| {
                let near = move |center: usize, size: usize| {
                    center.saturating_sub(reach)..(center + reach + 1).min(size)
                };
                near(row, height).flat_map(move |r| near(column, width).map(move |c| r * width + c))
            };
            let around: Vec<f64> = block(PAPER_REACH).map(|j| brightness[j]).collect();
            let paper = quantile(around, PAPER_QUANTILE).max(MIN_PAPER_SHARE_OF_PAGE * page_paper);
            let shade = block(OWN_PAPER_REACH)
                .filter_map(|j| own[j])
                .fold(paper, f64::min);
            let paper = if shade < SHADED_PAPER_SHARE * paper {
                shade
            } else {
                paper
            };
            classify(patch, paper)
        })
        .collect();
    Marks {
        width,
        height,
        cells,
    }
}

/// Blue over filled cells and a red outline around dotted ones.
pub fn draw_marks(photo: &mut RgbImage, lattice: &Lattice, marks: &Marks) {
    let filled: Vec<bool> = marks.cells.iter().map(|m| *m == Mark::Filled).collect();
    fill_cells(photo, lattice, &filled);
    for (i, _) in marks
        .cells
        .iter()
        .enumerate()
        .filter(|(_, m)| **m == Mark::Dotted)
    {
        let corners = lattice.grid_cell(i / marks.width, i % marks.width);
        outline_cell(photo, lattice, corners);
    }
}

/// The cell's paper in its own light, `bright` being its patch's brightness,
/// when the cell shows it: its printed borders read as ink against it and its
/// middle is about as bright. A filled cell shows none.
fn own_paper(patch: &GrayImage, bright: f64) -> Option<f64> {
    let (from, to) = middle_span();
    let border = quantile(
        patch.pixels().map(|v| f64::from(v.0[0])).collect(),
        BORDER_QUANTILE,
    );
    let middle = quantile(
        patch
            .enumerate_pixels()
            .filter(|(x, y, _)| (from..to).contains(x) && (from..to).contains(y))
            .map(|(_, _, v)| f64::from(v.0[0]))
            .collect(),
        0.5,
    );
    let shows_borders = border < INK_SHARE_OF_PAPER * bright;
    (shows_borders && middle - border >= OWN_PAPER_MIN_MIDDLE * (bright - border)).then_some(bright)
}

/// First and last-plus-one pixel of the middle along each side of a patch.
fn middle_span() -> (u32, u32) {
    let side = f64::from(PATCH_SIZE);
    (
        (EDGE_MARGIN * side) as u32,
        ((1.0 - EDGE_MARGIN) * side) as u32,
    )
}

fn classify(patch: &GrayImage, paper: f64) -> Mark {
    let side = f64::from(PATCH_SIZE);
    let span = |margin: f64| ((margin * side) as u32, ((1.0 - margin) * side) as u32);
    let (from, to) = span(EDGE_MARGIN);
    let (band_from, band_to) = span(TAIL_BAND_MARGIN);
    let half = f64::from(to - from) / 2.0;
    let is_ink =
        |x: u32, y: u32| f64::from(patch.get_pixel(x, y).0[0]) < INK_SHARE_OF_PAPER * paper;
    let (mut ink, mut edge, mut band) = (0u32, 0u32, 0u32);
    let (mut low, mut high) = ((to, to), (from, from));
    // Ink in the top, bottom, left and right halves; off the diagonals; on each diagonal outside the center.
    let (mut halves, mut off_diagonal, mut arms) = ([0u32; 4], 0u32, [0u32; 2]);
    let mut off_area = 0u32;
    for y in band_from..band_to {
        for x in band_from..band_to {
            let middle = (from..to).contains(&x) && (from..to).contains(&y);
            // Position in the middle, from -1 to 1 on each axis.
            let u = (f64::from(x) - f64::from(from) + 0.5 - half) / half;
            let v = (f64::from(y) - f64::from(from) + 0.5 - half) / half;
            let on_arm = [
                (u - v).abs() / 2.0 <= DIAGONAL_HALF_WIDTH,
                (u + v).abs() / 2.0 <= DIAGONAL_HALF_WIDTH,
            ];
            let diagonal = on_arm[0] || on_arm[1];
            if middle && !diagonal {
                off_area += 1;
            }
            if !is_ink(x, y) {
                continue;
            }
            if !middle {
                band += 1;
                continue;
            }
            ink += 1;
            if x == from || y == from || x == to - 1 || y == to - 1 {
                edge += 1;
            }
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
            for (count, inside) in halves
                .iter_mut()
                .zip([v < 0.0, v >= 0.0, u < 0.0, u >= 0.0])
            {
                *count += u32::from(inside);
            }
            if !diagonal {
                off_diagonal += 1;
            }
            if u.hypot(v) > CENTER_RADIUS {
                for (count, inside) in arms.iter_mut().zip(on_arm) {
                    *count += u32::from(inside);
                }
            }
        }
    }
    let area = f64::from((to - from) * (to - from));
    let share = f64::from(ink) / area;
    let ink = f64::from(ink.max(1));
    // Ink off the diagonals, against what an even spread of the same ink would put there.
    let spread = f64::from(off_diagonal) / ink / (f64::from(off_area) / area);
    let extent = (high.0.saturating_sub(low.0) + 1).max(high.1.saturating_sub(low.1) + 1);
    let cross = spread < CROSS_MAX_OFF_DIAGONAL
        && arms
            .iter()
            .all(|&arm| f64::from(arm) >= CROSS_MIN_ARM_SHARE * ink);
    let one_sided = halves
        .iter()
        .any(|&count| f64::from(count) < FILLED_MIN_HALF_SHARE * ink);
    // A stroke from a neighbor reaches the middle's edge and carries on past it.
    let tail = edge > TAIL_MAX_EDGE_PIXELS && band > TAIL_MAX_BAND_PIXELS;
    if share >= FILLED_SURE_INK {
        Mark::Filled
    } else if share >= MARK_MIN_INK && cross {
        Mark::Dotted
    } else if share >= FILLED_MIN_INK {
        if spread >= FILLED_MIN_OFF_DIAGONAL && !one_sided {
            Mark::Filled
        } else {
            Mark::Blank
        }
    } else if (MARK_MIN_INK..=DOTTED_MAX_INK).contains(&share)
        && f64::from(extent) <= DOTTED_MAX_EXTENT * f64::from(to - from)
        && !tail
    {
        Mark::Dotted
    } else {
        Mark::Blank
    }
}

/// The value `q` of the way up `values` once sorted.
fn quantile(mut values: Vec<f64>, q: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values[((values.len() - 1) as f64 * q).round() as usize]
}

#[cfg(test)]
mod tests {
    use image::Rgb;
    use imageproc::drawing::{draw_filled_circle_mut, draw_filled_rect_mut, draw_polygon_mut};
    use imageproc::point::Point;
    use imageproc::rect::Rect;

    use super::*;
    use crate::detect::detect;
    use crate::drawing::Sketch;

    const PUZZLE: Sketch = Sketch {
        cell: 40,
        ..Sketch::new((15, 10), (4, 3))
    };
    const BLACK: Rgb<u8> = Rgb([0, 0, 0]);

    /// Top-left pixel of grid cell (`row`, `column`).
    fn cell_origin(row: usize, column: usize) -> (i32, i32) {
        PUZZLE.at(4 + row, 3 + column)
    }

    /// A stroke `width` wide from `a` to `b`.
    fn stroke(image: &mut RgbImage, a: (f32, f32), b: (f32, f32), width: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let (nx, ny) = (-dy / length * width / 2.0, dx / length * width / 2.0);
        let corner = |x: f32, y: f32| Point::new(x.round() as i32, y.round() as i32);
        draw_polygon_mut(
            image,
            &[
                corner(a.0 + nx, a.1 + ny),
                corner(b.0 + nx, b.1 + ny),
                corner(b.0 - nx, b.1 - ny),
                corner(a.0 - nx, a.1 - ny),
            ],
            BLACK,
        );
    }

    fn read(image: &RgbImage) -> Marks {
        read_marks(image, &detect(image, None).unwrap())
    }

    fn only(marks: &Marks, expected: &[((usize, usize), Mark)]) {
        for row in 0..marks.height {
            for column in 0..marks.width {
                let want = expected
                    .iter()
                    .find(|(at, _)| *at == (row, column))
                    .map_or(Mark::Blank, |(_, mark)| *mark);
                assert_eq!(marks.get(row, column), want, "cell ({row}, {column})");
            }
        }
    }

    #[test]
    fn reads_filled_dotted_crossed_and_blank_cells() {
        let mut image = PUZZLE.draw();
        PUZZLE.fill_cell(&mut image, 0, 0);
        PUZZLE.fill_cell(&mut image, 0, 1);
        let (x, y) = cell_origin(1, 1);
        draw_filled_circle_mut(&mut image, (x + 20, y + 20), 3, BLACK);
        // A small cross, as drawn by hand inside the cell.
        let (x, y) = cell_origin(2, 2);
        let (x0, y0, x1, y1) = (
            (x + 16) as f32,
            (y + 16) as f32,
            (x + 24) as f32,
            (y + 24) as f32,
        );
        stroke(&mut image, (x0, y0), (x1, y1), 2.0);
        stroke(&mut image, (x1, y0), (x0, y1), 2.0);
        only(
            &read(&image),
            &[
                ((0, 0), Mark::Filled),
                ((0, 1), Mark::Filled),
                ((1, 1), Mark::Dotted),
                ((2, 2), Mark::Dotted),
            ],
        );
    }

    #[test]
    fn a_hatched_fill_reads_filled() {
        let mut image = PUZZLE.draw();
        let (x, y) = cell_origin(3, 3);
        let mut k = -40.0;
        while k < 40.0 {
            stroke(
                &mut image,
                (x as f32 + k, y as f32),
                (x as f32 + k + 40.0, y as f32 + 40.0),
                3.0,
            );
            k += 5.0 * std::f32::consts::SQRT_2;
        }
        // Keep the strokes inside the cell.
        let mut clean = PUZZLE.draw();
        for py in y..y + 40 {
            for px in x..x + 40 {
                clean.put_pixel(px as u32, py as u32, *image.get_pixel(px as u32, py as u32));
            }
        }
        only(&read(&clean), &[((3, 3), Mark::Filled)]);
    }

    /// A marker's strokes overlap unevenly, so a fill shows darker streaks along its edges.
    #[test]
    fn a_marker_fill_with_streaks_reads_filled() {
        let mut image = PUZZLE.draw();
        let mut fills = Vec::new();
        for row in 2..5 {
            for column in 3..8 {
                let (x, y) = cell_origin(row, column);
                draw_filled_rect_mut(&mut image, Rect::at(x, y).of_size(40, 40), Rgb([60; 3]));
                draw_filled_rect_mut(&mut image, Rect::at(x, y).of_size(40, 6), Rgb([20; 3]));
                fills.push(((row, column), Mark::Filled));
            }
        }
        only(&read(&image), &fills);
    }

    #[test]
    fn spill_into_a_neighbor_reads_blank() {
        let mut image = PUZZLE.draw();
        PUZZLE.fill_cell(&mut image, 3, 3);
        let (x, y) = cell_origin(3, 4);
        draw_filled_rect_mut(&mut image, Rect::at(x, y).of_size(6, 40), BLACK);
        only(&read(&image), &[((3, 3), Mark::Filled)]);
    }

    #[test]
    fn a_large_cross_reads_dotted_not_filled() {
        let mut image = PUZZLE.draw();
        let (x, y) = cell_origin(2, 2);
        let (x0, y0, x1, y1) = (
            (x + 6) as f32,
            (y + 6) as f32,
            (x + 34) as f32,
            (y + 34) as f32,
        );
        stroke(&mut image, (x0, y0), (x1, y1), 3.0);
        stroke(&mut image, (x1, y0), (x0, y1), 3.0);
        only(&read(&image), &[((2, 2), Mark::Dotted)]);
    }

    #[test]
    fn a_wide_spill_from_a_filled_neighbor_reads_blank() {
        // From 12 px in, up to where the spill alone inks a third of the middle.
        for width in [12, 15, 18] {
            let mut image = PUZZLE.draw();
            PUZZLE.fill_cell(&mut image, 3, 3);
            let (x, y) = cell_origin(3, 4);
            draw_filled_rect_mut(&mut image, Rect::at(x, y).of_size(width, 40), BLACK);
            let marks = read(&image);
            assert_eq!(marks.get(3, 4), Mark::Blank, "spill {width} px in");
        }
    }

    #[test]
    fn a_thick_line_along_the_cell_edge_reads_blank() {
        for inset in 5..=11 {
            let mut image = PUZZLE.draw();
            let (x, y) = cell_origin(5, 5);
            draw_filled_rect_mut(&mut image, Rect::at(x + inset, y).of_size(4, 40), BLACK);
            let marks = read(&image);
            assert_eq!(marks.get(5, 5), Mark::Blank, "line {inset} px in");
        }
    }

    #[test]
    fn a_pen_tail_from_the_cell_edge_reads_blank() {
        let mut image = PUZZLE.draw();
        let (x, y) = cell_origin(4, 4);
        stroke(
            &mut image,
            (x as f32 + 14.0, y as f32 + 1.0),
            (x as f32 + 16.0, y as f32 + 18.0),
            3.0,
        );
        only(&read(&image), &[]);
    }

    #[test]
    fn a_single_diagonal_stroke_reads_blank() {
        let mut image = PUZZLE.draw();
        let (x, y) = cell_origin(4, 4);
        stroke(
            &mut image,
            (x as f32 + 6.0, y as f32 + 6.0),
            (x as f32 + 34.0, y as f32 + 34.0),
            3.0,
        );
        only(&read(&image), &[]);
    }

    #[test]
    fn a_faint_smudge_reads_blank() {
        let mut image = PUZZLE.draw();
        let (x, y) = cell_origin(5, 5);
        draw_filled_rect_mut(
            &mut image,
            Rect::at(x + 10, y + 10).of_size(20, 20),
            Rgb([200, 200, 200]),
        );
        only(&read(&image), &[]);
    }

    /// What `PUZZLE` holds in the shadow tests: fills and dots in lit
    /// columns, in column 8 where the shadow starts, and deep in the shadow.
    const SHADED: &str = "\
        ...............
        ..#.....#......
        .............#.
        .........#.....
        ............x..
        ....x..........
        ........x......
        ..........x....
        ...............
        ...............";

    /// `SHADED` drawn on `PUZZLE`, then everything from `edge` pixels right of
    /// grid column 8's left line darkened, down to `factor` over `ramp`
    /// pixels and `factor` beyond.
    fn shaded(edge: i32, ramp: i32, factor: f64) -> RgbImage {
        let mut image = PUZZLE.draw();
        let marks = Marks::parse(SHADED).unwrap();
        for row in 0..marks.height {
            for column in 0..marks.width {
                let (x, y) = cell_origin(row, column);
                match marks.get(row, column) {
                    Mark::Filled => PUZZLE.fill_cell(&mut image, row, column),
                    Mark::Dotted => draw_filled_circle_mut(&mut image, (x + 20, y + 20), 3, BLACK),
                    Mark::Blank => {}
                }
            }
        }
        let start = cell_origin(0, 8).0 + edge;
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            let into = f64::from(x as i32 - start + 1);
            if into > 0.0 {
                let shade = 1.0 - (1.0 - factor) * (into / f64::from(ramp)).min(1.0);
                pixel.0 = pixel.0.map(|v| (f64::from(v) * shade).round() as u8);
            }
        }
        image
    }

    /// Reads `shaded(edge, ramp, factor)`, which detection must still find.
    fn read_shaded(edge: i32, ramp: i32, factor: f64) {
        let image = shaded(edge, ramp, factor);
        let lattice = detect(&image, None)
            .unwrap_or_else(|e| panic!("edge {edge}, ramp {ramp}, factor {factor}: {e}"));
        assert_eq!(
            read_marks(&image, &lattice).to_text(),
            Marks::parse(SHADED).unwrap().to_text(),
            "edge {edge}, ramp {ramp}, factor {factor}"
        );
    }

    #[test]
    fn a_sharp_shadow_reads_no_marks() {
        // On a grid line, then across the cell, so most of its middle is shaded.
        for edge in [0, 10, 20, 30] {
            for factor in [0.72, 0.69, 0.66, 0.63] {
                read_shaded(edge, 1, factor);
            }
        }
    }

    #[test]
    fn a_shadow_darkening_over_one_cell_reads_no_marks() {
        for factor in [0.65, 0.6, 0.55, 0.5] {
            read_shaded(0, 40, factor);
        }
    }

    #[test]
    fn a_shadow_darkening_over_three_cells_reads_no_marks() {
        for factor in [0.6, 0.55, 0.5, 0.45, 0.4] {
            read_shaded(0, 120, factor);
        }
    }
}
