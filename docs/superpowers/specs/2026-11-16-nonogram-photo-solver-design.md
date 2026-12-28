# Nonogram photo solver: design

**Status:** We reviewed the architecture and puzzle detection during brainstorming. Sections marked *(not yet reviewed)* hold defaults chosen when we moved to planning. Review each one before the plan that implements it starts.

## Goal

Take a phone photo of a printed single-color nonogram, read its clues, solve it, and draw the solution back onto the photo. The core is a Rust library that an Android app can use later through BoltFFI.

## What the sample photos show

There are eleven photos in `samples/`, taken in 2018–2026 on Samsung, Fairphone and Pixel phones. `fixtures/photos/` holds GPS-stripped copies of all eleven, named after the complete puzzle each one shows; on a page with two, that's the larger one, which detection picks.

- **Layouts:** There are three:
  - the *Maľované krížovky* magazine: two puzzles per page, a round number badge, dotted clue lines and condensed bold digits, sometimes printed in red ink;
  - a booklet with a V-shaped page header and a large italic puzzle number: usually one puzzle per page, though some pages hold two, and regular sans-serif digits. Some pages print clue cells narrower than grid cells, 0.84–0.88 of the grid pitch in puzzles 31 and 32;
  - a gray-framed booklet: very large grids, a gray clue background, and some puzzles printed rotated 90°. The booklet is no longer available for new photos, so its one photo is out of the fixtures for now.
- **Grid sizes:** from 30×15 to 30×45, 15 to 45 cells per side, not always square. A thick line marks every 5th cell. The clue strips are 3 to 11 cells deep.
- **Clue cells:** each clue number sits in its own cell of the clue lattice and has one or two digits. The largest seen is 24.
- **Photo problems:** page curvature near the spine, perspective, fingers covering cells, out-of-focus areas, shadows, EXIF rotation, and Pixel Ultra HDR JPEGs.

## Decisions

| Topic | Decision | Why |
|---|---|---|
| Language | Rust for everything that ships; Python only to train the clue reader | You prefer Rust. The pure-Rust crates cover the image operations we need |
| Layouts | Detect the puzzle by its structure, not by page layout | Titles, badges and page numbers are never read. A new layout needs only training crops for its font |
| Image processing | `imageproc` + `image` + `nalgebra` | Pure Rust, so it builds for Android with `cargo-ndk` and no native dependencies |
| Clue reader | Small CNN trained in PyTorch, exported to ONNX, run with `tract` | One fixed font needs only a tiny model. `tract` is pure Rust |
| Solver | `nonogrid` 0.7.3 (MIT), default features off | Rust and fast on 30×30 puzzles. Its own search can miss solutions, so `solve.rs` wraps it in a branching search that finds a second solution whenever one exists |
| Misread clues | Report them and let the user correct them | The CLI's draft clues file takes the corrections. The Android app stops with an error instead: see `2026-12-15-hints-and-android-app-design.md` |
| Training labels | Clue files, bootstrapped | The first files are typed by hand. After that, the model drafts them and you correct its mistakes |
| Android bindings | BoltFFI (`boltffi pack android`), added after v1 | It generates the Kotlin bindings and the per-ABI `.so` files in one step |
| Fallback | The `opencv` crate, for a single operation only | Only if one operation proves too hard in pure Rust |

## Architecture

| Crate | Responsibility |
|---|---|
| `nonogram-core` | `Clues`, `Solution`, `Mark`, `Marks` and the marks file, the clues file format, clue checks, the `nonogrid` wrapper, the line solver and `check_page` |
| `nonogram-vision` | Photo → `Lattice` (a photo position for every line crossing, the clue-cell crops, the orientation); finds puzzles on partly solved pages through covered ground; `read_marks` and `draw_marks`; draws the overlay with `fill_cells` and `outline_cell`; draws `cross_cell`, `tint_line` and `dot_cell` |
| `nonogram-reader` | Clue-cell crop → number and confidence score. `ClueReader::new(onnx)` receives the model as bytes. `read_cell` reads one patch, `read_cells` reads every clue cell and keeps each reading, `number_slots` gives where each number sits, and `read_clues(columns, rows, threshold)` reads a whole lattice into a `ClueFile`. `decode`, `assemble_line`, `assemble_clues` and `place_clues` are the steps in between, and `DEFAULT_THRESHOLD` is the shipped threshold |
| `nonogram` | Facade: `solve_photo(photo, clue_override) -> Result<Report, PhotoError>`, `render_overlay(photo, report)` returning JPEG bytes, `clue_file_text(report)` for the draft clues file, and `check_photo(photo) -> Result<PageCheck, PhotoError>` for partly solved pages. The report types are `Report`, `Puzzle`, `Clue`, `Outcome` and `PhotoError` |
| `nonogram-cli` | The `nonogram` binary |

