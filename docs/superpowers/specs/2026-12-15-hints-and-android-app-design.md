# Hints and the Android app: design

**Status:** Brainstormed on 2026-12-15. This is Phase 5 of the roadmap in `2026-11-16-nonogram-photo-solver-design.md`, which this document extends. Read that spec first: everything here builds on its crates, detection steps, clues file and overlay.

## Intent

The app is for one person, the owner of this repository, using a Pixel phone. They're partway through a puzzle from the magazine or the booklet, they're stuck, and they want one step, not the answer. They photograph the page and the app either:

- shows a **correction**, when something they filled or dotted is wrong; or
- shows a **hint**: one cell they can fill next, and why.

Today the tool only works on blank puzzles. A pen-filled cell breaks detection, so a half-solved page, the very page this app is for, fails with `NoPuzzleFound(NoFiveCellRhythm)`. `~/Downloads/03.jpg` (booklet puzzle 3, partly solved, with dots for known-empty cells) is the motivating photo.

## Goals

- Detection finds the grid on partly solved pages: pen fills, dots and crosses, ink spilling over cell borders.
- The tool reads each grid cell from the photo as filled, dotted or blank.
- Given the clues and the page, it returns exactly one of: a correction, a hint, "solved", or an error.
- A desktop command, `nonogram hint`, does all of this before any app exists.
- An Android app on the owner's Pixel does the same from a photo, built on this machine.

## Non-goals

- Showing the full solution in the app. The owner asked for one step at a time. (Reversed on 2026-12-28: see `2026-12-28-solve-and-send-photo-design.md`.)
- Fixing misread clues in the app. There's no tap-to-fix screen: this replaces the original spec's "Misread clues" decision for the app. The CLI keeps its draft clues file and `--clues`.
- Typing in clues by hand, saving puzzles, history, or progress between photos.
- Any phone other than the owner's Pixel, any ABI other than `arm64-v8a`, any store release.
- An in-app camera.

## Anti-goals

- **A hint built on a mistake.** If any mark on the page is wrong, the app shows the correction, never a hint.
- **A false correction.** Telling the owner to erase a correct cell is worse than missing a hint. When the reader isn't sure of a cell, it counts as blank (see "Reading the marks").
- **A hint that gives away more than one step,** or one they couldn't have worked out from the page, without saying so.
- **Detection that gets worse on clean pages.** All 12 current fixture photos must still detect and solve exactly as they do today.

## Decisions

"Owner" marks what the owner decided in the conversation. "Call" marks a choice Claude made, either proposed in the conversation or made while writing this up. The owner reviews the calls when approving this document.

| Topic | Decision | By |
|---|---|---|
| Bindings | BoltFFI | Owner |
| Who it's for | The owner only, on a Pixel | Owner |
| Build machine | This Fedora machine | Owner |
| Result when the page is wrong | A correction instead of a hint | Owner |
| What a hint is | One cell that follows from a single row or column, given the page | Call, from three options the owner saw |
| Hint kind | A cell to fill. When line logic finds only blank cells, a cell to dot. When it finds nothing, any unfilled cell of the solution, labeled as not a logical step | Owner (fill), call (fallbacks) |
| Unsure clue | Stop with an error showing the doubtful clues outlined in red. Since 2026-12-28, only when the clues as read don't have a single solution | Owner; the exception is a call |
| Result look | Drawn on the owner's own photo (mockup A) | Owner |
| Corrections | Every wrong cell is marked, not just the first | Call |
| Detection approach | Mark wide ink blobs as covered, and let lines bridge long gaps only through covered ground | Owner chose the recommendation |
| Reading cells | Measure ink in each straightened cell; no training | Owner chose the recommendation |
| Line solver | Our own, in `nonogram-core` | Call |
| FFI surface | One call per photo | Call |
| App stack | Kotlin, Jetpack Compose, system camera intent and photo picker | Call |

## Approaches considered

**Finding the grid when cells are filled in.**

- *Chosen: covered ground.* Before tracing, find every blob of ink wider than a printed line and mark it as covered. A line may cross a long gap only where the gap lies in covered ground. This targets the known cause of the failure (below) and leaves detection on clean pages as strict as it is now.
- *Rejected: rebuild from the survivors.* Keep only the outer frame and the thick 5th-cell lines and interpolate every thin line by even spacing. Simpler, but it throws away the thin lines that follow page curvature near the spine, which the current lattice relies on.

