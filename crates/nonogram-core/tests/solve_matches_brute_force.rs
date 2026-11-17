//! Cross-checks `solve()` against an exact brute-force solver on small random
//! puzzles, including unsolvable and ambiguous clue sets. `nonogrid`'s own
//! search can stop early and miss solutions, but it rarely does on these
//! puzzles; the regression tests in `solve.rs` are the targeted guards for
//! those early stops. This covers general correctness of `solve()`.

use nonogram_core::{Clues, Solution, SolveOutcome, check, solve};

const CASES: usize = 10000;

/// xorshift64 with a fixed seed, so failures reproduce.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

type Grid = Vec<Vec<bool>>;

fn runs(cells: impl Iterator<Item = bool>) -> Vec<u32> {
    let mut out = Vec::new();
    let mut run = 0;
    for cell in cells {
        if cell {
            run += 1;
        } else if run > 0 {
            out.push(run);
            run = 0;
        }
    }
    if run > 0 {
        out.push(run);
    }
    out
}

fn clues_of(width: usize, height: usize, filled: impl Fn(usize, usize) -> bool) -> Clues {
    Clues {
        rows: (0..height)
            .map(|r| runs((0..width).map(|c| filled(r, c))))
            .collect(),
        columns: (0..width)
            .map(|c| runs((0..height).map(|r| filled(r, c))))
            .collect(),
    }
}

/// Every way to place `clue` in a line of `len` cells.
fn placements(clue: &[u32], len: usize) -> Vec<Vec<bool>> {
    fn go(clue: &[u32], line: &[bool], len: usize, out: &mut Vec<Vec<bool>>) {
        let Some((&block, rest)) = clue.split_first() else {
            let mut done = line.to_vec();
            done.resize(len, false);
            out.push(done);
            return;
        };
        let block = block as usize;
        let needed: usize = rest.iter().map(|&n| n as usize + 1).sum();
        let start = line.len();
        let Some(slack) = len.checked_sub(start + block + needed) else {
            return;
        };
        for pos in start..=start + slack {
            let mut next = line.to_vec();
            next.resize(pos, false);
            next.extend(std::iter::repeat_n(true, block));
            if !rest.is_empty() {
                next.push(false);
            }
            go(rest, &next, len, out);
        }
    }
    let mut out = Vec::new();
    go(clue, &[], len, &mut out);
    out
}

/// Whether a column's top `cells` can still grow into `clue`.
fn prefix_fits(cells: &[bool], clue: &[u32], height: usize) -> bool {
    let found = runs(cells.iter().copied());
    let open = cells.last() == Some(&true);
    for (i, &run) in found.iter().enumerate() {
        let is_open_run = open && i + 1 == found.len();
        match clue.get(i) {
            None => return false,
            Some(&want) if is_open_run && run > want => return false,
            Some(&want) if !is_open_run && run != want => return false,
            Some(_) => {}
        }
    }
    cells.len() < height || found == clue
}

/// Up to `cap` solutions of `clues`, found exhaustively.
fn brute_force(clues: &Clues, cap: usize) -> Vec<Grid> {
    struct Search<'a> {
        clues: &'a Clues,
        rows: Vec<Vec<Vec<bool>>>,
        cap: usize,
        found: Vec<Grid>,
    }

    fn go(search: &mut Search, grid: &mut Grid) {
        if search.found.len() >= search.cap {
            return;
        }
        let row = grid.len();
        if row == search.clues.height() {
            search.found.push(grid.clone());
            return;
        }
        for i in 0..search.rows[row].len() {
            grid.push(search.rows[row][i].clone());
            let fits = (0..search.clues.width()).all(|c| {
                let column: Vec<bool> = grid.iter().map(|line| line[c]).collect();
                prefix_fits(&column, &search.clues.columns[c], search.clues.height())
            });
            if fits {
                go(search, grid);
            }
            grid.pop();
        }
    }

    let rows = clues
        .rows
        .iter()
        .map(|clue| placements(clue, clues.width()))
        .collect();
    let mut search = Search {
        clues,
        rows,
        cap,
        found: Vec::new(),
    };
    go(&mut search, &mut Vec::new());
    search.found
}

fn grid_of(solution: &Solution) -> Grid {
    (0..solution.height())
        .map(|r| {
            (0..solution.width())
                .map(|c| solution.is_filled(r, c))
                .collect()
        })
        .collect()
}

fn satisfies(solution: &Solution, clues: &Clues) -> bool {
    clues_of(solution.width(), solution.height(), |r, c| {
        solution.is_filled(r, c)
    }) == *clues
}

fn verify(clues: &Clues) {
    let exact = brute_force(clues, 2);
    let got = solve(clues);
    let ok = match (&got, exact.as_slice()) {
        (SolveOutcome::NoSolution, []) => true,
        (SolveOutcome::Unique(s), [only]) => grid_of(s) == *only,
        (SolveOutcome::Multiple(a, b), [_, _]) => {
            a != b && satisfies(a, clues) && satisfies(b, clues)
        }
        _ => false,
    };
    assert!(
        ok,
        "solve() disagrees with brute force\nclues: {clues:?}\nsolve: {got:?}\nexact: {exact:?}"
    );
}

#[test]
fn solve_matches_brute_force() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for case in 0..CASES {
        let width = 2 + rng.below(7);
        let height = 2 + rng.below(3);
        let cells: Vec<bool> = (0..width * height).map(|_| rng.below(2) == 0).collect();
        let mut clues = clues_of(width, height, |r, c| cells[r * width + c]);
        verify(&clues);

        // Every other case also moves one unit from one clue number to
        // another on the same axis. The sums still match, so `check()` often
        // passes and the clues are often unsolvable.
        if case % 2 == 0 {
            let lines = if rng.below(2) == 0 {
                &mut clues.rows
            } else {
                &mut clues.columns
            };
            let numbers: Vec<(usize, usize)> = lines
                .iter()
                .enumerate()
                .flat_map(|(l, line)| (0..line.len()).map(move |n| (l, n)))
                .collect();
            if numbers.len() >= 2 {
                let (la, na) = numbers[rng.below(numbers.len())];
                let (lb, nb) = numbers[rng.below(numbers.len())];
                if (la, na) != (lb, nb) && lines[lb][nb] > 1 {
                    lines[la][na] += 1;
                    lines[lb][nb] -= 1;
                    if check(&clues).is_empty() {
                        verify(&clues);
                    }
                }
            }
        }
    }
}
