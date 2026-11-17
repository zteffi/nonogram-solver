# Plan 1: Core and solver Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust workspace whose `nonogram solve-clues` command reads a clues file, checks it, and prints the unique solution or explains why there isn't one.

**Architecture:** The `nonogram-core` crate holds the shared types (`Axis`, `ClueRef`, `Clues`, `Solution`), the clues file format, the clue checks, and a wrapper around the `nonogrid` solver. The wrapper returns `Unique`, `NoSolution` or `Multiple`. The `nonogram-cli` crate builds the `nonogram` binary on top of it. Later plans add the vision, reader and facade crates beside these two, without changing them.

**Tech Stack:** Rust 2024 edition (tested with rustc 1.99.1), `nonogrid` 0.7.3 with default features off, `thiserror` 2, `clap` 4 with `derive`.

**Spec:** `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md`. This plan covers roadmap item 1.

---

## Before you start

- Run every command from the repository root, `nonogram-solver-ocr/`.
- `samples/` holds the user's original photos with GPS data in their EXIF. Never `git add` them. Task 1 git-ignores the folder.
- We prototyped every code block in this plan and checked it with `cargo test`, `cargo clippy --all-targets` and `cargo fmt --check`. If a step's output differs from the expected output, stop and investigate. Don't change the expected values to make a test pass.
- Why `nonogrid` has `default-features = false`: its defaults pull in `clap` 2, `env_logger`, `toml` and `serde` for its own binary. The library needs none of them, and they'd bloat the Android build.

## File structure

| Path | Responsibility |
|---|---|
| `Cargo.toml` | Workspace: members `crates/*`, shared package metadata and dependency versions |
| `.gitignore` | Ignores `target/` and `samples/` |
| `crates/nonogram-core/Cargo.toml` | Core crate manifest |
| `crates/nonogram-core/src/lib.rs` | Module list and public re-exports only |
| `crates/nonogram-core/src/clues.rs` | `Axis`, `ClueRef`, `Clues` |
| `crates/nonogram-core/src/solution.rs` | `Solution` and its ASCII rendering |
| `crates/nonogram-core/src/clue_file.rs` | `ClueFile` parsing and writing, `ClueFileError` |
| `crates/nonogram-core/src/checks.rs` | `check()` and `CheckFailure` |
| `crates/nonogram-core/src/solve.rs` | `solve()` and `SolveOutcome`, the only file that touches `nonogrid` |
| `crates/nonogram-core/tests/solve_matches_brute_force.rs` | Cross-checks `solve()` against a brute-force solver on random puzzles |
| `crates/nonogram-cli/Cargo.toml` | CLI crate manifest; the binary is named `nonogram` |
| `crates/nonogram-cli/src/main.rs` | Argument parsing and the `solve-clues` command |
| `crates/nonogram-cli/tests/solve_clues.rs` | Runs the real binary against fixtures |
| `fixtures/clues/*.txt` | Clue files used by the tests |

---

### Task 1: Repository and workspace

**Files:**
- Create: `.gitignore`
- Create: `Cargo.toml`
- Create: `crates/nonogram-core/Cargo.toml`
- Create: `crates/nonogram-core/src/lib.rs`

- [ ] **Step 1: Initialize git**

Run: `git init -b main`
Expected: `Initialized empty Git repository in .../nonogram-solver-ocr/.git/`

- [ ] **Step 2: Create `.gitignore`**

```gitignore
/target
# The original photos carry GPS data in their EXIF. Plan 2 commits stripped copies under fixtures/.
/samples/
```

- [ ] **Step 3: Create the workspace manifest `Cargo.toml`**

```toml
[workspace]
resolver = "3"
members = ["crates/*"]

[workspace.package]
edition = "2024"
license = "MIT"
publish = false

[workspace.dependencies]
nonogram-core = { path = "crates/nonogram-core" }
# solve.rs depends on how this version's search stops early.
nonogrid = { version = "=0.7.3", default-features = false }
thiserror = "2.0"
clap = { version = "4.6", features = ["derive"] }
```

- [ ] **Step 4: Create `crates/nonogram-core/Cargo.toml`**

```toml
[package]
name = "nonogram-core"
version = "0.1.0"
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
nonogrid.workspace = true
thiserror.workspace = true
```

