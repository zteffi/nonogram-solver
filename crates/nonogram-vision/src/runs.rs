use image::GrayImage;

use crate::ink::INK;

/// The direction a grid line runs in the photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Horizontal,
    Vertical,
}

/// Fills gaps of up to `max_gap` pixels between two ink pixels along `dir`,
/// so dotted lines turn solid.
pub fn close_gaps(mask: &GrayImage, dir: Direction, max_gap: u32) -> GrayImage {
    map_lines(mask, dir, |line| {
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
    })
}

/// Keeps only ink pixels in runs of at least `min_len` along `dir`. Digits
/// and text are shorter than that and drop out; grid lines stay.
pub fn keep_long_runs(mask: &GrayImage, dir: Direction, min_len: u32) -> GrayImage {
    map_lines(mask, dir, |line| {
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
    })
}

/// Applies `f` to every row (for `Horizontal`) or column (for `Vertical`).
fn map_lines(mask: &GrayImage, dir: Direction, mut f: impl FnMut(&mut [u8])) -> GrayImage {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    let mut out = mask.clone().into_raw();
    match dir {
        Direction::Horizontal => out.chunks_mut(w).for_each(f),
        Direction::Vertical => {
            let mut column = vec![0u8; h];
            for x in 0..w {
                for y in 0..h {
                    column[y] = out[y * w + x];
                }
                f(&mut column);
                for y in 0..h {
                    out[y * w + x] = column[y];
                }
            }
        }
    }
    GrayImage::from_raw(mask.width(), mask.height(), out).expect("same size")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pixels: &str) -> GrayImage {
        let raw = pixels
            .bytes()
            .map(|b| if b == b'#' { INK } else { 0 })
            .collect();
        GrayImage::from_raw(pixels.len() as u32, 1, raw).unwrap()
    }

    fn text(mask: &GrayImage) -> String {
        mask.pixels()
            .map(|p| if p.0[0] == INK { '#' } else { '.' })
            .collect()
    }

    #[test]
    fn close_gaps_joins_dots_but_not_distant_marks() {
        let closed = close_gaps(&row("#.#..#....#"), Direction::Horizontal, 2);
        assert_eq!(text(&closed), "######....#");
    }

    #[test]
    fn keep_long_runs_drops_short_runs() {
        let kept = keep_long_runs(&row("##.####.###"), Direction::Horizontal, 3);
        assert_eq!(text(&kept), "...####.###");
    }

    #[test]
    fn vertical_runs_follow_columns() {
        let column = GrayImage::from_raw(1, 5, vec![INK, INK, 0, INK, 0]).unwrap();
        let kept = keep_long_runs(&column, Direction::Vertical, 2);
        assert_eq!(kept.into_raw(), vec![INK, INK, 0, 0, 0]);
    }
}
