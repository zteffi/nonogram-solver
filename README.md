# nonogram-solver

Solves printed nonograms from phone photos. Take a photo of a puzzle in a magazine or a booklet, and it finds the grid, reads the clue numbers and draws the next hint or the whole solution onto the photo. It also handles pages you've partly filled in with pen, and points out wrong marks.

There are two ways to use it:

- **Maľované krížovky**, an Android app in Slovak and English.
- `nonogram`, a command-line tool.

Both use the same Rust library, and both run without internet. The clue reader is a small neural network trained in Python, exported to ONNX and run with [tract](https://github.com/sonos/tract).

## Install the Android app

You need a 64-bit ARM phone with Android 10 or later.

1. On the phone, download the `.apk` file from the [latest release](https://github.com/zteffi/nonogram-solver/releases/latest).
2. Open the file. If Android asks, allow your browser or file manager to install apps.
3. Tap **Install**.

To update the app, install the newer `.apk` file over it.

To use the app, take a photo of the whole puzzle, clues included, or pick one from the gallery:

- **Next hint** fills in one more cell and names the row or column that proves it.
- **Solve puzzle** shows the whole solution.
- If you've marked a cell wrong, the app crosses it out.

The app is in Slovak on a phone set to Slovak, and in English otherwise. On Android 13 and later, you can also set the language for this app alone in the phone's settings.

**Privacy:** the app has no internet permission. A photo leaves the phone only when you tap **Send photo** and send the email that opens. The app removes the photo's location and other metadata first.

## Quick start for the command line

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

Exit codes: 0 success, 1 bad input, 2 usage error, 3 the clues fail a basic check, 4 no solution, 5 more than one solution, 6 a correction. A printed puzzle has exactly one solution, so 3 to 5 point at a misread clue. `hint` uses 0 for a hint or a solved page, 6 for a correction, and 1 for a photo it can't use: clues without a single solution, unreadable or not, or bad input.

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
2. **Read the clues.** Each clue cell is straightened and read by the clue reader, a small CNN in `models/clue-reader.onnx`. Low-confidence reads are marked doubtful. A hint goes ahead despite a doubtful clue when the clues have a single solution, because a misread one would break the row and column totals.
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

## Building the Android app

The app is the Gradle project in `android/`. You need:

- Android Studio, or the Android SDK with platform `android-37.2`, and an NDK. Set `ANDROID_HOME` and `ANDROID_NDK_HOME`.
- A JDK with `javac`. The one bundled with Android Studio works: `export JAVA_HOME=~/.local/opt/android-studio/jbr`, if Android Studio is in `~/.local/opt/`.
- The Rust target and tools: `rustup target add aarch64-linux-android`, `cargo install cargo-ndk`, and `cargo install boltffi_cli --version 0.32.1`. The `boltffi` version must match the `boltffi` crate in `Cargo.toml`.

To build the app and install it on a phone connected with USB debugging:

```bash
cd android
./gradlew installDebug
```

The build runs `boltffi pack android --release` in `crates/nonogram-ffi` first, which builds `libnonogram_ffi.so` for `arm64-v8a` and generates its Kotlin bindings into `crates/nonogram-ffi/dist/`. The app runs on arm64 phones only. To run the app's unit tests, run `./gradlew testDebugUnitTest`.

To build an APK for other people, run `./gradlew assembleRelease`. The build signs it with the key that `~/.config/nonogram-release/keystore.properties` describes, which has the entries `storeFile`, `storePassword`, `keyAlias` and `keyPassword`. Without that file, the APK is unsigned. Android installs an update only if it's signed with the same key, so back up the key and never commit it. Before each release, raise `versionCode` and `versionName` in `android/app/build.gradle.kts`.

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

Phone photos carry GPS coordinates, the time and sometimes a short video. Keep originals in `samples/`, which is git-ignored, and commit only copies stripped of everything but their orientation:

```bash
exiftool -all= -tagsFromFile @ -Orientation -overwrite_original fixtures/photos/new-photo.jpg
```

Then draft its clues with `nonogram read-clues`, fix every `?`, and check the file solves with `nonogram solve-clues`.

## Known limits

- Detection expects a thick line every 5 cells, and clues on two adjacent sides.
- It can miss the grid on pages with heavy hatching or partly covered thick lines. The ignored tests list the known cases.
- A dark speck on the paper can be read as a dot.

The design documents are in `docs/superpowers/specs/`.

## License

MIT. See `LICENSE`.
