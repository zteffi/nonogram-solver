# Plan 4: End to end Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn a photo into a solved puzzle in one call, draw the solution back onto the photo, and give the command line a `nonogram solve` that writes the draft clues file and the overlay.

**Architecture:** `nonogram-reader` gains `read_cells` and `number_slots`, so the facade can keep each clue's confidence and the clue cell it sits in. `nonogram-vision` gains `fill_cells` and `outline_cell`, which draw along the lattice's quads. The new `nonogram` crate embeds the model and exposes three functions over FFI-friendly types: `solve_photo`, `render_overlay` and `clue_file_text`. `nonogram solve` in the CLI is a thin layer over them.

**Tech Stack:** Rust 2024 edition, `image` 0.25 (JPEG and PNG), `imageproc` 0.27, `thiserror` 2, `clap` 4, and `tract-onnx` 0.23 through `nonogram-reader`. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md`. This plan covers roadmap item 4. The spec's "Drawing the solution" section and the command-line part of "Error handling and the report" were reviewed for this plan on 2026-12-15.

## Global Constraints

- Everything is pure Rust and builds for Android with `cargo-ndk`. Add no dependency the workspace doesn't already have.
- The facade's public API uses only types an FFI layer can carry: byte buffers, `String`, plain structs with public fields, enums and error enums. Counts and indices in its types are `u32`, never `usize`.
- The facade embeds `models/clue-reader.onnx` with `include_bytes!` and reads with `nonogram_reader::DEFAULT_THRESHOLD`.
- The overlay is drawn on the upright photo, after its EXIF orientation is applied, and returned as a JPEG at quality 90.
- Solved cells: `Rgb([0, 80, 240])` at 50% opacity, each channel becoming `round(photo × 0.5 + fill × 0.5)`. Only when the outcome is `Unique`.
- Doubtful clue cells: opaque `Rgb([255, 0, 0])`, centered on the cell's edges, `max(2.0, 0.08 × shorter side of Lattice::clue_cell_size())` pixels wide.
- `nonogram solve` exit codes: 0 unique solution, 1 bad input, 2 usage error (clap), 3 check failed, 4 no solution, 5 more than one solution.
- `nonogram solve` never overwrites an existing draft clues file.
- Never `git add` anything under `samples/`.

## Review Focus

1. **Rerunning `nonogram solve` after correcting the draft, but without `--clues`:** the draft must stay untouched, and the command must exit 1 and point at `--clues`. Tested in Task 5.
2. **A `--clues` file from another puzzle:** `solve_photo` must refuse it with both sizes, and the command must exit 1 and write nothing. Tested in Tasks 3 and 5.
3. **Clues that fail a check or don't solve uniquely:** the draft and the overlay must still be written, the overlay with red outlines and no fill, and the exit code must say why. Tested in Tasks 4 and 5.
4. **A puzzle turned in the photo:** the grid must be the puzzle's own, not turned, and the fill must land on its cells. Tested in Tasks 3 and 4.
5. **A photo stored sideways with an EXIF rotation:** the overlay must come out upright, with no orientation tag that turns it again. Tested in Task 4.

---

## Before you start

- Run every command from the repository root, `nonogram-solver-ocr/`. No Python is needed.
- Every fixture photo already solves from the photo alone with the committed model: `read-clues` followed by `solve-clues` gives each fixture's solution. Task 3's end-to-end tests rely on that. If one fails, compare with `nonogram read-clues` on the same photo before changing any code, and report a reader regression instead of working around it.
- The fixture photos are 12 megapixels. The workspace optimizes dependencies even in test builds, so each photo takes about a second.
- The new library crate is named `nonogram`, like the CLI's binary. Cargo accepts that, and inside the CLI `nonogram::` refers to the library.

## File structure

| Path | Responsibility |
|---|---|
| `crates/nonogram-reader/src/assemble.rs` | Modify: `number_slots`, used by `assemble_line` |
| `crates/nonogram-reader/src/reader.rs` | Modify: `ClueReader::read_cells`, used by `read_clues` |
| `crates/nonogram-vision/src/lattice.rs` | Modify: `Lattice::points` |
| `crates/nonogram-vision/src/overlay.rs` | `fill_cells`, `outline_cell` |
| `crates/nonogram/src/lib.rs` | Public API and re-exports |
| `crates/nonogram/src/report.rs` | `Report`, `Puzzle`, `Clue`, `Outcome`, `PhotoError`, `clue_file_text` |
| `crates/nonogram/src/solve.rs` | `solve_photo` |
| `crates/nonogram/src/overlay.rs` | `render_overlay` |
| `crates/nonogram/tests/photos.rs` | `solve_photo` on fixture photos |
| `crates/nonogram/tests/overlay.rs` | `render_overlay` on fixture photos |
| `crates/nonogram-cli/src/solve.rs` | `nonogram solve` |
| `crates/nonogram-cli/tests/solve.rs` | Command tests |

---

### Task 1: Each cell's reading and where each number sits

**Files:**
- Modify: `crates/nonogram-reader/src/assemble.rs`, `crates/nonogram-reader/src/reader.rs`, `crates/nonogram-reader/src/lib.rs`

**Interfaces:**
- Produces:
  - `pub fn number_slots(cells: &[CellReading]) -> Vec<usize>`: the indices of the cells that hold a number, in order. A cell read as `0` holds no number, the same rule `assemble_line` applies.
  - `ClueReader::read_cells(&self, lines: &[Vec<GrayImage>]) -> Vec<Vec<CellReading>>`: one reading per patch, line by line.

- [ ] **Step 1: Write the failing tests**

In `assemble.rs`'s tests, which already have the helpers `n` and `empty`:

```rust
#[test]
fn number_slots_skip_empty_and_zero_cells() {
    let cells = [empty(0.99), n(3, 0.99), n(0, 0.99), n(12, 0.5)];
    assert_eq!(number_slots(&cells), vec![1, 3]);
}
```

In `reader.rs`'s tests:

```rust
#[test]
fn reads_cells_line_by_line() {
    let reader = ClueReader::new(MODEL).unwrap();
    let blank = GrayImage::from_pixel(32, 32, Luma([230]));
    let read = reader.read_cells(&[vec![blank.clone(); 3], vec![blank; 2]]);
    assert_eq!(read.iter().map(Vec::len).collect::<Vec<_>>(), vec![3, 2]);
    assert!(read.iter().flatten().all(|cell| cell.number.is_none()));
}
```

- [ ] **Step 2: Run them to make sure they fail**

Run: `cargo test -p nonogram-reader --lib`
Expected: compile errors, `number_slots` and `read_cells` not found.

- [ ] **Step 3: Implement both and export `number_slots`**

`assemble_line` takes its numbers from `number_slots`, and `read_clues` reads with `read_cells`, so there is one copy of each rule.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram-reader`
Expected: all pass, the existing `assemble_line` tests and `fixture_photos` included.

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-reader
git commit -m "feat(reader): expose each cell's reading and where each number sits"
```

### Task 2: Drawing on the lattice

**Files:**
- Create: `crates/nonogram-vision/src/overlay.rs`
- Modify: `crates/nonogram-vision/src/lattice.rs`, `crates/nonogram-vision/src/lib.rs`

**Interfaces:**
- Produces:
  - `Lattice::points(&self) -> &[Point]`: every line crossing, row by row, as `Lattice::new` takes them.
  - `pub fn fill_cells(photo: &mut RgbImage, lattice: &Lattice, filled: &[bool])`: fills each grid cell whose flag is set, row by row. Panics with `one flag per grid cell` unless `filled` holds `grid_width × grid_height` flags.
  - `pub fn outline_cell(photo: &mut RgbImage, lattice: &Lattice, corners: [Point; 4])`: outlines one cell. The lattice sets the width.

Colors, opacity and widths are in Global Constraints. Keep them as private constants in `overlay.rs`. Leave quad filling and line drawing to you: a pixel belongs to a quad when its coordinates fall inside it, and to an edge when it lies within half the width of it.

- [ ] **Step 1: Write the failing tests**

In `lattice.rs`'s tests:

```rust
#[test]
fn points_are_listed_row_by_row() {
    let points = (0..3)
        .flat_map(|r| (0..3).map(move |c| Point { x: c as f64, y: r as f64 }))
        .collect();
    let lattice = Lattice::new(Orientation::Upright, (1, 1), (1, 1), points);
    assert_eq!(lattice.points().len(), 9);
    assert_eq!(lattice.points()[5], lattice.point(1, 2));
}
```

In `overlay.rs`:

```rust
/// A 2x2 grid with one clue cell above each column and left of each row:
/// `cell`-pixel cells, the top-left crossing at (10.5, 10.5), so the pixels
/// on either side of an edge are half a pixel from it.
fn lattice(cell: f64) -> Lattice {
    let points = (0..4)
        .flat_map(|r| {
            (0..4).map(move |c| Point { x: 10.5 + cell * c as f64, y: 10.5 + cell * r as f64 })
        })
        .collect();
    Lattice::new(Orientation::Upright, (2, 2), (1, 1), points)
}