**Reading what's in each grid cell.**

- *Chosen: measure the ink.* Warp each grid cell to a fixed square, then measure how much of its middle is dark and where. Nothing to train; a handful of partly solved photos is enough to tune and test it.
- *Rejected for now: a small classifier,* like the clue reader. It would cope with messier marks, but it needs hundreds of labeled cells from partly solved photos that don't exist yet. It stays the fallback if measuring falls short on the fixtures.

## Why detection fails today

On `03.jpg`, the traced-line mask keeps the pen fills as thick bands. The tracer drops ink wider than its line-width limit, and it bridges gaps of at most 30 pixels between pieces of one line. A fill several cells long leaves gaps far longer than that. When pieces do get joined, pieces of different lines can be joined to each other. Two of the four thick lines in each direction are lost, so the structure check fails with `NoFiveCellRhythm`. The clue strips are untouched: once the lattice is found, clue reading works as it does today.

## Detection on partly solved pages (`nonogram-vision`)

Add a step between "keep only lines" and "trace each line" in the original spec's detection:

1. **Find covered ground.** On the darkest channel, mark every pixel darker than half the paper's brightness, where the paper is the brightest spot within a few cells, so a large fill can't darken its own reference. Close small gaps so hatched strokes join into one blob, open to drop every blob that isn't wider than a printed line in both directions, and grow what's left by a small margin. Printed lines, digits and dots stay unmarked.
2. **Bridge only through cover.** The tracer keeps its current 30-pixel limit for gaps in open paper. A longer gap may be bridged only when the gap lies within covered ground, and only along the piece's own fitted curve. Pieces of different lines can't meet inside a fill unless the curve leads there.
3. **Measure lines outside cover.** Thickness, which decides thin versus thick lines, is measured only on the stretches outside covered ground.

The structure checks gain one safeguard: each outer border must be found over at least 60% of the grid's width or height, because the lattice relies on the borders everywhere. In the lattice fill-in, a line found only in part counts only near where it was found; elsewhere the line is interpolated from the lines found on either side. Past the part of an outer border that was found, the border follows the shape of the nearest line found there. A thin line that's entirely hidden is interpolated, as the original spec already does for fingers.

How much of a grid may be filled before detection gives up is left to the builder. The goal is the partly solved fixtures (see Testing). A page detection can't handle must fail with `NoPuzzleFound`, never with a wrong lattice.

**What was built.** Detection finds 9 of the 13 partly solved photos. Photos 31, 31-b, 31-c and 32-g aren't found yet: patchy cover, often from hatched fills, leaves a border or thick line found over too little of its length. On 31 the bottom frame is found over only 50%; on 32-g it's the row-25 thick line. They're rejected rather than given a wrong lattice, and a test for each pins that it's found right or rejected. Fully filled outer rows or columns, and a fill along a whole thick line, are rejected the same way, pinned by synthetic tests. The rejection reason doesn't name the hidden line: 31 reports `NoFiveCellRhythm`, and 31-b, 31-c and 32-g report `NoClueStrips`.

## Reading the marks (`nonogram-vision`)

`read_marks(photo, lattice) -> Marks` returns one mark per grid cell, row by row:

- `Filled`: most of the cell's middle is dark.
- `Dotted`: a small blob of ink near the middle, and little else. A cross (✕) also counts as `Dotted`: both mean "known empty".
- `Blank`: neither.

Measure inside the cell's middle, away from its borders, so printed lines and ink that spills over from a neighbor don't count. The exact thresholds come from the fixtures. When a cell's measurements fall between thresholds, it reads as `Blank`. That way an unsure cell can cause a redundant hint but never a false correction.

`Mark` and `Marks` live in `nonogram-core`, with the marks file. As built, a dot or a cross reads `Dotted`. A fill reads `Filled` at 0.5 ink or more, or at 0.3 or more when the ink is spread across the cell. When unsure, a cell reads `Blank`. `draw_marks` draws the marks onto a photo.

