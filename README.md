# nonogram-solver

Solves printed nonograms from phone photos. Point it at a photo of a puzzle from a magazine or a puzzle booklet, and it finds the grid, reads the clue numbers, solves the puzzle and draws the solution onto the photo. It also handles pages you've partly filled in with pen, and can read what you've marked in each cell.

Everything runs locally in pure Rust. The clue reader is a small neural network trained in Python, exported to ONNX and run with [tract](https://github.com/sonos/tract).

## Quick start

You need a recent stable Rust toolchain (edition 2024).

```bash
cargo build --release
./target/release/nonogram solve photo.jpg --out out/
```

`solve` prints the solved grid and writes two files into `out/`:

- `photo.solved.jpg`: the upright photo with each filled cell tinted blue, and any clue the reader isn't sure of outlined in red.
- `photo.clues.txt`: the clues it read, as a draft clues file. A number it isn't sure of is marked with `?`.

If a clue was misread, fix the draft and solve again with your corrections:

```bash
./target/release/nonogram solve photo.jpg --clues out/photo.clues.txt --out out/
```

To check a page you've partly filled in:

```bash
./target/release/nonogram hint photo.jpg --out out/
```

It prints one sentence and writes `photo.hint.jpg`. If a mark is wrong, each wrong cell gets a red cross. Otherwise the next cell is filled in blue (or dotted, when it must stay empty); the sentence names the row or column that proves it.

## Commands

| Command | What it does |
|---|---|
| `nonogram solve PHOTO [--clues FILE] [--out DIR] [--wide]` | Find, read and solve the puzzle in a photo; write the overlay and a draft clues file |
| `nonogram solve-clues FILE [--wide]` | Solve a clues file and print the grid |
| `nonogram hint PHOTO [--out DIR]` | Check a partly solved page: cross out wrong marks, or draw one hint and say why; writes `<stem>.hint.jpg` |
| `nonogram detect PHOTO [--debug-dir DIR]` | Find the puzzle and print its size; optionally write an image of each detection step |
| `nonogram read-clues PHOTO [--threshold N]` | Print the photo's clues as a draft clues file |
| `nonogram read-marks PHOTO [--debug-image PATH]` | Print what's drawn in each grid cell as a marks file |
| `nonogram export-crops PHOTO CLUES --out DIR` | Save labeled clue-cell crops for training the reader |

`--wide` prints each cell as two characters, so the grid looks square in a terminal. Run `nonogram help <command>` for the details.

Exit codes: 0 success, 1 bad input, 2 usage error, 3 the clues fail a basic check, 4 no solution, 5 more than one solution, 6 a correction. A printed puzzle has exactly one solution, so 3 to 5 point at a misread clue. `hint` uses 0 for a hint or a solved page, 6 for a correction, and 1 for a photo it can't use: an unreadable clue, clues without a single solution, or bad input.

## File formats

**Clues file.** Under a `rows` header, one line per row from top to bottom; under a `columns` header, one line per column from left to right. Numbers are separated by spaces, `0` alone marks a line with no filled cells, and `?` after a number marks it as doubtful. Anything after `#` is a comment, and blank lines are ignored.

```text
# A 5x5 "F"
rows
5
1
3
1
1
columns
5
1 1
1 1
1
1
```

**Marks file.** One line per grid row, one character per cell: `#` filled, `x` dotted or crossed, `.` blank. It has no comments, because `#` is a cell.

## How it works

1. **Find the puzzle.** `nonogram-vision` flattens the lighting, keeps the printed lines, traces them as curves and looks for the 5-cell rhythm of thick lines. That gives a lattice of every line crossing, which follows page curvature, plus the clue strips above and left of the grid. Pen fills are found as "covered ground", and lines may bridge gaps only through it, so partly solved pages work too.
2. **Read the clues.** Each clue cell is straightened and read by the clue reader, a small CNN in `models/clue-reader.onnx`. Low-confidence reads are marked doubtful.
3. **Solve.** `nonogram-core` checks the clues and solves them, stopping once a second solution shows up.
4. **Draw.** The solution is drawn onto the upright photo at full resolution.

## Repository layout

| Path | What's there |
|---|---|
| `crates/nonogram-core` | Clues, the clues and marks file formats, checks and the solver |
| `crates/nonogram-vision` | Photo loading, puzzle detection, clue-cell crops, reading marks and drawing |
| `crates/nonogram-reader` | The clue reader on `tract` |
| `crates/nonogram` | The facade: `solve_photo`, `render_overlay` and `check_photo`, with FFI-friendly types |
| `crates/nonogram-cli` | The `nonogram` command |
| `crates/nonogram-ffi` | The facade for Kotlin, through BoltFFI |
| `android/` | The Android app, a Gradle project |
| `training/` | The Python training pipeline for the clue reader |
| `models/` | The trained clue reader, embedded in the binary at build time |
| `fixtures/` | Test photos (GPS stripped), their clues and solutions, and partly solved pages with their marks |
| `docs/superpowers/` | The design specs and the implementation plans |

## Tests

```bash
cargo test --workspace --release
```

Use `--release`: decoding a 12-megapixel photo unoptimized takes seconds, so the photo tests are slow in debug builds. A few tests are ignored on purpose, each with its reason, for photos detection or the reader can't handle yet.

## The Android app

The app in `android/` takes or picks a photo of a puzzle and shows a hint, a correction or the whole solution drawn on it. Everything runs on the phone. A photo leaves it only when you tap **Send photo** and send the email that opens; its location and other metadata are removed first.

You need:

- Android Studio, or the Android SDK with platform `android-37.2`, and an NDK. Set `ANDROID_HOME` and `ANDROID_NDK_HOME`.
- A JDK with `javac`. The one bundled with Android Studio works: `export JAVA_HOME=~/.local/opt/android-studio/jbr`, if Android Studio is in `~/.local/opt/`.
- The Rust target and tools: `rustup target add aarch64-linux-android`, `cargo install cargo-ndk`, and `cargo install boltffi_cli --version 0.32.1`. The `boltffi` version must match the `boltffi` crate in `Cargo.toml`.

To build the app and install it on a phone connected with USB debugging:

```bash
cd android
./gradlew installDebug
```

The build runs `boltffi pack android --release` in `crates/nonogram-ffi` first, which builds `libnonogram_ffi.so` for `arm64-v8a` and generates its Kotlin bindings into `crates/nonogram-ffi/dist/`. The app runs on arm64 phones only. To run the app's unit tests, run `./gradlew testDebugUnitTest`.

## Training the clue reader

The training code needs Python 3.12 and [uv](https://docs.astral.sh/uv/).

```bash
training/export-fixtures.sh   # crops every fixture photo's clue cells into dataset/
cd training
uv run python -m clue_reader.train --dataset ../dataset --out ../models/clue-reader.onnx
uv run python -m clue_reader.evaluate --dataset ../dataset --report reports/accuracy.md
uv run pytest
```

`evaluate` trains one model per held-out photo and writes a leave-one-photo-out accuracy report.

## Adding fixture photos

Phone photos carry GPS coordinates in their EXIF data. Keep originals in `samples/`, which is git-ignored, and commit only stripped copies:

```bash
exiftool -gps:all= -overwrite_original fixtures/photos/new-photo.jpg
```

Then draft its clues with `nonogram read-clues`, fix every `?`, and check the file solves with `nonogram solve-clues`.

## Roadmap

Hints and corrections for partly solved pages are done (`nonogram hint`), and so is the Android app (Plan 7), apart from its check on a phone. See `docs/superpowers/specs/2026-12-15-hints-and-android-app-design.md`.

## License

MIT. See `LICENSE`.
