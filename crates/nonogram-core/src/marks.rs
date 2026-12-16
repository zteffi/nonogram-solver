//! What the owner has drawn in each grid cell: the marks file format.
//!
//! ```text
//! #x.
//! ...
//! ```
//!
//! One line per grid row, one character per cell: `#` is filled, `x` is
//! dotted or crossed, `.` is blank. Blank lines are ignored and spaces around
//! a row are trimmed. There are no comments, because `#` is a cell.

use thiserror::Error;

/// What one grid cell holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Blank,
    Filled,
    Dotted,
}

/// What's drawn in each grid cell, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<Mark>,
}

/// Line numbers are 1-based.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MarksError {
    #[error("line {line_no}: `{character}` isn't `#`, `x` or `.`")]
    BadCharacter { line_no: usize, character: char },
    #[error("line {line_no}: {found} cells, but the first row has {expected}")]
    RaggedRow {
        line_no: usize,
        expected: usize,
        found: usize,
    },
    #[error("the marks file has no rows")]
    Empty,
}

impl Marks {
    pub fn blank(width: usize, height: usize) -> Marks {
        Marks {
            width,
            height,
            cells: vec![Mark::Blank; width * height],
        }
    }

    pub fn get(&self, row: usize, column: usize) -> Mark {
        self.cells[row * self.width + column]
    }

    pub fn parse(text: &str) -> Result<Marks, MarksError> {
        let mut width = None;
        let mut cells = Vec::new();
        let mut height = 0;

        for (i, raw) in text.lines().enumerate() {
            let line_no = i + 1;
            let content = raw.trim();
            if content.is_empty() {
                continue;
            }

            let row = content
                .chars()
                .map(|character| match character {
                    '#' => Ok(Mark::Filled),
                    'x' => Ok(Mark::Dotted),
                    '.' => Ok(Mark::Blank),
                    _ => Err(MarksError::BadCharacter { line_no, character }),
                })
                .collect::<Result<Vec<Mark>, MarksError>>()?;

            match width {
                None => width = Some(row.len()),
                Some(expected) if expected != row.len() => {
                    return Err(MarksError::RaggedRow {
                        line_no,
                        expected,
                        found: row.len(),
                    });
                }
                Some(_) => {}
            }
            cells.extend(row);
            height += 1;
        }

        let width = width.ok_or(MarksError::Empty)?;
        Ok(Marks {
            width,
            height,
            cells,
        })
    }

    /// One line per row, each ending in `\n`.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for row in 0..self.height {
            for column in 0..self.width {
                out.push(match self.get(row, column) {
                    Mark::Blank => '.',
                    Mark::Filled => '#',
                    Mark::Dotted => 'x',
                });
            }
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_each_mark() {
        let marks = Marks::parse("#x.\n...\n").unwrap();
        assert_eq!((marks.width, marks.height), (3, 2));
        assert_eq!(marks.get(0, 0), Mark::Filled);
        assert_eq!(marks.get(0, 1), Mark::Dotted);
        assert_eq!(marks.get(1, 2), Mark::Blank);
        assert_eq!(marks.to_text(), "#x.\n...\n");
    }

    #[test]
    fn ignores_blank_lines_and_surrounding_spaces() {
        assert_eq!(
            Marks::parse("\n  #.  \n\n.#\n").unwrap().to_text(),
            "#.\n.#\n"
        );
    }

    #[test]
    fn rejects_bad_files() {
        assert_eq!(
            Marks::parse("#o\n"),
            Err(MarksError::BadCharacter {
                line_no: 1,
                character: 'o'
            })
        );
        assert_eq!(
            Marks::parse("##\n#\n"),
            Err(MarksError::RaggedRow {
                line_no: 2,
                expected: 2,
                found: 1
            })
        );
        assert_eq!(Marks::parse("\n\n"), Err(MarksError::Empty));
    }

    #[test]
    fn blank_has_every_cell_blank() {
        assert_eq!(Marks::blank(2, 1).to_text(), "..\n");
    }
}
