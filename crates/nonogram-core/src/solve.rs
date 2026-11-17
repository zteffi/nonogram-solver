use nonogrid::{BinaryBlock, BinaryColor, Board, Description, FullProbe, LineSolver, RcBoard};

use crate::{Clues, Solution, check};

/// Result of solving a puzzle. Printed puzzles have exactly one solution,
/// so `NoSolution` and `Multiple` both point at a misread clue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolveOutcome {
    Unique(Solution),
    NoSolution,
    /// Two of the solutions; there may be more.
    Multiple(Solution, Solution),
}

/// Solves `clues`, stopping as soon as a second solution turns up.
/// Clues that fail [`check`] return `NoSolution` without running the solver.
pub fn solve(clues: &Clues) -> SolveOutcome {
    if !check(clues).is_empty() {
        return SolveOutcome::NoSolution;
    }

    let board = RcBoard::new(Board::with_descriptions_and_palette(
        descriptions(&clues.rows),
        descriptions(&clues.columns),
        None,
    ));
    let to_solution = |cells: &[BinaryColor]| {
        Solution::new(
            clues.width(),
            clues.height(),
            cells
                .iter()
                .map(|&cell| cell == BinaryColor::Black)
                .collect(),
        )
    };

    match nonogrid::solve::<_, LineSolver<_>, FullProbe<_>>(
        RcBoard::clone(&board),
        Some(2),
        None,
        None,
    ) {
        Err(_) => SolveOutcome::NoSolution,
        // Line propagation alone finished the board.
        Ok(None) => SolveOutcome::Unique(to_solution(&board.read().make_snapshot())),
        Ok(Some(search)) => match search.solutions.as_slice() {
            // Probing finished the board before any guessing.
            [] if board.read().is_solved_full() => {
                SolveOutcome::Unique(to_solution(&board.read().make_snapshot()))
            }
            [] => SolveOutcome::NoSolution,
            [only] => SolveOutcome::Unique(to_solution(only)),
            [first, second, ..] => SolveOutcome::Multiple(to_solution(first), to_solution(second)),
        },
    }
}

fn descriptions(lines: &[Vec<u32>]) -> Vec<Description<BinaryBlock>> {
    lines
        .iter()
        .map(|numbers| Description::new(numbers.iter().map(|&n| BinaryBlock(n as usize)).collect()))
        .collect()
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
    fn solves_a_unique_puzzle() {
        // The letter A.
        let a = clues(
            &[&[3], &[1, 1], &[5], &[1, 1], &[1, 1]],
            &[&[4], &[1, 1], &[1, 1], &[1, 1], &[4]],
        );
        let SolveOutcome::Unique(solution) = solve(&a) else {
            panic!("expected a unique solution");
        };
        assert_eq!(solution.to_ascii(), ".###.\n#...#\n#####\n#...#\n#...#\n");
    }

    #[test]
    fn reports_two_solutions_for_an_ambiguous_puzzle() {
        // Both diagonals of a 2x2 grid fit.
        let SolveOutcome::Multiple(first, second) = solve(&clues(&[&[1], &[1]], &[&[1], &[1]]))
        else {
            panic!("expected multiple solutions");
        };
        assert_ne!(first, second);
        let mut both = [first.to_ascii(), second.to_ascii()];
        both.sort();
        assert_eq!(both, ["#.\n.#\n".to_string(), ".#\n#.\n".to_string()]);
    }

    #[test]
    fn reports_no_solution_for_contradictory_clues() {
        // The full top row needs column 1 filled, but column 1's clue is 0.
        assert_eq!(
            solve(&clues(&[&[2], &[]], &[&[], &[2]])),
            SolveOutcome::NoSolution
        );
    }

    #[test]
    fn reports_no_solution_when_checks_fail() {
        assert_eq!(solve(&clues(&[&[1]], &[&[2]])), SolveOutcome::NoSolution);
    }
}
