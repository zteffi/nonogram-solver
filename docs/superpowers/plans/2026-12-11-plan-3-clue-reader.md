# Plan 3: Clue reader Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Read every clue cell of a detected puzzle into a number with a confidence score, using a small CNN trained in Python and run in Rust with `tract`, and print the result as a draft clues file.

**Architecture:** `nonogram export-crops` pairs each fixture photo's clue-cell patches with its typed clues file and writes a labeled dataset. A Python pipeline in `training/` cuts digit glyphs out of those crops to synthesize extra two-digit patches, trains a two-head CNN, measures accuracy by holding out each photo in turn, and exports the final model to `models/clue-reader.onnx`. The new `nonogram-reader` crate runs that model with `tract`, assembles each line's cells into clues with `?` marks, and `nonogram read-clues` prints the draft clues file.

**Tech Stack:** Rust 2024 edition, `tract-onnx` 0.23, `image` 0.25, `thiserror` 2, `clap` 4. Python 3.12 or later through `uv`, CPU-only `torch` and `torchvision` from PyTorch's CPU wheel index, `onnx` and `onnxscript` for the export, `numpy`, `pillow`, `pytest`.

**Spec:** `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md`. This plan covers roadmap item 3. The spec's "Reading clues" and "Training data" sections were reviewed for this plan on 2026-12-11.

## Global Constraints

- Everything that ships is pure Rust and builds for Android with `cargo-ndk`. Python lives only in `training/` and never ships.
- The model is under 300 KB, committed as `models/clue-reader.onnx`. `nonogram-reader` receives it as bytes.
- Model input `patch`: float32 `[1, 1, 32, 32]`, pixel value ÷ 255. Outputs, as probabilities: `tens` `[1, 6]` (0 = none, `k` = digit `k`) and `units` `[1, 11]` (0 = blank, `k + 1` = digit `k`).
- Confidence is the product of the two heads' top probabilities. Tens without units reads as the tens digit alone, with confidence 0.
- The doubt threshold defaults to 0.9 until Task 7 tunes it.
- Split training and validation data by photo, never by crop.
- Dataset: `dataset/<photo-stem>/` holds 32×32 PNGs and a `labels.csv` with header `path,label`; `label` is the number or `-` for an empty cell.
- Exit codes: 0 success, 1 bad input, 2 usage error (clap).
- Never `git add` anything under `samples/`. New photos get GPS stripped with `exiftool -gps:all= -overwrite_original` before they're committed.

## Review Focus

1. **A clues file for the wrong photo:** `export-crops` must refuse when the clues file's size differs from the detected grid, and write nothing. Tested in Task 3.
2. **A line with more clues than its strip has cells**, usually a typo: `export-crops` must name the line and refuse. Tested in Task 3.
3. **Rerunning `export-crops` after fixing a clues file:** stale patches from the earlier run must not stay in the photo's folder. Tested in Task 3.
4. **A held-out photo's glyphs leaking into synthesis:** the accuracy report must build each fold's glyph bank from the training photos only, or it overstates accuracy. Tested in Task 7.
5. **A missing or corrupt model file:** `ClueReader::new` must return `ModelLoadError`, not panic. Tested in Task 8.

---

## Before you start

- Run Rust commands from the repository root, `nonogram-solver-ocr/`, and Python commands from `training/` with `uv run`.
- Install `uv` before Task 4. No GPU is needed: the model is tiny, and a full training run takes minutes on a CPU.
- Tasks 6 and 7 train models, so their accuracy numbers aren't known in advance. Record what you get. Task 7 says when to stop and report instead of continuing.
- Tasks 8 and 9 need the committed `models/clue-reader.onnx` from Task 7.
- Task 11 is for the human, not an agent. Agents stop after Task 10.

## What the data looks like

| Fixture | Clue cells | Numbers | Two-digit numbers |
|---|---|---|---|
| `booklet-puzzle-01` | 220 | 143 | 1 |
| `booklet-puzzle-05` | 410 | 272 | 8 |
| `booklet-puzzle-14` | 450 | 297 | 10 |
| `booklet-puzzle-31` | 340 | 179 | 4 |
| `booklet-puzzle-32` | 240 | 147 | 22 |
| `gray-booklet-puzzle-18` | 645 | 400 | 12 |
| `magazine-puzzle-09` | 220 | 107 | 7 |
| `magazine-puzzle-31` | 165 | 106 | 7 |
| **Total** | **2,690** | **1,651** | **71** |

The `clue-cells.png` debug image from `nonogram detect --debug-dir` shows each patch keeps the cell's border lines at its edges. In the magazine layout, two-digit numbers are condensed to fit one cell. Row clues are right-aligned and column clues bottom-aligned, as the spec says.

## File structure

| Path | Responsibility |
|---|---|
| `crates/nonogram-reader/src/lib.rs` | Public API |
| `crates/nonogram-reader/src/layout.rs` | `place_clues`: which strip cell holds which clue |
| `crates/nonogram-reader/src/assemble.rs` | `CellReading`, `assemble_line`, `assemble_clues`: cell readings → `ClueFile` with `?` marks |
| `crates/nonogram-reader/src/reader.rs` | `ClueReader` on `tract`, `decode` of the two heads |
| `crates/nonogram-reader/tests/fixture_photos.rs` | The committed model reads every fixture photo |
| `crates/nonogram-cli/src/photo_file.rs` | Shared photo loading for every photo command |
| `crates/nonogram-cli/src/export_crops.rs` | `nonogram export-crops` |
| `crates/nonogram-cli/src/read_clues.rs` | `nonogram read-clues` |
| `crates/nonogram-cli/tests/export_crops.rs`, `read_clues.rs` | Command tests |
| `training/pyproject.toml`, `uv.lock` | Python project, CPU-only torch |
| `training/export-fixtures.sh` | Exports every fixture photo that has a clues file into `dataset/` |
| `training/clue_reader/labels.py` | Number ↔ head classes, decoding |
| `training/clue_reader/dataset.py` | Loads `dataset/` into `Sample`s |
| `training/clue_reader/synth.py` | Glyph bank and synthetic two-digit patches |
| `training/clue_reader/model.py` | `ClueNet` |
| `training/clue_reader/train.py` | Augmentation, training, ONNX export, `python -m clue_reader.train` |
| `training/clue_reader/evaluate.py` | Leave-one-photo-out report, `python -m clue_reader.evaluate` |
| `training/tests/` | `pytest` tests, one file per module |
| `training/reports/accuracy.md` | Generated accuracy report, committed |
| `models/clue-reader.onnx` | Trained model, committed |

---

### Task 1: `nonogram-reader` crate and clue placement

