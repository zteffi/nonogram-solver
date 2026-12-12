use image::GrayImage;

use crate::ink::INK;

/// The direction a grid line runs in the photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Horizontal,
    Vertical,
}

/// Keeps the ink of lines that run along `dir`, turned by any of `slopes`
/// (offset per pixel along `dir`). Along each slope, gaps of up to `max_gap`
/// pixels close, and only runs of at least `min_len` pixels stay. Digits and
/// text are shorter than that and drop out. Closed gaps are filled in only
/// along `dir` itself, so dotted lines turn solid there: on a slant, a
/// stair-stepped pixel line would fill pixels beside the line and thicken it.
pub fn keep_lines(
    mask: &GrayImage,
    dir: Direction,
    slopes: &[f64],
    max_gap: u32,
    min_len: u32,
) -> GrayImage {
    let raw = mask.as_raw();
    let mut out = vec![0u8; raw.len()];
    for &slope in slopes {
        for_each_slanted_line(mask, dir, slope, |pixels, values| {
            close_gaps(values, max_gap);
            keep_long_runs(values, min_len);
            for (&i, &v) in pixels.iter().zip(values.iter()) {
                if v == INK && (slope == 0.0 || raw[i] == INK) {
                    out[i] = INK;
                }
            }
        });
    }
    GrayImage::from_raw(mask.width(), mask.height(), out).expect("same size")
}

/// Fills gaps of up to `max_gap` pixels between two ink pixels in `line`.
fn close_gaps(line: &mut [u8], max_gap: u32) {
    let mut last_ink: Option<usize> = None;
    for i in 0..line.len() {
        if line[i] == INK {
            if let Some(last) = last_ink {
                let gap = i - last - 1;
                if gap > 0 && gap <= max_gap as usize {
                    line[last + 1..i].fill(INK);
                }
            }
            last_ink = Some(i);
        }
    }
}

/// Clears ink in runs shorter than `min_len` in `line`.
fn keep_long_runs(line: &mut [u8], min_len: u32) {
    let mut start = 0;
    while start < line.len() {
        if line[start] != INK {
            start += 1;
            continue;
        }
        let end = (start..line.len())
            .find(|&i| line[i] != INK)
            .unwrap_or(line.len());
        if end - start < min_len as usize {
            line[start..end].fill(0);
        }
        start = end;
    }
}

/// Calls `f` with every straight line of pixels along `dir` turned by
/// `slope`: the pixels' indexes into `mask`'s raw data, and their values.
/// With slope 0, the lines are the rows (for `Horizontal`) or the columns.
fn for_each_slanted_line(
    mask: &GrayImage,
    dir: Direction,
    slope: f64,
    mut f: impl FnMut(&[usize], &mut [u8]),
) {
    let (w, h) = (i64::from(mask.width()), i64::from(mask.height()));
    let raw = mask.as_raw();
    let (length, across) = match dir {
        Direction::Horizontal => (w, h),
        Direction::Vertical => (h, w),
    };
    let shifts: Vec<i64> = (0..length)
        .map(|p| (slope * p as f64).round() as i64)
        .collect();
    let last = shifts.last().copied().unwrap_or(0);
    let (lowest, highest) = (last.min(0), last.max(0));
    let (mut pixels, mut values) = (Vec::new(), Vec::new());
    for start in -highest..across - lowest {
        pixels.clear();
        values.clear();
        for (p, shift) in shifts.iter().enumerate() {
            let offset = start + shift;
            if !(0..across).contains(&offset) {
                continue;
            }
            let (x, y) = match dir {
                Direction::Horizontal => (p as i64, offset),
                Direction::Vertical => (offset, p as i64),
            };
            let i = (y * w + x) as usize;
            pixels.push(i);
            values.push(raw[i]);
        }
        if !pixels.is_empty() {
            f(&pixels, &mut values);
        }
    }
}

#[cfg(test)]
mod tests {
    use image::Luma;

    use super::*;

    fn line(pixels: &str) -> Vec<u8> {
        pixels
            .bytes()
            .map(|b| if b == b'#' { INK } else { 0 })
            .collect()
    }

    fn text(line: &[u8]) -> String {
        line.iter()
            .map(|&p| if p == INK { '#' } else { '.' })
            .collect()
    }

    fn is_ink(mask: &GrayImage, x: u32, y: u32) -> bool {
        mask.get_pixel(x, y).0[0] == INK
    }

    #[test]
    fn close_gaps_joins_dots_but_not_distant_marks() {
        let mut row = line("#.#..#....#");
        close_gaps(&mut row, 2);
        assert_eq!(text(&row), "######....#");
    }

    #[test]
    fn keep_long_runs_drops_short_runs() {
        let mut row = line("##.####.###");
        keep_long_runs(&mut row, 3);
        assert_eq!(text(&row), "...####.###");
    }

    #[test]
    fn vertical_runs_follow_columns() {
        let column = GrayImage::from_raw(1, 5, vec![INK, INK, 0, INK, 0]).unwrap();
        let kept = keep_lines(&column, Direction::Vertical, &[0.0], 0, 2);
        assert_eq!(kept.into_raw(), vec![INK, INK, 0, 0, 0]);
    }

    #[test]
    fn keeps_slanted_lines_and_drops_marks() {
        // A 2-pixel line falling 1 pixel every 5 (slope 0.2, about 11°), above a 10x10 blob.
        let mask = GrayImage::from_fn(100, 60, |x, y| {
            let line = y == 10 + x / 5 || y == 11 + x / 5;
            let blob = (70..80).contains(&x) && (40..50).contains(&y);
            Luma([if line || blob { INK } else { 0 }])
        });
        let level = keep_lines(&mask, Direction::Horizontal, &[0.0], 3, 24);
        assert!(level.pixels().all(|p| p.0[0] == 0), "level runs are short");
        let slanted = keep_lines(&mask, Direction::Horizontal, &[0.0, 0.2], 3, 24);
        for (x, y, _) in mask.enumerate_pixels() {
            if y < 40 && is_ink(&mask, x, y) {
                assert!(is_ink(&slanted, x, y), "line pixel ({x}, {y}) dropped");
            }
            if y >= 40 {
                assert!(!is_ink(&slanted, x, y), "blob pixel ({x}, {y}) kept");
            }
        }
    }

    #[test]
    fn keeps_a_slanted_line_without_thickening_it() {
        // A 1-pixel line falling 1 pixel every 5, with a 2-pixel gap at x = 50.
        // It steps where the slanted walks don't, so their closed gaps would
        // fall beside the line.
        let mask = GrayImage::from_fn(100, 40, |x, y| {
            let on = y == 10 + x / 5 && !(50..52).contains(&x);
            Luma([if on { INK } else { 0 }])
        });
        let kept = keep_lines(&mask, Direction::Horizontal, &[0.0, 0.2], 3, 24);
        for (x, y, _) in mask.enumerate_pixels() {
            assert_eq!(is_ink(&kept, x, y), is_ink(&mask, x, y), "pixel ({x}, {y})");
        }
    }
}
