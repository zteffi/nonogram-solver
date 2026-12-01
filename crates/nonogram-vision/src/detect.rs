use image::{GrayImage, RgbImage};

use crate::candidates::{Candidate, candidates};
use crate::ink::{flatten, threshold};
use crate::lines::{TraceSettings, trace_lines};
use crate::photo::darkest_channel;
use crate::rhythm::RhythmSettings;
use crate::runs::{Direction, close_gaps, keep_long_runs};
use crate::structure::StructureSettings;

// Detection runs on a copy 2000 pixels on its long side. Every pixel
// setting below is tuned for that size against the fixture photos.
/// Shadows and gray backgrounds wider than this radius flatten out.
const FLATTEN_RADIUS: u32 = 40;
/// Ink is darker than THRESHOLD_RATIO times the mean of this radius, about half a small cell.
const THRESHOLD_RADIUS: u32 = 12;
const THRESHOLD_RATIO: f32 = 0.85;
/// Gaps up to this long close along a line, so faint spots don't split it.
const MAX_GAP: u32 = 3;
/// Runs shorter than this are digits or text, not lines.
const MIN_RUN: u32 = 24;
const TRACE: TraceSettings = TraceSettings {
    min_segment: 30.0,
    max_thickness: 8.0,
    max_gap: 30.0,
    max_rms_error: 1.0,
    min_line: 150.0,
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

/// What steps 1 to 3 of detection found in a working image.
pub(crate) struct Traced {
    pub flat: GrayImage,
    pub candidates: Vec<Candidate>,
}

/// Steps 1 to 3: normalize, keep only lines, trace them, and group them into candidates.
pub(crate) fn trace(working: &RgbImage) -> Traced {
    let gray = darkest_channel(working);
    let flat = flatten(&gray, FLATTEN_RADIUS);
    let ink = threshold(&flat, THRESHOLD_RADIUS, THRESHOLD_RATIO);
    let masks = [Direction::Horizontal, Direction::Vertical]
        .map(|d| keep_long_runs(&close_gaps(&ink, d, MAX_GAP), d, MIN_RUN));
    let horizontal = trace_lines(&masks[0], Direction::Horizontal, TRACE);
    let vertical = trace_lines(&masks[1], Direction::Vertical, TRACE);
    let candidates = candidates(&horizontal, &vertical, CROSSING_TOLERANCE, MIN_CROSSINGS)
        .into_iter()
        .filter(|c| c.horizontal.len() >= MIN_LINES && c.vertical.len() >= MIN_LINES)
        .collect();
    Traced { flat, candidates }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Sketch;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    #[test]
    fn trace_groups_a_drawn_puzzle_into_one_candidate() {
        let traced = trace(&PUZZLE.draw());
        assert_eq!(traced.candidates.len(), 1);
        // 4 + 10 + 1 horizontal lines and 3 + 15 + 1 vertical ones.
        assert_eq!(traced.candidates[0].horizontal.len(), 15);
        assert_eq!(traced.candidates[0].vertical.len(), 19);
    }
}