fn canvas() -> RgbImage {
    RgbImage::from_pixel(170, 170, Rgb([200, 200, 200]))
}

#[test]
fn fills_solved_cells_with_translucent_blue() {
    let mut photo = canvas();
    fill_cells(&mut photo, &lattice(50.0), &[true, false, false, false]);
    assert_eq!(photo[(85, 85)], Rgb([100, 140, 220]));
    assert_eq!(photo[(135, 85)], Rgb([200, 200, 200]));
}

#[test]
#[should_panic(expected = "one flag per grid cell")]
fn refuses_the_wrong_number_of_flags() {
    fill_cells(&mut canvas(), &lattice(50.0), &[true]);
}

#[test]
fn outlines_a_cell_in_red_along_its_edges() {
    let mut photo = canvas();
    let lattice = lattice(50.0);
    outline_cell(&mut photo, &lattice, lattice.column_clue_cell(0, 0));
    // 8% of 50 is 4 pixels, centered on the top edge at y = 10.5.
    assert_eq!(photo[(85, 11)], Rgb([255, 0, 0]));
    assert_eq!(photo[(85, 14)], Rgb([200, 200, 200]));
    assert_eq!(photo[(85, 35)], Rgb([200, 200, 200]));
}

#[test]
fn an_outline_is_at_least_2_pixels_wide() {
    let mut photo = canvas();
    let lattice = lattice(10.0);
    outline_cell(&mut photo, &lattice, lattice.column_clue_cell(0, 0));
    // 8% of 10 is under a pixel, which would miss both pixels beside the edge.
    assert_eq!(photo[(25, 10)], Rgb([255, 0, 0]));
    assert_eq!(photo[(25, 11)], Rgb([255, 0, 0]));
}
```

- [ ] **Step 2: Run them to make sure they fail**

Run: `cargo test -p nonogram-vision --lib`
Expected: compile errors, `points`, `fill_cells` and `outline_cell` not found.

- [ ] **Step 3: Implement `points`, `fill_cells` and `outline_cell`, and export the two functions**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram-vision`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision
git commit -m "feat(vision): fill solved cells and outline clue cells on the photo"
```

### Task 3: The `nonogram` facade and `solve_photo`

**Files:**
- Create: `crates/nonogram/Cargo.toml`, `crates/nonogram/src/lib.rs`, `crates/nonogram/src/report.rs`, `crates/nonogram/src/solve.rs`, `crates/nonogram/tests/photos.rs`
- Modify: `Cargo.toml` (add `nonogram = { path = "crates/nonogram" }` to the workspace dependencies)

**Interfaces:**
- Consumes: `read_cells`, `number_slots` from Task 1; `Lattice::points` from Task 2. Also `load_photo`, `detect`, `crop_clue_cells`, `Lattice::new` from `nonogram-vision`, and `ClueFile`, `check`, `solve` from `nonogram-core`.
- Produces, all re-exported from `lib.rs` together with `nonogram_core::Axis` and `nonogram_vision::{Orientation, Point, Reason}`:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub puzzle: Puzzle,
    /// Every clue number: rows top to bottom, then columns left to right,
    /// each line in reading order. A line with no filled cells has one clue, 0.
    pub clues: Vec<Clue>,
    /// One message per failed check, from `CheckFailure`'s `Display`. Empty when every check passes.
    pub check_failures: Vec<String>,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Puzzle {
    pub orientation: Orientation,
    pub grid_width: u32,
    pub grid_height: u32,
    pub top_depth: u32,
    pub left_depth: u32,
    /// Every lattice line crossing, in the upright photo's pixels, as `Lattice::points` lists them.
    pub points: Vec<Point>,
}

impl Puzzle {
    /// The lattice these fields describe.
    pub fn lattice(&self) -> nonogram_vision::Lattice;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clue {
    pub axis: Axis,
    /// 0-based, like `ClueRef`.
    pub line: u32,
    pub index: u32,
    pub value: u32,
    /// The reader's confidence; 1.0 for clues from an override file.
    pub confidence: f32,
    pub doubtful: bool,
    /// The clue cell that holds it, as `Lattice::column_clue_cell` and
    /// `row_clue_cell` count slots. `None` when the line has more clues than its strip has cells.
    pub slot: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Grid cells row by row, `true` when filled.
    Unique { filled: Vec<bool> },
    NoSolution,
    Multiple { first: Vec<bool>, second: Vec<bool> },
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PhotoError {
    /// `ImageDecodeError`'s message.
    #[error("{0}")]
    ImageDecode(String),
    #[error("no puzzle found: {0}")]
    NoPuzzleFound(Reason),
    /// `ModelLoadError`'s message.
    #[error("{0}")]
    ModelLoad(String),
    #[error("the clues file: {0}")]
    BadClues(String),
    #[error("the clues describe a {clues_width}x{clues_height} puzzle, but the photo shows {grid_width}x{grid_height}")]
    CluesDontFit { clues_width: u32, clues_height: u32, grid_width: u32, grid_height: u32 },
}

/// Finds, reads, checks and solves the puzzle in a JPEG or PNG. With
/// `clue_override`, the text of a clues file, solves those clues instead of reading the photo's.
pub fn solve_photo(photo: &[u8], clue_override: Option<&str>) -> Result<Report, PhotoError>;

/// The report's clues as a clues file, with `?` marks on the doubtful ones.
pub fn clue_file_text(report: &Report) -> String;
```