**Files:**
- Create: `crates/nonogram-reader/Cargo.toml`, `crates/nonogram-reader/src/lib.rs`, `crates/nonogram-reader/src/layout.rs`
- Modify: `Cargo.toml` (workspace dependencies)

**Interfaces:**
- Produces: `nonogram_reader::place_clues(clues: &[u32], depth: usize) -> Result<Vec<Option<u32>>, TooManyClues>`; `TooManyClues { pub count: usize, pub depth: usize }`, `Display`: `"{count} clues don't fit in {depth} cells"`.

- [ ] **Step 1: Create the crate**

`Cargo.toml` follows `nonogram-vision`'s: workspace `edition`, `license` and `publish`; dependencies `nonogram-core`, `image` and `thiserror` from the workspace. In the root `Cargo.toml`, add `nonogram-reader = { path = "crates/nonogram-reader" }` to `[workspace.dependencies]`. `lib.rs` starts with `//! Reads clue-cell patches into numbers and assembles them into clues.`

- [ ] **Step 2: Write the failing tests in `layout.rs`**

```rust
#[test]
fn clues_fill_the_last_cells() {
    assert_eq!(place_clues(&[2, 5], 4), Ok(vec![None, None, Some(2), Some(5)]));
}

#[test]
fn a_line_without_clues_leaves_every_cell_empty() {
    assert_eq!(place_clues(&[], 3), Ok(vec![None, None, None]));
}

#[test]
fn a_full_strip_has_no_empty_cells() {
    assert_eq!(place_clues(&[1, 2, 3], 3), Ok(vec![Some(1), Some(2), Some(3)]));
}

#[test]
fn refuses_more_clues_than_cells() {
    let err = place_clues(&[1, 1, 1], 2).unwrap_err();
    assert_eq!(err, TooManyClues { count: 3, depth: 2 });
    assert_eq!(err.to_string(), "3 clues don't fit in 2 cells");
}
```

- [ ] **Step 3: Run them to make sure they fail**

Run: `cargo test -p nonogram-reader`
Expected: compile error, `place_clues` not found.

- [ ] **Step 4: Implement `place_clues` and `TooManyClues` in `layout.rs`**

Doc comment: cells are counted from the top or left, and clues fill the last cells because row clues are right-aligned and column clues bottom-aligned. `TooManyClues` derives `Debug, Clone, PartialEq, Eq, thiserror::Error`. Re-export both from `lib.rs`.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p nonogram-reader`
Expected: 4 passed.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock crates/nonogram-reader
git commit -m "feat(reader): add nonogram-reader with clue placement"
```

### Task 2: Assembling cell readings into clues

**Files:**
- Create: `crates/nonogram-reader/src/assemble.rs`
- Modify: `crates/nonogram-reader/src/lib.rs`

**Interfaces:**
- Consumes: `nonogram_core::{Axis, ClueFile, ClueRef, Clues}`.
- Produces:
  - `#[derive(Debug, Clone, Copy, PartialEq)] pub struct CellReading { pub number: Option<u32>, pub confidence: f32 }`
  - `pub fn assemble_line(cells: &[CellReading], threshold: f32) -> (Vec<u32>, Vec<usize>)`: the line's clues in cell order, and the indices of the doubtful ones.
  - `pub fn assemble_clues(columns: &[Vec<CellReading>], rows: &[Vec<CellReading>], threshold: f32) -> ClueFile`

`assemble_line` rules, from the spec:
1. A number is doubtful when its own confidence is below `threshold`.
2. The numbers must fill the line's last cells without a gap. If they don't, or if any empty cell's confidence is below `threshold`, every number is doubtful.
3. A line with no numbers is the `0` line. Under rule 2 it's doubtful, so it gets index `0`, which `ClueFile::to_text` prints as `0?`.

The returned indices are sorted and unique.

- [ ] **Step 1: Write the failing tests in `assemble.rs`**

```rust
fn n(number: u32, confidence: f32) -> CellReading {
    CellReading { number: Some(number), confidence }
}
fn empty(confidence: f32) -> CellReading {
    CellReading { number: None, confidence }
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
    assert_eq!(assemble_line(&[empty(0.99), empty(0.99)], 0.9), (vec![], vec![]));
}

#[test]
fn a_doubtful_all_empty_line_is_zero_with_a_question_mark() {
    assert_eq!(assemble_line(&[empty(0.99), empty(0.3)], 0.9), (vec![], vec![0]));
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
```

- [ ] **Step 2: Run them to make sure they fail**

Run: `cargo test -p nonogram-reader assemble`
Expected: compile error, `assemble_line` not found.

- [ ] **Step 3: Implement `CellReading`, `assemble_line` and `assemble_clues`**

