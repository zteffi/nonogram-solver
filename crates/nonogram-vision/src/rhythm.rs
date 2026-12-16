use image::GrayImage;

use crate::candidates::{intersection, lines_cross};
use crate::ink::INK;
use crate::lines::Line;
use crate::runs::Direction;

/// The grid's thick lines in one direction, which border its 5-cell blocks.
#[derive(Debug, Clone)]
pub struct Chain {
    pub borders: Vec<Line>,
    /// Cells in each block, between neighboring borders.
    pub cells: Vec<usize>,
    /// Pixels per cell in each block.
    pub pitches: Vec<f64>,
    /// The borders and every full-length line found between them, each with
    /// its line number counted from the first border.
    pub known: Vec<(usize, Line)>,
}

impl Chain {
    /// Cells from the first border to the last.
    pub fn total(&self) -> usize {
        self.cells.iter().sum()
    }
}

/// Settings for [`chains`], in working-image pixels unless noted.
#[derive(Debug, Clone, Copy)]
pub struct RhythmSettings {
    /// How far apart two line ends may be and still count as crossing.
    pub crossing_tolerance: f64,
    /// A line is thick when it carries this many times the ink of its neighbors.
    pub thick_ratio: f64,
}

/// Finds every run of thick lines among `lines` that borders 5-cell blocks.
/// One end block may hold fewer than 5 cells, as in a 23-cell-wide grid.
/// `across` holds the lines of the other direction; `flat` is the
/// flattened working image, for weighing each line's ink outside `cover`.
pub fn chains(
    lines: &[Line],
    across: &[Line],
    flat: &GrayImage,
    cover: &GrayImage,
    settings: RhythmSettings,
) -> Vec<Chain> {
    let measured = measure(lines, across, settings.crossing_tolerance);
    if measured.len() < 3 {
        return Vec::new();
    }
    let gaps: Vec<f64> = measured.windows(2).map(|w| w[1].0 - w[0].0).collect();
    let rough = median(&gaps);
    let pitch = median_within(&gaps, rough).unwrap_or(rough);
    // Pieces of one line can sit side by side; keep the longest.
    let mut unique: Vec<(f64, &Line)> = Vec::new();
    for (p, line) in measured {
        match unique.last_mut() {
            Some(last) if p - last.0 < 0.4 * pitch => {
                if line.length() > last.1.length() {
                    *last = (p, line);
                }
            }
            _ => unique.push((p, line)),
        }
    }
    let measured = unique;

    // A line is thick when it carries much more ink than the lines around
    // it. Block borders run the whole grid, so short pieces can't be borders.
    // A line hidden under cover weighs what its neighbors do.
    let measured_weights: Vec<Option<f64>> = measured
        .iter()
        .map(|(_, l)| ink_weight(flat, cover, l, (0.2 * pitch).max(1.5)))
        .collect();
    let around =
        |k: usize| (k.saturating_sub(4)..(k + 5).min(measured.len())).filter(move |&i| i != k);
    let weights: Vec<f64> = (0..measured.len())
        .map(|k| {
            measured_weights[k].unwrap_or_else(|| {
                median(
                    &around(k)
                        .filter_map(|i| measured_weights[i])
                        .collect::<Vec<_>>(),
                )
            })
        })
        .collect();
    let longest = measured.iter().map(|(_, l)| l.length()).fold(0.0, f64::max);
    let full_length = |k: usize| measured[k].1.length() >= 0.6 * longest;
    let thick: Vec<usize> = (0..measured.len())
        .filter(|&k| full_length(k))
        .filter(|&k| {
            let around: Vec<f64> = around(k).map(|i| weights[i]).collect();
            weights[k] >= settings.thick_ratio * median(&around)
        })
        .collect();

    // Count each block's cells. A gap much wider than the block's other
    // gaps hides lines that weren't found.
    let blocks: Vec<Block> = thick
        .windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let gaps: Vec<f64> = (a..b).map(|i| measured[i + 1].0 - measured[i].0).collect();
            let mut cells = 0;
            let mut inner = Vec::new();
            for (i, gap) in gaps.iter().enumerate() {
                let others: Vec<f64> = (0..gaps.len())
                    .filter(|&k| k != i)
                    .map(|k| gaps[k])
                    .collect();
                let reference = if others.len() >= 2 {
                    median(&others)
                } else {
                    pitch
                };
                cells += ((gap / reference).round() as usize).max(1);
                let next = a + i + 1;
                if next < b && full_length(next) {
                    inner.push((cells, next));
                }
            }
            Block {
                cells,
                pitch: (measured[b].0 - measured[a].0) / cells as f64,
                inner,
            }
        })
        .collect();

    let mut out = Vec::new();
    for first in 0..blocks.len() {
        for last in first..blocks.len() {
            let run = &blocks[first..=last];
            if !is_rhythm(run) {
                continue;
            }
            let mut known = vec![(0, measured[thick[first]].1.clone())];
            let mut offset = 0;
            for (k, block) in run.iter().enumerate() {
                for &(number, i) in &block.inner {
                    known.push((offset + number, measured[i].1.clone()));
                }
                offset += block.cells;
                known.push((offset, measured[thick[first + k + 1]].1.clone()));
            }
            let chain = Chain {
                borders: (first..=last + 1)
                    .map(|i| measured[thick[i]].1.clone())
                    .collect(),
                cells: run.iter().map(|b| b.cells).collect(),
                pitches: run.iter().map(|b| b.pitch).collect(),
                known,
            };
            if chain.total() >= 5 {
                out.push(chain);
            }
        }
    }
    out
}

