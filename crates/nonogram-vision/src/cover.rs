use image::{GrayImage, Luma, imageops};
use imageproc::distance_transform::Norm;
use imageproc::morphology::{close, dilate, open};

use crate::ink::INK;

/// Settings for [`find_cover`], in working-image pixels.
#[derive(Debug, Clone, Copy)]
pub struct CoverSettings {
    /// Paper's brightness is the brightest spot within this radius, so a
    /// large fill can't darken its own reference.
    pub paper_radius: u32,
    /// Paper's brightness is found on a copy this many times smaller.
    pub paper_scale: u32,
    /// A pixel is dark below this fraction of the paper's brightness.
    pub dark_ratio: f32,
    /// Gaps up to about twice this wide close, so hatched strokes form one blob.
    pub close: u8,
    /// Dark blobs that hold no square of side `2 * open + 1` drop out:
    /// printed lines, digits and dots.
    pub open: u8,
    /// Cover grows by this much, over a fill's ragged edge and spill.
    pub margin: u8,
}

/// Marks covered ground, such as cells filled in pen: dark blobs wider than
/// a printed line in both directions. `gray` is the working image's darkest
/// channel. Covered pixels are [`INK`] and the rest 0.
pub(crate) fn find_cover(gray: &GrayImage, settings: CoverSettings) -> GrayImage {
    let paper = paper(gray, settings.paper_radius, settings.paper_scale);
    let dark = GrayImage::from_fn(gray.width(), gray.height(), |x, y| {
        let p = f32::from(paper.get_pixel(x, y).0[0]);
        let dark = f32::from(gray.get_pixel(x, y).0[0]) < settings.dark_ratio * p;
        Luma([if dark { INK } else { 0 }])
    });
    let blobs = open(
        &close(&dark, Norm::LInf, settings.close),
        Norm::LInf,
        settings.open,
    );
    dilate(&blobs, Norm::LInf, settings.margin)
}

/// The paper's brightness around each pixel: the brightest spot within
/// `radius`, found on a copy `scale` times smaller and scaled back up.
fn paper(gray: &GrayImage, radius: u32, scale: u32) -> GrayImage {
    let (w, h) = gray.dimensions();
    let small = imageops::resize(
        gray,
        w.div_ceil(scale),
        h.div_ceil(scale),
        imageops::FilterType::Triangle,
    );
    let r = radius.div_ceil(scale);
    let brightest = max_along(&max_along(&small, r, true), r, false);
    imageops::resize(&brightest, w, h, imageops::FilterType::Triangle)
}

/// Each pixel's maximum within `radius` along rows, or along columns.
fn max_along(image: &GrayImage, radius: u32, rows: bool) -> GrayImage {
    let (w, h) = image.dimensions();
    GrayImage::from_fn(w, h, |x, y| {
        let (at, end) = if rows { (x, w) } else { (y, h) };
        let range = at.saturating_sub(radius)..(at + radius + 1).min(end);
        let max = range
            .map(|k| {
                let (x, y) = if rows { (k, y) } else { (x, k) };
                image.get_pixel(x, y).0[0]
            })
            .max()
            .unwrap_or(0);
        Luma([max])
    })
}

#[cfg(test)]
mod tests {
    use image::{Rgb, RgbImage};

    use super::*;
    use crate::detect::COVER;
    use crate::drawing::Sketch;
    use crate::photo::darkest_channel;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    fn covered(image: &RgbImage) -> GrayImage {
        find_cover(&darkest_channel(image), COVER)
    }

    /// Center pixel of grid cell (`row`, `column`).
    fn center(row: usize, column: usize) -> (u32, u32) {
        let (top, left) = PUZZLE.depths;
        let (x0, y0) = PUZZLE.at(top + row, left + column);
        let (x1, y1) = PUZZLE.at(top + row + 1, left + column + 1);
        (((x0 + x1) / 2) as u32, ((y0 + y1) / 2) as u32)
    }

    fn is_covered(cover: &GrayImage, (x, y): (u32, u32)) -> bool {
        cover.get_pixel(x, y).0[0] == INK
    }

    #[test]
    fn covers_filled_cells_but_not_lines_or_dots() {
        let mut image = PUZZLE.draw();
        for column in 3..6 {
            PUZZLE.fill_cell(&mut image, 2, column);
        }
        let (dx, dy) = center(6, 8);
        for y in dy - 3..dy + 3 {
            for x in dx - 3..dx + 3 {
                image.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
        let cover = covered(&image);
        for column in 3..6 {
            assert!(is_covered(&cover, center(2, column)), "cell (2, {column})");
        }
        assert!(!is_covered(&cover, (dx, dy)), "the dot");
        // Grid lines are numbered from the grid's top-left. The fills span
        // lines 2 to 3 down and 3 to 6 across.
        let (top, left) = PUZZLE.depths;
        let (width, height) = PUZZLE.grid;
        let near = |rows: (usize, usize), columns: (usize, usize)| {
            rows.1 > 1 && rows.0 < 4 && columns.1 > 2 && columns.0 < 7
        };
        for row in 0..=height {
            for column in 0..=width {
                let (x, y) = PUZZLE.at(top + row, left + column);
                if column < width && !near((row, row), (column, column + 1)) {
                    let x1 = PUZZLE.at(top + row, left + column + 1).0;
                    let mid = (((x + x1) / 2) as u32, y as u32);
                    assert!(!is_covered(&cover, mid), "row line {row} at {mid:?}");
                }
                if row < height && !near((row, row + 1), (column, column)) {
                    let y1 = PUZZLE.at(top + row + 1, left + column).1;
                    let mid = (x as u32, ((y + y1) / 2) as u32);
                    assert!(!is_covered(&cover, mid), "column line {column} at {mid:?}");
                }
            }
        }
    }

    #[test]
    fn covers_a_large_solid_block() {
        let mut image = PUZZLE.draw();
        for row in 1..9 {
            for column in 3..11 {
                PUZZLE.fill_cell(&mut image, row, column);
            }
        }
        let cover = covered(&image);
        let (top, left) = PUZZLE.depths;
        let (x, y) = PUZZLE.at(top + 5, left + 7);
        assert!(
            is_covered(&cover, (x as u32, y as u32)),
            "the block's center"
        );
        for (row, column) in [(1, 3), (1, 10), (8, 3), (8, 10)] {
            assert!(
                is_covered(&cover, center(row, column)),
                "cell ({row}, {column})"
            );
        }
    }

    #[test]
    fn covers_a_hatched_fill() {
        let mut image = PUZZLE.draw();
        let (top, left) = PUZZLE.depths;
        let (x0, y0) = PUZZLE.at(top + 4, left + 4);
        let (x1, y1) = PUZZLE.at(top + 5, left + 5);
        for y in y0..y1 {
            for x in x0..x1 {
                if (x + y) % 4 < 2 {
                    image.put_pixel(x as u32, y as u32, Rgb([0, 0, 0]));
                }
            }
        }
        assert!(is_covered(&covered(&image), center(4, 4)));
    }
}