`assemble_clues` turns each line's doubtful indices into `ClueRef { axis, line, index }`, rows first and then columns. Re-export the three items from `lib.rs`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram-reader`
Expected: 12 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-reader
git commit -m "feat(reader): assemble cell readings into clues"
```

### Task 2b: Fixtures for booklet puzzles 31 and 32

Added on 2026-12-11, after the plan was written: two new photos in `samples/` show booklet puzzles that detection finds. Puzzle 32 has many two-digit column clues, which the training data lacks. Both print row-clue cells narrower than grid cells; the detection fix committed before this task counts them correctly.

**Files:**
- Create: `fixtures/photos/booklet-puzzle-31.jpg`, `fixtures/photos/booklet-puzzle-32.jpg`, `fixtures/clues/booklet-puzzle-31.txt`, `fixtures/clues/booklet-puzzle-31.solution.txt`, `fixtures/clues/booklet-puzzle-32.txt`, `fixtures/clues/booklet-puzzle-32.solution.txt`
- Modify: `crates/nonogram-vision/tests/detect_photos.rs`, `crates/nonogram-cli/tests/solve_clues.rs`, this plan's "What the data looks like" table

| Source | Fixture | Detected grid | Clue cells above / left |
|---|---|---|---|
| `samples/PXL_20261211_144508722.MP.jpg` | `booklet-puzzle-31` | 20×30 | 8 / 6 |
| `samples/PXL_20261211_144503174.MP.jpg` | `booklet-puzzle-32` | 25×35 | 4 / 4 |

- [ ] **Step 1: Copy the photos and strip GPS**

Copy each source to its fixture path, then run `exiftool -gps:all= -overwrite_original fixtures/photos/booklet-puzzle-3{1,2}.jpg`. Check with `exiftool -s -GPSPosition -Orientation` that GPS is gone and the orientation tag stays.

- [ ] **Step 2: Add the detection golden tests**

In `detect_photos.rs`, add `booklet_puzzle_31` with `check("booklet-puzzle-31", (20, 30, 8, 6))` and `booklet_puzzle_32` with `check("booklet-puzzle-32", (25, 35, 4, 4))`. Run `cargo test -p nonogram-vision --test detect_photos`; all pass.

- [ ] **Step 3: Transcribe the clues**

Run `cargo run --release -p nonogram-cli -- detect PHOTO --debug-dir DIR` and read the clues from `DIR/6-clue-cells.png`. That mosaic shows the patches exactly as `export-crops` will label them. Zoom into it in pieces (for example with `magick … -crop … -resize 300%`) rather than reading the whole mosaic at once. Check doubtful digits against the photo itself. Write each clues file in the format of `fixtures/clues/booklet-puzzle-14.txt`, with the same header comment naming the puzzle, its size and the fixture photo. Rows top to bottom, each left to right; columns left to right, each top to bottom.

- [ ] **Step 4: Prove each transcription**

Run `cargo run --release -p nonogram-cli -- solve-clues fixtures/clues/booklet-puzzle-3N.txt`. Exit 0 with one grid proves the transcription. Exit 3 names the line whose totals are off; exits 4 and 5 mean a misread digit somewhere. Re-check the cells and repeat until it exits 0, then save its output as `booklet-puzzle-3N.solution.txt`. Never edit a clue to make it solve without seeing that digit in the photo.

- [ ] **Step 5: Add both puzzles to `solves_every_sample_puzzle`**

In `crates/nonogram-cli/tests/solve_clues.rs`, add `"booklet-puzzle-31"` and `"booklet-puzzle-32"` to the list. Run `cargo test -p nonogram-cli --test solve_clues`; all pass.

- [ ] **Step 6: Update the data table**

Add a row for each puzzle to "What the data looks like" in this plan, with its clue cells (`width × top + height × left`), numbers and two-digit numbers, and update the total.

- [ ] **Step 7: Commit**

```bash
git add fixtures crates/nonogram-vision/tests/detect_photos.rs crates/nonogram-cli/tests/solve_clues.rs docs/superpowers/plans/2026-12-11-plan-3-clue-reader.md
git commit -m "test: add booklet puzzles 31 and 32 as fixtures"
```

### Task 3: `nonogram export-crops` and the dataset

**Files:**
- Create: `crates/nonogram-cli/src/photo_file.rs`, `crates/nonogram-cli/src/export_crops.rs`, `crates/nonogram-cli/tests/export_crops.rs`, `training/export-fixtures.sh`
- Modify: `crates/nonogram-cli/src/main.rs`, `crates/nonogram-cli/Cargo.toml`, `.gitignore`

**Interfaces:**
- Consumes: `nonogram_reader::place_clues`, `nonogram_vision::{detect, crop_clue_cells, load_photo}`, `nonogram_core::ClueFile`.
- Produces: the dataset layout from the Global Constraints. Patch file names are `column-CC-K.png` and `row-RR-K.png`: `CC`/`RR` is the 0-based line, zero-padded to 2 digits, and `K` the 0-based cell, counted from the top or left. `labels.csv` lists every column patch, then every row patch, in line and cell order.
- Produces: `photo_file::load(path: &Path) -> Result<RgbImage, ExitCode>`, which prints the error and returns exit code 1. `detect` switches to it in this task, and `read-clues` uses it in Task 9.

Command: `nonogram export-crops PHOTO CLUES --out DIR`. It works in this order and writes nothing until every check passes:
1. Load the photo and detect the puzzle. On failure, exit 1 with the same message as `detect`.
2. Parse the clues file. On failure, exit 1 with `error: {path}: {err}`.
3. If the clues file has `?` marks, exit 1 with `error: {path}: {n} clue(s) still marked with `?`; check them first`.
4. If the clues file's size differs from the grid, exit 1 with `error: {path} has {w} columns and {h} rows, but the photo's grid is {gw}x{gh}`.
5. Place every line's clues with `place_clues`. On `TooManyClues`, exit 1 with `error: {path}: {axis} {line}: {err}`, where `line` is 1-based.
6. Delete `DIR/<photo-stem>/` if it exists, recreate it, and write the patches and `labels.csv`.
7. Print `wrote {cells} crops ({numbers} numbers) to {DIR/<photo-stem>}`.

- [ ] **Step 1: Write the failing tests in `tests/export_crops.rs`**

Use the `run` helper pattern from `tests/detect.rs` with `"export-crops"` as the subcommand, and write output under `env!("CARGO_TARGET_TMPDIR")`. Helper `clues_with_first_row(text: &str) -> PathBuf` copies `fixtures/clues/magazine-puzzle-09.txt` to a temp file with its first row line (`7`) replaced.

```rust
#[test]
fn exports_labeled_crops() {
    let out = fresh_dir("export-09");
    let output = run(&[&photo("magazine-puzzle-09"), &clues("magazine-puzzle-09"), "--out", out_str(&out)]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let folder = out.join("magazine-puzzle-09");
    let labels = fs::read_to_string(folder.join("labels.csv")).unwrap();
    let lines: Vec<&str> = labels.lines().collect();
    assert_eq!(lines[0], "path,label");
    assert_eq!(lines.len(), 1 + 220);
    assert_eq!(lines.iter().skip(1).filter(|l| !l.ends_with(",-")).count(), 107);
    assert!(lines.contains(&"column-00-3.png,2"));
    assert!(lines.contains(&"row-00-4.png,7"));
    let patch = image::open(folder.join("column-00-3.png")).unwrap();
    assert_eq!((patch.width(), patch.height()), (32, 32));
}

#[test]
fn rerunning_removes_stale_crops() {
    let out = fresh_dir("export-rerun");
    let (photo, clues) = (photo("magazine-puzzle-31"), clues("magazine-puzzle-31"));
    let args = [photo.as_str(), clues.as_str(), "--out", out_str(&out)];
    assert_eq!(run(&args).status.code(), Some(0));
    let stale = out.join("magazine-puzzle-31/stale.png");
    fs::write(&stale, b"old").unwrap();
    assert_eq!(run(&args).status.code(), Some(0));
    assert!(!stale.exists());
}

#[test]
fn refuses_clues_for_another_puzzle() {
    let out = fresh_dir("export-mismatch");
    let output = run(&[&photo("magazine-puzzle-09"), &clues("magazine-puzzle-31"), "--out", out_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("but the photo's grid is 30x20"), "{}", stderr(&output));
    assert!(!out.join("magazine-puzzle-09").exists());
}

#[test]
fn refuses_a_line_with_too_many_clues() {
    let out = fresh_dir("export-too-many");
    let file = clues_with_first_row("1 1 1 1 1 1");
    let output = run(&[&photo("magazine-puzzle-09"), path_str(&file), "--out", out_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("row 1: 6 clues don't fit in 5 cells"), "{}", stderr(&output));
}

#[test]
fn refuses_unchecked_clues() {
    let out = fresh_dir("export-doubtful");
    let file = clues_with_first_row("7?");
    let output = run(&[&photo("magazine-puzzle-09"), path_str(&file), "--out", out_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("still marked with `?`"), "{}", stderr(&output));
}
```

