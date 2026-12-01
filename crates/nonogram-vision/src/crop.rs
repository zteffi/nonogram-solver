use image::{GrayImage, Luma, Rgb, RgbImage};
use imageproc::geometric_transformations::Projection;

use crate::lattice::{Lattice, Point};
use crate::photo::darkest_channel;

/// Side of each clue-cell patch, in pixels.
pub const PATCH_SIZE: u32 = 32;
/// Samples per patch pixel along each axis, so small patches from large cells don't alias.
const SUPERSAMPLE: u32 = 3;

/// Every clue cell as an upright `PATCH_SIZE` square patch, empty cells included.
#[derive(Debug, Clone, PartialEq)]
pub struct ClueCells {
    /// `columns[c][k]`: column `c`'s `k`-th clue cell, counted from the top.
    pub columns: Vec<Vec<GrayImage>>,
    /// `rows[r][k]`: row `r`'s `k`-th clue cell, counted from the left.
    pub rows: Vec<Vec<GrayImage>>,
}

/// Warps each clue cell of `lattice` out of `photo` into a grayscale patch.
/// Because the lattice is in the puzzle's orientation, the patches come out
/// upright even when the puzzle is turned in the photo.
pub fn crop_clue_cells(photo: &RgbImage, lattice: &Lattice) -> ClueCells {
    let gray = darkest_channel(photo);
    ClueCells {
        columns: (0..lattice.grid_width)
            .map(|c| {
                (0..lattice.top_depth)
                    .map(|k| warp_cell(&gray, lattice.column_clue_cell(c, k)))
                    .collect()
            })
            .collect(),
        rows: (0..lattice.grid_height)
            .map(|r| {
                (0..lattice.left_depth)
                    .map(|k| warp_cell(&gray, lattice.row_clue_cell(r, k)))
                    .collect()
            })
            .collect(),
    }
}

/// Lays the patches out the way they're printed, for a debug image: column
/// clues along the top, row clues down the left, one pixel apart, with the
/// corner left gray.
pub fn mosaic(cells: &ClueCells) -> RgbImage {
    let top_depth = cells.columns.first().map_or(0, Vec::len) as u32;
    let left_depth = cells.rows.first().map_or(0, Vec::len) as u32;
    let (width, height) = (cells.columns.len() as u32, cells.rows.len() as u32);
    let step = PATCH_SIZE + 1;
    let mut out = RgbImage::from_pixel(
        (left_depth + width) * step,
        (top_depth + height) * step,
        Rgb([128, 128, 128]),
    );
    let mut place = |patch: &GrayImage, column: u32, row: u32| {
        for (x, y, p) in patch.enumerate_pixels() {
            let v = p.0[0];
            out.put_pixel(column * step + x, row * step + y, Rgb([v, v, v]));
        }
    };
    for (c, column) in cells.columns.iter().enumerate() {
        for (k, patch) in column.iter().enumerate() {
            place(patch, left_depth + c as u32, k as u32);
        }
    }
    for (r, row) in cells.rows.iter().enumerate() {
        for (k, patch) in row.iter().enumerate() {
            place(patch, k as u32, top_depth + r as u32);
        }
    }
    out
}

/// Maps the quad `corners` (top left, top right, bottom right, bottom left)
/// onto a `PATCH_SIZE` square.
pub fn warp_cell(gray: &GrayImage, corners: [Point; 4]) -> GrayImage {
    let size = PATCH_SIZE as f32;
    let square = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
    let quad = corners.map(|p| (p.x as f32, p.y as f32));
    let Some(projection) = Projection::from_control_points(square, quad) else {
        // A degenerate quad has no projection; return a white patch.
        return GrayImage::from_pixel(PATCH_SIZE, PATCH_SIZE, Luma([255]));
    };
    GrayImage::from_fn(PATCH_SIZE, PATCH_SIZE, |px, py| {
        let mut sum = 0.0;
        for sy in 0..SUPERSAMPLE {
            for sx in 0..SUPERSAMPLE {
                let x = px as f32 + (sx as f32 + 0.5) / SUPERSAMPLE as f32;
                let y = py as f32 + (sy as f32 + 0.5) / SUPERSAMPLE as f32;
                let (u, v) = projection * (x, y);
                sum += bilinear(gray, u, v);
            }
        }
        Luma([(sum / (SUPERSAMPLE * SUPERSAMPLE) as f32).round() as u8])
    })
}

/// Samples `gray` at a fractional pixel position, with pixel centers at
/// half-integers; positions past the border repeat the edge pixels.
fn bilinear(gray: &GrayImage, x: f32, y: f32) -> f32 {
    let (w, h) = (gray.width() as i64, gray.height() as i64);
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let at = |x: i64, y: i64| {
        let p = gray.get_pixel(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32);
        f32::from(p.0[0])
    };
    let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1, y0) * tx;
    let bottom = at(x0, y0 + 1) * (1.0 - tx) + at(x0 + 1, y0 + 1) * tx;
    top * (1.0 - ty) + bottom * ty
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lattice::Orientation;

    fn p(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[test]
    fn warps_a_square_cell_onto_the_whole_patch() {
        // A 64x64 cell whose left half is black.
        let gray = GrayImage::from_fn(64, 64, |x, _| Luma([if x < 32 { 0 } else { 255 }]));
        let patch = warp_cell(
            &gray,
            [p(0.0, 0.0), p(64.0, 0.0), p(64.0, 64.0), p(0.0, 64.0)],
        );
        assert_eq!(patch.dimensions(), (PATCH_SIZE, PATCH_SIZE));
        assert_eq!(patch.get_pixel(3, 10).0[0], 0);
        assert_eq!(patch.get_pixel(28, 10).0[0], 255);
    }

    #[test]
    fn corner_order_turns_the_patch_upright() {
        // Top half black; corners listed starting from the bottom left turn it a quarter.
        let gray = GrayImage::from_fn(64, 64, |_, y| Luma([if y < 32 { 0 } else { 255 }]));
        let patch = warp_cell(
            &gray,
            [p(0.0, 64.0), p(0.0, 0.0), p(64.0, 0.0), p(64.0, 64.0)],
        );
        assert_eq!(patch.get_pixel(3, 10).0[0], 255);
        assert_eq!(patch.get_pixel(28, 10).0[0], 0);
    }

    #[test]
    fn crops_one_patch_per_clue_cell() {
        // A 2x1 grid with 2 clue rows above and 1 clue column to the left.
        let points = (0..4)
            .flat_map(|r| (0..4).map(move |c| p(f64::from(c) * 10.0, f64::from(r) * 10.0)))
            .collect();
        let lattice = Lattice::new(Orientation::Upright, (2, 1), (2, 1), points);
        let photo = RgbImage::from_pixel(40, 40, Rgb([255, 255, 255]));
        let cells = crop_clue_cells(&photo, &lattice);
        assert_eq!(cells.columns.len(), 2);
        assert_eq!(cells.columns[0].len(), 2);
        assert_eq!(cells.rows.len(), 1);
        assert_eq!(cells.rows[0].len(), 1);
        // 1 + 2 patches across and 2 + 1 down, each 33 pixels with its gap.
        assert_eq!(mosaic(&cells).dimensions(), (99, 99));
    }
}
