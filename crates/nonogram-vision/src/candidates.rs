use crate::lattice::Point;
use crate::lines::Line;
use crate::runs::Direction;

/// Where a horizontal and a vertical line meet, extending their curves if needed.
pub fn intersection(horizontal: &Line, vertical: &Line) -> Point {
    let mut x = vertical.curve.at((vertical.start + vertical.end) / 2.0);
    let mut y = horizontal.curve.at(x);
    // Both curves are nearly axis-aligned, so alternating between them converges fast.
    for _ in 0..20 {
        x = vertical.curve.at(y);
        y = horizontal.curve.at(x);
    }
    Point { x, y }
}

/// Whether two lines cross within `tolerance` pixels of both their ends.
pub fn crosses(horizontal: &Line, vertical: &Line, tolerance: f64) -> bool {
    let p = intersection(horizontal, vertical);
    p.x >= horizontal.start - tolerance
        && p.x <= horizontal.end + tolerance
        && p.y >= vertical.start - tolerance
        && p.y <= vertical.end + tolerance
}

/// Whether two lines of different directions cross, given in either order.
pub fn lines_cross(a: &Line, b: &Line, tolerance: f64) -> bool {
    match a.direction {
        Direction::Horizontal => crosses(a, b, tolerance),
        Direction::Vertical => crosses(b, a, tolerance),
    }
}

/// A set of lines that cross each other: one puzzle, possibly.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// Top to bottom.
    pub horizontal: Vec<Line>,
    /// Left to right.
    pub vertical: Vec<Line>,
    /// What the candidate falls apart into when its lines are cut at the gaps
    /// no crossing line explains, if that gives two or more groups. Only
    /// worth trying when the candidate as a whole isn't a puzzle.
    pub parts: Vec<Candidate>,
}

/// Groups lines into candidates: lines that cross, directly or through other
/// lines, land in the same candidate. Lines that cross fewer than
/// `min_crossings` lines are dropped first, since grid lines cross many.
///
/// The tracer joins pieces of a line across short gaps, so a column of one
/// puzzle can join the column of another printed just below it, and the two
/// puzzles become one group. A group that falls apart when its lines are cut
/// at the gaps no other line crosses keeps those parts as `parts`.
pub fn candidates(
    horizontal: &[Line],
    vertical: &[Line],
    tolerance: f64,
    min_crossings: usize,
) -> Vec<Candidate> {
    group(horizontal, vertical, tolerance, min_crossings)
        .into_iter()
        .map(|(h, v)| Candidate {
            horizontal: h.iter().map(|&i| horizontal[i].clone()).collect(),
            vertical: v.iter().map(|&j| vertical[j].clone()).collect(),
            parts: Vec::new(),
        })
        .map(|mut c| {
            c.parts = split_at_gaps(&c, tolerance, min_crossings);
            for part in &mut c.parts {
                sort_lines(part, tolerance);
            }
            sort_lines(&mut c, tolerance);
            c
        })
        .collect()
}