Add `image` as a dev-dependency of `nonogram-cli` for the patch check. The helpers' exact shape is yours to choose.

- [ ] **Step 2: Run them to make sure they fail**

Run: `cargo test -p nonogram-cli --test export_crops`
Expected: every test fails, because clap rejects the unknown `export-crops` subcommand.

- [ ] **Step 3: Implement the command**

Move photo loading out of `detect_puzzle` into `photo_file::load`. Add the `ExportCrops { photo, clues, out }` variant with doc comment `/// Save labeled clue-cell crops from a photo and its checked clues file, for training.` Put the command in `export_crops.rs`. Add `nonogram-reader` to the CLI's dependencies.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram-cli`
Expected: all pass, the earlier `detect` and `solve_clues` tests included.

- [ ] **Step 5: Add the export script and ignore the dataset**

`training/export-fixtures.sh`, executable:

```bash
#!/usr/bin/env bash
# Exports every fixture photo that has a clues file into dataset/.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p nonogram-cli
for photo in fixtures/photos/*.jpg; do
  name=$(basename "$photo" .jpg)
  clues=fixtures/clues/$name.txt
  if [[ ! -f $clues ]]; then
    echo "skipping $name: no clues file"
    continue
  fi
  target/release/nonogram export-crops "$photo" "$clues" --out dataset
done
```

Append `/dataset/` to `.gitignore`.

- [ ] **Step 6: Export the fixtures**

Run: `training/export-fixtures.sh`
Expected: one `wrote … crops` line per fixture photo, eight in all, with the cell and number counts from "What the data looks like", for example `wrote 645 crops (400 numbers) to dataset/gray-booklet-puzzle-18`.

- [ ] **Step 7: Look at a few patches**

Open `dataset/booklet-puzzle-14/row-00-7.png` and two other patches with labels, and confirm each shows its label's number. A wrong number means the alignment is off, so stop and investigate.

- [ ] **Step 8: Commit**

```bash
git add .gitignore crates/nonogram-cli training/export-fixtures.sh
git commit -m "feat(cli): add nonogram export-crops"
```

### Task 4: Python project, labels and dataset loading

**Files:**
- Create: `training/pyproject.toml`, `training/clue_reader/__init__.py`, `training/clue_reader/labels.py`, `training/clue_reader/dataset.py`, `training/tests/test_labels.py`, `training/tests/test_dataset.py`
- Modify: `.gitignore`

**Interfaces:**
- Produces, in `labels.py`:
  - `TENS_CLASSES = 6`, `UNITS_CLASSES = 11`
  - `encode(number: int | None) -> tuple[int, int]`: `None` → `(0, 0)`; 0–9 → `(0, n + 1)`; 10–59 → `(n // 10, n % 10 + 1)`. Raises `ValueError` otherwise.
  - `decode(tens: Sequence[float], units: Sequence[float]) -> tuple[int | None, float]`: the spec's confidence rule. Task 8's Rust `decode` mirrors it.
  - `parse_label(text: str) -> int | None`: `"-"` → `None`, otherwise `int(text)`.
- Produces, in `dataset.py`:
  - `@dataclass(frozen=True) class Sample: photo: str; path: str; image: np.ndarray; number: int | None`. `image` is `uint8`, shape `(32, 32)`.
  - `load_dataset(root: Path) -> list[Sample]`: every subfolder with a `labels.csv`, sorted by folder name. `photo` is the folder name.

- [ ] **Step 1: Create the project**

`training/pyproject.toml`:

```toml
[project]
name = "clue-reader"
version = "0.1.0"
requires-python = ">=3.12"
dependencies = [
  "numpy>=2.3",
  "onnx>=1.19",
  "onnxscript>=0.5",
  "pillow>=11",
  "torch>=2.9",
  "torchvision>=0.24",
]

[dependency-groups]
dev = ["pytest>=8"]

[tool.uv]
package = false

[tool.uv.sources]
torch = { index = "pytorch-cpu" }
torchvision = { index = "pytorch-cpu" }

[[tool.uv.index]]
name = "pytorch-cpu"
url = "https://download.pytorch.org/whl/cpu"
explicit = true

[tool.pytest.ini_options]
pythonpath = ["."]
testpaths = ["tests"]
```

Append `training/.venv/` and `__pycache__/` to `.gitignore`. Run `cd training && uv sync`; it creates `uv.lock`.

- [ ] **Step 2: Write the failing tests**

```python
# tests/test_labels.py
import pytest
from clue_reader.labels import decode, encode, parse_label

def test_encode():
    assert encode(None) == (0, 0)
    assert encode(7) == (0, 8)
    assert encode(10) == (1, 1)
    assert encode(24) == (2, 5)
    with pytest.raises(ValueError):
        encode(60)

def test_decode_a_two_digit_number():
    tens = [0.1, 0.9, 0, 0, 0, 0]
    units = [0, 0, 0, 0, 0, 0.8, 0, 0, 0, 0, 0.2]  # class 5 is digit 4
    number, confidence = decode(tens, units)
    assert number == 14
    assert confidence == pytest.approx(0.72)

def test_decode_an_empty_cell():
    assert decode([0.9, 0.1, 0, 0, 0, 0], [0.95] + [0.005] * 10) == (None, pytest.approx(0.855))

def test_tens_without_units_reads_as_the_digit_with_zero_confidence():
    assert decode([0, 0, 0.9, 0, 0, 0.1], [0.9] + [0.01] * 10) == (2, 0.0)

def test_parse_label():
    assert parse_label("-") is None
    assert parse_label("17") == 17
```

```python
# tests/test_dataset.py
import numpy as np
from PIL import Image
from clue_reader.dataset import load_dataset

def test_loads_every_photo_folder(tmp_path):
    for photo, rows in {"b": [("row-00-0.png", "-")], "a": [("column-00-0.png", "12")]}.items():
        folder = tmp_path / photo
        folder.mkdir()
        lines = ["path,label"]
        for name, label in rows:
            Image.fromarray(np.full((32, 32), 200, np.uint8)).save(folder / name)
            lines.append(f"{name},{label}")
        (folder / "labels.csv").write_text("\n".join(lines) + "\n")
    samples = load_dataset(tmp_path)
    assert [(s.photo, s.path, s.number) for s in samples] == [
        ("a", "column-00-0.png", 12),
        ("b", "row-00-0.png", None),
    ]
    assert samples[0].image.shape == (32, 32)
    assert samples[0].image.dtype == np.uint8
```