- [ ] **Step 5: Create `crates/nonogram-core/src/lib.rs`**

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.
```

- [ ] **Step 6: Build and check the dependency tree**

Run: `cargo build && cargo tree -p nonogram-core --depth 1`
Expected: the build ends with `Finished`. The tree lists only `nonogrid v0.7.3` and `thiserror v2.x` under `nonogram-core v0.1.0`. If `clap v2` appears, `default-features = false` is missing.

- [ ] **Step 7: Commit**

```bash
git add .gitignore Cargo.toml Cargo.lock crates docs
git commit -m "chore: set up Cargo workspace with nonogram-core"
```

---

### Task 2: `Axis`, `ClueRef` and `Clues`

**Files:**
- Create: `crates/nonogram-core/src/clues.rs`
- Modify: `crates/nonogram-core/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-core/src/clues.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_and_line_lengths_follow_the_clue_lists() {
        let clues = Clues {
            rows: vec![vec![1], vec![], vec![2]],
            columns: vec![vec![1], vec![2]],
        };
        assert_eq!(clues.width(), 2);
        assert_eq!(clues.height(), 3);
        assert_eq!(clues.line_length(Axis::Row), 2);
        assert_eq!(clues.line_length(Axis::Column), 3);
        assert_eq!(clues.lines(Axis::Column), &[vec![1], vec![2]]);
    }

    #[test]
    fn axis_displays_in_lowercase() {
        assert_eq!(Axis::Row.to_string(), "row");
        assert_eq!(Axis::Column.to_string(), "column");
    }
}
```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod clues;
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-core clues::`
Expected: compilation fails because `Clues` and `Axis` don't exist yet, for example `cannot find struct, variant or union type `Clues` in this scope`.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-core/src/clues.rs`, above `#[cfg(test)]`:

```rust
use std::fmt;

/// The set of lines a clue belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    Row,
    Column,
}

impl fmt::Display for Axis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Axis::Row => "row",
            Axis::Column => "column",
        })
    }
}

/// Position of one clue number. `line` and `index` are 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClueRef {
    pub axis: Axis,
    pub line: usize,
    pub index: usize,
}

/// Row clues top to bottom, each read left to right, and column clues left
/// to right, each read top to bottom. A line with no filled cells has an
/// empty clue list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clues {
    pub rows: Vec<Vec<u32>>,
    pub columns: Vec<Vec<u32>>,
}

impl Clues {
    pub fn width(&self) -> usize {
        self.columns.len()
    }

    pub fn height(&self) -> usize {
        self.rows.len()
    }

    pub fn lines(&self, axis: Axis) -> &[Vec<u32>] {
        match axis {
            Axis::Row => &self.rows,
            Axis::Column => &self.columns,
        }
    }

    /// Number of cells in each line of `axis`: a row spans the full width.
    pub fn line_length(&self, axis: Axis) -> usize {
        match axis {
            Axis::Row => self.width(),
            Axis::Column => self.height(),
        }
    }
}

```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod clues;

pub use clues::{Axis, ClueRef, Clues};
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-core clues::`
Expected: `test result: ok. 2 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-core/src
git commit -m "feat(core): add Axis, ClueRef and Clues"
```

---

### Task 3: `Solution`

**Files:**
- Create: `crates/nonogram-core/src/solution.rs`
- Modify: `crates/nonogram-core/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-core/src/solution.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_stored_row_by_row() {
        let solution = Solution::new(3, 2, vec![true, false, false, false, false, true]);
        assert!(solution.is_filled(0, 0));
        assert!(solution.is_filled(1, 2));
        assert!(!solution.is_filled(0, 2));
    }

    #[test]
    fn ascii_marks_filled_cells_with_hash() {
        let solution = Solution::new(3, 2, vec![true, false, false, false, false, true]);
        assert_eq!(solution.to_ascii(), "#..\n..#\n");
    }

    #[test]
    #[should_panic(expected = "a 2x2 solution needs 4 cells")]
    fn rejects_wrong_cell_count() {
        let _ = Solution::new(2, 2, vec![true]);
    }
}
```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod clues;
mod solution;

pub use clues::{Axis, ClueRef, Clues};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-core solution::`
Expected: compilation fails because `Solution` doesn't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-core/src/solution.rs`, above `#[cfg(test)]`:

