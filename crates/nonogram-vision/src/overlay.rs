use image::{Rgb, RgbImage};
use nonogram_core::Axis;

use crate::lattice::{Lattice, Point};

const SOLVED_FILL: Rgb<u8> = Rgb([0, 80, 240]);
const FAINT_DOT: Rgb<u8> = Rgb([140, 175, 250]);
const DOUBT_OUTLINE: Rgb<u8> = Rgb([255, 0, 0]);
/// Stroke width as a share of the cell's shorter side.
const OUTLINE_SHARE: f64 = 0.08;
const MIN_OUTLINE_WIDTH: f64 = 2.0;
/// Where a cross's strokes end, as a share of each diagonal.
const CROSS_INSET: f64 = 0.15;
/// Dot radius as a share of the cell's shorter side.
const DOT_SHARE: f64 = 0.2;
const MIN_DOT_RADIUS: f64 = 2.0;

/// Blends the solved-cell color at 50% over every grid cell whose flag is set.
/// `filled` holds one flag per grid cell, row by row.
pub fn fill_cells(photo: &mut RgbImage, lattice: &Lattice, filled: &[bool]) {
    blend_cells(photo, lattice, filled, 0.5);
}

/// Blends the solved-cell color at 25% over every grid cell whose flag is set,
/// for hints already given.
pub fn fill_cells_faint(photo: &mut RgbImage, lattice: &Lattice, filled: &[bool]) {
    blend_cells(photo, lattice, filled, 0.25);
}

fn blend_cells(photo: &mut RgbImage, lattice: &Lattice, filled: &[bool], share: f64) {
    assert_eq!(
        filled.len(),
        lattice.grid_width * lattice.grid_height,
        "one flag per grid cell"
    );
    for (i, _) in filled.iter().enumerate().filter(|(_, set)| **set) {
        let corners = lattice.grid_cell(i / lattice.grid_width, i % lattice.grid_width);
        paint(photo, corners, |pixel| {
            for (channel, fill) in pixel.0.iter_mut().zip(SOLVED_FILL.0) {
                let (old, fill) = (f64::from(*channel), f64::from(fill));
                *channel = (old + (fill - old) * share).round() as u8;
            }
        });
    }
}

/// Outlines `corners` in opaque red, centered on its edges. The width follows
/// the lattice's clue cells.
pub fn outline_cell(photo: &mut RgbImage, lattice: &Lattice, corners: [Point; 4]) {
    let (width, height) = lattice.clue_cell_size();
    let half = half_stroke_width(width.min(height));
    for i in 0..4 {
        stroke(photo, corners[i], corners[(i + 1) % 4], half, DOUBT_OUTLINE);
    }
}

/// Draws an opaque red ✕ across grid cell (row, column), its strokes joining
/// the points 15% and 85% along each diagonal.
pub fn cross_cell(photo: &mut RgbImage, lattice: &Lattice, row: usize, column: usize) {
    let corners = lattice.grid_cell(row, column);
    let half = half_stroke_width(shorter_side(corners));
    for (a, b) in [(corners[0], corners[2]), (corners[1], corners[3])] {
        let start = lerp(a, b, CROSS_INSET);
        let end = lerp(a, b, 1.0 - CROSS_INSET);
        stroke(photo, start, end, half, DOUBT_OUTLINE);
    }
}

/// Blends the solved-cell blue at 25% over every cell of grid row or column `line`.
pub fn tint_line(photo: &mut RgbImage, lattice: &Lattice, axis: Axis, line: usize) {
    let cells: Vec<(usize, usize)> = match axis {
        Axis::Row => {
            assert!(line < lattice.grid_height, "row {line} is outside the grid");
            (0..lattice.grid_width)
                .map(|column| (line, column))
                .collect()
        }
        Axis::Column => {
            assert!(
                line < lattice.grid_width,
                "column {line} is outside the grid"
            );
            (0..lattice.grid_height).map(|row| (row, line)).collect()
        }
    };
    for (row, column) in cells {
        paint(photo, lattice.grid_cell(row, column), |pixel| {
            for (channel, fill) in pixel.0.iter_mut().zip(SOLVED_FILL.0) {
                *channel = ((3.0 * f64::from(*channel) + f64::from(fill)) / 4.0).round() as u8;
            }
        });
    }
}