- [ ] **Step 3: Run them to make sure they fail**

Run: `cd training && uv run pytest`
Expected: `ModuleNotFoundError: No module named 'clue_reader.labels'`.

- [ ] **Step 4: Implement `labels.py` and `dataset.py`**

Read `labels.csv` with the `csv` module. Load PNGs with Pillow, converted to mode `L`.

- [ ] **Step 5: Run the tests**

Run: `cd training && uv run pytest`
Expected: 6 passed.

- [ ] **Step 6: Commit**

```bash
git add .gitignore training/pyproject.toml training/uv.lock training/clue_reader training/tests
git commit -m "feat(training): add the Python project and dataset loading"
```

### Task 5: Synthetic two-digit patches

**Files:**
- Create: `training/clue_reader/synth.py`, `training/tests/test_synth.py`

**Interfaces:**
- Consumes: `Sample` from Task 4.
- Produces:
  - `ink_box(patch: np.ndarray) -> tuple[int, int, int, int] | None`: `(x0, y0, x1, y1)`, exclusive end, of the ink inside the patch's inner region.
  - `split_pair(patch: np.ndarray) -> tuple[np.ndarray, np.ndarray] | None`: the two glyphs of a two-digit patch.
  - `@dataclass class GlyphBank: glyphs: dict[str, dict[int, list[np.ndarray]]]; backgrounds: dict[str, list[np.ndarray]]`, keyed by photo, then digit.
  - `build_bank(samples: Iterable[Sample]) -> GlyphBank`
  - `compose(background: np.ndarray, left: np.ndarray, right: np.ndarray) -> np.ndarray`: a `uint8` `(32, 32)` patch.
  - `synthesize(bank: GlyphBank, per_number: int, rng: np.random.Generator) -> list[Sample]`: `per_number` samples for every number from 10 to 45, with `photo="synthetic"` and `path=""`.

How each step works:
- **Inner region:** `patch[4:28, 4:28]`. The 4-pixel margin skips the cell's border lines.
- **Ink:** pixels in the inner region darker than `(min + median) / 2` of that region. With fewer than 8 ink pixels, `ink_box` returns `None`.
- **Glyph:** the patch cropped to its `ink_box`. Single-digit samples give one glyph of their number.
- **Split:** in a two-digit patch's ink box, sum the ink in each column. Split at the column with the least ink in the box's middle third, and return each side cropped to its own ink box. Each side gives a glyph of its digit.
- **Backgrounds:** empty-cell samples.
- **Compose:** place the two glyphs side by side, 1 pixel apart. If they're wider than 24 pixels together, scale both horizontally with `PIL.Image.resize` to fit 24, which condenses them the way the magazine prints them. Center the pair on the patch center and paste with `np.minimum`, so dark ink wins over the background.
- **Synthesize:** for each number, pick a random photo that has both digits' glyphs and a background. If no photo has both, take each glyph from any photo that has it, and the background from the tens glyph's photo, or from any photo if that one has none. Skip a number whose digit no photo has.

- [ ] **Step 1: Write the failing tests**

```python
import numpy as np
from clue_reader.dataset import Sample
from clue_reader.synth import build_bank, compose, ink_box, split_pair, synthesize

def blank():
    return np.full((32, 32), 220, np.uint8)

def with_bars(*spans):
    """A blank patch with a dark vertical bar over each (x0, x1) span, rows 8 to 23."""
    patch = blank()
    for x0, x1 in spans:
        patch[8:24, x0:x1] = 20
    return patch

def test_ink_box_ignores_the_border_lines():
    patch = with_bars((12, 18))
    patch[:, 0:2] = 0  # a cell border
    assert ink_box(patch) == (12, 8, 18, 24)
    assert ink_box(blank()) is None

def test_split_pair_finds_both_digits():
    left, right = split_pair(with_bars((8, 14), (18, 24)))
    assert left.shape == (16, 6)
    assert right.shape == (16, 6)

def test_compose_puts_the_tens_digit_left_of_center():
    glyph = np.full((16, 6), 20, np.uint8)
    patch = compose(blank(), glyph, glyph)
    assert patch.shape == (32, 32)
    dark = patch < 100
    assert dark[:, :16].any() and dark[:, 16:].any()
    assert not dark[:, 15:17].all()  # the gap between the glyphs

def test_compose_condenses_wide_pairs():
    glyph = np.full((16, 16), 20, np.uint8)
    xs = np.nonzero((compose(blank(), glyph, glyph) < 100).any(axis=0))[0]
    assert xs.max() - xs.min() + 1 <= 24

def test_synthesize_covers_10_to_45():
    samples = [
        Sample("p", "a", with_bars((12, 18)), 1),
        Sample("p", "b", with_bars((10, 20)), 4),
        Sample("q", "c", with_bars((8, 14), (18, 24)), 10),
        Sample("p", "d", blank(), None),
    ]
    out = synthesize(build_bank(samples), per_number=2, rng=np.random.default_rng(0))
    numbers = {s.number for s in out}
    assert {10, 11, 14, 40, 41, 44} <= numbers
    assert numbers <= set(range(10, 46))
    assert all(s.photo == "synthetic" and s.image.shape == (32, 32) for s in out)
```

The bars in `test_synthesize_covers_10_to_45` give digits 0, 1 and 4, so every number made of those digits must appear and nothing outside 10–45 may.

- [ ] **Step 2: Run them to make sure they fail**

Run: `cd training && uv run pytest tests/test_synth.py`
Expected: `ImportError` for `clue_reader.synth`.

- [ ] **Step 3: Implement `synth.py`**

- [ ] **Step 4: Run the tests**

Run: `cd training && uv run pytest`
Expected: 11 passed.

- [ ] **Step 5: Look at real synthetic patches**

Run a short script with `uv run python` that loads `../dataset`, synthesizes 3 samples per number, and saves a mosaic PNG to your scratch folder. Confirm the pairs look like the real two-digit crops of their photos: same stroke weight, digits fully inside the cell. If glyphs come out clipped or include border lines, fix `ink_box` before going on.

- [ ] **Step 6: Commit**

```bash
git add training/clue_reader/synth.py training/tests/test_synth.py
git commit -m "feat(training): synthesize two-digit patches from real glyphs"
```

### Task 6: Model, training and ONNX export

