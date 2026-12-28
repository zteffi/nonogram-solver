//! Checks a photo of a partly solved page and draws one step on it.

use image::RgbImage;
use nonogram_core::{Axis, Clues, Hint, HintKind, Mark, Marks, Solution, Verdict, check_page};
use nonogram_vision::{
    Lattice, cross_cell, dot_cell, faint_dot_cell, fill_cells, fill_cells_faint, read_marks,
};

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
    /// The whole solution, drawn on request. `wrong` lists the cells the page
    /// fills by mistake, row by row; they're crossed.
    Solution {
        wrong: Vec<GridCell>,
    },
    /// The doubtful clues, when the clues as read don't have a single solution.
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

/// A row or column, 0-based, and its clue numbers: none when it has no filled cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLine {
    pub axis: Axis,
    pub index: u32,
    pub numbers: Vec<u32>,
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
    Page::check(photo).map(Page::into_current)
}

/// A checked photo that can give the step after each hint, as if the owner
/// had followed every hint so far.
pub struct Page {
    /// The upright photo with nothing drawn on it.
    photo: RgbImage,
    lattice: Lattice,
    clues: Clues,
    /// The solution and the marks with every followed hint, when the clues
    /// have a single solution.
    puzzle: Option<(Solution, Marks)>,
    followed: Vec<Hint>,
    /// The current verdict's hint, when it is one.
    hint: Option<Hint>,
    current: PageCheck,
}

impl Page {
    /// Checks the photo as `check_photo` does, and keeps what the next hints need.
    pub fn check(photo: &[u8]) -> Result<Page, PhotoError> {
        let image = decode(photo)?;
        let Solved {
            report,
            lattice,
            clues,
        } = solve_image(&image, None)?;

        // A single solution settles any doubt: one misread clue makes the row
        // and column totals differ, so the clues would have no solution.
        let (puzzle, verdict, hint) = if let Outcome::Unique { filled } = report.outcome {
            let solution = Solution::new(lattice.grid_width, lattice.grid_height, filled);
            let marks = read_marks(&image, &lattice);
            let (verdict, hint) = page_verdict(check_page(&clues, &solution, &marks), &clues);
            (Some((solution, marks)), verdict, hint)
        } else {
            let doubtful: Vec<Clue> = report
                .clues
                .into_iter()
                .filter(|clue| clue.doubtful)
                .collect();
            let verdict = if doubtful.is_empty() {
                PageVerdict::NoSingleSolution
            } else {
                PageVerdict::Unreadable { clues: doubtful }
            };
            (None, verdict, None)
        };

        let mut page = Page {
            photo: image,
            lattice,
            clues,
            puzzle,
            followed: Vec::new(),
            hint: None,
            current: PageCheck {
                verdict: PageVerdict::Solved,
                caption: String::new(),
                overlay: Vec::new(),
            },
        };
        page.show(verdict, hint)?;
        Ok(page)
    }

    pub fn current(&self) -> &PageCheck {
        &self.current
    }

    pub fn into_current(self) -> PageCheck {
        self.current
    }

    /// Follows the current hint and picks the next step. Any other verdict
    /// stays as it is. Fails only when the overlay can't be encoded.
    pub fn next_hint(&mut self) -> Result<&PageCheck, PhotoError> {
        let (Some(hint), Some((solution, marks))) = (self.hint, self.puzzle.as_mut()) else {
            return Ok(&self.current);
        };
        follow(marks, &hint);
        let (verdict, next) = page_verdict(check_page(&self.clues, solution, marks), &self.clues);
        self.followed.push(hint);
        self.show(verdict, next)?;
        Ok(&self.current)
    }

