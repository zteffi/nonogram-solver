//! Cross-checks `solve_line()` against an exact brute-force enumeration of
//! every filling of short lines, with known cells that sometimes contradict
//! the clue.

use nonogram_core::{LineCell, solve_line};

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

fn runs(cells: &[bool]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut run = 0;
    for &cell in cells {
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

fn brute_force(clue: &[u32], cells: &[LineCell]) -> Option<Vec<LineCell>> {
    let n = cells.len();
    let mut common: Option<Vec<LineCell>> = None;
    for bits in 0u32..(1 << n) {
        let filling: Vec<bool> = (0..n).map(|i| bits >> i & 1 == 1).collect();
        let agrees = filling.iter().zip(cells).all(|(&f, &c)| match c {
            LineCell::Unknown => true,
            LineCell::Filled => f,
            LineCell::Empty => !f,
        });
        if !agrees || runs(&filling) != clue {
            continue;
        }
        let this = filling
            .iter()
            .map(|&f| if f { LineCell::Filled } else { LineCell::Empty });
        common = Some(match common {
            None => this.collect(),
            Some(prev) => prev
                .into_iter()
                .zip(this)
                .map(|(a, b)| if a == b { a } else { LineCell::Unknown })
                .collect(),
        });
    }
    common
}

#[test]
fn solve_line_matches_brute_force() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..CASES {
        let len = 1 + rng.below(10);
        let filling: Vec<bool> = (0..len).map(|_| rng.below(2) == 0).collect();
        let clue = runs(&filling);
        // Mostly unknown, some known cells, some of them from a different
        // random filling, so the cells sometimes contradict the clue.
        let from_clue = rng.below(2) == 0;
        let cells: Vec<LineCell> = (0..len)
            .map(|i| match rng.below(3) {
                0 => {
                    let filled = if from_clue {
                        filling[i]
                    } else {
                        rng.below(2) == 0
                    };
                    if filled {
                        LineCell::Filled
                    } else {
                        LineCell::Empty
                    }
                }
                _ => LineCell::Unknown,
            })
            .collect();
        assert_eq!(
            solve_line(&clue, &cells),
            brute_force(&clue, &cells),
            "clue: {clue:?}\ncells: {cells:?}"
        );
    }
}