The crate's `Cargo.toml` follows `nonogram-reader`'s: workspace edition, license and publish, and the dependencies `nonogram-core`, `nonogram-vision`, `nonogram-reader`, `image` and `thiserror`. A row's strip depth is `left_depth`, a column's is `top_depth`.

**Reading the photo** (no override): `load_photo`, `detect`, `crop_clue_cells`, `ClueReader::new`, `read_cells` for columns and rows, then `assemble_clues` with `DEFAULT_THRESHOLD`. For each line, `number_slots` gives the cell of each number in the order `assemble_clues` lists them. A clue's confidence is its cell's confidence, and it's doubtful when the file's `doubtful` holds its `ClueRef`. A line with no numbers gets one clue: value 0, index 0, slot `depth - 1`, the lowest confidence among its cells, and doubtful as the file says.

**An override:** parse it with `ClueFile::parse` first, then detect the lattice as above without loading the model, and compare the clues' size with the grid. Each clue has confidence 1.0, is doubtful when the file marks it `?`, and sits in slot `depth - count + index` when the line's `count` fits its strip, otherwise `None`. A lone `0` sits in slot `depth - 1`.

**Both:** `check` gives `check_failures`, and `solve` gives `outcome`. `clue_file_text` builds a `ClueFile` from `report.clues`, turning a lone value 0 back into an empty line, and returns `to_text()`.

