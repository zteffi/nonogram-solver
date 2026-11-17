use thiserror::Error;

use crate::{Axis, Clues};

/// A reason the clues can't describe a valid puzzle. Line numbers in
/// messages are 1-based; the `line` fields are 0-based.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CheckFailure {
    #[error("the puzzle has no {axis}s")]
    EmptyAxis { axis: Axis },
    #[error("{axis} {}: a clue is 0", line + 1)]
    ZeroClue { axis: Axis, line: usize },
    #[error("{axis} {}: the clues need {needed} cells but the line has {available}", line + 1)]
    LineOverflow {
        axis: Axis,
        line: usize,
        needed: usize,
        available: usize,
    },
    #[error("row clues fill {rows_total} cells but column clues fill {columns_total}")]
    SumMismatch { rows_total: u64, columns_total: u64 },
}

/// Runs every check and returns all failures. An empty result means the
/// clues are consistent, not that the puzzle has a unique solution.
pub fn check(clues: &Clues) -> Vec<CheckFailure> {
    let mut failures = Vec::new();
    for axis in [Axis::Row, Axis::Column] {
        if clues.lines(axis).is_empty() {
            failures.push(CheckFailure::EmptyAxis { axis });
        }
    }
    for axis in [Axis::Row, Axis::Column] {
        let available = clues.line_length(axis);
        for (line, numbers) in clues.lines(axis).iter().enumerate() {
            if numbers.contains(&0) {
                failures.push(CheckFailure::ZeroClue { axis, line });
            }
            let needed = numbers.iter().map(|&n| n as usize).sum::<usize>()
                + numbers.len().saturating_sub(1);
            if needed > available {
                failures.push(CheckFailure::LineOverflow {
                    axis,
                    line,
                    needed,
                    available,
                });
            }
        }
    }
    let total = |axis| -> u64 {
        clues
            .lines(axis)
            .iter()
            .flatten()
            .map(|&n| u64::from(n))
            .sum()
    };
    let (rows_total, columns_total) = (total(Axis::Row), total(Axis::Column));
    if rows_total != columns_total {
        failures.push(CheckFailure::SumMismatch {
            rows_total,
            columns_total,
        });
    }
    failures
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clues(rows: &[&[u32]], columns: &[&[u32]]) -> Clues {
        Clues {
            rows: rows.iter().map(|line| line.to_vec()).collect(),
            columns: columns.iter().map(|line| line.to_vec()).collect(),
        }
    }

    #[test]
    fn consistent_clues_pass() {
        assert_eq!(
            check(&clues(&[&[2], &[], &[1, 1]], &[&[1, 1], &[1], &[1]])),
            vec![]
        );
    }

    #[test]
    fn detects_empty_axes() {
        assert_eq!(
            check(&clues(&[], &[])),
            vec![
                CheckFailure::EmptyAxis { axis: Axis::Row },
                CheckFailure::EmptyAxis { axis: Axis::Column },
            ]
        );
    }

    #[test]
    fn detects_zero_clue() {
        assert!(
            check(&clues(&[&[0, 1]], &[&[1], &[]])).contains(&CheckFailure::ZeroClue {
                axis: Axis::Row,
                line: 0
            })
        );
    }

    #[test]
    fn detects_line_overflow() {
        // 2 + gap + 1 needs 4 cells; the row has 3.
        assert!(check(&clues(&[&[2, 1]], &[&[1], &[1], &[1]])).contains(
            &CheckFailure::LineOverflow {
                axis: Axis::Row,
                line: 0,
                needed: 4,
                available: 3
            }
        ));
    }

    #[test]
    fn detects_sum_mismatch() {
        assert_eq!(
            check(&clues(&[&[1], &[1]], &[&[2], &[1]])),
            vec![CheckFailure::SumMismatch {
                rows_total: 2,
                columns_total: 3
            }]
        );
    }

    #[test]
    fn messages_use_one_based_lines() {
        let failure = CheckFailure::LineOverflow {
            axis: Axis::Column,
            line: 4,
            needed: 7,
            available: 5,
        };
        assert_eq!(
            failure.to_string(),
            "column 5: the clues need 7 cells but the line has 5"
        );
    }
}