**Files:**
- Create: `training/clue_reader/model.py`, `training/clue_reader/train.py`, `training/tests/test_model.py`, `training/tests/test_train.py`

**Interfaces:**
- Consumes: `Sample`, `encode`, `load_dataset`, `build_bank`, `synthesize`.
- Produces:
  - `class ClueNet(torch.nn.Module)`: `forward(x: Tensor[N, 1, 32, 32]) -> tuple[Tensor[N, 6], Tensor[N, 11]]`, logits.
  - `augment(batch: Tensor[N, 1, 32, 32]) -> Tensor[N, 1, 32, 32]`: values stay in `[0, 1]`.
  - `train(samples: list[Sample], *, epochs: int = 50, seed: int = 0) -> ClueNet`: builds its glyph bank from `samples` only.
  - `export_onnx(model: ClueNet, path: Path) -> None`: writes the spec's model file contract.
  - `python -m clue_reader.train --dataset DIR --out FILE [--epochs N] [--seed N]`: trains on every photo in `DIR`.

**`ClueNet` layers:** five 3×3 convolutions with padding 1, each followed by batch norm and ReLU. Their widths are 16, 16, 32, 32 and 48, with a 2×2 max pool after the 2nd, 4th and 5th, giving 48×4×4. Then flatten, dropout 0.3, a linear layer to 32, ReLU, and the two linear heads. Don't pool globally: the heads need to know where a digit sits to tell tens from units. That's about 55,000 parameters, roughly 220 KB as float32.

**Training:** cross-entropy on both heads, summed. Adam with learning rate 1e-3, batch size 64. Each epoch uses every real sample plus 20 fresh synthetic samples per number, all passed through `augment`. Seed `torch`, `numpy` and `random` from `seed`.

**`augment`:** `torchvision.transforms.v2` with `RandomAffine(degrees=3, translate=(2/32, 2/32), scale=(0.9, 1.1), fill=1.0)`, `GaussianBlur(3, sigma=(0.1, 1.0))` with probability 0.5, and `ColorJitter(brightness=0.3, contrast=0.3)`. Add Gaussian noise with standard deviation 0.02, then clamp to `[0, 1]`.

**Export:** wrap the model so it applies softmax to each head and run it in eval mode. Export with `torch.onnx.export(wrapper, (torch.zeros(1, 1, 32, 32),), path, input_names=["patch"], output_names=["tens", "units"], opset_version=18, dynamo=True, external_data=False)`. Keep the batch dimension fixed at 1. The Rust side reads one patch at a time, and a fixed shape avoids symbolic dimensions in `tract`.

- [ ] **Step 1: Write the failing tests**

```python
# tests/test_model.py
import torch
from clue_reader.model import ClueNet

def test_heads_have_6_and_11_classes():
    tens, units = ClueNet()(torch.zeros(4, 1, 32, 32))
    assert tens.shape == (4, 6)
    assert units.shape == (4, 11)

def test_model_is_under_300_kb():
    assert sum(p.numel() for p in ClueNet().parameters()) * 4 < 300_000
```

```python
# tests/test_train.py
import numpy as np
import onnx
import torch
from clue_reader.dataset import Sample
from clue_reader.labels import encode
from clue_reader.model import ClueNet
from clue_reader.train import augment, export_onnx, train

def test_augment_keeps_shape_and_range():
    out = augment(torch.rand(8, 1, 32, 32))
    assert out.shape == (8, 1, 32, 32)
    assert out.min() >= 0 and out.max() <= 1

def test_export_follows_the_model_file_contract(tmp_path):
    path = tmp_path / "model.onnx"
    export_onnx(ClueNet(), path)
    assert path.stat().st_size < 300_000
    assert [p.name for p in tmp_path.iterdir()] == ["model.onnx"]  # no external data file
    model = onnx.load(path)
    onnx.checker.check_model(model)
    assert [i.name for i in model.graph.input] == ["patch"]
    dims = [d.dim_value for d in model.graph.input[0].type.tensor_type.shape.dim]
    assert dims == [1, 1, 32, 32]
    assert [o.name for o in model.graph.output] == ["tens", "units"]

def test_learns_to_tell_a_digit_from_an_empty_cell():
    blank = np.full((32, 32), 220, np.uint8)
    bar = blank.copy()
    bar[8:24, 14:18] = 20
    samples = [Sample("p", "", blank, None), Sample("p", "", bar, 1)] * 32
    model = train(samples, epochs=10, seed=0).eval()
    x = torch.tensor(np.stack([blank, bar]) / 255.0, dtype=torch.float32)[:, None]
    tens, units = model(x)
    assert units.argmax(1).tolist() == [encode(None)[1], encode(1)[1]]
```

- [ ] **Step 2: Run them to make sure they fail**

Run: `cd training && uv run pytest tests/test_model.py tests/test_train.py`
Expected: `ImportError` for `clue_reader.model`.

- [ ] **Step 3: Implement `model.py` and `train.py`**

The `__main__` block parses the arguments with `argparse`, prints each epoch's mean loss, exports, and prints the model's size in KB.

- [ ] **Step 4: Run the tests**

Run: `cd training && uv run pytest`
Expected: 16 passed.

- [ ] **Step 5: Train once on the real dataset**

Run: `cd training && uv run python -m clue_reader.train --dataset ../dataset --out /tmp/clue-reader-smoke.onnx`
Expected: the loss falls over the 50 epochs, and the model is under 300 KB. Training on every photo only proves the pipeline runs. Task 7 measures accuracy.

- [ ] **Step 6: Commit**

```bash
git add training/clue_reader training/tests
git commit -m "feat(training): train the clue reader and export it to ONNX"
```

### Task 7: Accuracy report, threshold and the shipped model

**Files:**
- Create: `training/clue_reader/evaluate.py`, `training/tests/test_evaluate.py`, `training/reports/accuracy.md`, `models/clue-reader.onnx`

**Interfaces:**
- Consumes: `train`, `decode`, `load_dataset`, `export_onnx`.
- Produces:
  - `@dataclass(frozen=True) class Reading: photo: str; path: str; truth: int | None; number: int | None; confidence: float`
  - `predict(model: ClueNet, samples: list[Sample]) -> list[Reading]`: softmax on both heads, then `decode`.
  - `leave_one_photo_out(samples: list[Sample], train_fn: Callable[[list[Sample]], ClueNet]) -> list[Reading]`: one fold per photo. `train_fn` receives only the other photos' samples.
  - `THRESHOLDS = (0.5, 0.7, 0.8, 0.9, 0.95, 0.99)`
  - `recommend_threshold(readings: list[Reading]) -> float`: the smallest value in `THRESHOLDS` under which every misread's confidence falls, so every misread gets a `?`; `0.99` if none does.
  - `write_report(readings: list[Reading], path: Path) -> None`
  - `python -m clue_reader.evaluate --dataset DIR --report FILE`