- [ ] **Step 1: Write the failing tests in `tests/photos.rs`**

```rust
use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use nonogram::{
    Axis, Clue, Orientation, Outcome, PhotoError, Reason, clue_file_text, solve_photo,
};
use nonogram_core::ClueFile;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn photo(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/photos/{name}.jpg")).expect("fixture photo")
}

fn clues(name: &str) -> String {
    std::fs::read_to_string(format!("{FIXTURES}/clues/{name}.txt")).expect("clues file")
}

/// The fixture's solution, row by row.
fn solution(name: &str) -> Vec<bool> {
    std::fs::read_to_string(format!("{FIXTURES}/clues/{name}.solution.txt"))
        .expect("solution file")
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c == '#')
        .collect()
}

fn check(name: &str) {
    let report = solve_photo(&photo(name), None).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(report.outcome, Outcome::Unique { filled: solution(name) }, "{name}");
}

#[test]
fn solves_booklet_puzzle_01() {
    check("booklet-puzzle-01");
}
// One #[test] per fixture photo, all 12 in fixtures/photos/, named after it.

/// Puzzle 31's clues with its first row, `6 3`, replaced by `first_row`.
fn puzzle_31_clues_with_first_row(first_row: &str) -> String {
    clues("magazine-puzzle-31").replacen("rows\n6 3\n", &format!("rows\n{first_row}\n"), 1)
}

#[test]
fn reports_the_puzzle_it_found() {
    let p = solve_photo(&photo("magazine-puzzle-31"), None).unwrap().puzzle;
    assert_eq!(
        (p.orientation, p.grid_width, p.grid_height, p.top_depth, p.left_depth),
        (Orientation::Upright, 30, 15, 3, 5)
    );
    assert_eq!(p.points.len(), (3 + 15 + 1) * (5 + 30 + 1));
}

#[test]
fn every_read_clue_has_its_confidence_and_its_cell() {
    let report = solve_photo(&photo("magazine-puzzle-31"), None).unwrap();
    let first_row: Vec<&Clue> =
        report.clues.iter().filter(|c| c.axis == Axis::Row && c.line == 0).collect();
    // Row 1 is `6 3`, right-aligned in a 5-cell strip.
    assert_eq!(
        first_row.iter().map(|c| (c.value, c.slot)).collect::<Vec<_>>(),
        vec![(6, Some(3)), (3, Some(4))]
    );
    assert!(first_row.iter().all(|c| c.confidence > 0.0 && c.confidence <= 1.0));
    assert!(report.check_failures.is_empty());
}

#[test]
fn a_turned_photo_solves_to_the_puzzle_s_own_grid() {
    // PNG, so re-encoding loses nothing the reader needs.
    let turned = image::load_from_memory(&photo("booklet-puzzle-01")).unwrap().rotate270();
    let mut png = Vec::new();
    turned.write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
    let report = solve_photo(&png, None).unwrap();
    assert_eq!(report.puzzle.orientation, Orientation::CounterClockwise90);
    assert_eq!(report.outcome, Outcome::Unique { filled: solution("booklet-puzzle-01") });
}

#[test]
fn an_override_skips_the_reader() {
    let report =
        solve_photo(&photo("magazine-puzzle-31"), Some(&clues("magazine-puzzle-31"))).unwrap();
    assert_eq!(report.outcome, Outcome::Unique { filled: solution("magazine-puzzle-31") });
    assert!(report.clues.iter().all(|c| c.confidence == 1.0 && !c.doubtful));
}

#[test]
fn an_override_keeps_its_question_marks_and_fails_its_checks() {
    // 7 instead of 6: the row total no longer matches the columns'.
    let text = puzzle_31_clues_with_first_row("7? 3");
    let report = solve_photo(&photo("magazine-puzzle-31"), Some(&text)).unwrap();
    assert_eq!(report.outcome, Outcome::NoSolution);
    assert_eq!(report.check_failures.len(), 1, "{:?}", report.check_failures);
    assert!(report.check_failures[0].starts_with("row clues fill"));
    let doubtful: Vec<&Clue> = report.clues.iter().filter(|c| c.doubtful).collect();
    assert_eq!(doubtful.len(), 1);
    let c = doubtful[0];
    assert_eq!((c.axis, c.line, c.index, c.value, c.slot), (Axis::Row, 0, 0, 7, Some(3)));
}

#[test]
fn refuses_clues_for_another_puzzle() {
    let result = solve_photo(&photo("magazine-puzzle-31"), Some(&clues("booklet-puzzle-01")));
    assert_eq!(
        result.unwrap_err(),
        PhotoError::CluesDontFit { clues_width: 20, clues_height: 20, grid_width: 30, grid_height: 15 }
    );
}

#[test]
fn refuses_a_clues_file_that_does_not_parse() {
    let result = solve_photo(&photo("magazine-puzzle-31"), Some("rows\nx\n"));
    assert!(matches!(result, Err(PhotoError::BadClues(_))), "{result:?}");
}

#[test]
fn refuses_bytes_that_are_not_a_photo() {
    let result = solve_photo(b"not a photo", None);
    assert!(matches!(result, Err(PhotoError::ImageDecode(_))), "{result:?}");
}

#[test]
fn a_photo_without_a_puzzle_is_no_puzzle_found() {
    let mut png = Vec::new();
    RgbImage::from_pixel(400, 300, Rgb([240, 240, 240]))
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    assert_eq!(solve_photo(&png, None).unwrap_err(), PhotoError::NoPuzzleFound(Reason::NoGrid));
}

#[test]
fn the_clue_file_text_keeps_question_marks() {
    let text = puzzle_31_clues_with_first_row("6? 3");
    let report = solve_photo(&photo("magazine-puzzle-31"), Some(&text)).unwrap();
    assert_eq!(
        ClueFile::parse(&clue_file_text(&report)).unwrap(),
        ClueFile::parse(&text).unwrap()
    );
}

#[test]
fn the_draft_holds_the_read_clues() {
    let report = solve_photo(&photo("magazine-puzzle-31"), None).unwrap();
    let draft = ClueFile::parse(&clue_file_text(&report)).unwrap();
    assert_eq!(draft.clues, ClueFile::parse(&clues("magazine-puzzle-31")).unwrap().clues);
}
```

