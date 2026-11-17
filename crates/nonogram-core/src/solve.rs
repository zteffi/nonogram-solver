use nonogrid::{BinaryBlock, BinaryColor, Board, Description, FullProbe, LineSolver, RcBoard};

use crate::{Clues, Solution, check};

/// Enough to tell unique from ambiguous.
const MAX_SOLUTIONS: usize = 2;

/// Result of solving a puzzle. Printed puzzles have exactly one solution,
/// so `NoSolution` and `Multiple` both point at a misread clue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolveOutcome {
    Unique(Solution),
    NoSolution,
    /// Two of the solutions, in no particular order; there may be more.
    Multiple(Solution, Solution),
}

/// Solves `clues`, stopping as soon as a second solution turns up.
/// Clues that fail [`check`] return `NoSolution` without running the solver.
pub fn solve(clues: &Clues) -> SolveOutcome {
    if !check(clues).is_empty() {
        return SolveOutcome::NoSolution;
    }

    let board = Board::with_descriptions_and_palette(
        descriptions(&clues.rows),
        descriptions(&clues.columns),
        None,
    );
    let mut found = Vec::new();
    collect_solutions(board, &mut found);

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
    match found.as_slice() {
        [] => SolveOutcome::NoSolution,
        [only] => SolveOutcome::Unique(to_solution(only)),
        [first, second, ..] => SolveOutcome::Multiple(to_solution(first), to_solution(second)),
    }
}

/// Adds distinct solutions of `board` to `out` until it holds `MAX_SOLUTIONS`.
///
/// `nonogrid`'s search can stop early with unknown cells left, and with fewer
/// solutions than exist. Whatever it leaves on the board is proven, so when
/// cells remain unknown this branches on one of them and searches each side.
fn collect_solutions(board: Board<BinaryBlock>, out: &mut Vec<Vec<BinaryColor>>) {
    fn push(out: &mut Vec<Vec<BinaryColor>>, cells: Vec<BinaryColor>) {
        if !out.contains(&cells) {
            out.push(cells);
        }
    }

    let shared = RcBoard::new(board);
    match nonogrid::solve::<_, LineSolver<_>, FullProbe<_>>(
        RcBoard::clone(&shared),
        Some(MAX_SOLUTIONS),
        None,
        None,
    ) {
        // This board, with any cells forced by branching, has no solution.
        Err(_) => {}
        // Line propagation alone finished the board.
        Ok(None) => push(out, shared.read().make_snapshot()),
        Ok(Some(search)) => {
            for cells in search.solutions {
                push(out, cells);
            }
            if out.len() >= MAX_SOLUTIONS {
                return;
            }
            let board = shared.read();
            if board.is_solved_full() {
                push(out, board.make_snapshot());
                return;
            }
            let point = board
                .unsolved_cells()
                .next()
                .expect("an unsolved board has unknown cells");
            for color in [BinaryColor::Black, BinaryColor::White] {
                let child = RcBoard::new(board.clone());
                Board::set_color_with_callback(&child, &point, &color);
                let child = child.read().clone();
                collect_solutions(child, out);
                if out.len() >= MAX_SOLUTIONS {
                    return;
                }
            }
        }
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

    #[test]
    fn solves_by_line_propagation_alone() {
        let SolveOutcome::Unique(solution) = solve(&clues(&[&[2], &[1]], &[&[2], &[1]])) else {
            panic!("expected a unique solution");
        };
        assert_eq!(solution.to_ascii(), "##\n#.\n");
    }

    // nonogrid's own search stops early on the next three puzzles.

    #[test]
    fn finds_both_solutions_when_the_search_stops_early() {
        let SolveOutcome::Multiple(first, second) = solve(&clues(
            &[&[2, 1], &[1, 1, 1]],
            &[&[1], &[1], &[1], &[], &[1], &[1], &[1]],
        )) else {
            panic!("expected multiple solutions");
        };
        let mut both = [first.to_ascii(), second.to_ascii()];
        both.sort();
        assert_eq!(
            both,
            [
                "##...#.\n..#.#.#\n".to_string(),
                ".##..#.\n#...#.#\n".to_string()
            ]
        );
    }

    #[test]
    fn finds_a_unique_solution_the_search_misses() {
        let puzzle = clues(
            &[
                &[1, 1, 2],
                &[1, 1, 1],
                &[1],
                &[1, 1],
                &[2, 2],
                &[1, 1, 2],
                &[1, 1, 1],
                &[2, 2],
                &[1, 2],
            ],
            &[
                &[2, 1, 1, 1],
                &[2],
                &[1, 2],
                &[2, 1],
                &[2, 2],
                &[1, 1, 1, 1],
                &[],
                &[1],
                &[2, 1],
                &[2, 1],
            ],
        );
        let SolveOutcome::Unique(solution) = solve(&puzzle) else {
            panic!("expected a unique solution");
        };
        assert_eq!(
            solution.to_ascii(),
            "#.#.##....\n#...#..#..\n.....#....\n#...#.....\n....##..##\n\
             #..#....##\n.#.#.#....\n.##.....##\n#.##......\n"
        );
    }

    #[test]
    fn finds_a_second_solution_the_search_misses() {
        let puzzle = clues(
            &[
                &[1, 1, 1],
                &[2, 1],
                &[2, 2, 2, 1],
                &[2, 1],
                &[1, 2, 1, 1, 1],
                &[1, 2],
                &[2, 2],
                &[2, 2],
                &[1, 2, 1],
                &[2, 2, 1],
            ],
            &[
                &[1, 1],
                &[2],
                &[3, 1, 1],
                &[1, 3],
                &[3, 1, 1],
                &[1, 1, 1],
                &[3, 1],
                &[1, 2, 2],
                &[2, 1],
                &[1],
                &[1, 2, 1],
                &[1, 3],
            ],
        );
        let SolveOutcome::Multiple(first, second) = solve(&puzzle) else {
            panic!("expected multiple solutions");
        };
        let mut both = [first.to_ascii(), second.to_ascii()];
        both.sort();
        assert_eq!(
            both,
            [
                "#...#.....#.\n...##...#...\n.##.##.##.#.\n.##.......#.\n#.##..#..#.#\n\
                 ...#..##....\n..##..##....\n....##....##\n..#...##...#\n....##.##..#\n"
                    .to_string(),
                "..#.#..#....\n.##.#.......\n.##.##.##..#\n.......##.#.\n#..##.#..#.#\n\
                 ......#...##\n.....##...##\n..##...##...\n#..##..#....\n..##.##...#.\n"
                    .to_string(),
            ]
        );
    }
}
