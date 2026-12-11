/// Places a line's clues into its `depth` cells, counted from the top or left.
///
/// Clues fill the last cells, because row clues are right-aligned and column
/// clues bottom-aligned. Cells before the first clue are `None`.
pub fn place_clues(clues: &[u32], depth: usize) -> Result<Vec<Option<u32>>, TooManyClues> {
    if clues.len() > depth {
        return Err(TooManyClues {
            count: clues.len(),
            depth,
        });
    }
    let mut cells = vec![None; depth - clues.len()];
    cells.extend(clues.iter().map(|&clue| Some(clue)));
    Ok(cells)
}

/// More clues than a line has cells.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{count} clues don't fit in {depth} cells")]
pub struct TooManyClues {
    pub count: usize,
    pub depth: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clues_fill_the_last_cells() {
        assert_eq!(
            place_clues(&[2, 5], 4),
            Ok(vec![None, None, Some(2), Some(5)])
        );
    }

    #[test]
    fn a_line_without_clues_leaves_every_cell_empty() {
        assert_eq!(place_clues(&[], 3), Ok(vec![None, None, None]));
    }

    #[test]
    fn a_full_strip_has_no_empty_cells() {
        assert_eq!(
            place_clues(&[1, 2, 3], 3),
            Ok(vec![Some(1), Some(2), Some(3)])
        );
    }

    #[test]
    fn refuses_more_clues_than_cells() {
        let err = place_clues(&[1, 1, 1], 2).unwrap_err();
        assert_eq!(err, TooManyClues { count: 3, depth: 2 });
        assert_eq!(err.to_string(), "3 clues don't fit in 2 cells");
    }
}