Add one unit test in `report.rs` for an empty line, which no fixture has: a hand-built `Report` whose row 0 is a single clue of value 0 gives a `clue_file_text` that parses with an empty `rows[0]`.

- [ ] **Step 2: Run them to make sure they fail**

Run: `cargo test -p nonogram`
Expected: compile errors, the crate's items not found.

- [ ] **Step 3: Implement `report.rs`, `solve.rs` and `lib.rs`**

Map `ImageDecodeError` and `ModelLoadError` to their variants with `to_string()`, and `NoPuzzleFound(reason)` to `PhotoError::NoPuzzleFound(reason)`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock crates/nonogram
git commit -m "feat: add the nonogram facade with solve_photo"
```

### Task 4: `render_overlay`

**Files:**
- Create: `crates/nonogram/src/overlay.rs`, `crates/nonogram/tests/overlay.rs`
- Modify: `crates/nonogram/src/lib.rs`

**Interfaces:**
- Consumes: `fill_cells`, `outline_cell` from Task 2; `Report`, `Puzzle::lattice`, `solve_photo` from Task 3.
- Produces: `pub fn render_overlay(photo: &[u8], report: &Report) -> Result<Vec<u8>, PhotoError>`, which returns JPEG bytes. Its only error is `ImageDecode`. `report` must come from `solve_photo` on the same photo.

Decode with `load_photo`, which applies the EXIF orientation. When the outcome is `Unique`, call `fill_cells`. Call `outline_cell` on each doubtful clue that has a slot, with `row_clue_cell` or `column_clue_cell` by its axis. Encode with `image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)`.

- [ ] **Step 1: Write the failing tests in `tests/overlay.rs`**

Copy `photo`, `clues` and `puzzle_31_clues_with_first_row` from `tests/photos.rs`.

```rust
use image::RgbImage;
use nonogram::{Outcome, Report, render_overlay, solve_photo};
use nonogram_vision::{Point, load_photo};