/// The cells between two neighboring thick lines.
struct Block {
    cells: usize,
    pitch: f64,
    /// Full-length lines inside the block: (line number within the block, index into the measured lines).
    inner: Vec<(usize, usize)>,
}

/// Every block holds 5 cells, except that one end block may hold fewer.
fn is_rhythm(run: &[Block]) -> bool {
    let full = |b: &Block| b.cells == 5;
    let short = |b: &Block| (1..5).contains(&b.cells);
    match run {
        [] => false,
        [only] => full(only) || short(only),
        [first, inner @ .., last] => {
            inner.iter().all(full)
                && ((full(first) && (full(last) || short(last))) || (short(first) && full(last)))
        }
    }
}

/// The lines that cross the line of the other direction that crosses the
/// most of them, sorted by where they cross it.
fn measure<'a>(lines: &'a [Line], across: &[Line], tolerance: f64) -> Vec<(f64, &'a Line)> {
    let Some(ruler) = across.iter().max_by_key(|r| {
        lines
            .iter()
            .filter(|l| lines_cross(l, r, tolerance))
            .count()
    }) else {
        return Vec::new();
    };
    let mut measured: Vec<(f64, &Line)> = lines
        .iter()
        .filter(|l| lines_cross(l, ruler, tolerance))
        .map(|l| match l.direction {
            Direction::Horizontal => (intersection(l, ruler).y, l),
            Direction::Vertical => (intersection(ruler, l).x, l),
        })
        .collect();
    measured.sort_by(|a, b| a.0.total_cmp(&b.0));
    measured
}

/// Median ink across `line`: at each position, the darkness summed over
/// `half_width` pixels to either side, where 1.0 is one pixel of full ink.
/// Positions where the line's center is covered are skipped; with none
/// left, there's no weight.
fn ink_weight(flat: &GrayImage, cover: &GrayImage, line: &Line, half_width: f64) -> Option<f64> {
    let (w, h) = (i64::from(flat.width()), i64::from(flat.height()));
    let inside = |x: i64, y: i64| (0..w).contains(&x) && (0..h).contains(&y);
    let reach = half_width.round() as i64;
    let mut sums = Vec::new();
    let mut position = line.start;
    while position <= line.end {
        let center = line.point_at(position);
        let (cx, cy) = (center.x.round() as i64, center.y.round() as i64);
        if inside(cx, cy) && cover.get_pixel(cx as u32, cy as u32).0[0] == INK {
            position += 2.0;
            continue;
        }
        let mut sum = 0.0;
        for d in -reach..=reach {
            let (x, y) = match line.direction {
                Direction::Horizontal => (center.x, center.y + d as f64),
                Direction::Vertical => (center.x + d as f64, center.y),
            };
            let (x, y) = (x.round() as i64, y.round() as i64);
            if inside(x, y) {
                sum += f64::from(255 - flat.get_pixel(x as u32, y as u32).0[0]) / 255.0;
            }
        }
        sums.push(sum);
        position += 2.0;
    }
    (!sums.is_empty()).then(|| median(&sums))
}

