use image::{Rgb, RgbImage};

use crate::lattice::{Lattice, Point};

const SOLVED_FILL: Rgb<u8> = Rgb([0, 80, 240]);
const DOUBT_OUTLINE: Rgb<u8> = Rgb([255, 0, 0]);
/// Outline width as a share of the clue cell's shorter side.
const OUTLINE_SHARE: f64 = 0.08;
const MIN_OUTLINE_WIDTH: f64 = 2.0;

/// Blends the solved-cell color at 50% over every grid cell whose flag is set.
/// `filled` holds one flag per grid cell, row by row.
pub fn fill_cells(photo: &mut RgbImage, lattice: &Lattice, filled: &[bool]) {
    assert_eq!(
        filled.len(),
        lattice.grid_width * lattice.grid_height,
        "one flag per grid cell"
    );
    for (i, _) in filled.iter().enumerate().filter(|(_, set)| **set) {
        let corners = lattice.grid_cell(i / lattice.grid_width, i % lattice.grid_width);
        paint(photo, corners, |pixel| {
            for (channel, fill) in pixel.0.iter_mut().zip(SOLVED_FILL.0) {
                *channel = ((f64::from(*channel) + f64::from(fill)) / 2.0).round() as u8;
            }
        });
    }
}

/// Outlines `corners` in opaque red, centered on its edges. The width follows
/// the lattice's clue cells.
pub fn outline_cell(photo: &mut RgbImage, lattice: &Lattice, corners: [Point; 4]) {
    let (width, height) = lattice.clue_cell_size();
    let half = (OUTLINE_SHARE * width.min(height)).max(MIN_OUTLINE_WIDTH) / 2.0;
    let reach = half.ceil() as i64;
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        for y in pixel_range(y0, y1, reach, photo.height()) {
            for x in pixel_range(x0, x1, reach, photo.width()) {
                let p = Point {
                    x: f64::from(x),
                    y: f64::from(y),
                };
                if distance_to_segment(p, a, b) <= half {
                    photo.put_pixel(x, y, DOUBT_OUTLINE);
                }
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
}