fn upright(bytes: &[u8]) -> RgbImage {
    load_photo(bytes).expect("decodes")
}

fn pixel_at(points: &[Point]) -> (u32, u32) {
    let n = points.len() as f64;
    let x = points.iter().map(|p| p.x).sum::<f64>() / n;
    let y = points.iter().map(|p| p.y).sum::<f64>() / n;
    (x.round() as u32, y.round() as u32)
}

/// How much darker the overlay's red channel is than the photo's, at each grid cell's center.
fn red_drops(bytes: &[u8], report: &Report) -> Vec<i32> {
    let (before, after) = (upright(bytes), upright(&render_overlay(bytes, report).unwrap()));
    let lattice = report.puzzle.lattice();
    let (width, height) = (report.puzzle.grid_width as usize, report.puzzle.grid_height as usize);
    (0..width * height)
        .map(|i| {
            let (x, y) = pixel_at(&lattice.grid_cell(i / width, i % width));
            i32::from(before[(x, y)][0]) - i32::from(after[(x, y)][0])
        })
        .collect()
}

/// Filled cells lose half their red, at least 30 even on shadowed paper; the
/// others keep it, give or take JPEG noise.
fn assert_fills_the_solution(bytes: &[u8]) {
    let report = solve_photo(bytes, None).unwrap();
    let Outcome::Unique { filled } = &report.outcome else {
        panic!("{:?}", report.outcome)
    };
    for (i, (drop, &is_filled)) in red_drops(bytes, &report).iter().zip(filled).enumerate() {
        if is_filled {
            assert!(*drop > 30, "cell {i}: red dropped by {drop}");
        } else {
            assert!(drop.abs() <= 12, "cell {i}: red changed by {drop}");
        }
    }
}

#[test]
fn the_overlay_is_the_upright_photo_as_a_jpeg() {
    // Puzzle 9's photo is stored sideways with an EXIF rotation.
    let bytes = photo("magazine-puzzle-09");
    let overlay = render_overlay(&bytes, &solve_photo(&bytes, None).unwrap()).unwrap();
    assert_eq!(&overlay[..2], &[0xFF, 0xD8]);
    assert_eq!(upright(&overlay).dimensions(), upright(&bytes).dimensions());
}

#[test]
fn solved_cells_turn_blue() {
    assert_fills_the_solution(&photo("booklet-puzzle-01"));
}

#[test]
fn the_fill_follows_a_turned_puzzle() {
    let turned = image::load_from_memory(&photo("booklet-puzzle-01")).unwrap().rotate270();
    let mut png = Vec::new();
    turned
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    assert_fills_the_solution(&png);
}

