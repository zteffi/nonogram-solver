//! Solves a single row or column: which cells every placement agrees on.

/// What's known about one cell of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineCell {
    Unknown,
    Filled,
    Empty,
}

/// `table[j][i]`: whether `cells[..i]` can hold exactly the first `j` blocks,
/// every other cell being empty.
fn prefix_table(clue: &[usize], cells: &[LineCell]) -> Vec<Vec<bool>> {
    let n = cells.len();
    let mut table = vec![vec![false; n + 1]; clue.len() + 1];
    table[0][0] = true;
    for i in 1..=n {
        table[0][i] = table[0][i - 1] && cells[i - 1] != LineCell::Filled;
    }
    for j in 1..=clue.len() {
        let len = clue[j - 1];
        for i in 1..=n {
            // Cell `i - 1` is empty, or it ends block `j`.
            let mut ok = table[j][i - 1] && cells[i - 1] != LineCell::Filled;
            if !ok && i >= len {
                let start = i - len;
                if cells[start..i].iter().all(|&c| c != LineCell::Empty) {
                    ok = if j == 1 {
                        table[0][start]
                    } else {
                        start >= 1
                            && cells[start - 1] != LineCell::Filled
                            && table[j - 1][start - 1]
                    };
                }
            }
            table[j][i] = ok;
        }
    }
    table
}

/// The cells every placement of `clue` that agrees with `cells` agrees on;
/// the others stay `Unknown`. Known cells come back unchanged. `None` when
/// no placement fits. An empty `clue` means the line has no filled cells.
pub fn solve_line(clue: &[u32], cells: &[LineCell]) -> Option<Vec<LineCell>> {
    let clue: Vec<usize> = clue
        .iter()
        .filter(|&&n| n > 0)
        .map(|&n| n as usize)
        .collect();
    let n = cells.len();
    let k = clue.len();

    let pre = prefix_table(&clue, cells);
    if !pre[k][n] {
        return None;
    }
    let reversed_clue: Vec<usize> = clue.iter().rev().copied().collect();
    let reversed_cells: Vec<LineCell> = cells.iter().rev().copied().collect();
    let rev = prefix_table(&reversed_clue, &reversed_cells);
    // Whether `cells[i..]` can hold exactly blocks `j..`, the rest empty.
    let suf = |j: usize, i: usize| rev[k - j][n - i];

    let mut can_empty = vec![false; n];
    for (c, can) in can_empty.iter_mut().enumerate() {
        *can = cells[c] != LineCell::Filled && (0..=k).any(|j| pre[j][c] && suf(j, c + 1));
    }

    // A difference array marks the cells each valid block placement covers.
    let mut cover = vec![0i32; n + 1];
    for (j, &len) in clue.iter().enumerate() {
        for start in 0..=n.saturating_sub(len) {
            let end = start + len;
            if end > n || cells[start..end].contains(&LineCell::Empty) {
                continue;
            }
            let left = if j == 0 {
                pre[0][start]
            } else {
                start >= 1 && cells[start - 1] != LineCell::Filled && pre[j][start - 1]
            };
            let right = if j + 1 == k {
                suf(k, end)
            } else {
                end < n && cells[end] != LineCell::Filled && suf(j + 1, end + 1)
            };
            if left && right {
                cover[start] += 1;
                cover[end] -= 1;
            }
        }
    }

    let mut open = 0;
    let solved = (0..n)
        .map(|c| {
            open += cover[c];
            match (open > 0, can_empty[c]) {
                (true, false) => LineCell::Filled,
                (false, true) => LineCell::Empty,
                _ => LineCell::Unknown,
            }
        })
        .collect();
    Some(solved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use LineCell::{Empty as E, Filled as F, Unknown as U};

    #[test]
    fn overlap_fills_the_middle() {
        assert_eq!(solve_line(&[3], &[U; 5]), Some(vec![U, U, F, U, U]));
    }

    #[test]
    fn an_empty_clue_empties_the_line() {
        assert_eq!(solve_line(&[], &[U; 3]), Some(vec![E, E, E]));
    }

    #[test]
    fn known_cells_narrow_the_placements() {
        assert_eq!(solve_line(&[1], &[F, U, U]), Some(vec![F, E, E]));
    }

    #[test]
    fn a_clue_that_fills_the_line_settles_every_cell() {
        assert_eq!(solve_line(&[2, 1], &[U; 4]), Some(vec![F, F, E, F]));
    }

    #[test]
    fn contradictions_return_none() {
        assert_eq!(solve_line(&[3], &[U; 2]), None);
        assert_eq!(solve_line(&[1], &[E, E]), None);
        assert_eq!(solve_line(&[], &[F]), None);
        assert_eq!(solve_line(&[1, 1], &[F, F, U]), None);
    }
}