```rust
/// A solved grid. Cells are stored row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solution {
    width: usize,
    height: usize,
    filled: Vec<bool>,
}

impl Solution {
    /// Panics if `filled` doesn't hold exactly `width * height` cells.
    pub fn new(width: usize, height: usize, filled: Vec<bool>) -> Self {
        assert_eq!(
            filled.len(),
            width * height,
            "a {width}x{height} solution needs {} cells",
            width * height
        );
        Self {
            width,
            height,
            filled,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn is_filled(&self, row: usize, column: usize) -> bool {
        self.filled[row * self.width + column]
    }

    /// One text line per row: `#` for a filled cell, `.` for an empty one.
    pub fn to_ascii(&self) -> String {
        let mut out = String::with_capacity((self.width + 1) * self.height);
        for row in 0..self.height {
            for column in 0..self.width {
                out.push(if self.is_filled(row, column) {
                    '#'
                } else {
                    '.'
                });
            }
            out.push('\n');
        }
        out
    }
}

```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod clues;
mod solution;

pub use clues::{Axis, ClueRef, Clues};
pub use solution::Solution;
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-core solution::`
Expected: `test result: ok. 3 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-core/src
git commit -m "feat(core): add Solution with ASCII rendering"
```

---

### Task 4: Parse clues files

The format, which the module doc comment below also records:

```text
# Anything after `#` is a comment. Blank lines are ignored.
rows
3
1 1
0
columns
2
1?
```

Each line holds one row's or column's clues. `0` alone means an empty line. A trailing `?` marks a doubtful number. The reader writes `?` in Plan 4, and you remove it once you've checked the number.

**Files:**
- Create: `crates/nonogram-core/src/clue_file.rs`
- Modify: `crates/nonogram-core/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-core/src/clue_file.rs`:

```rust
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
```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod clue_file;
mod clues;
mod solution;

pub use clues::{Axis, ClueRef, Clues};
pub use solution::Solution;
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-core clue_file::`
Expected: compilation fails because `ClueFile` and `ClueFileError` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-core/src/clue_file.rs`, above `#[cfg(test)]`:

```rust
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

```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod clue_file;
mod clues;
mod solution;

pub use clue_file::{ClueFile, ClueFileError};
pub use clues::{Axis, ClueRef, Clues};
pub use solution::Solution;
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-core clue_file::`
Expected: `test result: ok. 7 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-core/src
git commit -m "feat(core): parse clues files"
```

---

### Task 5: Write clues files

**Files:**
- Modify: `crates/nonogram-core/src/clue_file.rs`

- [ ] **Step 1: Write the failing test**

In `crates/nonogram-core/src/clue_file.rs`, add this test inside `mod tests`, after `records_doubtful_numbers`:

```rust
    #[test]
    fn to_text_round_trips() {
        let file = ClueFile::parse(SMALL).unwrap();
        let text = file.to_text();
        assert_eq!(text, "rows\n2\n0\n1 1?\ncolumns\n2?\n1\n");
        assert_eq!(ClueFile::parse(&text).unwrap(), file);
    }
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p nonogram-core clue_file::`
Expected: compilation fails with `no method named `to_text` found for struct `ClueFile``.

- [ ] **Step 3: Write the implementation**

In `crates/nonogram-core/src/clue_file.rs`, add these two methods inside `impl ClueFile`, after `parse`:

```rust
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
```

An empty line is written as `0`. If it's marked doubtful at index 0, it's written as `0?`.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-core clue_file::`
Expected: `test result: ok. 8 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-core/src/clue_file.rs
git commit -m "feat(core): write clues files"
```

---

### Task 6: Clue checks

Four checks catch misread clues before the solver runs:

- both axes are non-empty;
- no clue is 0;
- each line's clues fit its length (the sum of the clues plus one gap between each pair);
- row clues and column clues fill the same number of cells.

**Files:**
- Create: `crates/nonogram-core/src/checks.rs`
- Modify: `crates/nonogram-core/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-core/src/checks.rs`:

```rust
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
```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod checks;
mod clue_file;
mod clues;
mod solution;

pub use clue_file::{ClueFile, ClueFileError};
pub use clues::{Axis, ClueRef, Clues};
pub use solution::Solution;
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-core checks::`
Expected: compilation fails because `check`, `CheckFailure` and `Clues` aren't in scope.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-core/src/checks.rs`, above `#[cfg(test)]`:

```rust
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

```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod checks;
mod clue_file;
mod clues;
mod solution;