The Python training code lives in `training/`. The trained model goes in `models/clue-reader.onnx` and is committed.

The facade API uses only types an FFI layer can carry: byte buffers, plain structs, enums and error enums. When the bindings crate is added after v1, check that BoltFFI supports each one.

**Data flow:**

1. Decode the JPEG and apply its EXIF orientation.
2. `nonogram-vision` finds the lattice and crops the clue cells.
3. `nonogram-reader` reads each cell.
4. `nonogram-core` checks the clues and solves them.
5. `nonogram-vision` draws the solution.

## Finding the puzzle (`nonogram-vision`)

Detection runs on a copy scaled to about 2000 px on the long side. The crops come from the full-resolution photo.

1. **Normalize.** Convert to grayscale using the darkest color channel, so red ink becomes as dark as black ink. Divide by a heavily blurred copy to flatten shadows and gray backgrounds. Apply an adaptive threshold.
2. **Keep only lines.** Follow the ink along each direction and along slants of ±5°, ±10° and ±15° from it, so the thin lines of a turned photo or a curving page stay. Along each, close gaps of up to 3 pixels, then keep only runs of ink at least 24 pixels long. Closed gaps are filled in only straight along the direction: on a slant, filling them would thicken the stair-stepped line. Digits and text drop out. So do most dotted and faint clue-strip lines, which the later steps don't need as traced lines. Step 5 reads that printed ink from the flattened image.

   On a partly solved page, pen fills are found first as covered ground. Step 3 bridges a long gap only through cover, and line thickness is measured outside it. See `2026-12-15-hints-and-android-app-design.md`, "Detection on partly solved pages".
3. **Trace each line as a curve.** Fit every line with a cubic curve, joining pieces that line up when one is continued along its slope across the gap between them. Lines that cross, directly or through other lines, form one candidate. Joining can link a column of one puzzle to a column of another printed just below it, across the paper between them. So each candidate's lines are also cut at the gaps that joining bridged where no other line crosses. If that splits the candidate into separate groups, the candidate keeps them as parts. Step 4 tries the parts only when the candidate as a whole fails its checks, so a single puzzle with a crease across it is never split.
4. **Check the structure.** Accept a candidate only if:
   - none of its lines runs into the photo's edge;
   - its thick lines border 5-cell blocks, with at most one shorter block, on the side away from the clues;
   - the grid's lines continue past exactly two adjacent borders into clue strips. How far they continue, in grid cells, is each strip's width. Its depth, the number of clue cells, is counted later from the strip's own repeating ink, because some booklets print clue cells narrower than grid cells;
   - no line crosses the corner block where the strips meet.

   The strips' sides set the orientation. When several candidates pass, the largest grid wins.
5. **Fill in the lattice.** Inside the grid, each line comes from its traced curve, or is interpolated between the nearest traced lines. The strip is sampled along the grid's own lines that cross into it, so on a turned page each sample stays inside one row or column of clue cells. The strip's depth is its width divided by the spacing at which its printed lines and digits repeat best: once per clue cell. When a strip shows no clear repeat, the depth falls back to its width rounded to whole grid cells. Strip lines are then spread between the grid's border and the strip's outer edge, a curve through the ends of the grid's lines. This handles page curvature without a global dewarp. Where the page curves away at the spine, the outer clue cells look narrower than the inner ones, so the strip's lines aren't spread evenly. Each half of the strip gets a bend: the one that puts its lines on the printed ones. Those run the whole strip and digits don't, so the median across the strip tells them apart. When fewer than three quarters of the lines show, the lines are spread evenly.
6. **Crop the clue cells.** Warp each clue cell into a fixed 32×32 grayscale patch. The lattice is numbered in the puzzle's own orientation, so the patches come out upright.

If no candidate passes, detection returns `NoPuzzleFound` with the largest candidate's reason: `NoGrid`, `CutOffAtEdge`, `NoFiveCellRhythm`, `NoClueStrips` or `CornerNotEmpty`. With `--debug-dir`, each step writes its intermediate image.

A finger that hides the middle of a thick line can split it into pieces too short to border a block, and detection then fails with `NoFiveCellRhythm`. Thin lines hidden the same way are interpolated.

## Reading clues (`nonogram-reader`)

- **Input:** one clue-cell patch, empty cells included. The reader decides which cells are empty.
- **Model:** a small CNN, under 300 KB, with two output heads:
  - `tens`: none or 1–5;
  - `units`: blank or 0–9.

  An empty cell is (none, blank). A number is `tens × 10 + units`. Rare numbers such as 17 or 24 share their digits with common ones, so they need fewer training examples of their own than a single "whole number" head would.