/// An opaque blue disc at the center of grid cell (row, column).
pub fn dot_cell(photo: &mut RgbImage, lattice: &Lattice, row: usize, column: usize) {
    dot(photo, lattice, row, column, SOLVED_FILL);
}

/// Draws the dot of a hint already given, in light blue.
pub fn faint_dot_cell(photo: &mut RgbImage, lattice: &Lattice, row: usize, column: usize) {
    dot(photo, lattice, row, column, FAINT_DOT);
}

fn dot(photo: &mut RgbImage, lattice: &Lattice, row: usize, column: usize, color: Rgb<u8>) {
    let corners = lattice.grid_cell(row, column);
    let center = Point {
        x: corners.iter().map(|p| p.x).sum::<f64>() / 4.0,
        y: corners.iter().map(|p| p.y).sum::<f64>() / 4.0,
    };
    let radius = (DOT_SHARE * shorter_side(corners)).max(MIN_DOT_RADIUS);
    stroke(photo, center, center, radius, color);
}

/// Half the width of a stroke on a cell with the given shorter side.
fn half_stroke_width(shorter_side: f64) -> f64 {
    (OUTLINE_SHARE * shorter_side).max(MIN_OUTLINE_WIDTH) / 2.0
}

/// The shortest of a quad's four sides.
fn shorter_side(corners: [Point; 4]) -> f64 {
    (0..4)
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            (b.x - a.x).hypot(b.y - a.y)
        })
        .fold(f64::INFINITY, f64::min)
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    Point {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    }
}

/// Paints opaque `color` on every pixel within `half` of the segment `a`-`b`.
/// A segment with equal ends paints a disc.
fn stroke(photo: &mut RgbImage, a: Point, b: Point, half: f64, color: Rgb<u8>) {
    let reach = half.ceil() as i64;
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    for y in pixel_range(y0, y1, reach, photo.height()) {
        for x in pixel_range(x0, x1, reach, photo.width()) {
            let p = Point {
                x: f64::from(x),
                y: f64::from(y),
            };
            if distance_to_segment(p, a, b) <= half {
                photo.put_pixel(x, y, color);
            }
        }
    }
}

/// Pixel indices within `margin` of `lo..=hi`, clipped to `0..size`.
fn pixel_range(lo: f64, hi: f64, margin: i64, size: u32) -> std::ops::Range<u32> {
    let clip = |v: i64| v.clamp(0, i64::from(size)) as u32;
    let first = clip(lo.floor() as i64 - margin);
    let end = clip(hi.ceil() as i64 + margin + 1).max(first);
    first..end
}

/// Applies `change` to every pixel whose coordinates fall inside the convex `corners`.
fn paint(photo: &mut RgbImage, corners: [Point; 4], mut change: impl FnMut(&mut Rgb<u8>)) {
    let (width, height) = photo.dimensions();
    let xs = corners.map(|p| p.x);
    let ys = corners.map(|p| p.y);
    let min = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min);
    let max = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max);
    for y in pixel_range(min(ys), max(ys), 0, height) {
        for x in pixel_range(min(xs), max(xs), 0, width) {
            let p = Point {
                x: f64::from(x),
                y: f64::from(y),
            };
            if inside(p, corners) {
                change(photo.get_pixel_mut(x, y));
            }
        }
    }
}