    /// Shows the whole solution, with a cross on every cell the page fills by
    /// mistake. Without a known solution, the verdict stays as it is. Fails
    /// only when the overlay can't be encoded.
    pub fn solve(&mut self) -> Result<&PageCheck, PhotoError> {
        let Some((solution, marks)) = &self.puzzle else {
            return Ok(&self.current);
        };
        let (width, height) = (self.lattice.grid_width, self.lattice.grid_height);
        let cells = || (0..height).flat_map(|row| (0..width).map(move |column| (row, column)));

        let mut image = self.photo.clone();
        let filled: Vec<bool> = cells().map(|(r, c)| solution.is_filled(r, c)).collect();
        fill_cells(&mut image, &self.lattice, &filled);
        let wrong: Vec<(usize, usize)> = cells()
            .filter(|&(r, c)| marks.get(r, c) == Mark::Filled && !solution.is_filled(r, c))
            .collect();
        for &(row, column) in &wrong {
            cross_cell(&mut image, &self.lattice, row, column);
        }

        let verdict = PageVerdict::Solution {
            wrong: wrong.into_iter().map(GridCell::new).collect(),
        };
        self.current = PageCheck {
            caption: caption(&verdict),
            overlay: encode(&image)?,
            verdict,
        };
        self.hint = None;
        Ok(&self.current)
    }

    fn show(&mut self, verdict: PageVerdict, hint: Option<Hint>) -> Result<(), PhotoError> {
        self.current = PageCheck {
            caption: caption(&verdict),
            overlay: encode(&self.draw(&verdict))?,
            verdict,
        };
        self.hint = hint;
        Ok(())
    }

    /// A clean copy of the photo with the followed hints drawn faintly and
    /// the verdict drawn on top.
    fn draw(&self, verdict: &PageVerdict) -> RgbImage {
        let (mut image, lattice) = (self.photo.clone(), &self.lattice);
        let cell = |row: u32, column: u32| row as usize * lattice.grid_width + column as usize;

        let mut faint = vec![false; lattice.grid_width * lattice.grid_height];
        for hint in &self.followed {
            match hint.kind {
                HintKind::Fill => faint[hint.row * lattice.grid_width + hint.column] = true,
                HintKind::Dot => faint_dot_cell(&mut image, lattice, hint.row, hint.column),
            }
        }
        fill_cells_faint(&mut image, lattice, &faint);

        match verdict {
            PageVerdict::Correction { cells } => {
                for c in cells {
                    cross_cell(&mut image, lattice, c.row as usize, c.column as usize);
                }
            }
            PageVerdict::Hint { cell: c, kind, .. } => match kind {
                HintKind::Fill => {
                    let mut filled = vec![false; lattice.grid_width * lattice.grid_height];
                    filled[cell(c.row, c.column)] = true;
                    fill_cells(&mut image, lattice, &filled);
                }
                HintKind::Dot => dot_cell(&mut image, lattice, c.row as usize, c.column as usize),
            },
            PageVerdict::Unreadable { clues } => outline_doubtful(&mut image, lattice, clues),
            // `solve` draws its own solution.
            PageVerdict::Solved | PageVerdict::Solution { .. } | PageVerdict::NoSingleSolution => {}
        }
        image
    }
}

/// The facade's verdict for `check_page`'s, and the hint to follow next, if any.
fn page_verdict(verdict: Verdict, clues: &Clues) -> (PageVerdict, Option<Hint>) {
    match verdict {
        Verdict::Correction { cells } => (
            PageVerdict::Correction {
                cells: cells.into_iter().map(GridCell::new).collect(),
            },
            None,
        ),
        Verdict::Hint(hint) => (
            PageVerdict::Hint {
                cell: GridCell::new((hint.row, hint.column)),
                kind: hint.kind,
                line: hint.line.map(|(axis, index)| GridLine {
                    axis,
                    index: index as u32,
                    numbers: clues.lines(axis)[index].clone(),
                }),
            },
            Some(hint),
        ),
        Verdict::Solved => (PageVerdict::Solved, None),
    }
}

/// Marks the hint's cell as the owner would after following it.
fn follow(marks: &mut Marks, hint: &Hint) {
    marks.cells[hint.row * marks.width + hint.column] = match hint.kind {
        HintKind::Fill => Mark::Filled,
        HintKind::Dot => Mark::Dotted,
    };
}