#[test]
fn an_unsolved_overlay_fills_nothing_and_outlines_doubtful_clues() {
    let bytes = photo("magazine-puzzle-31");
    let text = puzzle_31_clues_with_first_row("7? 3");
    let report = solve_photo(&bytes, Some(&text)).unwrap();
    assert!(red_drops(&bytes, &report).iter().all(|drop| drop.abs() <= 12));
    // Row 1's first clue sits in clue cell 3 of its strip. Sample the middle of that cell's top edge.
    let [top_left, top_right, _, _] = report.puzzle.lattice().row_clue_cell(0, 3);
    let after = upright(&render_overlay(&bytes, &report).unwrap());
    let p = after[pixel_at(&[top_left, top_right])];
    assert!(p[0] > 180 && p[1] < 100 && p[2] < 100, "{p:?}");
}
```

- [ ] **Step 2: Run them to make sure they fail**

Run: `cargo test -p nonogram --test overlay`
Expected: compile error, `render_overlay` not found.

- [ ] **Step 3: Implement `render_overlay`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram
git commit -m "feat: draw the solution and doubtful clues onto the photo"
```

### Task 5: `nonogram solve`

**Files:**
- Create: `crates/nonogram-cli/src/solve.rs`, `crates/nonogram-cli/tests/solve.rs`
- Modify: `crates/nonogram-cli/src/main.rs`, `crates/nonogram-cli/Cargo.toml` (add `nonogram.workspace = true`)

**Interfaces:**
- Consumes: `solve_photo`, `render_overlay`, `clue_file_text`, `Outcome` from Tasks 3 and 4.
- Produces: `fn grid_text(solution: &Solution, wide: bool) -> String` in `main.rs`, the `--wide` doubling moved out of `solve_clues` so both commands use it.

The command:

```rust
/// Solve the puzzle in a photo: print the grid, and write a draft clues file and the photo with the solution drawn on it.
Solve {
    /// Path to the photo, a JPEG or PNG.
    photo: PathBuf,
    /// Solve this corrected clues file instead of reading the photo's clues.
    #[arg(long)]
    clues: Option<PathBuf>,
    /// Directory to write `<photo name>.clues.txt` and `<photo name>.solved.jpg` into.
    #[arg(long, default_value = ".")]
    out: PathBuf,
    /// Print each cell as two characters, so the grid looks square in a terminal.
    #[arg(long)]
    wide: bool,
},
```

In order:

1. The draft is `OUT/<photo file stem>.clues.txt` and the overlay `OUT/<photo file stem>.solved.jpg`.
2. Without `--clues`, if the draft exists, print `error: {draft} already exists and may hold your corrections; solve with it: nonogram solve {photo} --clues {draft}` and exit 1, before reading anything.
3. Read the photo's bytes and the `--clues` text. On failure print `error: can't read {path}: {err}` and exit 1.
4. On a `solve_photo` error, print `error: {photo}: {err}` and exit 1. Nothing is written.
5. Create `OUT`. Without `--clues`, write the draft: the line `# Drafted from {photo}. Check every number marked ?, then solve again with --clues {draft}.` and then `clue_file_text`. Write the overlay. Print `wrote {path}` to stderr for each file. Exit 1 if a write fails.
6. Finish like `solve-clues`, with its messages. Warn on stderr when any clue is doubtful. Print each check failure as `check failed: {message}` and exit 3. Otherwise print the grid with `grid_text` and exit 0, report no solution and exit 4, or report more than one solution, print both grids and exit 5.

- [ ] **Step 1: Write the failing tests in `tests/solve.rs`**

Copy `photo`, `clues`, `fresh_dir`, `path_str` and `stderr` from `tests/export_crops.rs`. `run` passes `solve` before its arguments. Import `image::GenericImageView` for `dimensions()` and `nonogram_core::ClueFile`.