A pixel is ink when darker than 0.7 of the cell's paper. The paper is the bright end of the cells around it, so filled neighbors don't darken it. A shadow would leave that too bright for the cells it darkens, and they would read `Filled`. So a cell also shows its own paper when its printed borders read as ink against its brightest and its middle is about as bright; a fill keeps its middle dark. When the cell or a neighbor shows paper darker than 0.9 of the paper around, that paper is the cell's. In synthetic tests, a shadow over blank cells reads `Blank`, whether its edge is sharp, on a line or across a cell, or spread over one to three cells, and the fills and dots inside it still read. No fixture photo has a shadow yet.

**The owner's decision on 2026-12-16.** The reader couldn't reach 98% agreement with the marks files without false marks. The owner kept zero false marks and accepted each photo's reached agreement, rounded down, as its test floor (currently 94% to 100%). Misses are safe: a hint may name a cell already marked. A trained classifier stays a possible later step, and the checked marks files are its training data.

**Marks file.** The expected marks for a fixture photo are stored as text, one line per grid row:

```text
....##....
xxxx##xx..
..........
```

`#` is filled, `x` is dotted or crossed, `.` is blank. Marks files have no comments, since `#` is a filled cell, and blank lines are ignored. `nonogram read-marks photo.jpg` prints the marks it reads in this format; `--debug-image out.jpg` also writes the photo with the marks drawn on it. As with clues, you correct a draft instead of typing every cell.

## Hints (`nonogram-core` and `nonogram`)

### Line solver

`nonogram-core` has a line solver, `solve_line(clue, cells) -> Option<Vec<LineCell>>`, where `LineCell` is `Filled`, `Empty` or `Unknown`. For one row or column, given its clue numbers and each cell's known state (filled, empty or unknown), it finds the cells that every valid placement of the clue numbers agrees on. A line with no valid placement is a contradiction, and `solve_line` returns `None`. The standard dynamic-programming method fits. `nonogrid` doesn't expose one, and this one must explain itself.

### Check and hint

`check_page(clues, solution, marks) -> Verdict` is built in `nonogram-core`, where `solution` is the unique solution. `Verdict` is `Correction { cells }`, `Solved` or `Hint(Hint)`, and a `Hint` holds the cell, a `HintKind` (`Fill` or `Dot`) and the line as `Option<(Axis, usize)>`. It works in this order:

1. **Correction.** Every cell marked `Filled` that's empty in the solution, and every cell marked `Dotted` that's filled in it, is wrong. If any is, return `Correction` with all of them.
2. **Solved.** If every filled cell of the solution is marked `Filled`, return `Solved`. Dots on the rest aren't required.
3. **Hint.** Treat `Filled` marks as filled, `Dotted` marks as empty and `Blank` as unknown. For each row, then each column, run the line solver and collect the cells it proves that the page doesn't show yet.
   - If any line proves a cell filled, pick the line that proves the most new filled cells. On a tie, pick the first row from the top, then the first column from the left. Within the line, pick the first proven cell. Return a `Hint` to fill it, naming the line.
   - Otherwise, if any line proves a cell empty, choose the same way and return a hint to dot it.
   - Otherwise, return a hint for the first unfilled cell of the solution, with no line, which is how a hint is flagged as not a logical step.

The hint uses one pass of single-line logic only, so each hint is something the owner can see from one row or column.

### Facade

`check_photo(photo: &[u8]) -> Result<PageCheck, PhotoError>` runs detection, the clue reader, the solver, `read_marks` and `check_page`, then draws the overlay. `PageCheck` holds a `PageVerdict`, a caption in English, and the overlay as JPEG bytes. The app words the verdict itself, in its own language; see `2026-12-28-slovak-design.md`. As built, `PageVerdict` has these variants, with cells as `GridCell { row, column }` and lines as `GridLine { axis, index, numbers }`, both 0-based `u32`s (the caption counts from 1). `numbers` holds the line's clues. A hint carries `cell`, `kind` and `line`, with no separate `logical` flag: `line` is `None` for a hint that isn't a logical step. `Axis` and `HintKind` come from `nonogram-core`. Plan 7 flattens whatever BoltFFI can't carry.