/// What the verdict says, in English. The app words verdicts itself, in the phone's language.
fn caption(verdict: &PageVerdict) -> String {
    match verdict {
        PageVerdict::Correction { .. } => "Erase the marked cells.".to_string(),
        PageVerdict::Hint {
            kind,
            line: Some(line),
            ..
        } => {
            let name = match line.axis {
                Axis::Row => "Row",
                Axis::Column => "Column",
            };
            let numbers = if line.numbers.is_empty() {
                "0".to_string()
            } else {
                line.numbers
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
                line.index + 1
            )
        }
        PageVerdict::Hint { line: None, .. } => {
            "No single row or column gives the next step. This cell is filled in the solution."
                .to_string()
        }
        PageVerdict::Solved => "Solved.".to_string(),
        PageVerdict::Solution { wrong } if wrong.is_empty() => "The whole solution.".to_string(),
        PageVerdict::Solution { .. } => "The whole solution. Erase the crossed cells.".to_string(),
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

    fn hint(kind: HintKind, axis: Axis, index: u32, numbers: &[u32]) -> PageVerdict {
        PageVerdict::Hint {
            cell: GridCell { row: 0, column: 0 },
            kind,
            line: Some(GridLine {
                axis,
                index,
                numbers: numbers.to_vec(),
            }),
        }
    }

    #[test]
    fn a_hints_line_carries_its_numbers() {
        let clues = Clues {
            rows: vec![vec![1], vec![2, 1], vec![]],
            columns: vec![vec![3], vec![1, 1], vec![1]],
        };
        for (axis, index, numbers) in [
            (Axis::Row, 1, vec![2, 1]),
            (Axis::Row, 2, vec![]),
            (Axis::Column, 1, vec![1, 1]),
        ] {
            let hint = Hint {
                row: 0,
                column: 0,
                kind: HintKind::Fill,
                line: Some((axis, index)),
            };
            let (verdict, _) = page_verdict(Verdict::Hint(hint), &clues);
            let PageVerdict::Hint {
                line: Some(line), ..
            } = verdict
            else {
                panic!("{verdict:?}")
            };
            assert_eq!(line.numbers, numbers, "{axis} {index}");
        }
    }

    /// Starting from a blank page, following every hint reaches `Solved`, and every hint agrees with the solution.
    #[test]
    fn following_hints_reaches_the_solution() {
        // The diagonal from check_page.rs's fallback test: no line proves a cell on a blank page,
        // so the first hint is a fallback with no line.
        let clues = Clues {
            rows: vec![vec![1], vec![1]],
            columns: vec![vec![1], vec![1]],
        };
        let solution = Solution::new(2, 2, vec![true, false, false, true]);
        let mut marks = Marks::blank(2, 2);
        let mut steps = 0;
        loop {
            match check_page(&clues, &solution, &marks) {
                Verdict::Solved => break,
                Verdict::Hint(hint) => {
                    assert_eq!(
                        solution.is_filled(hint.row, hint.column),
                        hint.kind == HintKind::Fill
                    );
                    follow(&mut marks, &hint);
                }
                other => panic!("{other:?}"),
            }
            steps += 1;
            assert!(steps <= 4, "more steps than cells");
        }
    }

    #[test]
    fn captions_name_the_line_from_1_and_its_clues() {
        assert_eq!(
            caption(&hint(HintKind::Fill, Axis::Row, 1, &[2, 1])),
            "Row 2 · 2 1: every way to place these numbers fills this cell."
        );
        assert_eq!(
            caption(&hint(HintKind::Dot, Axis::Column, 1, &[1, 1])),
            "Column 2 · 1 1: every way to place these numbers leaves this cell empty."
        );
    }

    #[test]
    fn captions_name_an_empty_line_with_0() {
        assert_eq!(
            caption(&hint(HintKind::Dot, Axis::Row, 2, &[])),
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
                PageVerdict::Solution { wrong: Vec::new() },
                "The whole solution.",
            ),
            (
                PageVerdict::Solution { wrong: vec![cell] },
                "The whole solution. Erase the crossed cells.",
            ),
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
            assert_eq!(caption(&verdict), sentence, "{verdict:?}");
        }
    }
}