```rust
fn solution(name: &str) -> String {
    fs::read_to_string(format!("{FIXTURES}/clues/{name}.solution.txt")).unwrap()
}

#[test]
fn prints_the_grid_and_writes_the_draft_and_the_overlay() {
    let out = fresh_dir("solve-writes-both");
    let output = run(&[&photo("magazine-puzzle-31"), "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), solution("magazine-puzzle-31"));
    let draft = fs::read_to_string(out.join("magazine-puzzle-31.clues.txt")).unwrap();
    assert!(draft.starts_with("# Drafted from "), "{draft}");
    let expected = fs::read_to_string(clues("magazine-puzzle-31")).unwrap();
    assert_eq!(
        ClueFile::parse(&draft).unwrap().clues,
        ClueFile::parse(&expected).unwrap().clues
    );
    let overlay = image::open(out.join("magazine-puzzle-31.solved.jpg")).unwrap();
    let original = image::open(photo("magazine-puzzle-31")).unwrap();
    assert_eq!(overlay.dimensions(), original.dimensions());
}

#[test]
fn never_overwrites_a_draft() {
    let out = fresh_dir("solve-keeps-draft");
    fs::create_dir_all(&out).unwrap();
    let draft = out.join("magazine-puzzle-31.clues.txt");
    fs::write(&draft, "# my corrections\n").unwrap();
    let output = run(&[&photo("magazine-puzzle-31"), "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("--clues"), "{}", stderr(&output));
    assert_eq!(fs::read_to_string(&draft).unwrap(), "# my corrections\n");
    assert!(!out.join("magazine-puzzle-31.solved.jpg").exists());
}

#[test]
fn solves_corrected_clues_without_writing_a_draft() {
    let out = fresh_dir("solve-with-clues");
    let output = run(&[
        &photo("magazine-puzzle-31"),
        "--clues",
        &clues("magazine-puzzle-31"),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), solution("magazine-puzzle-31"));
    assert!(out.join("magazine-puzzle-31.solved.jpg").exists());
    assert!(!out.join("magazine-puzzle-31.clues.txt").exists());
}

#[test]
fn exits_3_and_still_writes_the_overlay_when_a_check_fails() {
    let out = fresh_dir("solve-check-fails");
    fs::create_dir_all(&out).unwrap();
    let fixed = out.join("fixed.txt");
    let text = fs::read_to_string(clues("magazine-puzzle-31")).unwrap();
    fs::write(&fixed, text.replacen("rows\n6 3\n", "rows\n7? 3\n", 1)).unwrap();
    let output = run(&[
        &photo("magazine-puzzle-31"),
        "--clues",
        path_str(&fixed),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(3));
    assert!(stderr(&output).contains("check failed"), "{}", stderr(&output));
    assert!(out.join("magazine-puzzle-31.solved.jpg").exists());
}

#[test]
fn exits_1_and_writes_nothing_for_clues_of_another_size() {
    let out = fresh_dir("solve-wrong-size");
    let output = run(&[
        &photo("magazine-puzzle-31"),
        "--clues",
        &clues("booklet-puzzle-01"),
        "--out",
        path_str(&out),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let message = stderr(&output);
    assert!(message.contains("20x20") && message.contains("30x15"), "{message}");
    assert!(!out.exists());
}

#[test]
fn exits_1_for_a_file_that_is_not_a_photo() {
    let out = fresh_dir("solve-not-a-photo");
    let output = run(&[&clues("magazine-puzzle-31"), "--out", path_str(&out)]);
    assert_eq!(output.status.code(), Some(1));
}
```

- [ ] **Step 2: Run them to make sure they fail**

Run: `cargo test -p nonogram-cli --test solve`
Expected: all fail, because clap rejects the unknown `solve` subcommand.

- [ ] **Step 3: Implement the command and `grid_text`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram-cli`
Expected: all pass, `solve_clues`' `--wide` test included.

- [ ] **Step 5: Try it end to end**

Run: `cargo run --release -p nonogram-cli -- solve fixtures/photos/booklet-puzzle-14.jpg --out target/solve-demo`
Expected: the 30×30 grid on stdout, and two `wrote` lines on stderr. Open `target/solve-demo/booklet-puzzle-14.solved.jpg`: the solved cells are blue, aligned with the printed grid all the way to its far corner, and no clue cell is outlined unless the draft has a `?`.

- [ ] **Step 6: Commit**

```bash
git add Cargo.lock crates/nonogram-cli
git commit -m "feat(cli): add nonogram solve"
```

### Task 6: Update the spec and verify

**Files:**
- Modify: `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md`

- [ ] **Step 1: Record what Plan 4 built**

In the spec:
- In the Architecture table, replace the `nonogram` row's text with the facade's actual API: `solve_photo`, `render_overlay` returning JPEG bytes, `clue_file_text`, and the report types. Add `fill_cells` and `outline_cell` to the `nonogram-vision` row and `read_cells` and `number_slots` to the `nonogram-reader` row.
- In the Testing section, replace the "End to end" line: every fixture photo goes through `solve_photo` to its fixture's solution, and so does a turned photo. Add an "Overlay" line for the pixel checks in `nonogram-vision`'s `overlay.rs` and `crates/nonogram/tests/overlay.rs`.
- In the bootstrap loop's step 4, replace "From Plan 4 on, `nonogram solve` writes the same draft." with how `nonogram solve` fits the loop: it writes the draft, and `--clues` solves the corrected one.

- [ ] **Step 2: Run every check**

Run:
```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
Expected: no output from `fmt`, no warnings from `clippy`, and every test passes.

- [ ] **Step 3: Commit**

```bash
git add docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md
git commit -m "docs: record what Plan 4 built in the spec"
```