- **Model file contract:** the ONNX model takes one patch, `patch`, a float32 tensor of shape `[1, 1, 32, 32]` holding each pixel's value divided by 255. It returns probabilities, not logits: `tens` of shape `[1, 6]` (class 0 is none, class `k` is digit `k`) and `units` of shape `[1, 11]` (class 0 is blank, class `k + 1` is digit `k`).
- **Confidence:** the product of the two heads' top probabilities. A tens digit without a units digit is invalid. It reads as that single digit with confidence 0, so the user sees what the model saw. A lone units `0` (no tens digit) is invalid too. It reads as an empty cell with confidence 0, so its line is marked doubtful. Numbers below a threshold are marked doubtful. The default is 0.99, tuned in Plan 3 (see `training/reports/accuracy.md`). On held-out photos the reader gets 1,636 of 1,651 numbers right (99.1%) over 8 photos. The weakest is `gray-booklet-puzzle-18` at 387 of 400 (96.75%), whose font no other photo has. At 0.99, 14 of the 15 misreads get a `?`. The other has confidence 0.999.
- **Assembling lines:** row clues are right-aligned in their strip, and column clues are bottom-aligned, so a line's numbers fill the strip's last cells without gaps. When they don't, or when any empty cell's own confidence is below the threshold, every number in the line is marked doubtful. A line with no numbers then becomes `0?`.

**Training data is thin.** The 12 fixture photos with clue files hold 2,055 clue numbers, but only 75 have two digits: none has tens digit `2`, and units digit `0` appears 21 times. Two measures address this:

- **Synthesis:** training cuts digit glyphs out of real crops, from single-digit numbers and by splitting two-digit numbers at their narrowest ink column. It pairs them on empty cells from the same photo into new two-digit patches for every number from 10 to 45. Random shifts, scaling, rotation, blur, contrast changes and noise augment every patch, real or synthetic.
- **More photos:** after the pipeline works, you photograph more puzzles, especially ones with many two-digit clues, then retrain.

## Checks and solving (`nonogram-core`)

- **Checks:** both axes are non-empty, no clue is 0, each line's clues fit its length, and the row and column totals match.
- **Solving:** `solve` returns `Unique`, `NoSolution` or `Multiple`, and stops at the second solution. Clues that fail a check return `NoSolution` without running the solver.
- **No timeout in v1.** Printed puzzles solve in well under a second. The Android app must still call `solve` off the UI thread.

## Drawing the solution

`render_overlay` draws on the upright photo, after its EXIF orientation is applied, and returns a JPEG at quality 90. When the clues have exactly one solution, it fills each solved cell's quad with translucent blue, `RGB(0, 80, 240)` at 50% opacity, so the solution stands out from printed ink and from cells filled in with pen. It outlines each doubtful clue cell in opaque red, `RGB(255, 0, 0)`, centered on the cell's edges and 8% of the clue cells' shorter side wide, at least 2 pixels. When the clues have no solution or more than one, it fills no cells: the red outlines and the draft clues file show where to look. Because the quads come from the lattice in photo coordinates, the overlay follows page curvature.

## Training data and the clues file

**Clues file format** (implemented in Plan 1):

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

- Each line holds one row's or column's clues, separated by spaces.
- `0` alone marks a line with no filled cells.
- A trailing `?` marks a doubtful number. `solve-clues` warns about any that remain.

**Bootstrap loop:**

1. Someone types the clue files for the first 2–3 photos.
2. `nonogram export-crops photo.jpg clues.txt --out dataset/` matches the detected cells to the typed clues and saves labeled crops.
3. Train the first model.
4. For each new photo, `nonogram read-clues photo.jpg` prints a draft clues file with doubtful numbers marked. Correct it, check that `nonogram solve-clues` finds exactly one solution, and feed it back into step 2. `nonogram solve photo.jpg` writes the same draft, and `nonogram solve photo.jpg --clues corrected.txt` solves the corrected one.

The dataset lives in the git-ignored `dataset/` folder, one subfolder per photo. Each holds the photo's 32×32 PNG patches and a `labels.csv` of `path,label` rows, where `label` is the number or `-` for an empty cell. `export-crops` refuses a clues file that still has `?` marks, since its labels aren't checked yet.

Split training and validation data by photo, never by crop, so crops from one photo don't leak into the validation set. The accuracy report holds out each photo in turn: it trains once per photo on the other photos, synthetic pairs included, and reads the held-out photo. The shipped model is then trained on every photo.

## Error handling and the report

- **Errors:** `ImageDecode`, `NoPuzzleFound(reason)` and `ModelLoad`. With an override clues file, also `BadClues` when it doesn't parse, and `CluesDontFit` when its size differs from the detected grid.
- **Report:** everything else is a `Report`:
  - the lattice summary;
  - every clue with its confidence and doubtful flag;
  - the check failures;
  - the solve outcome.
