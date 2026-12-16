//! Checks a partly solved page against the solution and picks one step.

use crate::{Axis, Clues, LineCell, Mark, Marks, Solution, solve_line};

/// What to tell the owner about a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Every wrong cell as (row, column), row by row.
    Correction {
        cells: Vec<(usize, usize)>,
    },
    Solved,
    Hint(Hint),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub row: usize,
    pub column: usize,
    pub kind: HintKind,
    /// The row or column that proves it; `None` when no single line does
    /// and the cell comes from the solution.
    pub line: Option<(Axis, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    Fill,
    Dot,
}

/// What one line proves beyond what the page shows.
struct Proof {
    axis: Axis,
    line: usize,
    /// Cell positions within the line.
    new_filled: Vec<usize>,
    new_empty: Vec<usize>,
}

/// Panics when `clues`, `solution` and `marks` don't share one size, or when
/// `solution` doesn't satisfy `clues`.
pub fn check_page(clues: &Clues, solution: &Solution, marks: &Marks) -> Verdict {
    let (width, height) = (solution.width(), solution.height());
    assert!(
        marks.width == width && marks.height == height,
        "marks are {}x{}, but the solution is {width}x{height}",
        marks.width,
        marks.height,
    );
    assert!(
        clues.width() == width && clues.height() == height,
        "clues are {}x{}, but the solution is {width}x{height}",
        clues.width(),
        clues.height(),
    );

    let mut wrong = Vec::new();
    for row in 0..height {
        for column in 0..width {
            let is_wrong = match marks.get(row, column) {
                Mark::Filled => !solution.is_filled(row, column),
                Mark::Dotted => solution.is_filled(row, column),
                Mark::Blank => false,
            };
            if is_wrong {
                wrong.push((row, column));
            }
        }
    }
    if !wrong.is_empty() {
        return Verdict::Correction { cells: wrong };
    }

    let unfilled =
        |row, column| solution.is_filled(row, column) && marks.get(row, column) != Mark::Filled;
    if !(0..height).any(|r| (0..width).any(|c| unfilled(r, c))) {
        return Verdict::Solved;
    }

    let cell_at = |axis: Axis, line: usize, i: usize| match axis {
        Axis::Row => (line, i),
        Axis::Column => (i, line),
    };
    let mut proofs = Vec::new();
    for axis in [Axis::Row, Axis::Column] {
        let length = match axis {
            Axis::Row => width,
            Axis::Column => height,
        };
        for (line, clue) in clues.lines(axis).iter().enumerate() {
            let known: Vec<LineCell> = (0..length)
                .map(|i| {
                    let (r, c) = cell_at(axis, line, i);
                    match marks.get(r, c) {
                        Mark::Filled => LineCell::Filled,
                        Mark::Dotted => LineCell::Empty,
                        Mark::Blank => LineCell::Unknown,
                    }
                })
                .collect();
            let solved = solve_line(clue, &known)
                .expect("a page that agrees with the solution can't contradict a clue");
            let mut proof = Proof {
                axis,
                line,
                new_filled: Vec::new(),
                new_empty: Vec::new(),
            };
            for i in 0..length {
                if known[i] != LineCell::Unknown {
                    continue;
                }
                match solved[i] {
                    LineCell::Filled => proof.new_filled.push(i),
                    LineCell::Empty => proof.new_empty.push(i),
                    LineCell::Unknown => {}
                }
            }
            proofs.push(proof);
        }
    }

    // Proofs are in row-then-column, low-index order, and `max_by_key` keeps
    // the last maximum, so search with a strict comparison for the first.
    let best = |count: fn(&Proof) -> usize| {
        let mut best: Option<&Proof> = None;
        for proof in &proofs {
            if count(proof) > best.map_or(0, count) {
                best = Some(proof);
            }
        }
        best
    };
    for (kind, count) in [
        (
            HintKind::Fill,
            (|p| p.new_filled.len()) as fn(&Proof) -> usize,
        ),
        (HintKind::Dot, |p| p.new_empty.len()),
    ] {
        if let Some(proof) = best(count) {
            let cells = if kind == HintKind::Fill {
                &proof.new_filled
            } else {
                &proof.new_empty
            };
            let (row, column) = cell_at(proof.axis, proof.line, cells[0]);
            return Verdict::Hint(Hint {
                row,
                column,
                kind,
                line: Some((proof.axis, proof.line)),
            });
        }
    }

    let (row, column) = (0..height)
        .flat_map(|r| (0..width).map(move |c| (r, c)))
        .find(|&(r, c)| unfilled(r, c))
        .expect("an unsolved page has a cell left to fill");
    Verdict::Hint(Hint {
        row,
        column,
        kind: HintKind::Fill,
        line: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Puzzle {
        clues: Clues,
        solution: Solution,
    }

    fn puzzle(solution: &str, rows: &[&[u32]], columns: &[&[u32]]) -> Puzzle {
        let lines: Vec<&str> = solution.lines().collect();
        let filled = lines
            .iter()
            .flat_map(|l| l.chars().map(|c| c == '#'))
            .collect();
        Puzzle {
            clues: Clues {
                rows: rows.iter().map(|r| r.to_vec()).collect(),
                columns: columns.iter().map(|c| c.to_vec()).collect(),
            },
            solution: Solution::new(lines[0].len(), lines.len(), filled),
        }
    }

    const F_PUZZLE: fn() -> Puzzle = || {
        puzzle(
            "#####\n#....\n###..\n#....\n#....\n",
            &[&[5], &[1], &[3], &[1], &[1]],
            &[&[5], &[1, 1], &[1, 1], &[1], &[1]],
        )
    };
    const DIAGONAL: fn() -> Puzzle = || puzzle("#.\n.#\n", &[&[1], &[1]], &[&[1], &[1]]);
    const BLANK_5X5: &str = ".....\n.....\n.....\n.....\n.....\n";

    fn check(puzzle: fn() -> Puzzle, marks: &str) -> Verdict {
        let p = puzzle();
        check_page(&p.clues, &p.solution, &Marks::parse(marks).unwrap())
    }

    fn hint(row: usize, column: usize, kind: HintKind, line: Option<(Axis, usize)>) -> Verdict {
        Verdict::Hint(Hint {
            row,
            column,
            kind,
            line,
        })
    }

    #[test]
    fn lists_every_wrong_fill_and_wrong_dot_row_by_row() {
        // (0, 0) dotted but filled in the solution, (1, 1) filled but empty.
        let marks = "x#...\n.#...\n.....\n.....\n.....\n";
        assert_eq!(
            check(F_PUZZLE, marks),
            Verdict::Correction {
                cells: vec![(0, 0), (1, 1)]
            }
        );
    }

    #[test]
    fn a_mistake_wins_over_a_finished_page() {
        let marks = "#####\n#...#\n###..\n#....\n#....\n";
        assert_eq!(
            check(F_PUZZLE, marks),
            Verdict::Correction {
                cells: vec![(1, 4)]
            }
        );
    }

    #[test]
    fn solved_needs_every_fill_but_no_dots() {
        assert_eq!(
            check(F_PUZZLE, "#####\n#....\n###..\n#....\n#....\n"),
            Verdict::Solved
        );
        assert_eq!(
            check(F_PUZZLE, "#####\n#xxxx\n###xx\n#xxxx\n#xxxx\n"),
            Verdict::Solved
        );
    }

    #[test]
    fn a_blank_page_gets_a_fill_from_the_first_of_the_tied_lines() {
        // Row 0 and column 0 each prove 5 cells; rows come first.
        assert_eq!(
            check(F_PUZZLE, BLANK_5X5),
            hint(0, 0, HintKind::Fill, Some((Axis::Row, 0)))
        );
    }

    #[test]
    fn picks_the_line_that_proves_the_most_new_filled_cells() {
        // Row 2 proves 1 new cell, column 0 proves 4.
        let marks = "#####\n.....\n.....\n.....\n.....\n";
        assert_eq!(
            check(F_PUZZLE, marks),
            hint(1, 0, HintKind::Fill, Some((Axis::Column, 0)))
        );
    }

    #[test]
    fn dots_a_cell_when_lines_prove_only_empty_cells() {
        // Row 0 and column 0 each prove 1 empty cell; rows come first.
        assert_eq!(
            check(DIAGONAL, "#.\n..\n"),
            hint(0, 1, HintKind::Dot, Some((Axis::Row, 0)))
        );
    }

    #[test]
    fn falls_back_to_the_solution_when_no_line_proves_a_cell() {
        assert_eq!(
            check(DIAGONAL, "..\n..\n"),
            hint(0, 0, HintKind::Fill, None)
        );
    }

    #[test]
    #[should_panic(expected = "marks are 2x2, but the solution is 5x5")]
    fn refuses_marks_of_another_size() {
        check(F_PUZZLE, "..\n..\n");
    }
}