/// The groups of crossing lines, as indices into `horizontal` and `vertical`.
fn group(
    horizontal: &[Line],
    vertical: &[Line],
    tolerance: f64,
    min_crossings: usize,
) -> Vec<(Vec<usize>, Vec<usize>)> {
    let (nh, nv) = (horizontal.len(), vertical.len());
    let mut crossing = vec![vec![false; nv]; nh];
    for (i, h) in horizontal.iter().enumerate() {
        for (j, v) in vertical.iter().enumerate() {
            crossing[i][j] = crosses(h, v, tolerance);
        }
    }
    // Drop lines with few crossings until none are left to drop.
    let mut keep_h = vec![true; nh];
    let mut keep_v = vec![true; nv];
    loop {
        let mut changed = false;
        for i in 0..nh {
            let count = (0..nv).filter(|&j| keep_v[j] && crossing[i][j]).count();
            if keep_h[i] && count < min_crossings {
                keep_h[i] = false;
                changed = true;
            }
        }
        for j in 0..nv {
            let count = (0..nh).filter(|&i| keep_h[i] && crossing[i][j]).count();
            if keep_v[j] && count < min_crossings {
                keep_v[j] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Union-find over horizontal lines 0..nh and vertical lines nh..nh+nv.
    let mut parent: Vec<usize> = (0..nh + nv).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for i in 0..nh {
        for j in 0..nv {
            if keep_h[i] && keep_v[j] && crossing[i][j] {
                let (a, b) = (root(&mut parent, i), root(&mut parent, nh + j));
                parent[a] = b;
            }
        }
    }

    let mut groups: Vec<(usize, Vec<usize>, Vec<usize>)> = Vec::new();
    for k in 0..nh + nv {
        let kept = if k < nh { keep_h[k] } else { keep_v[k - nh] };
        if !kept {
            continue;
        }
        let r = root(&mut parent, k);
        let index = match groups.iter().position(|(root, _, _)| *root == r) {
            Some(index) => index,
            None => {
                groups.push((r, Vec::new(), Vec::new()));
                groups.len() - 1
            }
        };
        if k < nh {
            groups[index].1.push(k);
        } else {
            groups[index].2.push(k - nh);
        }
    }
    groups.into_iter().map(|(_, h, v)| (h, v)).collect()
}

/// The groups a candidate's lines form when cut at every gap that no line of
/// the other direction crosses. A gap a crossing line explains, such as where
/// a thin line fades next to a thick one, stays bridged. With fewer than two
/// groups, there are no parts.
fn split_at_gaps(candidate: &Candidate, tolerance: f64, min_crossings: usize) -> Vec<Candidate> {
    let horizontal = pieces(&candidate.horizontal, &candidate.vertical, tolerance);
    let vertical = pieces(&candidate.vertical, &candidate.horizontal, tolerance);
    if horizontal.len() == candidate.horizontal.len() && vertical.len() == candidate.vertical.len()
    {
        return Vec::new();
    }
    let lines = |pieces: &[(usize, Line)]| -> Vec<Line> {
        pieces.iter().map(|(_, line)| line.clone()).collect()
    };
    let parts = group(
        &lines(&horizontal),
        &lines(&vertical),
        tolerance,
        min_crossings,
    );
    if parts.len() < 2 {
        return Vec::new();
    }
    parts
        .into_iter()
        .map(|(h, v)| Candidate {
            horizontal: rejoin(&candidate.horizontal, &horizontal, &h),
            vertical: rejoin(&candidate.vertical, &vertical, &v),
            parts: Vec::new(),
        })
        .collect()
}

/// Each line cut at its gaps that no line of `across` crosses, with the
/// index of the line each piece came from.
fn pieces(lines: &[Line], across: &[Line], tolerance: f64) -> Vec<(usize, Line)> {
    let mut out = Vec::new();
    for (k, line) in lines.iter().enumerate() {
        if line.gaps.is_empty() {
            out.push((k, line.clone()));
            continue;
        }
        let crossed: Vec<f64> = across
            .iter()
            .filter(|a| lines_cross(line, a, tolerance))
            .map(|a| match line.direction {
                Direction::Horizontal => intersection(line, a).x,
                Direction::Vertical => intersection(a, line).y,
            })
            .collect();
        let mut piece = Line {
            gaps: Vec::new(),
            ..line.clone()
        };
        for &(from, to) in &line.gaps {
            if crossed.iter().any(|&p| p > from && p < to) {
                piece.gaps.push((from, to));
            } else {
                let rest = Line {
                    start: to,
                    gaps: Vec::new(),
                    ..line.clone()
                };
                let mut done = std::mem::replace(&mut piece, rest);
                done.end = from;
                out.push((k, done));
            }
        }
        out.push((k, piece));
    }
    out
}

/// The lines of one part, `part` indexing into `pieces`. Pieces of the same
/// line that stayed together become one line again. Every piece keeps the
/// curve fitted across the whole joined line.
fn rejoin(lines: &[Line], pieces: &[(usize, Line)], part: &[usize]) -> Vec<Line> {
    let mut joined: Vec<(usize, Line)> = Vec::new();
    for &i in part {
        let (k, piece) = &pieces[i];
        match joined.iter_mut().find(|(j, _)| j == k) {
            Some((_, line)) => {
                line.start = line.start.min(piece.start);
                line.end = line.end.max(piece.end);
            }
            None => joined.push((*k, piece.clone())),
        }
    }
    joined
        .into_iter()
        .map(|(k, mut line)| {
            line.gaps = lines[k]
                .gaps
                .iter()
                .copied()
                .filter(|&(from, to)| from >= line.start && to <= line.end)
                .collect();
            line
        })
        .collect()
}

/// Sorts horizontal lines top to bottom where they meet the vertical line
/// that crosses the most of them, and vertical lines left to right likewise.
fn sort_lines(candidate: &mut Candidate, tolerance: f64) {
    let busiest = |lines: &[Line], others: &[Line]| {
        lines
            .iter()
            .max_by_key(|a| {
                others
                    .iter()
                    .filter(|b| lines_cross(a, b, tolerance))
                    .count()
            })
            .cloned()
    };
    let h = busiest(&candidate.horizontal, &candidate.vertical);
    let v = busiest(&candidate.vertical, &candidate.horizontal);
    if let (Some(h), Some(v)) = (h, v) {
        candidate
            .horizontal
            .sort_by(|a, b| intersection(a, &v).y.total_cmp(&intersection(b, &v).y));
        candidate
            .vertical
            .sort_by(|a, b| intersection(&h, a).x.total_cmp(&intersection(&h, b).x));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Curve;

    /// A straight line at `offset`, from `start` to `end` along `direction`.
    fn line(direction: Direction, offset: f64, start: f64, end: f64) -> Line {
        let samples: Vec<(f64, f64)> = (0..=10)
            .map(|k| (start + (end - start) * f64::from(k) / 10.0, offset))
            .collect();
        Line {
            direction,
            curve: Curve::fit(&samples).unwrap(),
            start,
            end,
            gaps: Vec::new(),
        }
    }

    /// A square grid of `n` lines each way, `step` apart, from (`x`, `y`).
    fn grid(n: usize, step: f64, x: f64, y: f64) -> (Vec<Line>, Vec<Line>) {
        let span = step * (n - 1) as f64;
        let at = |k: usize| k as f64 * step;
        (
            (0..n)
                .map(|k| line(Direction::Horizontal, y + at(k), x, x + span))
                .collect(),
            (0..n)
                .map(|k| line(Direction::Vertical, x + at(k), y, y + span))
                .collect(),
        )
    }

    #[test]
    fn intersection_extends_both_curves() {
        let h = line(Direction::Horizontal, 10.0, 0.0, 30.0);
        let v = line(Direction::Vertical, 40.0, 20.0, 50.0);
        let p = intersection(&h, &v);
        assert!(
            (p.x - 40.0).abs() < 1e-6 && (p.y - 10.0).abs() < 1e-6,
            "{p:?}"
        );
    }

    #[test]
    fn crossing_allows_a_tolerance_at_the_ends() {
        let h = line(Direction::Horizontal, 10.0, 0.0, 30.0);
        let v = line(Direction::Vertical, 34.0, 0.0, 50.0);
        assert!(!crosses(&h, &v, 3.0));
        assert!(crosses(&h, &v, 5.0));
    }

    #[test]
    fn separate_grids_become_separate_candidates() {
        let (mut horizontal, mut vertical) = grid(6, 10.0, 0.0, 0.0);
        let (h2, v2) = grid(6, 10.0, 200.0, 0.0);
        horizontal.extend(h2);
        vertical.extend(v2);
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        assert_eq!(found.len(), 2);
        assert!(
            found
                .iter()
                .all(|c| c.horizontal.len() == 6 && c.vertical.len() == 6)
        );
    }

    #[test]
    fn splits_grids_joined_across_a_gap() {
        // Two grids, one above the other, whose vertical lines were traced
        // as single lines across the paper between them. Ink runs on through
        // the grids' bottom and top lines, so the gaps start past them.
        let (mut horizontal, vertical) = grid(6, 10.0, 0.0, 0.0);
        horizontal.extend(grid(6, 10.0, 0.0, 100.0).0);
        let joined: Vec<Line> = vertical
            .into_iter()
            .map(|l| Line {
                start: -1.0,
                end: 151.0,
                gaps: vec![(51.0, 99.0)],
                ..l
            })
            .collect();
        let found = candidates(&horizontal, &joined, 2.0, 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].vertical.len(), 6);
        assert_eq!(found[0].vertical[0].gaps, [(51.0, 99.0)]);
        let parts = &found[0].parts;
        assert_eq!(parts.len(), 2);
        for (c, ends) in parts.iter().zip([(-1.0, 51.0), (99.0, 151.0)]) {
            assert_eq!((c.horizontal.len(), c.vertical.len()), (6, 6));
            for l in &c.vertical {
                assert_eq!((l.start, l.end), ends);
                assert!(l.gaps.is_empty());
            }
        }
    }

    #[test]
    fn keeps_a_gap_that_a_line_crosses() {
        // Where a thin line fades on both sides of a thick one.
        let (horizontal, mut vertical) = grid(6, 10.0, 0.0, 0.0);
        vertical[2].gaps = vec![(15.0, 25.0)];
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].vertical[2].gaps, [(15.0, 25.0)]);
        assert!(found[0].parts.is_empty());
    }

    #[test]
    fn keeps_gaps_that_a_thick_line_explains_on_every_line() {
        // Every vertical line fades on both sides of one horizontal line, with
        // enough rows on each side to stand as grids if the lines were cut.
        let (horizontal, mut vertical) = grid(9, 10.0, 0.0, 0.0);
        for l in &mut vertical {
            l.gaps = vec![(32.0, 48.0)];
        }
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        assert_eq!(found.len(), 1);
        assert!(found[0].parts.is_empty());
        assert!(found[0].vertical.iter().all(|l| l.gaps.len() == 1));
    }

    #[test]
    fn keeps_a_tail_that_would_not_stand_as_a_group() {
        // A tail past a gap that crosses too few lines to be kept: cutting
        // there splits nothing, so the line stays whole.
        let (mut horizontal, mut vertical) = grid(6, 10.0, 0.0, 0.0);
        vertical[2].end = 80.0;
        vertical[2].gaps = vec![(55.0, 70.0)];
        horizontal.push(line(Direction::Horizontal, 75.0, -5.0, 25.0));
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        let line = &found[0].vertical[2];
        assert_eq!((line.start, line.end), (0.0, 80.0));
        assert!(found[0].parts.is_empty());
    }

    #[test]
    fn keeps_a_line_whole_when_cutting_it_splits_nothing() {
        // A faded stretch between two crossings inside one grid.
        let (horizontal, mut vertical) = grid(6, 10.0, 0.0, 0.0);
        vertical[2].gaps = vec![(22.0, 28.0)];
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        assert_eq!(found.len(), 1);
        let line = &found[0].vertical[2];
        assert_eq!((line.start, line.end), (0.0, 50.0));
        assert_eq!(line.gaps, [(22.0, 28.0)]);
    }

    #[test]
    fn drops_lines_with_few_crossings() {
        let (mut horizontal, vertical) = grid(6, 10.0, 0.0, 0.0);
        // A stray line that only touches the first vertical line.
        horizontal.push(line(Direction::Horizontal, 25.0, -40.0, 0.0));
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].horizontal.len(), 6);
    }

    #[test]
    fn sorts_lines_top_to_bottom_and_left_to_right() {
        let (mut horizontal, mut vertical) = grid(6, 10.0, 0.0, 0.0);
        horizontal.reverse();
        vertical.swap(0, 3);
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        let ys: Vec<f64> = found[0]
            .horizontal
            .iter()
            .map(|l| l.curve.at(0.0).round())
            .collect();
        let xs: Vec<f64> = found[0]
            .vertical
            .iter()
            .map(|l| l.curve.at(0.0).round())
            .collect();
        assert_eq!(ys, [0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
        assert_eq!(xs, [0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
    }
}