- **The command-line tool:** `nonogram solve photo.jpg` prints the grid, as `solve-clues` does, and writes two files into `--out DIR`, the current directory by default: `<photo name>.clues.txt`, the draft clues file with `?` marks, and `<photo name>.solved.jpg`, the overlay. It never overwrites an existing draft, since the draft may hold your corrections. `--clues fixed.txt` solves your corrected file instead, skips the reader, and writes only the overlay.
- **Exit codes:**

  | Code | Meaning |
  |---|---|
  | 0 | Unique solution |
  | 1 | Bad input |
  | 2 | Usage error (from clap) |
  | 3 | Check failed |
  | 4 | No solution |
  | 5 | More than one solution |
  | 6 | A correction (`nonogram hint` only: a mark on the page is wrong) |

  `nonogram hint PHOTO [--out DIR]` exits 0 for a hint or a solved page, 6 for a correction, and 1 for an unreadable clue, clues without a single solution, or bad input. It writes `<photo name>.hint.jpg`.

## Testing *(not yet reviewed)*

- **Unit tests** in every crate.
- **Clue fixtures:** transcribed clue files for the sample puzzles. Each must solve to exactly one solution, which also proves the transcription is right.
- **Detection golden tests:** for each fixture photo, the expected grid size, clue-strip depths and orientation.
- **Synthetic puzzles:** drawn lattices test each detection step and each rejection reason without photos.
- **End to end:** `crates/nonogram/tests/photos.rs` sends every fixture photo through `solve_photo` to its fixture's solution. A turned photo does the same.
- **Overlay:** pixel checks in `crates/nonogram-vision/src/overlay.rs` and `crates/nonogram/tests/overlay.rs` confirm the filled cells and the doubtful-clue outlines.
- **Reader accuracy:** a script reports accuracy per number on held-out photos.
- **Fixture-photo reader test:** `crates/nonogram-reader/tests/fixture_photos.rs` runs the committed model on every fixture photo. It must read at least 98% of lines exactly.
- **Partly solved fixtures:** `crates/nonogram-vision/tests/detect_partly_solved.rs` and `crates/nonogram/tests/partly_solved.rs` send the photos in `fixtures/partly-solved/` through detection and `solve_photo`.
- **Marks reader:** `crates/nonogram-vision/tests/read_marks_photos.rs` reads every clean fixture photo as all blank, and each found partly solved photo with no false marks and above an agreement floor.

## Privacy

The sample photos carry GPS coordinates in their EXIF data. Before committing photos as fixtures, strip GPS with `exiftool -gps:all= -overwrite_original` and keep the orientation tag, since detection must handle it. `samples/` stays git-ignored. If the repository ever goes public, check the publisher's terms before publishing its puzzles.

## Roadmap

1. **Plan 1, core and solver:** the workspace, `nonogram-core`, and `nonogram solve-clues`. Planned in `docs/superpowers/plans/2026-11-16-plan-1-core-and-solver.md`.
2. **Plan 2, finding the puzzle:** `nonogram-vision` detection, crops and debug images; `nonogram detect`; GPS-stripped photo fixtures; clue files for every sample puzzle. Planned in `docs/superpowers/plans/2026-11-30-plan-2-finding-the-puzzle.md`.
3. **Plan 3, clue reader:** `nonogram export-crops`, the Python training pipeline with synthetic two-digit patches, the ONNX export, `nonogram-reader` on `tract`, `nonogram read-clues`, and a leave-one-photo-out accuracy report. Planned in `docs/superpowers/plans/2026-12-11-plan-3-clue-reader.md`.
4. **Plan 4, end to end:** the `nonogram` facade, the overlay, and `nonogram solve` with draft clue files and `--clues`. Planned in `docs/superpowers/plans/2026-12-15-plan-4-end-to-end.md`.
5. **Phase 5, hints and the Android app:** partly solved pages, hints and corrections, and the app on BoltFFI. Designed in `2026-12-15-hints-and-android-app-design.md`, in three plans: Plan 5, partly solved pages, planned in `docs/superpowers/plans/2026-12-15-plan-5-partly-solved-pages.md`; Plan 6, hints and corrections, planned in `docs/superpowers/plans/2026-12-16-plan-6-hints.md`; Plan 7, the Android app.

## Open questions

- Does this publisher print `0` for an empty line, or leave the strip blank? It leaves it blank: see row 11 of puzzle 30, added on 2026-12-28.

**Resolved in Plan 2:** 32×32 patches are big enough. The smallest clue cells, in the 30×45 gray-booklet puzzle, measure about 40×39 pixels in the photo, and two-digit clues stay legible after the warp.
