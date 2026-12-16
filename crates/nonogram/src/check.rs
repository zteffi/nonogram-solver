//! Checks a photo of a partly solved page and draws one step on it.

use nonogram_core::{Axis, Clues, HintKind, Solution, Verdict, check_page};
use nonogram_vision::{cross_cell, dot_cell, fill_cells, read_marks, tint_line};

use crate::overlay::{encode, outline_doubtful};
use crate::report::{Clue, Outcome, PhotoError};
use crate::solve::{Solved, decode, solve_image};

/// What `check_photo` found, ready to show.
#[derive(Debug, Clone, PartialEq)]
pub struct PageCheck {
    pub verdict: PageVerdict,
    pub caption: String,
    /// The upright photo with the verdict drawn on it, as a JPEG.
    pub overlay: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PageVerdict {
    /// Every wrong cell, row by row.
    Correction {
        cells: Vec<GridCell>,
    },
    /// `line` is `None` when no single row or column proves the cell.
    Hint {
        cell: GridCell,
        kind: HintKind,
        line: Option<GridLine>,
    },
    Solved,
    /// The doubtful clues.
    Unreadable {
        clues: Vec<Clue>,
    },
    NoSingleSolution,
}

/// 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridCell {
    pub row: u32,
    pub column: u32,
}

/// 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridLine {
    pub axis: Axis,
    pub index: u32,
}

impl GridCell {
    fn new((row, column): (usize, usize)) -> GridCell {
        GridCell {
            row: row as u32,
            column: column as u32,
        }
    }
}

/// Finds the puzzle in a JPEG or PNG of a partly solved page and picks one
/// step: a correction when a mark is wrong, otherwise a hint for one cell.
pub fn check_photo(photo: &[u8]) -> Result<PageCheck, PhotoError> {
    let mut image = decode(photo)?;
    let Solved {
        report,
        lattice,
        clues,
    } = solve_image(&image, None)?;

    let doubtful: Vec<Clue> = report
        .clues
        .iter()
        .filter(|clue| clue.doubtful)
        .copied()
        .collect();
    let verdict = if !doubtful.is_empty() {
        outline_doubtful(&mut image, &lattice, &doubtful);
        PageVerdict::Unreadable { clues: doubtful }
    } else if let Outcome::Unique { filled } = report.outcome {
        let solution = Solution::new(lattice.grid_width, lattice.grid_height, filled);
        let marks = read_marks(&image, &lattice);
        match check_page(&clues, &solution, &marks) {
            Verdict::Correction { cells } => {
                for &(row, column) in &cells {
                    cross_cell(&mut image, &lattice, row, column);
                }
                PageVerdict::Correction {
                    cells: cells.into_iter().map(GridCell::new).collect(),
                }
            }
            Verdict::Hint(hint) => {
                if let Some((axis, line)) = hint.line {
                    tint_line(&mut image, &lattice, axis, line);
                }
                match hint.kind {
                    HintKind::Fill => {
                        let mut filled = vec![false; lattice.grid_width * lattice.grid_height];
                        filled[hint.row * lattice.grid_width + hint.column] = true;
                        fill_cells(&mut image, &lattice, &filled);
                    }
                    HintKind::Dot => dot_cell(&mut image, &lattice, hint.row, hint.column),
                }
                PageVerdict::Hint {
                    cell: GridCell::new((hint.row, hint.column)),
                    kind: hint.kind,
                    line: hint.line.map(|(axis, index)| GridLine {
                        axis,
                        index: index as u32,
                    }),
                }
            }
            Verdict::Solved => PageVerdict::Solved,
        }
    } else {
        PageVerdict::NoSingleSolution
    };

    Ok(PageCheck {
        caption: caption(&verdict, &clues),
        verdict,
        overlay: encode(&image)?,
    })
}

/// The sentence shown under the overlay.
fn caption(verdict: &PageVerdict, clues: &Clues) -> String {
    match verdict {
        PageVerdict::Correction { .. } => "Erase the marked cells.".to_string(),
        PageVerdict::Hint {
            kind,
            line: Some(line),
            ..
        } => {
            let index = line.index as usize;
            let (name, numbers) = match line.axis {
                Axis::Row => ("Row", &clues.rows[index]),
                Axis::Column => ("Column", &clues.columns[index]),
            };
            let numbers = if numbers.is_empty() {
                "0".to_string()
            } else {
                numbers
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let effect = match kind {
                HintKind::Fill => "fills this cell",
                HintKind::Dot => "leaves this cell empty",
            };
            format!(
                "{name} {} · {numbers}: every way to place these numbers {effect}.",
                index + 1
            )
        }
        PageVerdict::Hint { line: None, .. } => {
            "No single row or column gives the next step. This cell is filled in the solution."
                .to_string()
        }
        PageVerdict::Solved => "Solved.".to_string(),
        PageVerdict::Unreadable { .. } => {
            "Couldn't read the outlined clues. Retake the photo.".to_string()
        }
        PageVerdict::NoSingleSolution => {
            "These clues don't have a single solution. Retake the photo.".to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clues() -> Clues {
        Clues {
            rows: vec![vec![1], vec![2, 1], vec![]],
            columns: vec![vec![3], vec![1, 1], vec![1]],
        }
    }

    fn hint(kind: HintKind, axis: Axis, index: u32) -> PageVerdict {
        PageVerdict::Hint {
            cell: GridCell { row: 0, column: 0 },
            kind,
            line: Some(GridLine { axis, index }),
        }
    }

    #[test]
    fn captions_name_the_line_from_1_and_its_clues() {
        assert_eq!(
            caption(&hint(HintKind::Fill, Axis::Row, 1), &clues()),
            "Row 2 · 2 1: every way to place these numbers fills this cell."
        );
        assert_eq!(
            caption(&hint(HintKind::Dot, Axis::Column, 1), &clues()),
            "Column 2 · 1 1: every way to place these numbers leaves this cell empty."
        );
    }

    #[test]
    fn captions_name_an_empty_line_with_0() {
        assert_eq!(
            caption(&hint(HintKind::Dot, Axis::Row, 2), &clues()),
            "Row 3 · 0: every way to place these numbers leaves this cell empty."
        );
    }

    #[test]
    fn captions_for_every_other_verdict() {
        let cell = GridCell { row: 1, column: 2 };
        let doubtful = Clue {
            axis: Axis::Row,
            line: 0,
            index: 0,
            value: 1,
            confidence: 0.4,
            doubtful: true,
            slot: Some(0),
        };
        for (verdict, sentence) in [
            (
                PageVerdict::Correction { cells: vec![cell] },
                "Erase the marked cells.",
            ),
            (
                PageVerdict::Hint {
                    cell,
                    kind: HintKind::Fill,
                    line: None,
                },
                "No single row or column gives the next step. This cell is filled in the solution.",
            ),
            (PageVerdict::Solved, "Solved."),
            (
                PageVerdict::Unreadable {
                    clues: vec![doubtful],
                },
                "Couldn't read the outlined clues. Retake the photo.",
            ),
            (
                PageVerdict::NoSingleSolution,
                "These clues don't have a single solution. Retake the photo.",
            ),
        ] {
            assert_eq!(caption(&verdict, &clues()), sentence, "{verdict:?}");
        }
    }
}