- `Correction { cells }`: a red ✕ on each wrong cell. The caption reads "Erase the marked cells."
- `Hint { cell, kind, line }`: the cell filled with the existing overlay blue for a fill, or given a blue dot for a dot. The caption names the line, 1-based, and its clues, for example "Row 4 · 8: every way to place these numbers fills this cell." A dot hint ends "leaves this cell empty." instead. As built after Plan 8, the hint's row or column isn't tinted: the owner found it confusing, and the caption names it. When `line` is `None`, the caption reads "No single row or column gives the next step. This cell is filled in the solution."
- `Solved`: no marks. The caption reads "Solved."
- `Solution { wrong }`: only from `Page::solve`. Every filled cell is tinted, and the cells that the page fills by mistake, listed in `wrong`, are crossed.
- `Unreadable { clues }`: when a clue is doubtful and the clues as read don't have a single solution. A single solution settles the doubt: one misread clue makes the row and column totals differ, so there would be no solution. Of 6,000 simulated pairs of misreads that cancel out in the totals, about 1% still had a single solution. The doubtful clue cells are outlined in red, as `render_overlay` does today. The caption reads "Couldn't read the outlined clues. Retake the photo."
- `NoSingleSolution`: when the reader is sure of every clue but the clues have no solution or more than one. No marks. The caption reads "These clues don't have a single solution. Retake the photo."

`NoPuzzleFound` and the other `PhotoError`s stay errors: there's no lattice to draw on.

The overlay is drawn on the upright photo and keeps its full resolution, so the owner can zoom in on a 30×30 grid. Colors, opacity and outline widths follow the original spec's "Drawing the solution".

The CLI gets `nonogram hint PHOTO [--out DIR]`. As built, it writes `<photo name>.hint.jpg` into `--out DIR` (the current directory by default) for every verdict, including `Unreadable` and `NoSingleSolution`, whose overlay shows the outlined clues or nothing. It prints the caption on stdout and exits 0 for a hint or solved, and 6 for a correction. It exits 1 for `Unreadable`, `NoSingleSolution` and every `PhotoError`, with the caption on stderr as `error: <photo>: <caption>` for the first two.

## Android

### Bindings

A new crate, `crates/nonogram-ffi`, exports `check_photo` and the types it returns through BoltFFI. `boltffi pack android` generates the Kotlin bindings and `libnonogram_ffi.so` for `arm64-v8a`. The model stays embedded in the library, as it is today.

Only `check_photo` crosses the boundary. `solve_photo`, `render_overlay` and `clue_file_text` stay Rust-only, so a hand-edited `Report` can't reach them from Kotlin. As built, `nonogram-ffi` defines its own copies of the types `check_photo` returns and converts the facade's into them, so no facade type crosses the boundary and `Puzzle::lattice()` stays public; `crates/nonogram/tests/check_photo.rs` uses it. The original spec asks to check that BoltFFI supports every exported type. Do that first, with a spike if needed, and flatten whatever it can't carry.

**What the spike found (BoltFFI 0.32.1, 2026-12-21).** A scratch crate with the shapes `check_photo` returns went through `boltffi pack android --release --deny-skipped` with nothing skipped:

- `#[data]` enums with struct-like variants become Kotlin sealed classes, and unit variants become `object`s. Fieldless enums such as `Axis` and `HintKind` become `enum class`es.
- `Option<struct>` becomes a nullable type, `Vec<struct>` a `List`, `Vec<u8>` a `ByteArray`, `u32` a `UInt`, `Option<u32>` a `UInt?`, and `String` a `String`.
- `Result<T, E>` with a `#[data]` error enum becomes a function that returns `T` and throws `E`, a sealed class extending `Exception`. Kotlin's `Exception.message` is filled only by a variant field named `message`, so every error variant should carry one.
- The JNI glue is compiled into `lib<crate>.so`, so the app needs only `jniLibs/arm64-v8a/` and the one generated `.kt` file, no CMake. Set `architectures = ["arm64"]` under `[targets.android]` in `boltffi.toml`; by default BoltFFI also builds for `x86_64` and `x86`, and those builds fail here.
- The spike's release library was 5.7 MB, unstripped.
- The crate needs `staticlib` among its crate types: BoltFFI links the Android library from the static archive and the JNI glue, not from the `cdylib`.
- As built, `libnonogram_ffi.so` is 36.9 MB unstripped and 19.9 MB stripped, with the model embedded. It needs only `libc`, `libm`, `libdl` and `liblog`.