pub use checks::{CheckFailure, check};
pub use clue_file::{ClueFile, ClueFileError};
pub use clues::{Axis, ClueRef, Clues};
pub use solution::Solution;
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-core checks::`
Expected: `test result: ok. 6 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-core/src
git commit -m "feat(core): add clue checks"
```

---

### Task 7: Solver wrapper

`solve.rs` is the only file that touches `nonogrid`. Facts about the `nonogrid` 0.7.3 API (verified against its source) that the code relies on:

- `nonogrid::solve::<B, S, P>(board, max_solutions, timeout, max_depth)` returns `Result<Option<backtracking::Solver>, String>`.
  - `Err` means the clues contradict each other.
  - `Ok(None)` means line propagation alone solved the board.
  - `Ok(Some(search))` means probing or backtracking ran. In that case, `search.solutions` holds up to `max_solutions` distinct solutions. The search isn't exhaustive: it can return with unknown cells left and no solutions, or with one solution while more exist. Whatever it leaves on the board is proven.
- `solve` therefore branches on an unknown cell (black, then white) and re-runs the search until it has 2 solutions or has covered every branch.
- `Board::with_descriptions_and_palette(rows, columns, None)` builds a black-and-white board. The plain `with_descriptions` is test-only inside `nonogrid`.
- `RcBoard::new` wraps the board in `nonogrid`'s shared-mutable pointer. `Board::make_snapshot()` returns the cells row by row.
- `Description::new` silently drops zeros, so `solve` must run `check` first to keep a `0` clue from passing as a valid puzzle.

**Files:**
- Create: `crates/nonogram-core/src/solve.rs`
- Modify: `crates/nonogram-core/src/lib.rs`
- Create: `crates/nonogram-core/tests/solve_matches_brute_force.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-core/src/solve.rs`:

```rust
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
```

Replace `crates/nonogram-core/src/lib.rs` with:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod checks;
mod clue_file;
mod clues;
mod solution;
mod solve;

pub use checks::{CheckFailure, check};
pub use clue_file::{ClueFile, ClueFileError};
pub use clues::{Axis, ClueRef, Clues};
pub use solution::Solution;
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-core solve::`
Expected: compilation fails because `solve`, `SolveOutcome` and `Clues` aren't in scope.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-core/src/solve.rs`, above `#[cfg(test)]`:

```rust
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

```

Replace `crates/nonogram-core/src/lib.rs` with the final version:

```rust
//! Clues, solutions, the clues file format, clue checks and the solver.

mod checks;
mod clue_file;
mod clues;
mod solution;
mod solve;

pub use checks::{CheckFailure, check};
pub use clue_file::{ClueFile, ClueFileError};
pub use clues::{Axis, ClueRef, Clues};
pub use solution::Solution;
pub use solve::{SolveOutcome, solve};
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-core`
Expected: `test result: ok. 27 passed; 0 failed`. That's every core test: clues 2, solution 3, clue_file 8, checks 6, solve 8.

- [ ] **Step 5: Add the brute-force cross-check**

`nonogrid`'s own search can stop early, so this integration test compares `solve()` with an exact solver on random puzzles. It uses only the public API, so it doesn't change the `27 passed` lib count above.

Create `crates/nonogram-core/tests/solve_matches_brute_force.rs`:

```rust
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
```

Run: `cargo test -p nonogram-core --test solve_matches_brute_force`
Expected: `test result: ok. 1 passed; 0 failed`.

- [ ] **Step 6: Commit**

```bash
git add crates/nonogram-core/src crates/nonogram-core/tests
git commit -m "feat(core): wrap nonogrid as solve() with uniqueness detection"
```

---

### Task 8: `nonogram solve-clues`

The command reads a clues file and prints the grid. Its exit codes come from the spec:

| Code | Meaning |
|---|---|
| 0 | Unique solution, printed to stdout |
| 1 | Can't read or parse the file |
| 2 | Usage error (from clap) |
| 3 | A check failed |
| 4 | No solution |
| 5 | More than one solution; two of them are printed |

**Files:**
- Create: `crates/nonogram-cli/Cargo.toml`
- Create: `crates/nonogram-cli/src/main.rs`
- Create: `crates/nonogram-cli/tests/solve_clues.rs`
- Create: `fixtures/clues/letter-a-5x5.txt`
- Create: `fixtures/clues/ambiguous-2x2.txt`
- Create: `fixtures/clues/sum-mismatch.txt`

- [ ] **Step 1: Create the crate manifest and a stub binary**

Create `crates/nonogram-cli/Cargo.toml`:

```toml
[package]
name = "nonogram-cli"
version = "0.1.0"
edition.workspace = true
license.workspace = true
publish.workspace = true

[[bin]]
name = "nonogram"
path = "src/main.rs"

[dependencies]
nonogram-core.workspace = true
clap.workspace = true
```