**Report contents**, in `training/reports/accuracy.md`:
1. The date, the training settings, and how the folds work.
2. Per held-out photo: cells read correctly, numbers read correctly, and misreads.
3. Per true number: count and correct reads, with empty cells as `-`.
4. Every misread: photo, patch path, true label, read label, confidence.
5. Per threshold: misreads flagged, out of all misreads, and correct reads flagged. A read is flagged when its confidence is below the threshold.
6. The recommended threshold.

- [ ] **Step 1: Write the failing tests**

```python
import numpy as np
from clue_reader.dataset import Sample
from clue_reader.evaluate import Reading, leave_one_photo_out, recommend_threshold

def test_each_fold_trains_without_its_held_out_photo():
    samples = [Sample(p, f"{p}.png", np.zeros((32, 32), np.uint8), 1) for p in "abc"]
    seen = []

    def fake_train(training):
        seen.append(sorted({s.photo for s in training}))
        from clue_reader.model import ClueNet
        return ClueNet()

    readings = leave_one_photo_out(samples, fake_train)
    assert seen == [["b", "c"], ["a", "c"], ["a", "b"]]
    assert sorted(r.photo for r in readings) == ["a", "b", "c"]

def test_threshold_flags_every_misread():
    readings = [
        Reading("a", "x", 3, 8, 0.75),   # misread
        Reading("a", "y", 3, 3, 0.99),
        Reading("a", "z", None, 1, 0.6),  # misread
    ]
    assert recommend_threshold(readings) == 0.8

def test_threshold_falls_back_to_099():
    assert recommend_threshold([Reading("a", "x", 3, 8, 0.995)]) == 0.99
```

- [ ] **Step 2: Run them to make sure they fail**

Run: `cd training && uv run pytest tests/test_evaluate.py`
Expected: `ImportError` for `clue_reader.evaluate`.

- [ ] **Step 3: Implement `evaluate.py`**

- [ ] **Step 4: Run the tests**

Run: `cd training && uv run pytest`
Expected: 19 passed.

- [ ] **Step 5: Run the leave-one-photo-out report**

Run: `cd training && uv run python -m clue_reader.evaluate --dataset ../dataset --report reports/accuracy.md`
Expected: one fold per fixture photo, then the report. Read it. If any photo reads fewer than 90% of its numbers correctly, stop and report the per-photo and per-number tables to the human before you go on. Don't tune the model to raise the numbers in this task.

- [ ] **Step 6: Train and export the shipped model**

Run: `cd training && uv run python -m clue_reader.train --dataset ../dataset --out ../models/clue-reader.onnx`
Expected: under 300 KB.

- [ ] **Step 7: Commit**

```bash
git add training/clue_reader/evaluate.py training/tests/test_evaluate.py training/reports/accuracy.md models/clue-reader.onnx
git commit -m "feat(training): report held-out accuracy and ship the first model"
```

### Task 8: `ClueReader` on `tract`

**Files:**
- Create: `crates/nonogram-reader/src/reader.rs`, `crates/nonogram-reader/tests/fixture_photos.rs`
- Modify: `crates/nonogram-reader/Cargo.toml`, `crates/nonogram-reader/src/lib.rs`, `Cargo.toml`

**Interfaces:**
- Consumes: `CellReading`, `assemble_clues` from Task 2; the model file from Task 7.
- Produces:
  - `pub const DEFAULT_THRESHOLD: f32`: the threshold Task 7's report recommends.
  - `#[derive(Debug, thiserror::Error)] #[error("can't load the clue reader model: {0}")] pub struct ModelLoadError(String)`
  - `pub fn decode(tens: &[f32], units: &[f32]) -> CellReading`: mirrors Python's `decode`.
  - `pub struct ClueReader`, with:
    - `pub fn new(onnx: &[u8]) -> Result<ClueReader, ModelLoadError>`
    - `pub fn read_cell(&self, patch: &GrayImage) -> CellReading`. It panics unless the patch is 32×32.
    - `pub fn read_clues(&self, columns: &[Vec<GrayImage>], rows: &[Vec<GrayImage>], threshold: f32) -> ClueFile`

Add `tract-onnx = "0.23"` to the workspace dependencies and to the reader. Load the model with `tract_onnx::onnx().model_for_read(&mut Cursor::new(onnx))`, then `into_optimized()` and `into_runnable()`. Store the runnable model; check its exact type name and generic arguments in the `tract` docs for the version you get. Build the input as a `[1, 1, 32, 32]` `f32` tensor indexed `(0, 0, y, x)`. The outputs come back in the order `tens`, `units`.

- [ ] **Step 1: Write the failing unit tests in `reader.rs`**

```rust
const MODEL: &[u8] = include_bytes!("../../../models/clue-reader.onnx");

#[test]
fn decodes_a_two_digit_number() {
    let reading = decode(&[0.1, 0.9, 0.0, 0.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 0.0, 0.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.2]);
    assert_eq!(reading.number, Some(14));
    assert!((reading.confidence - 0.72).abs() < 1e-6);
}

#[test]
fn decodes_an_empty_cell() {
    let mut units = [0.005; 11];
    units[0] = 0.95;
    assert_eq!(decode(&[0.9, 0.1, 0.0, 0.0, 0.0, 0.0], &units).number, None);
}

#[test]
fn tens_without_units_reads_as_the_digit_with_zero_confidence() {
    let mut units = [0.01; 11];
    units[0] = 0.9;
    assert_eq!(
        decode(&[0.0, 0.0, 0.9, 0.0, 0.0, 0.1], &units),
        CellReading { number: Some(2), confidence: 0.0 }
    );
}

#[test]
fn refuses_a_file_that_is_not_a_model() {
    assert!(ClueReader::new(b"not a model").is_err());
}

#[test]
fn a_blank_patch_reads_as_empty() {
    let reader = ClueReader::new(MODEL).unwrap();
    let blank = GrayImage::from_pixel(32, 32, Luma([230]));
    assert_eq!(reader.read_cell(&blank).number, None);
}

#[test]
#[should_panic(expected = "32x32")]
fn refuses_a_patch_of_the_wrong_size() {
    ClueReader::new(MODEL).unwrap().read_cell(&GrayImage::new(16, 16));
}
```

- [ ] **Step 2: Write the failing fixture test in `tests/fixture_photos.rs`**