pub fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[sorted.len() / 2]
}

/// Median of the values from 30% below to 40% above `around`, if any.
fn median_within(values: &[f64], around: f64) -> Option<f64> {
    let near: Vec<f64> = values
        .iter()
        .copied()
        .filter(|&v| v >= 0.7 * around && v <= 1.4 * around)
        .collect();
    (!near.is_empty()).then(|| median(&near))
}

#[cfg(test)]
mod tests {
    use image::Rgb;
    use imageproc::drawing::draw_filled_rect_mut;
    use imageproc::rect::Rect;

    use super::*;
    use crate::detect::{RHYTHM, trace};
    use crate::drawing::Sketch;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    /// The blocks of the longest chain in each direction: rows, then columns.
    fn chain_cells(sketch: &image::RgbImage) -> (Option<Vec<usize>>, Option<Vec<usize>>) {
        let traced = trace(sketch);
        let candidate = &traced.candidates[0];
        let cells =
            |chains: Vec<Chain>| chains.into_iter().max_by_key(Chain::total).map(|c| c.cells);
        (
            cells(chains(
                &candidate.horizontal,
                &candidate.vertical,
                &traced.flat,
                &traced.cover,
                RHYTHM,
            )),
            cells(chains(
                &candidate.vertical,
                &candidate.horizontal,
                &traced.flat,
                &traced.cover,
                RHYTHM,
            )),
        )
    }

    #[test]
    fn finds_the_blocks_of_a_drawn_grid() {
        let (rows, columns) = chain_cells(&PUZZLE.draw());
        assert_eq!(rows, Some(vec![5, 5]));
        assert_eq!(columns, Some(vec![5, 5, 5]));
    }

    #[test]
    fn counts_cells_across_a_missing_line() {
        // Erase the grid's 7th column line, a thin one.
        let mut image = PUZZLE.draw();
        let (x, y0) = PUZZLE.at(0, 3 + 7);
        let y1 = PUZZLE.at(4 + 10, 3 + 7).1;
        draw_filled_rect_mut(
            &mut image,
            Rect::at(x - 2, y0).of_size(5, (y1 - y0) as u32 + 3),
            Rgb([245, 245, 240]),
        );
        let (_, columns) = chain_cells(&image);
        assert_eq!(columns, Some(vec![5, 5, 5]));
    }

    #[test]
    fn a_thin_line_along_a_filled_row_stays_thin() {
        let mut image = PUZZLE.draw();
        for column in 0..PUZZLE.grid.0 {
            PUZZLE.fill_cell(&mut image, 2, column);
        }
        let (rows, columns) = chain_cells(&image);
        assert_eq!(rows, Some(vec![5, 5]));
        assert_eq!(columns, Some(vec![5, 5, 5]));
    }

    #[test]
    fn finds_no_blocks_without_thick_lines() {
        let sketch = Sketch {
            rhythm: false,
            ..PUZZLE
        };
        assert_eq!(chain_cells(&sketch.draw()), (None, None));
    }

    #[test]
    fn one_end_block_may_be_short() {
        let sketch = Sketch::new((13, 10), (4, 3));
        let (_, columns) = chain_cells(&sketch.draw());
        assert_eq!(columns, Some(vec![5, 5, 3]));
    }

    #[test]
    fn median_within_ignores_outliers() {
        assert_eq!(median_within(&[10.0, 11.0, 30.0, 2.0], 10.0), Some(11.0));
        assert_eq!(median_within(&[30.0], 10.0), None);
    }
}
