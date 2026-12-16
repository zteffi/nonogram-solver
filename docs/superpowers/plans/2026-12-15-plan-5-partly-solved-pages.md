# Plan 5: Partly solved pages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Find the puzzle on a page the owner has partly solved in pen, and read every grid cell as filled, dotted or blank.

**Architecture:** Detection gains a *covered ground* mask: ink blobs wider than any printed line. Line masks drop covered pixels, the tracer bridges long gaps only through cover, and thick-line measurement skips covered stretches. A new `read_marks` warps each grid cell and measures its ink. The marks live in `nonogram-core` as `Mark` and `Marks`, with a text format, so Plan 6's `check_page` can use them. `nonogram read-marks` prints a draft marks file.

**Tech Stack:** Rust 2024 workspace, `image`, `imageproc`, `clap`; `exiftool` for fixture photos.

**Spec:** `docs/superpowers/specs/2026-12-15-hints-and-android-app-design.md` (sections "Detection on partly solved pages", "Reading the marks", "Testing", "Anti-goals"), which extends `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md` ("Finding the puzzle").

## Global Constraints

- Pure Rust. No dependency the workspace doesn't already have. `nonogram-vision` may add `nonogram-core.workspace = true`.
- **Clean pages don't regress:** every existing test in `crates/nonogram-vision/tests/detect_photos.rs` and `crates/nonogram/tests/photos.rs` passes with its expected values unchanged.
- **Never a wrong lattice:** a page detection can't handle fails with `NoPuzzleFound`, never with a lattice of the wrong size or position.
- **Never a false mark:** when `read_marks` isn't sure, the cell reads `Blank`.
- Pixel settings in `detect.rs` are for the working image, whose long side is `WORKING_SIZE` = 2000 pixels.
- **Marks file:** one line per grid row, one character per cell: `#` filled, `x` dotted or crossed, `.` blank. Blank lines are ignored. There are no comments, because `#` is a cell. (This departs from the design's sample, which Task 8 corrects.)
- Fixture photos are GPS-stripped with `exiftool -gps:all= -overwrite_original`, keeping the orientation tag. Never `git add` anything under `samples/`.
- CLI exit codes: 0 success, 1 bad input, 2 usage error (clap).
- Commit straight to `main`. End every commit message with a blank line and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **A clean page detects exactly as before.** Covered ground must stay empty, or harmless, on printed lines, bold digits, thick-line crossings and red ink. Pinned by the unchanged existing tests (Task 2, Step 7) and by every clean fixture reading all `Blank` (Task 5).
2. **A fill over a thick line or across a 5-cell boundary** must not hide the thick line or make a thin neighbor look thick. Pinned by `a_thin_line_along_a_filled_row_stays_thin` and `finds_a_grid_with_filled_cells` (Task 2).
3. **A fill touching the grid's outer frame** must not cut the frame short, or the puzzle looks cut off. Pinned in `finds_a_grid_with_filled_cells` (Task 2).
4. **A mostly filled page** must give the right lattice or `NoPuzzleFound`, never a wrong one. Pinned by `a_mostly_filled_grid_is_found_or_rejected` (Task 2).
5. **Ink spilling over a border** must leave the neighbor cell `Blank`, and a printed thick line at a cell's edge must never count as a mark. Pinned by `spill_into_a_neighbor_reads_blank` (Task 5) and the clean-fixture test (Task 5).

---

### Task 1: Partly solved fixture photos (human, then agent)

**Files:**
- Create: `fixtures/partly-solved/<name>.jpg` for each photo
- Create: `fixtures/partly-solved/README.md`

**Interfaces:**
- Produces: the photos and `README.md`, which every later task reads. `<name>` is `<layout>-puzzle-<NN>`, as in `fixtures/photos/`, where `<layout>` is `booklet` or `magazine`. Later photos of the same puzzle get `-b`, `-c` and so on, in the order they were taken.

**Status, 2026-12-16:** Steps 1 to 4 are done, except the deliberately wrong cells. The owner supplied 12 Pixel photos of booklet puzzles 31, 32 and 36, plus `03.jpg`, all in blue or black pen. `README.md` lists them. Puzzles 31 and 32 already had clues files, and puzzle 36 got one with a blank photo, `fixtures/photos/booklet-puzzle-36.jpg`, so Task 3 only needs booklet puzzle 3's. What's missing from the list below: a magazine page and crosses (the owner uses dots). The owner reports that puzzles 31 and 32 have mistakes but doesn't know where, so Task 7 locates them and fills in `README.md`'s last column. Task 5's synthetic tests cover crosses.

- [x] **Step 1 (owner): Take the photos.**

  Ask the owner for these, and wait until they reply. Take at least 5 photos of partly solved puzzles with the Pixel, from both the booklet and the magazine. Together they must include:
  - fills that spill over cell borders and cover parts of thick lines;
  - dots and crosses for known-empty cells;
  - at least one page with a deliberately wrong fill, and one with a deliberately wrong dot;
  - one page with almost nothing filled, and one about half filled.

  Puzzles that already have a clues file save work later: booklet 01, 05, 07, 08, 14, 15, 27, 31, 32 and 42, and magazine 09 and 31 (`fixtures/clues/`). Put the photos in `samples/partly-solved/`, along with `~/Downloads/03.jpg`, which is booklet puzzle 3. For each photo, the owner reports the layout, the puzzle number, and every deliberately wrong cell as (row, column), 1-based from the grid's top-left.

- [x] **Step 2: Copy each photo into `fixtures/partly-solved/` and strip GPS.**

  ```bash
  cp samples/partly-solved/03.jpg fixtures/partly-solved/booklet-puzzle-03.jpg
  exiftool -gps:all= -overwrite_original fixtures/partly-solved/booklet-puzzle-03.jpg
  exiftool -gps:all fixtures/partly-solved/booklet-puzzle-03.jpg   # expect no output
  exiftool -Orientation fixtures/partly-solved/booklet-puzzle-03.jpg   # still present
  ```

- [x] **Step 3: Write `fixtures/partly-solved/README.md`.**

  It holds one table row per photo: the file name, the layout, the puzzle number, and the deliberately wrong cells as (row, column), 1-based, or "none". Under the table, add one sentence: wrong cells are the owner's deliberate mistakes, which Plan 6's corrections are tested against.

- [x] **Step 4: Commit.**

  ```bash
  git add fixtures/partly-solved/
  git commit -m "test(fixtures): add partly solved photos"
  ```

### Task 2: Detection through covered ground

This task needs judgment: the tests below fix the behavior, and the constants come from the fixtures. Use the most capable model.

**Files:**
- Create: `crates/nonogram-vision/src/cover.rs`
- Modify: `crates/nonogram-vision/src/lib.rs` (add `mod cover;`)
- Modify: `crates/nonogram-vision/src/detect.rs` (`Traced`, `trace`, `TRACE`, a `COVER` constant, the debug images)
- Modify: `crates/nonogram-vision/src/lines.rs` (`TraceSettings`, `trace_lines`)
- Modify: `crates/nonogram-vision/src/rhythm.rs` (`chains`, `ink_weight`)
- Modify: `crates/nonogram-vision/src/structure.rs` (`find_lattice` passes cover through)
- Modify: `crates/nonogram-vision/src/drawing.rs` (a fill helper for tests)
- Test: `crates/nonogram-vision/tests/detect_partly_solved.rs`

**Interfaces:**
- Consumes: the photos from Task 1.
- Produces:
  - `pub(crate) fn find_cover(gray: &GrayImage, settings: CoverSettings) -> GrayImage` in `cover.rs`. It returns a mask with `INK` (255) on covered pixels. `gray` is the working image's darkest channel. `CoverSettings`' fields are the implementer's.
  - `Traced` gains `pub cover: GrayImage`.
  - `TraceSettings` gains `pub max_covered_gap: f64`. The signature becomes `trace_lines(mask: &GrayImage, direction: Direction, settings: TraceSettings, cover: &GrayImage) -> Vec<Line>`.
  - `rhythm::chains` and `structure::find_lattice` each gain a `cover: &GrayImage` parameter after `flat`.
  - A debug image named `covered`, added right after `lines`.
  - In `drawing.rs`: `Sketch::fill_cell(&self, image: &mut RgbImage, row: usize, column: usize)`, which paints grid cell (row, column) solid black from line to line, covering both borders.

**The method.** The design fixes the idea. These are the facts a builder can't see from the code:

- *Why `03.jpg` fails:* `threshold` is adaptive, with a radius of 12, so a pen fill wider than about 25 pixels comes out hollow. Its outline then looks like lines. `flatten`, with a radius of 40, also lightens fills wider than about 80 pixels. So `find_cover` must not work from `ink` or `flat`. Judge darkness against a paper brightness that a big fill can't drag down: for example, a local maximum over a radius several cells wide, taken on a downscaled copy.
- *Cover itself:* keep dark regions that survive a morphological opening with a square wider than `TRACE.max_thickness` (14), so lines, digits and dots drop out. Close small holes first, so hatched pen strokes count as one blob. Then grow the result by a small margin, so the fill's ragged edge and spill are covered too.
- *Line masks:* clear covered pixels from both masks in `trace`, before `trace_lines`.
- *Bridging:* in `trace_lines`, a gap longer than `max_gap` may still join two pieces when it is at most `max_covered_gap` long, the offsets meet as they do today, and nearly all of the gap lies in cover. To check that, follow the group's `offset_along` across the gap. Gaps in open paper keep today's 30-pixel limit.
- *Thickness:* `ink_weight` skips positions where the line's center is covered. A line that is mostly covered falls back to its uncovered samples. With none at all, its weight is the median of its neighbors.

- [ ] **Step 1: Write the failing unit tests.**

  In `cover.rs`, using `Sketch::new((15, 10), (4, 3))` drawn into an `RgbImage`, then `darkest_channel`:

  ```rust
  #[test]
  fn covers_filled_cells_but_not_lines_or_dots() {
      // Fill cells (2, 3), (2, 4) and (2, 5), draw a 6-pixel dot in the middle of (6, 8).
      // Every pixel at the filled cells' centers is covered.
      // No pixel is covered at the dot's center, or on the midpoint of any
      // grid line segment at least one cell away from the fills.
  }

  #[test]
  fn covers_a_large_solid_block() {
      // Fill an 8x8 block of cells, rows 1..9 and columns 3..11.
      // The block's center pixel and all four of its corner cells' centers are covered.
  }

  #[test]
  fn covers_a_hatched_fill() {
      // In cell (4, 4), draw diagonal strokes 2 px wide and 2 px apart instead of a solid fill.
      // The cell's center pixel is covered.
  }
  ```

  In `lines.rs`, on a 700×200 mask:

  ```rust
  #[test]
  fn bridges_a_long_gap_only_through_cover() {
      // A 2-px horizontal line at y = 100 from x = 0 to 199, and again from x = 400 to 599.
      // With an empty cover: two lines.
      // With cover over x = 190..=410, y = 80..=120: one line whose gaps are [(199.0, 400.0)].
  }

  #[test]
  fn doesnt_bridge_to_another_line_through_cover() {
      // The same two pieces, the second at y = 112 instead, with the same cover: two lines.
  }
  ```

  In `rhythm.rs`, extend `chain_cells` to pass `&traced.cover`, then:

  ```rust
  #[test]
  fn a_thin_line_along_a_filled_row_stays_thin() {
      // PUZZLE with every cell of grid row 2 filled.
      // chain_cells gives (Some(vec![5, 5]), Some(vec![5, 5, 5])), as for the clean PUZZLE.
  }
  ```

  In `detect.rs`'s tests:

  ```rust
  #[test]
  fn finds_a_grid_with_filled_cells() {
      // Sketch::new((15, 10), (4, 3)), with these filled: (0, 0) to (0, 4), which touch the
      // outer frame; (4, 4), (4, 5), (5, 4) and (5, 5), across the thick lines' crossing;
      // and column 14 from row 3 to row 7, along the right frame.
      // detect gives Ok with grid_width 15, grid_height 10, top_depth 4, left_depth 3, Orientation::Upright.
  }

  #[test]
  fn a_mostly_filled_grid_is_found_or_rejected() {
      // Fill 90% of the grid's cells: every cell except where (row + 2 * column) % 10 == 0.
      // detect gives either Ok with grid (15, 10) and depths (4, 3), or Err. Never Ok with anything else.
  }
  ```

- [ ] **Step 2: Run the unit tests and see them fail.**

  Run: `cargo test -p nonogram-vision --lib`
  Expected: compile errors for `find_cover`, `fill_cell` and the new parameters.

- [ ] **Step 3: Implement covered ground, bridging and thickness as described above.** Add `COVER` and `max_covered_gap` next to the other settings in `detect.rs`, each with a one-line comment that gives its reason in pixels of the working image.

- [ ] **Step 4: Run the unit tests and see them pass.**

  Run: `cargo test -p nonogram-vision --lib`
  Expected: every test passes, old and new.

- [ ] **Step 5: Write the photo tests.**

  For each Task 1 photo, count the grid's width and height, and both strips' depths in clue cells, in the photo. Run `cargo run --release -p nonogram-cli -- detect PHOTO --debug-dir /tmp/claude-1000/plan5-detect/<name>` and view the `lattice` image to confirm the counts once detection works. Write the tests in `crates/nonogram-vision/tests/detect_partly_solved.rs` in `detect_photos.rs`'s style, with `PHOTOS` pointing at `fixtures/partly-solved`:

  ```rust
  #[test]
  fn booklet_puzzle_03() {
      // Partly solved: a 14-cell fill along row 6 touches the right frame.
      check("booklet-puzzle-03", (20, 15, TOP, LEFT)); // TOP and LEFT counted in the photo
  }
  ```

- [ ] **Step 6: Run the photo tests and make them pass.**

  Run: `cargo test --release -p nonogram-vision --test detect_partly_solved`
  Expected: PASS. If a photo fails, look at its `covered`, `lines` and `candidates` debug images, adjust the settings, and rerun Step 4 and Step 7 after each change.

- [ ] **Step 7: Run the clean photo tests unchanged.**

  Run: `cargo test --release -p nonogram-vision --test detect_photos && cargo test --release -p nonogram --test photos`
  Expected: PASS, with no change to either file.

- [ ] **Step 8: Commit.**

  ```bash
  git add crates/nonogram-vision/
  git commit -m "feat(vision): find puzzles on partly solved pages"
  ```

### Task 3: Clues files for the partly solved puzzles

**Files:**
- Create: `fixtures/clues/<name>.txt` and `fixtures/clues/<name>.solution.txt` for each Task 1 puzzle that has none yet
- Test: `crates/nonogram/tests/partly_solved.rs`

**Interfaces:**
- Consumes: Task 2's detection.
- Produces: a clues file and a solution file for every partly solved photo, found by the photo's puzzle name with its letter suffix dropped.

- [ ] **Step 1: Draft each missing clues file.**

  Run: `cargo run --release -p nonogram-cli -- read-clues fixtures/partly-solved/<name>.jpg > fixtures/clues/<name>.txt`

- [ ] **Step 2: Correct each draft.** For every number marked `?`, view that clue cell in the photo, fix the number and remove the `?`. Replace the draft's first comment line with `# <name>, typed from the photo and checked by solving.`

- [ ] **Step 3: Check that it solves.**

  Run: `cargo run --release -p nonogram-cli -- solve-clues fixtures/clues/<name>.txt`
  Expected: exit 0 and a grid. If it reports no solution or more than one, a number is still wrong: compare each line with the photo again. Then save the grid as `fixtures/clues/<name>.solution.txt`, in the same format as the existing solution files.

- [ ] **Step 4: Write the end-to-end tests.** In `crates/nonogram/tests/partly_solved.rs`, follow `photos.rs`: `photo(name)` reads `fixtures/partly-solved/<name>.jpg`, and `solution(name)` reads `fixtures/clues/<puzzle>.solution.txt`. Write one test per photo, named `solves_<name with _ for ->`, asserting `solve_photo(&photo(name), None)` gives `Outcome::Unique { filled: solution(name) }`.

- [ ] **Step 5: Run them.**

  Run: `cargo test --release -p nonogram --test partly_solved`
  Expected: PASS. If a photo fails only because the reader misreads a clue, compare `report.clues` with the clues file to confirm it. The clue strips are untouched by pen, so that's a reader problem, not a detection one. Mark that test `#[ignore = "the reader misreads <which clues>; retrain with this photo"]`, and record it in the task report.

- [ ] **Step 6: Commit.**

  ```bash
  git add fixtures/clues/ crates/nonogram/tests/partly_solved.rs
  git commit -m "test: solve the partly solved photos end to end"
  ```

### Task 4: `Mark` and the marks file

**Files:**
- Create: `crates/nonogram-core/src/marks.rs`
- Modify: `crates/nonogram-core/src/lib.rs`

**Interfaces:**
- Produces, re-exported from `nonogram_core`:

  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum Mark { Blank, Filled, Dotted }

  /// What's drawn in each grid cell, row by row.
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct Marks { pub width: usize, pub height: usize, pub cells: Vec<Mark> }

  impl Marks {
      pub fn blank(width: usize, height: usize) -> Marks;
      pub fn get(&self, row: usize, column: usize) -> Mark;
      pub fn parse(text: &str) -> Result<Marks, MarksError>;
      /// One line per row, each ending in `\n`.
      pub fn to_text(&self) -> String;
  }

  /// Line numbers are 1-based.
  #[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
  pub enum MarksError {
      #[error("line {line_no}: `{character}` isn't `#`, `x` or `.`")]
      BadCharacter { line_no: usize, character: char },
      #[error("line {line_no}: {found} cells, but the first row has {expected}")]
      RaggedRow { line_no: usize, expected: usize, found: usize },
      #[error("the marks file has no rows")]
      Empty,
  }
  ```

- [ ] **Step 1: Write the failing tests** in `marks.rs`:

  ```rust
  #[test]
  fn parses_and_prints_each_mark() {
      let marks = Marks::parse("#x.\n...\n").unwrap();
      assert_eq!((marks.width, marks.height), (3, 2));
      assert_eq!(marks.get(0, 0), Mark::Filled);
      assert_eq!(marks.get(0, 1), Mark::Dotted);
      assert_eq!(marks.get(1, 2), Mark::Blank);
      assert_eq!(marks.to_text(), "#x.\n...\n");
  }

  #[test]
  fn ignores_blank_lines_and_surrounding_spaces() {
      assert_eq!(Marks::parse("\n  #.  \n\n.#\n").unwrap().to_text(), "#.\n.#\n");
  }

  #[test]
  fn rejects_bad_files() {
      assert_eq!(Marks::parse("#o\n"), Err(MarksError::BadCharacter { line_no: 1, character: 'o' }));
      assert_eq!(Marks::parse("##\n#\n"), Err(MarksError::RaggedRow { line_no: 2, expected: 2, found: 1 }));
      assert_eq!(Marks::parse("\n\n"), Err(MarksError::Empty));
  }

  #[test]
  fn blank_has_every_cell_blank() {
      assert_eq!(Marks::blank(2, 1).to_text(), "..\n");
  }
  ```

- [ ] **Step 2: Run them and see them fail.**
  Run: `cargo test -p nonogram-core marks`
  Expected: compile errors, `Marks` not found.

- [ ] **Step 3: Implement `marks.rs` and re-export `Mark`, `Marks` and `MarksError` from `lib.rs`.** Add the file format to the module doc, as `clue_file.rs` does.

- [ ] **Step 4: Run them and see them pass.**
  Run: `cargo test -p nonogram-core`
  Expected: PASS.

- [ ] **Step 5: Commit.**

  ```bash
  git add crates/nonogram-core/
  git commit -m "feat(core): add marks and the marks file"
  ```

### Task 5: Reading the marks

**Files:**
- Create: `crates/nonogram-vision/src/marks.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`, `crates/nonogram-vision/Cargo.toml` (`nonogram-core.workspace = true`)
- Test: `crates/nonogram-vision/tests/read_marks_photos.rs`

**Interfaces:**
- Consumes: `Mark` and `Marks` (Task 4); `Lattice::grid_cell`, `warp_cell` and `darkest_channel`.
- Produces: `pub fn read_marks(photo: &RgbImage, lattice: &Lattice) -> Marks` and `pub fn draw_marks(photo: &mut RgbImage, lattice: &Lattice, marks: &Marks)`, both re-exported from `nonogram_vision`. `draw_marks` fills `Filled` cells with `fill_cells`' blue, outlines `Dotted` cells with `outline_cell`'s red, and leaves `Blank` cells alone.

**The method.** Warp each grid cell from the darkest channel into a patch with `warp_cell`. Measure only the patch's middle, dropping about a fifth of it on each side, so borders and spill from neighbors don't count. A filled cell holds no paper, so judge darkness against the paper around the cell, never against the cell alone. Then:
- `Filled`: most of the middle is dark.
- `Dotted`: a small share of the middle is dark, and it sits near the center or along both diagonals, as a cross does.
- `Blank`: almost nothing in the middle is dark.
- Anything between those bands is `Blank`.

Name each threshold as a constant with a one-line reason.

- [ ] **Step 1: Write the failing unit tests** in `marks.rs`, on `Sketch::new((15, 10), (4, 3))` with `cell: 40`, with the lattice from `detect`:

  ```rust
  #[test]
  fn reads_filled_dotted_crossed_and_blank_cells() {
      // Filled: (0, 0) and (0, 1) via fill_cell. Dot: a 7-px disc at (1, 1)'s center.
      // Cross: two 3-px diagonal strokes corner to corner in (2, 2), stopping 6 px short of the borders.
      // Expected: those cells Filled, Filled, Dotted, Dotted; every other cell Blank.
  }

  #[test]
  fn a_hatched_fill_reads_filled() {
      // (3, 3): diagonal strokes 3 px wide, 2 px apart, across the whole cell.
  }

  #[test]
  fn spill_into_a_neighbor_reads_blank() {
      // (3, 3) filled, plus a solid band 6 px into (3, 4) along their shared border.
      // (3, 4) reads Blank.
  }

  #[test]
  fn a_faint_smudge_reads_blank() {
      // A 20x20-px square of gray 200 in the middle of (5, 5). (5, 5) reads Blank.
  }
  ```

- [ ] **Step 2: Write the failing clean-photo test** in `crates/nonogram-vision/tests/read_marks_photos.rs`: for every photo in `fixtures/photos/`, `read_marks(&photo, &detect(&photo, None).unwrap())` equals `Marks::blank(grid_width, grid_height)`. Write one test per photo, as `detect_photos.rs` does, so a failure names the photo.

- [ ] **Step 3: Run both and see them fail.**
  Run: `cargo test -p nonogram-vision marks && cargo test --release -p nonogram-vision --test read_marks_photos`
  Expected: compile errors, `read_marks` not found.

- [ ] **Step 4: Implement `read_marks` and `draw_marks`.**

- [ ] **Step 5: Run both and see them pass.** Same commands. Expected: PASS.

- [ ] **Step 6: Commit.**

  ```bash
  git add crates/nonogram-vision/
  git commit -m "feat(vision): read each grid cell as filled, dotted or blank"
  ```

### Task 6: `nonogram read-marks`

**Files:**
- Create: `crates/nonogram-cli/src/read_marks.rs`
- Modify: `crates/nonogram-cli/src/main.rs` (the `ReadMarks` command)
- Test: `crates/nonogram-cli/tests/read_marks.rs`

**Interfaces:**
- Consumes: `read_marks` and `draw_marks` (Task 5).
- Produces: `nonogram read-marks PHOTO [--debug-image PATH]`, with the doc comment "Read what's drawn in each grid cell of a photo and print it as a draft marks file." It prints `Marks::to_text()` to stdout and nothing else, so `> file` gives a valid marks file. Notes go to stderr. `--debug-image PATH` writes the photo, upright, with `draw_marks` applied, as JPEG quality 90 or PNG by the path's extension. Exits 1 with `error: <path>: <message>` when the photo can't be read, decoded or detected, or when the debug image can't be written.

- [ ] **Step 1: Write the failing tests**, copying `run` and the photo helpers from `tests/read_clues.rs`:

  ```rust
  #[test]
  fn a_clean_page_reads_all_blank() {
      // read-marks fixtures/photos/booklet-puzzle-08.jpg: exit 0, stdout is 20 lines of 20 `.`.
  }

  #[test]
  fn the_output_parses_as_a_marks_file() {
      // read-marks fixtures/partly-solved/booklet-puzzle-03.jpg: exit 0,
      // Marks::parse(stdout) is Ok with width 20 and height 15, and holds at least one Filled.
  }

  #[test]
  fn writes_the_debug_image() {
      // With --debug-image DIR/03.png: the file decodes, with the upright photo's dimensions.
  }

  #[test]
  fn a_file_that_isnt_a_photo_is_bad_input() {
      // A text file as PHOTO: exit 1, stderr starts with "error: ".
  }
  ```

- [ ] **Step 2: Run them and see them fail.**
  Run: `cargo test --release -p nonogram-cli --test read_marks`
  Expected: FAIL, clap rejects `read-marks` with exit 2.

- [ ] **Step 3: Implement `read_marks.rs`,** in `read_clues.rs`'s style, using `photo_file::load`.

- [ ] **Step 4: Run them and see them pass.** Same command. Expected: PASS.

- [ ] **Step 5: Commit.**

  ```bash
  git add crates/nonogram-cli/
  git commit -m "feat(cli): add nonogram read-marks"
  ```

### Task 7: Marks files for the partly solved photos

**Files:**
- Create: `fixtures/partly-solved/<name>.marks.txt` for each photo
- Modify: `crates/nonogram-vision/tests/read_marks_photos.rs`
- Modify, if tuning is needed: `crates/nonogram-vision/src/marks.rs` (constants only)

**Interfaces:**
- Consumes: `nonogram read-marks` (Task 6), the solution files (Task 3), and the deliberate mistakes in `README.md` (Task 1).
- Produces: a checked marks file per photo, which Plan 6's `check_page` tests use.

- [ ] **Step 1: Draft each marks file.**
  Run: `cargo run --release -p nonogram-cli -- read-marks fixtures/partly-solved/<name>.jpg --debug-image /tmp/claude-1000/plan5-marks/<name>.jpg > fixtures/partly-solved/<name>.marks.txt`

- [ ] **Step 2: Check each draft against the photo.** View the debug image next to the photo, row by row, zooming into crops, and fix every cell the reader got wrong. Then check each file against its solution: every `#` must be filled in the solution and every `x` must be empty in it, except the deliberate mistakes in `README.md`. Each disagreement is either a misread, so fix the file, or a real mistake on the paper. The owner says puzzles 31 and 32 have mistakes without knowing where, so confirm each suspected one in a zoomed crop of the photo, and check that it persists in that puzzle's later photos. Record every confirmed mistake in `README.md`'s last column, and list them in the task report for the owner to check. These files are ground truth: edit them by what's on the paper, never to match the reader.

- [ ] **Step 3: Write the photo tests.** In `read_marks_photos.rs`, add one test per partly solved photo. It compares `read_marks` with the marks file:
  - no cell reads `Filled` or `Dotted` unless the file has the same mark there, so there are no false marks;
  - at least 98% of all cells match.

  On failure, print each disagreeing cell as `(row, column): read X, file Y`, 1-based.

- [ ] **Step 4: Run them.**
  Run: `cargo test --release -p nonogram-vision --test read_marks_photos`
  Expected: PASS. If not, tune the constants in `marks.rs`, then rerun this and `cargo test -p nonogram-vision marks` after each change. If 98% can't be reached without false marks, stop and report the cells: the design's fallback is a trained classifier, and that's the owner's call.

- [ ] **Step 5: Commit.**

  ```bash
  git add fixtures/partly-solved/ crates/nonogram-vision/
  git commit -m "test(fixtures): add marks files for the partly solved photos"
  ```

### Task 8: Update the specs and verify

**Files:**
- Modify: `docs/superpowers/specs/2026-12-15-hints-and-android-app-design.md`
- Modify: `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md`

- [ ] **Step 1: Correct the design's marks file.** In "Reading the marks", replace the sample's comment line and its sentence. Marks files have no comments, since `#` is a filled cell, and blank lines are ignored. Mention `--debug-image`. Change `read_marks`' signature to return `Marks`, and say that `Mark` and `Marks` live in `nonogram-core`.

- [ ] **Step 2: Update the main spec.**
  - Architecture table: `nonogram-core` adds "`Mark`, `Marks` and the marks file". `nonogram-vision` adds "finds puzzles on partly solved pages through covered ground; `read_marks` and `draw_marks`".
  - "Finding the puzzle": add a short paragraph after step 2 on covered ground, bridging through cover, and thickness measured outside it, pointing at the Phase 5 design.
  - Testing: add one line each for the partly solved fixtures (`crates/nonogram-vision/tests/detect_partly_solved.rs`, `crates/nonogram/tests/partly_solved.rs`) and for `read_marks_photos.rs`.
  - Roadmap item 5: Plan 5's path, `docs/superpowers/plans/2026-12-15-plan-5-partly-solved-pages.md`.

- [ ] **Step 3: Run every check.**
  Run: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --release`
  Expected: all clean. Any test marked `#[ignore]` in Task 3 shows as ignored, and is listed in the task report.

- [ ] **Step 4: Commit.**

  ```bash
  git add docs/
  git commit -m "docs: record what Plan 5 built in the specs"
  ```