Add `nonogram-vision` as a dev-dependency. For each of the eight fixture photos: load it, `detect`, `crop_clue_cells`, then `read_clues` with `DEFAULT_THRESHOLD`. Compare the read clues with `fixtures/clues/<name>.txt` line by line, rows and columns together. Print every line that differs, then assert that at least 98% of the photo's lines match exactly. The model trained on these photos, so this test checks that the Rust side feeds it the same pixels Python did. A mistake in scaling, axis order or class order drops it far below 98%.

```rust
#[test]
fn reads_magazine_puzzle_09() { check("magazine-puzzle-09"); }
// One #[test] per fixture, named after it, as in nonogram-vision's detect_photos.rs.
```

- [ ] **Step 3: Run them to make sure they fail**

Run: `cargo test -p nonogram-reader`
Expected: compile error, `ClueReader` not found.

- [ ] **Step 4: Implement `reader.rs`**

`read_clues` reads every patch with `read_cell` and passes the readings to `assemble_clues`. `tract` errors from `new` become `ModelLoadError(err.to_string())`. A failed `run` on a valid 32×32 input is a bug, so `read_cell` may `expect` it.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p nonogram-reader`
Expected: all pass. If a fixture is below 98%, compare its misreads with the same photo's misreads in `training/reports/accuracy.md`, which come from a model that never saw the photo. Many more misreads here than there point to a preprocessing mismatch between Python and Rust.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock crates/nonogram-reader
git commit -m "feat(reader): read clue cells with tract"
```

### Task 9: `nonogram read-clues`

**Files:**
- Create: `crates/nonogram-cli/src/read_clues.rs`, `crates/nonogram-cli/tests/read_clues.rs`
- Modify: `crates/nonogram-cli/src/main.rs`

**Interfaces:**
- Consumes: `photo_file::load` from Task 3; `ClueReader`, `DEFAULT_THRESHOLD` from Task 8.

Command: `nonogram read-clues PHOTO [--threshold T]`, with doc comment `/// Read a photo's clues and print them as a draft clues file.` It embeds the model with `include_bytes!("../../../models/clue-reader.onnx")`. It prints a first line `# Drafted from {photo}. Check every number marked ?, then run solve-clues.`, then `ClueFile::to_text()`. Exit 1 if the photo can't be loaded or holds no puzzle, and 0 otherwise.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn prints_a_draft_clues_file() {
    let output = run(&[&photo("magazine-puzzle-09")]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("# Drafted from "), "{stdout}");
    let file = nonogram_core::ClueFile::parse(&stdout).unwrap();
    assert_eq!((file.clues.width(), file.clues.height()), (30, 20));
}

#[test]
fn a_higher_threshold_marks_more_numbers_doubtful() {
    let doubtful = |threshold: &str| {
        let output = run(&[&photo("magazine-puzzle-31"), "--threshold", threshold]);
        assert_eq!(output.status.code(), Some(0));
        let file = nonogram_core::ClueFile::parse(&String::from_utf8(output.stdout).unwrap()).unwrap();
        file.doubtful.len()
    };
    let (low, high) = (doubtful("0.0"), doubtful("1.0"));
    assert!(high > 0 && high >= low, "{low} at 0.0, {high} at 1.0");
}
```

- [ ] **Step 2: Run them to make sure they fail**

Run: `cargo test -p nonogram-cli --test read_clues`
Expected: both fail, because clap rejects the unknown `read-clues` subcommand.

A threshold of exactly 1.0 doesn't mark every number: `f32` softmax can round a confident read up to 1.0, so the test checks only that a higher threshold marks more.

- [ ] **Step 3: Implement the command**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram-cli`
Expected: all pass.

- [ ] **Step 5: Try it end to end**

Run: `cargo run --release -p nonogram-cli -- read-clues fixtures/photos/booklet-puzzle-14.jpg > /tmp/draft.txt && cargo run --release -p nonogram-cli -- solve-clues /tmp/draft.txt`
Expected: if the draft has no misreads, `solve-clues` prints the grid. Otherwise it warns about `?` marks or exits 3, 4 or 5, and the `?` marks show where to look.

- [ ] **Step 6: Commit**

```bash
git add crates/nonogram-cli
git commit -m "feat(cli): add nonogram read-clues"
```

### Task 10: Update the spec and verify

**Files:**
- Modify: `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md`

- [ ] **Step 1: Record what Plan 3 found**

In the spec:
- In "Reading clues", replace "default 0.9, tuned in Plan 3" with the tuned threshold and a pointer to `training/reports/accuracy.md`. Add one sentence with the held-out accuracy over all photos and the weakest photo.
- Add `nonogram-reader`'s actual public API to the Architecture table row if it differs from the row's text.
- In the Testing section, add the fixture-photo reader test.

- [ ] **Step 2: Run every check**

Run:
```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd training && uv run pytest)
```
Expected: no output from `fmt`, no warnings from `clippy`, and every test passes.

- [ ] **Step 3: Commit**

```bash
git add docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md
git commit -m "docs: record what Plan 3 found in the spec"
```

### Task 11 (human): Add photos and retrain

This task needs a person with the puzzle books and a phone. Agents stop before it.

- [ ] **Step 1: Take the photos**

Photograph at least six more puzzles. Include at least two gray-booklet pages and puzzles with many two-digit clues, especially numbers from 20 to 45. While you look, check for a line with no filled cells: does the publisher print `0` or leave the strip blank? That's the spec's open question.

- [ ] **Step 2: Strip GPS and add each photo**

For each photo, run `exiftool -gps:all= -overwrite_original PHOTO` and copy it to `fixtures/photos/<layout>-puzzle-<NN>.jpg`.

- [ ] **Step 3: Draft and correct each clues file**

Run `nonogram read-clues fixtures/photos/NAME.jpg > fixtures/clues/NAME.txt`. Fix every misread against the photo and remove the `?` marks. Then run `nonogram solve-clues fixtures/clues/NAME.txt`. Exactly one solution proves the transcription is right. Save its grid as `fixtures/clues/NAME.solution.txt`.

- [ ] **Step 4: Retrain**

Run:
```bash
training/export-fixtures.sh
cd training
uv run python -m clue_reader.evaluate --dataset ../dataset --report reports/accuracy.md
uv run python -m clue_reader.train --dataset ../dataset --out ../models/clue-reader.onnx
```
If the report recommends a new threshold, update `DEFAULT_THRESHOLD` in `crates/nonogram-reader/src/reader.rs`. Then run `cargo test --workspace`.

- [ ] **Step 5: Commit**

```bash
git add fixtures models training/reports crates/nonogram-reader/src/reader.rs
git commit -m "feat(training): retrain the clue reader on more photos"
```
