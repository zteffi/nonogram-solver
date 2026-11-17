//! The clues file: a text format people can read and correct.
//!
//! ```text
//! # Anything after `#` is a comment. Blank lines are ignored.
//! rows
//! 3
//! 1 1
//! 0
//! columns
//! 2
//! 1?
//! ```
//!
//! A line holds one row's or column's clues, separated by spaces. `0` alone
//! marks a line with no filled cells. A trailing `?` marks a doubtful number.

use thiserror::Error;

use crate::{Axis, ClueRef, Clues};

/// Parsed clues plus the numbers marked doubtful with `?`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClueFile {
    pub clues: Clues,
    pub doubtful: Vec<ClueRef>,
}

/// Line numbers in errors are 1-based.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ClueFileError {
    #[error("line {line_no}: clues appear before a `rows` or `columns` header")]
    ClueOutsideSection { line_no: usize },
    #[error("line {line_no}: the `{section}` section appears twice")]
    DuplicateSection {
        line_no: usize,
        section: &'static str,
    },
    #[error("the `{section}` section is missing or empty")]
    MissingSection { section: &'static str },
    #[error("line {line_no}: `{token}` isn't a number")]
    BadNumber { line_no: usize, token: String },
    #[error("line {line_no}: `0` must be the only number on its line")]
    ZeroWithOtherNumbers { line_no: usize },
}

impl ClueFile {
    pub fn parse(text: &str) -> Result<Self, ClueFileError> {
        let mut rows: Option<Vec<Vec<u32>>> = None;
        let mut columns: Option<Vec<Vec<u32>>> = None;
        let mut current: Option<Axis> = None;
        let mut doubtful = Vec::new();

        for (i, raw) in text.lines().enumerate() {
            let line_no = i + 1;
            let content = raw.split('#').next().unwrap_or("").trim();
            if content.is_empty() {
                continue;
            }

            let header = match content {
                "rows" => Some((Axis::Row, &mut rows, "rows")),
                "columns" => Some((Axis::Column, &mut columns, "columns")),
                _ => None,
            };
            if let Some((axis, slot, section)) = header {
                if slot.is_some() {
                    return Err(ClueFileError::DuplicateSection { line_no, section });
                }
                *slot = Some(Vec::new());
                current = Some(axis);
                continue;
            }

            let axis = current.ok_or(ClueFileError::ClueOutsideSection { line_no })?;
            let lines = match axis {
                Axis::Row => rows.as_mut(),
                Axis::Column => columns.as_mut(),
            }
            .expect("the current section was opened by its header");
            let line_index = lines.len();
            let (numbers, marked) = parse_clue_line(content, line_no)?;
            doubtful.extend(marked.into_iter().map(|index| ClueRef {
                axis,
                line: line_index,
                index,
            }));
            lines.push(numbers);
        }

        let rows = rows
            .filter(|lines| !lines.is_empty())
            .ok_or(ClueFileError::MissingSection { section: "rows" })?;
        let columns = columns
            .filter(|lines| !lines.is_empty())
            .ok_or(ClueFileError::MissingSection { section: "columns" })?;

        Ok(Self {
            clues: Clues { rows, columns },
            doubtful,
        })
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (axis, header) in [(Axis::Row, "rows"), (Axis::Column, "columns")] {
            out.push_str(header);
            out.push('\n');
            for (line, numbers) in self.clues.lines(axis).iter().enumerate() {
                let tokens: Vec<String> = if numbers.is_empty() {
                    vec![self.token(axis, line, 0, 0)]
                } else {
                    numbers
                        .iter()
                        .enumerate()
                        .map(|(index, &n)| self.token(axis, line, index, n))
                        .collect()
                };
                out.push_str(&tokens.join(" "));
                out.push('\n');
            }
        }
        out
    }

    fn token(&self, axis: Axis, line: usize, index: usize, number: u32) -> String {
        let clue = ClueRef { axis, line, index };
        if self.doubtful.contains(&clue) {
            format!("{number}?")
        } else {
            number.to_string()
        }
    }
}

/// Returns the line's numbers (empty for `0`) and the indexes marked with `?`.
fn parse_clue_line(content: &str, line_no: usize) -> Result<(Vec<u32>, Vec<usize>), ClueFileError> {
    let mut numbers = Vec::new();
    let mut marked = Vec::new();
    for (index, token) in content.split_whitespace().enumerate() {
        let (digits, is_doubtful) = match token.strip_suffix('?') {
            Some(digits) => (digits, true),
            None => (token, false),
        };
        let number: u32 = digits.parse().map_err(|_| ClueFileError::BadNumber {
            line_no,
            token: token.to_string(),
        })?;
        numbers.push(number);
        if is_doubtful {
            marked.push(index);
        }
    }
    if numbers.contains(&0) {
        if numbers.len() > 1 {
            return Err(ClueFileError::ZeroWithOtherNumbers { line_no });
        }
        numbers.clear();
    }
    Ok((numbers, marked))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "\
# a 3x2 puzzle
rows
2
0     # an empty row
1 1?

columns
2?
1
";

    #[test]
    fn parses_sections_comments_and_blank_lines() {
        let file = ClueFile::parse(SMALL).unwrap();
        assert_eq!(file.clues.rows, vec![vec![2], vec![], vec![1, 1]]);
        assert_eq!(file.clues.columns, vec![vec![2], vec![1]]);
    }

    #[test]
    fn records_doubtful_numbers() {
        let file = ClueFile::parse(SMALL).unwrap();
        assert_eq!(
            file.doubtful,
            vec![
                ClueRef {
                    axis: Axis::Row,
                    line: 2,
                    index: 1
                },
                ClueRef {
                    axis: Axis::Column,
                    line: 0,
                    index: 0
                },
            ]
        );
    }

    #[test]
    fn to_text_round_trips() {
        let file = ClueFile::parse(SMALL).unwrap();
        let text = file.to_text();
        assert_eq!(text, "rows\n2\n0\n1 1?\ncolumns\n2?\n1\n");
        assert_eq!(ClueFile::parse(&text).unwrap(), file);
    }

    #[test]
    fn rejects_clues_before_a_header() {
        assert_eq!(
            ClueFile::parse("3\nrows\n1\ncolumns\n1\n"),
            Err(ClueFileError::ClueOutsideSection { line_no: 1 })
        );
    }

    #[test]
    fn rejects_a_repeated_section() {
        assert_eq!(
            ClueFile::parse("rows\n1\nrows\n1\ncolumns\n1\n"),
            Err(ClueFileError::DuplicateSection {
                line_no: 3,
                section: "rows"
            })
        );
    }

    #[test]
    fn rejects_a_missing_section() {
        assert_eq!(
            ClueFile::parse("rows\n1\n"),
            Err(ClueFileError::MissingSection { section: "columns" })
        );
    }

    #[test]
    fn rejects_non_numbers() {
        assert_eq!(
            ClueFile::parse("rows\n1 x\ncolumns\n1\n"),
            Err(ClueFileError::BadNumber {
                line_no: 2,
                token: "x".to_string()
            })
        );
    }

    #[test]
    fn rejects_zero_next_to_other_numbers() {
        assert_eq!(
            ClueFile::parse("rows\n0 1\ncolumns\n1\n"),
            Err(ClueFileError::ZeroWithOtherNumbers { line_no: 2 })
        );
    }
}