So `crates/nonogram-ffi` can mirror the facade's types closely. It still defines its own, so `nonogram` needs no BoltFFI attributes, and it uses named fields everywhere.

### App

- **Stack:** Kotlin, Jetpack Compose, one activity. `minSdk` and `targetSdk` are the builder's choice, as long as the owner's Pixel runs it.
- **Location:** `android/` at the repository root, a Gradle project. Building it runs `boltffi pack android` first, then Gradle.
- **Screens:**
  1. *Start:* **Take photo**, which opens the system camera through an intent, and **Pick from gallery**, the system photo picker.
  2. *Working:* a spinner. `check_photo` runs off the main thread.
  3. *Result:* the overlay JPEG, pinch-to-zoom, the caption below it, and **Take another photo**.
  4. *Error:* the message for `NoPuzzleFound` and other errors, with **Take another photo**.
- Nothing is saved between photos. The camera writes to a temporary file that the app deletes afterward.
- **Speed:** the result should appear within about 3 seconds of taking the photo on the Pixel. Measure it. If it's much slower, look first at decoding the photo twice and at building the model on every call.

### Tooling on this machine

None of the Android tools are installed yet: no Android SDK, NDK, `cargo-ndk`, Gradle or `adb`, and `ANDROID_HOME` is unset. `boltffi` and the Rust target `aarch64-linux-android` are installed. The Android plan starts with installing the command-line tools, the SDK platform, the build tools, the NDK and `cargo-ndk`, and with a check that a trivial app installs on the Pixel over `adb`. Android Studio is optional.

## Testing

- **Clean fixtures don't regress.** Every current fixture photo still detects with the same lattice and solves to its solution, and `read_marks` reads every cell `Blank`.
- **Partly solved fixtures.** New photos in `fixtures/partly-solved/`, each with its clues file and its marks file. Detection, `read_marks` and `check_page` are tested against them. `03.jpg` is the first. `crates/nonogram-vision/tests/detect_partly_solved.rs` and `crates/nonogram/tests/partly_solved.rs` run every photo; the tests for 31, 31-b, 31-c and 32-g are ignored because detection doesn't find them yet. Photo 31-d's end-to-end test is ignored because the clue reader misreads one row clue (16 for 15) and flags two others as doubtful, though their values are right (`13?`, `4?`). `crates/nonogram-vision/tests/read_marks_photos.rs` reads every clean photo as all blank, and each found partly solved photo must read no false mark and agree with its marks file above a floor. The owner's mistakes in puzzles 31 and 32 are recorded in `fixtures/partly-solved/README.md`.
- **The owner takes the photos.** At least 5 partly solved pages, from both the magazine and the booklet, covering:
  - fills that spill over cell borders and cover parts of thick lines;
  - dots and crosses;
  - at least one page with a wrong fill and one with a wrong dot;
  - one page with almost nothing filled, and one about half filled.

  Strip GPS from each photo as the original spec's Privacy section describes. This is a human task, and it comes first in the detection plan.
- **Line solver:** unit tests on hand-made lines, including contradictions, plus a property test against brute-force enumeration on short lines, like the existing `solve_matches_brute_force`.
- **`check_page`:** unit tests for each verdict, the hint tie-breaks, and both fallbacks, on small hand-made puzzles.
- **Overlay:** pixel checks for the ✕, the hint cell and the dot, and that the hint's line isn't tinted.
- **App:** a manual check on the Pixel with each partly solved fixture photo shown on a screen or printed. No automated UI tests.

## Plans

Three plans, in this order. Each one leaves the repository working.

1. **Plan 5, partly solved pages:** the owner's fixture photos, the covered-ground detection, `read_marks`, the marks file and `nonogram read-marks`.
2. **Plan 6, hints:** the line solver, `check_page`, `check_photo` with its overlay, and `nonogram hint`.
3. **Plan 7, the Android app:** the tooling on this machine, `crates/nonogram-ffi`, and the app.

## Left to the builder

- The covered-ground width threshold, its margin, and the longest gap a covered bridge may span.
- The `read_marks` thresholds, the patch size, and how large "the middle" of a cell is.
- The marks file parser's error messages, following the clues file's.
- Exact type and field names, as long as they carry what this document lists and stay FFI-friendly.
- `minSdk`, `targetSdk`, and how the Gradle build calls `boltffi pack android`.
