use nonogram_core::{Axis, ClueFile, ClueRef, Clues};

/// One clue cell after reading: its number, if any, and the confidence of
/// that reading.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellReading {
    pub number: Option<u32>,
    pub confidence: f32,
}

/// The indices of the cells that hold a number, in order. A cell read as `0`
/// holds none.
pub fn number_slots(cells: &[CellReading]) -> Vec<usize> {
    cells
        .iter()
        .enumerate()
        .filter(|(_, cell)| matches!(cell.number, Some(number) if number != 0))
        .map(|(index, _)| index)
        .collect()
}

/// Returns a line's clues in cell order and the indices of the doubtful ones.
///
/// Numbers are doubtful on their own when below `threshold`. If they don't
/// fill the line's last cells without a gap, or an empty cell is below
/// `threshold`, every number is doubtful. A line with no numbers is `0`,
/// doubtful as index `0` when the rule above applies.
pub fn assemble_line(cells: &[CellReading], threshold: f32) -> (Vec<u32>, Vec<usize>) {
    // A `0` is never a printed clue in a multi-cell line: treat it as a
    // doubtful empty cell.
    let cells: Vec<CellReading> = cells
        .iter()
        .map(|cell| match cell.number {
            Some(0) => CellReading {
                number: None,
                confidence: 0.0,
            },
            _ => *cell,
        })
        .collect();
    let numbers: Vec<u32> = number_slots(&cells)
        .into_iter()
        .filter_map(|slot| cells[slot].number)
        .collect();
    let count = numbers.len();
    let tail_start = cells.len() - count;
    let packed = cells[tail_start..].iter().all(|cell| cell.number.is_some())
        && cells[..tail_start].iter().all(|cell| cell.number.is_none());
    let unsure_gap = cells
        .iter()
        .any(|cell| cell.number.is_none() && cell.confidence < threshold);
    let line_doubtful = !packed || unsure_gap;

    let doubtful = if line_doubtful {
        if count == 0 {
            vec![0]
        } else {
            (0..count).collect()
        }
    } else {
        cells
            .iter()
            .filter_map(|cell| cell.number.map(|_| cell.confidence))
            .enumerate()
            .filter(|&(_, confidence)| confidence < threshold)
            .map(|(index, _)| index)
            .collect()
    };
    (numbers, doubtful)
}

/// Assembles every row and column into a clues file. `columns` and `rows`
/// hold one cell list per line.
pub fn assemble_clues(
    columns: &[Vec<CellReading>],
    rows: &[Vec<CellReading>],
    threshold: f32,
) -> ClueFile {
    let mut doubtful = Vec::new();
    let rows = assemble_axis(Axis::Row, rows, threshold, &mut doubtful);
    let columns = assemble_axis(Axis::Column, columns, threshold, &mut doubtful);
    ClueFile {
        clues: Clues { rows, columns },
        doubtful,
    }
}

fn assemble_axis(
    axis: Axis,
    lines: &[Vec<CellReading>],
    threshold: f32,
    doubtful: &mut Vec<ClueRef>,
) -> Vec<Vec<u32>> {
    lines
        .iter()
        .enumerate()
        .map(|(line, cells)| {
            let (numbers, indices) = assemble_line(cells, threshold);
            doubtful.extend(
                indices
                    .into_iter()
                    .map(|index| ClueRef { axis, line, index }),
            );
            numbers
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(number: u32, confidence: f32) -> CellReading {
        CellReading {
            number: Some(number),
            confidence,
        }
    }
    fn empty(confidence: f32) -> CellReading {
        CellReading {
            number: None,
            confidence,
        }
    }

    #[test]
    fn number_slots_skip_empty_and_zero_cells() {
        let cells = [empty(0.99), n(3, 0.99), n(0, 0.99), n(12, 0.5)];
        assert_eq!(number_slots(&cells), vec![1, 3]);
    }

    #[test]
    fn a_zero_reading_is_a_doubtful_empty_cell_never_a_number() {
        let cells = [n(3, 0.99), n(0, 0.99)];
        assert_eq!(assemble_line(&cells, 0.9), (vec![3], vec![0]));
        assert_eq!(assemble_line(&[n(0, 0.99)], 0.9), (vec![], vec![0]));
    }

    #[test]
    fn confident_numbers_at_the_end_are_not_doubtful() {
        let cells = [empty(0.99), n(2, 0.95), n(14, 0.97)];
        assert_eq!(assemble_line(&cells, 0.9), (vec![2, 14], vec![]));
    }

    #[test]
    fn a_low_confidence_number_is_doubtful() {
        let cells = [empty(0.99), n(2, 0.5), n(14, 0.97)];
        assert_eq!(assemble_line(&cells, 0.9), (vec![2, 14], vec![0]));
    }

    #[test]
    fn a_gap_between_numbers_makes_the_whole_line_doubtful() {
        let cells = [n(3, 0.99), empty(0.99), n(1, 0.99)];
        assert_eq!(assemble_line(&cells, 0.9), (vec![3, 1], vec![0, 1]));
    }

    #[test]
    fn an_empty_cell_after_the_numbers_makes_the_whole_line_doubtful() {
        let cells = [n(3, 0.99), n(1, 0.99), empty(0.99)];
        assert_eq!(assemble_line(&cells, 0.9), (vec![3, 1], vec![0, 1]));
    }

    #[test]
    fn a_doubtful_empty_cell_makes_the_whole_line_doubtful() {
        let cells = [empty(0.4), n(3, 0.99), n(1, 0.99)];
        assert_eq!(assemble_line(&cells, 0.9), (vec![3, 1], vec![0, 1]));
    }

    #[test]
    fn an_all_empty_line_is_zero() {
        assert_eq!(
            assemble_line(&[empty(0.99), empty(0.99)], 0.9),
            (vec![], vec![])
        );
    }

    #[test]
    fn a_doubtful_all_empty_line_is_zero_with_a_question_mark() {
        assert_eq!(
            assemble_line(&[empty(0.99), empty(0.3)], 0.9),
            (vec![], vec![0])
        );
    }

    #[test]
    fn assembles_a_clue_file() {
        let columns = vec![vec![empty(0.99), n(1, 0.99)], vec![n(1, 0.99), n(1, 0.5)]];
        let rows = vec![vec![n(2, 0.99)], vec![n(1, 0.99)]];
        let file = assemble_clues(&columns, &rows, 0.9);
        assert_eq!(file.clues.columns, vec![vec![1], vec![1, 1]]);
        assert_eq!(file.clues.rows, vec![vec![2], vec![1]]);
        assert_eq!(file.to_text(), "rows\n2\n1\ncolumns\n1\n1 1?\n");
    }
}