Create `crates/nonogram-cli/src/main.rs` with an empty `main`, so the tests compile and fail on behavior:

```rust
fn main() {}
```

- [ ] **Step 2: Create the fixtures**

Create `fixtures/clues/letter-a-5x5.txt`:

```text
# The letter A.
rows
3
1 1
5
1 1
1 1
columns
4
1 1
1 1
1 1
4
```

Create `fixtures/clues/ambiguous-2x2.txt`:

```text
# Both diagonals fit.
rows
1
1
columns
1
1
```

Create `fixtures/clues/sum-mismatch.txt`:

```text
# Rows fill 2 cells, columns fill 3.
rows
1
1
columns
2
1
```

- [ ] **Step 3: Write the failing integration tests**

Create `crates/nonogram-cli/tests/solve_clues.rs`:

```rust
use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/clues");

fn run(fixture: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .args(["solve-clues", &format!("{FIXTURES}/{fixture}")])
        .output()
        .expect("the nonogram binary runs")
}

#[test]
fn prints_the_grid_of_a_unique_puzzle() {
    let output = run("letter-a-5x5.txt");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        ".###.\n#...#\n#####\n#...#\n#...#\n"
    );
}

#[test]
fn exits_5_for_an_ambiguous_puzzle() {
    let output = run("ambiguous-2x2.txt");
    assert_eq!(output.status.code(), Some(5));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("more than one solution")
    );
}

#[test]
fn exits_3_when_checks_fail() {
    let output = run("sum-mismatch.txt");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("row clues fill 2 cells but column clues fill 3")
    );
}

#[test]
fn exits_1_for_a_missing_file() {
    let output = run("does-not-exist.txt");
    assert_eq!(output.status.code(), Some(1));
}
```

- [ ] **Step 4: Run the tests to verify they fail**

Run: `cargo test -p nonogram-cli`
Expected: `test result: FAILED. 0 passed; 4 failed`. The stub exits 0 with no output, so every assertion on exit codes and output fails.

- [ ] **Step 5: Write the implementation**

Replace `crates/nonogram-cli/src/main.rs` with:

```rust
use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use nonogram_core::{ClueFile, SolveOutcome, check, solve};

/// Exit codes, so scripts can tell failures apart. clap uses 2 for usage errors.
const EXIT_BAD_INPUT: u8 = 1;
const EXIT_CHECK_FAILED: u8 = 3;
const EXIT_NO_SOLUTION: u8 = 4;
const EXIT_MULTIPLE: u8 = 5;

#[derive(Parser)]
#[command(name = "nonogram", version, about = "Solve nonograms from photos")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Solve a puzzle from a clues file and print the grid.
    SolveClues {
        /// Path to the clues file.
        path: PathBuf,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::SolveClues { path } => solve_clues(&path),
    }
}

fn solve_clues(path: &Path) -> ExitCode {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("error: can't read {}: {err}", path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    let file = match ClueFile::parse(&text) {
        Ok(file) => file,
        Err(err) => {
            eprintln!("error: {}: {err}", path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    if !file.doubtful.is_empty() {
        eprintln!(
            "warning: {} clue(s) still marked with `?`",
            file.doubtful.len()
        );
    }

    let failures = check(&file.clues);
    if !failures.is_empty() {
        for failure in &failures {
            eprintln!("check failed: {failure}");
        }
        return ExitCode::from(EXIT_CHECK_FAILED);
    }

    match solve(&file.clues) {
        SolveOutcome::Unique(solution) => {
            print!("{}", solution.to_ascii());
            ExitCode::SUCCESS
        }
        SolveOutcome::NoSolution => {
            eprintln!("no solution: at least one clue is wrong");
            ExitCode::from(EXIT_NO_SOLUTION)
        }
        SolveOutcome::Multiple(first, second) => {
            eprintln!("more than one solution: at least one clue is wrong");
            print!("{}\n{}", first.to_ascii(), second.to_ascii());
            ExitCode::from(EXIT_MULTIPLE)
        }
    }
}
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p nonogram-cli`
Expected: `test result: ok. 4 passed; 0 failed`

- [ ] **Step 7: Try it by hand**

Run: `cargo run --quiet -- solve-clues fixtures/clues/letter-a-5x5.txt; echo "exit=$?"`
Expected:

```text
.###.
#...#
#####
#...#
#...#
exit=0
```

- [ ] **Step 8: Commit**