/// Whether `p` is inside the convex quad `corners`, however it is wound.
fn inside(p: Point, corners: [Point; 4]) -> bool {
    let sides = (0..4).map(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
    });
    let sides: Vec<f64> = sides.collect();
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length_sq = dx * dx + dy * dy;
    let t = if length_sq == 0.0 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length_sq).clamp(0.0, 1.0)
    };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lattice::Orientation;

    /// A 2x2 grid with one clue cell above each column and left of each row:
    /// `cell`-pixel cells, the top-left crossing at (10.5, 10.5), so the pixels
    /// on either side of an edge are half a pixel from it.
    fn lattice(cell: f64) -> Lattice {
        let points = (0..4)
            .flat_map(|r| {
                (0..4).map(move |c| Point {
                    x: 10.5 + cell * c as f64,
                    y: 10.5 + cell * r as f64,
                })
            })
            .collect();
        Lattice::new(Orientation::Upright, (2, 2), (1, 1), points)
    }

    fn canvas() -> RgbImage {
        RgbImage::from_pixel(170, 170, Rgb([200, 200, 200]))
    }

    #[test]
    fn fills_solved_cells_with_translucent_blue() {
        let mut photo = canvas();
        fill_cells(&mut photo, &lattice(50.0), &[true, false, false, false]);
        assert_eq!(photo[(85, 85)], Rgb([100, 140, 220]));
        assert_eq!(photo[(135, 85)], Rgb([200, 200, 200]));
    }

    #[test]
    fn fills_earlier_hints_with_faint_blue() {
        let mut photo = canvas();
        fill_cells_faint(&mut photo, &lattice(50.0), &[true, false, false, false]);
        assert_eq!(photo[(85, 85)], Rgb([150, 170, 210]));
        assert_eq!(photo[(135, 85)], Rgb([200, 200, 200]));
    }

    #[test]
    fn dots_an_earlier_hint_in_light_blue() {
        let mut photo = canvas();
        faint_dot_cell(&mut photo, &lattice(50.0), 0, 0);
        assert_eq!(photo[(85, 85)], Rgb([140, 175, 250]));
        assert_eq!(photo[(85, 100)], Rgb([200, 200, 200]));
    }

    #[test]
    #[should_panic(expected = "one flag per grid cell")]
    fn refuses_the_wrong_number_of_flags() {
        fill_cells(&mut canvas(), &lattice(50.0), &[true]);
    }

    #[test]
    fn outlines_a_cell_in_red_along_its_edges() {
        let mut photo = canvas();
        let lattice = lattice(50.0);
        outline_cell(&mut photo, &lattice, lattice.column_clue_cell(0, 0));
        // 8% of 50 is 4 pixels, centered on the top edge at y = 10.5.
        assert_eq!(photo[(85, 11)], Rgb([255, 0, 0]));
        assert_eq!(photo[(85, 14)], Rgb([200, 200, 200]));
        assert_eq!(photo[(85, 35)], Rgb([200, 200, 200]));
    }

    #[test]
    fn an_outline_is_at_least_2_pixels_wide() {
        let mut photo = canvas();
        let lattice = lattice(10.0);
        outline_cell(&mut photo, &lattice, lattice.column_clue_cell(0, 0));
        // 8% of 10 is under a pixel, which would miss both pixels beside the edge.
        assert_eq!(photo[(25, 10)], Rgb([255, 0, 0]));
        assert_eq!(photo[(25, 11)], Rgb([255, 0, 0]));
    }

    #[test]
    fn crosses_a_cell_in_red_along_its_diagonals() {
        let mut photo = canvas();
        cross_cell(&mut photo, &lattice(50.0), 0, 0);
        for pixel in [(85, 85), (75, 75), (95, 75)] {
            assert_eq!(photo[pixel], Rgb([255, 0, 0]), "{pixel:?}");
        }
        // Past the 15% inset, and off both diagonals.
        for pixel in [(62, 62), (85, 70)] {
            assert_eq!(photo[pixel], Rgb([200, 200, 200]), "{pixel:?}");
        }
    }

    #[test]
    fn tints_every_cell_of_one_line() {
        let mut photo = canvas();
        tint_line(&mut photo, &lattice(50.0), Axis::Row, 0);
        assert_eq!(photo[(85, 85)], Rgb([150, 170, 210]));
        assert_eq!(photo[(135, 85)], Rgb([150, 170, 210]));
        assert_eq!(photo[(85, 135)], Rgb([200, 200, 200]));
    }

    #[test]
    fn tints_every_cell_of_one_column() {
        let mut photo = canvas();
        tint_line(&mut photo, &lattice(50.0), Axis::Column, 0);
        assert_eq!(photo[(85, 85)], Rgb([150, 170, 210]));
        assert_eq!(photo[(85, 135)], Rgb([150, 170, 210]));
        assert_eq!(photo[(135, 85)], Rgb([200, 200, 200]));
    }

    #[test]
    fn dots_the_middle_of_a_cell() {
        let mut photo = canvas();
        dot_cell(&mut photo, &lattice(50.0), 0, 0);
        assert_eq!(photo[(85, 85)], Rgb([0, 80, 240]));
        assert_eq!(photo[(85, 78)], Rgb([0, 80, 240]));
        assert_eq!(photo[(85, 100)], Rgb([200, 200, 200]));
    }
}