```bash
git add Cargo.lock crates/nonogram-cli fixtures/clues
git commit -m "feat(cli): add nonogram solve-clues"
```

---

### Task 9: Real puzzle regression test

This fixture is puzzle 1 (20×20) from `samples/PXL_20260204_151818094.MP.jpg`, transcribed by hand. Both clue strips add up to 174 cells, and the solver finds exactly one solution, which confirms the transcription. It's also the first labeled photo for the Plan 3 training bootstrap.

**Files:**
- Create: `fixtures/clues/booklet-puzzle-01.txt`
- Create: `fixtures/clues/booklet-puzzle-01.solution.txt`
- Modify: `crates/nonogram-cli/tests/solve_clues.rs`

- [ ] **Step 1: Create the clues fixture**

Create `fixtures/clues/booklet-puzzle-01.txt`:

```text
# Puzzle 1 (20x20), transcribed from samples/PXL_20260204_151818094.MP.jpg.
rows
1 1
3 2 2
5 2
4 5
3 3 1
2 1 4 1
2 1 8
4 1 6
2 4 1
1 1 4 2
4 2 1 1
1 4 1 4
1 1 3 1 1
2 7
5 1 1
1 6 1 2 2
2 2 1 3 2
3 1 3 2 1
1 3 2 5
6 5 2
columns
1 2 2
4 2 2
2 5 2
1 3 2 4 1
3 1 5 3 2
4 1 1 2 2
4 1 1 1 2
4 7 3 1
3 1 2 2 1 1
4 1 2 2
11 1 4
7 3 2
1 2 1 1 2 1
5 1 1 3 1
2 5 2
2 2
1 1 3
1 2
1 2
2 1
```

- [ ] **Step 2: Create the expected solution**

Create `fixtures/clues/booklet-puzzle-01.solution.txt` with exactly these 20 lines, each ending in a newline:

```text
........#.#.........
...###.##.##........
....#####.##........
....####.#####......
.....###.###.#......
...##.#.####.#......
..##...#.########...
.####..#..######....
##..####..#.........
.#..#..####..##.....
.####..##.#...#.....
#.####.#...####.....
#.#...###..#..#.....
.##.....#######.....
.#####...#...#......
#..######.#.##..##..
##.##..#..###.....##
.###...#.###....##.#
..#.###..##...#####.
...######...#####.##
```

- [ ] **Step 3: Add the regression test**

Append this test to `crates/nonogram-cli/tests/solve_clues.rs`:

```rust

#[test]
fn solves_a_real_booklet_puzzle() {
    let output = run("booklet-puzzle-01.txt");
    assert_eq!(output.status.code(), Some(0));
    let expected =
        std::fs::read_to_string(format!("{FIXTURES}/booklet-puzzle-01.solution.txt")).unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
```

- [ ] **Step 4: Run the test**

Run: `cargo test -p nonogram-cli solves_a_real_booklet_puzzle`
Expected: `test result: ok. 1 passed; 0 failed`. This test guards behavior that already works, so it passes straight away. If it fails with exit code 4 or 5, a clue was mistyped. Compare the fixture with Step 1 line by line.

- [ ] **Step 5: Commit**

```bash
git add fixtures/clues/booklet-puzzle-01.txt fixtures/clues/booklet-puzzle-01.solution.txt crates/nonogram-cli/tests/solve_clues.rs
git commit -m "test: add real booklet puzzle 1 as a solver regression test"
```

---

### Task 10: Final verification

**Files:** none changed, unless a check below fails.

- [ ] **Step 1: Check formatting**

Run: `cargo fmt --check`
Expected: no output, exit code 0.

- [ ] **Step 2: Run clippy with warnings as errors**

Run: `cargo clippy --all-targets -- -D warnings`
Expected: ends with `Finished`, with no warnings.

- [ ] **Step 3: Run the whole test suite**

Run: `cargo test`
Expected: `nonogram-core` reports `27 passed` for its unit tests and `1 passed` for `solve_matches_brute_force`, `nonogram-cli` reports `5 passed`, and nothing fails.

- [ ] **Step 4: Confirm no photos are tracked**

Run: `git ls-files | grep -i -E '\.(jpe?g|png)$' || echo "no images tracked"`
Expected: `no images tracked`

- [ ] **Step 5: Commit any fixes**

If Steps 1–3 required changes, commit them:

```bash
git add -u
git commit -m "chore: fix formatting and lints"
```

Otherwise there's nothing to commit, and Plan 1 is complete.
