# Plan 2: Finding the puzzle Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a `nonogram-vision` crate that finds a nonogram's cell lattice in a phone photo and crops its clue cells, and a `nonogram detect` command that prints what it found.

**Architecture:** Detection works on a copy of the photo scaled to 2000 pixels on the long side. It flattens shadows, keeps only long horizontal and vertical runs of ink, traces each line as a cubic curve, and groups lines that cross into candidates. For each candidate, it finds the thick lines that border the grid's 5-cell blocks, measures how far the grid's lines run past each border to find the two clue strips, checks that the corner between the strips is empty, and fills in every line crossing. Lines it didn't trace are interpolated, so faint or dotted lines don't matter. The largest lattice wins, and its points are scaled back to the full photo for cropping.

**Tech Stack:** Rust 2024 edition (tested with rustc 1.100.0), `image` 0.25 with only the JPEG and PNG codecs, `imageproc` 0.27 with default features off, `thiserror` 2, `clap` 4. `exiftool` strips GPS data from the fixture photos.

**Spec:** `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md`. This plan covers roadmap item 2.

---

## Before you start

- Run every command from the repository root, `nonogram-solver-ocr/`.
- `samples/` holds the original photos with GPS data in their EXIF. Never `git add` them. Task 1 commits stripped copies under `fixtures/photos/`.
- Install `exiftool` before Task 1. On Fedora it's the `perl-Image-ExifTool` package.
- We prototyped every code block in this plan against the six sample photos and checked it with `cargo test`, `cargo clippy --all-targets` and `cargo fmt --check`. If a step's output differs from the expected output, stop and investigate. Don't change expected values, or the tuned constants in `detect.rs`, to make a test pass.
- Until Task 14 wires everything up, `cargo build` warns that some functions are never used. That's expected. Task 17 checks that no warnings remain.
- From Task 16 on, `cargo run -p nonogram-cli -- detect PHOTO --debug-dir target/debug-images` writes an image of each detection step. Look at them first when detection misbehaves.

## What the prototype showed

These facts shaped the design. They also update the spec, which Task 17 does.

- `samples/` holds six photos, not seven. Each shows one complete puzzle, plus parts of others cut off at the edge:

  | Fixture | Layout | Grid | Clue rows above | Clue columns left |
  |---|---|---|---|---|
  | `booklet-puzzle-01` | Booklet, V-shaped header | 20×20 | 6 | 5 |
  | `booklet-puzzle-05` | Booklet, V-shaped header | 25×35 | 8 | 6 |
  | `booklet-puzzle-14` | Booklet, V-shaped header | 30×30 | 7 | 8 |
  | `gray-booklet-puzzle-18` | Gray-framed booklet | 30×45 | 11 | 7 |
  | `magazine-puzzle-09` | Magazine, black ink | 30×20 | 4 | 5 |
  | `magazine-puzzle-31` | Magazine, red ink | 30×15 | 3 | 5 |

- The clue strips' inner lines are dotted in the magazine and thin and broken in the booklets, so they can't be traced reliably. The grid's own lines are solid, and they run on through the strips to the strips' outer edges. Detection therefore measures each strip's depth from how far the grid's lines run past the grid, and spreads the strip's inner lines evenly. It never needs to trace them.
- Near the gray booklet's spine, the page curves away and the last block's lines crowd together. Counting cells by comparing each gap with the block's other gaps, rather than with one global pitch, keeps that block at 5 cells.
- In the gray booklet, stacks of digits inside the row clues looked like thick lines and added a short block next to the grid. Printed blocks are counted from the clues, so a short block is only allowed on the far side, and block borders must run most of the grid's length.
- The smallest clue cells, in `gray-booklet-puzzle-18`, measure about 40×39 pixels in the photo, so the spec's 32×32 patches are big enough.
- None of the six puzzles has a line with no clues, so the spec's open question about `0` versus a blank strip stays open.

## How detection works

`detect()` in `detect.rs` runs these steps. Each one is a module with its own task:

1. **Normalize** (`ink.rs`, Task 4). Take the darkest of the three color channels, so red ink is as dark as black. Divide by an 81×81 box mean to flatten shadows and gray backgrounds, then mark as ink every pixel darker than 85% of its 25×25 neighborhood.
2. **Keep only lines** (`runs.rs`, Task 5). Close gaps of up to 3 pixels along each direction, then keep only runs of at least 24 pixels. Digits and text drop out.
3. **Trace** (`lines.rs`, `candidates.rs`, Tasks 8 and 9). Find each connected piece's center line, join pieces that fit one cubic curve, and group lines that cross into candidates.
4. **Check the structure** (`rhythm.rs`, `structure.rs`, Tasks 11 and 12). Find the thick lines that border 5-cell blocks, find the clue strips and the orientation, check the empty corner, and fill in every crossing of the `Lattice` (`lattice.rs`, Task 7).
5. **Crop** (`crop.rs`, Task 14). Warp each clue cell to a 32×32 grayscale patch.

## File structure

| Path | Responsibility |
|---|---|
| `fixtures/photos/*.jpg` | GPS-stripped copies of the six sample photos, named after the puzzle each one shows |
| `fixtures/clues/*.txt` | A clue file and its solution for each sample puzzle |
| `Cargo.toml` | Adds `image`, `imageproc` and `nonogram-vision` to the workspace, and optimizes dependencies in test builds |
| `crates/nonogram-vision/Cargo.toml` | Vision crate manifest |
| `crates/nonogram-vision/src/lib.rs` | Module list and public re-exports only |
| `crates/nonogram-vision/src/photo.rs` | `load_photo()` decodes and applies EXIF orientation; `darkest_channel()` |
| `crates/nonogram-vision/src/ink.rs` | `flatten()` and `threshold()`: the ink mask |
| `crates/nonogram-vision/src/runs.rs` | `Direction`, `close_gaps()` and `keep_long_runs()`: the line masks |
| `crates/nonogram-vision/src/curve.rs` | `Curve`: a least-squares cubic |
| `crates/nonogram-vision/src/lattice.rs` | `Point`, `Orientation` and `Lattice`, the public result |
| `crates/nonogram-vision/src/lines.rs` | `Line` and `trace_lines()` |
| `crates/nonogram-vision/src/candidates.rs` | `intersection()`, `crosses()` and `candidates()` |
| `crates/nonogram-vision/src/drawing.rs` | `Sketch`, a test helper that draws a synthetic puzzle |
| `crates/nonogram-vision/src/detect.rs` | The tuned constants, `trace()` for steps 1 to 3, `detect()`, and the debug images |
| `crates/nonogram-vision/src/rhythm.rs` | `Chain` and `chains()`: the thick lines every 5th cell |
| `crates/nonogram-vision/src/structure.rs` | `Reason` and `find_lattice()`: strips, orientation, empty corner, and every crossing |
| `crates/nonogram-vision/src/crop.rs` | `ClueCells`, `crop_clue_cells()` and `mosaic()` |
| `crates/nonogram-vision/tests/detect_photos.rs` | Golden tests on the six fixture photos |
| `crates/nonogram-cli/src/main.rs` | Adds the `detect` command |
| `crates/nonogram-cli/tests/detect.rs` | Runs `nonogram detect` against a fixture photo |
| `crates/nonogram-cli/tests/solve_clues.rs` | Solves every sample puzzle |
| `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md` | Records what Plan 2 found |

---

### Task 1: GPS-stripped fixture photos

The detection tests need the sample photos in the repository. The originals carry GPS coordinates, so commit copies with the GPS tags removed. Keep the orientation tag: the two Samsung photos are stored sideways, and the tests check that `load_photo()` turns them upright. Each copy is named after the complete puzzle it shows.

**Files:**
- Create: `fixtures/photos/*.jpg` (6 files)

- [ ] **Step 1: Copy the photos**

Run:

```bash
mkdir -p fixtures/photos
cp samples/PXL_20260204_151818094.MP.jpg fixtures/photos/booklet-puzzle-01.jpg
cp samples/PXL_20260204_151806692.MP.jpg fixtures/photos/booklet-puzzle-05.jpg
cp samples/PXL_20260204_151734474.MP.jpg fixtures/photos/booklet-puzzle-14.jpg
cp samples/20190722_203545.jpg fixtures/photos/gray-booklet-puzzle-18.jpg
cp samples/20200113_223415.jpg fixtures/photos/magazine-puzzle-09.jpg
cp samples/IMG_20180821_190857.jpg fixtures/photos/magazine-puzzle-31.jpg
```

Expected: no output.

- [ ] **Step 2: Strip the GPS tags**

Run: `exiftool -gps:all= -overwrite_original fixtures/photos/*.jpg`
Expected: it ends with `6 image files updated`. It may also print `Warning: [minor]` lines about `magazine-puzzle-31.jpg`; those are harmless.

- [ ] **Step 3: Check that no GPS tag is left**

Run: `exiftool -a -gps:all fixtures/photos/*.jpg | grep -v -E '^(=+ |\s+6 image files read)' || echo 'no GPS tags'`
Expected: `no GPS tags`

- [ ] **Step 4: Check that the orientation tags survived**

Run: `exiftool -T -FileName -Orientation fixtures/photos/*.jpg`
Expected: `gray-booklet-puzzle-18.jpg` and `magazine-puzzle-09.jpg` show `Rotate 90 CW`. The Pixel photos show `Horizontal (normal)`, and `magazine-puzzle-31.jpg` shows `-` because its camera wrote no orientation tag.

- [ ] **Step 5: Commit**

The six photos add about 21 MB to the repository.

```bash
git add fixtures/photos
git commit -m "test: add GPS-stripped fixture photos"
```

---

### Task 2: Clue fixtures for every sample puzzle

Each fixture photo gets a clue file, read off the photo by Claude agents during planning, and its solution. The solver finds exactly one solution for each, and the row and column totals match, which proves the transcription right. Plan 3 uses these files as the first training labels, and Plan 4's end-to-end tests compare against the solutions. `booklet-puzzle-01` already exists from Plan 1; its comment now points at its fixture photo.

**Files:**
- Create: `fixtures/clues/booklet-puzzle-05.txt`
- Create: `fixtures/clues/booklet-puzzle-05.solution.txt`
- Create: `fixtures/clues/booklet-puzzle-14.txt`
- Create: `fixtures/clues/booklet-puzzle-14.solution.txt`
- Create: `fixtures/clues/gray-booklet-puzzle-18.txt`
- Create: `fixtures/clues/gray-booklet-puzzle-18.solution.txt`
- Create: `fixtures/clues/magazine-puzzle-09.txt`
- Create: `fixtures/clues/magazine-puzzle-09.solution.txt`
- Create: `fixtures/clues/magazine-puzzle-31.txt`
- Create: `fixtures/clues/magazine-puzzle-31.solution.txt`
- Modify: `fixtures/clues/booklet-puzzle-01.txt:1`
- Modify: `crates/nonogram-cli/tests/solve_clues.rs`

- [ ] **Step 1: Create the clue files and their solutions**

Each solution file ends with a newline after its last row.

Create `fixtures/clues/booklet-puzzle-05.txt`:

```text
# Puzzle 5 (25x35), transcribed from fixtures/photos/booklet-puzzle-05.jpg.
rows
1 1
3 2
5 3
9 1 1
3 3 1 1
3 3 1 1
2 2 2 1 1
2 5 2 1 1
2 1 5 2 1 1
2 7 1 1 1
2 7 1 1 1
2 4 1 1 1 1
2 3 1 1 1 2
2 3 2 1 1 4
2 5 3 10 1
2 5 6 1 2
2 4 15 1
2 3 3 1 1 1
2 3 1 4
6 1 9 2
9 7 2
9
2 6
1 12
2 3 1 2
8 5 2
2 1
1 3 1
1 2 5 1
1 1 8
3 3 2 1
1 5 1 5
2 1 3 4
6 6 1 2
4 16
columns
11 3
13 5
4 2 5 2
3 7 2 2 2
2 8 2 1 1
3 8 2 3
2 2 4 1 2 1 2
2 2 2 6 1 2
3 2 4 2 2 1 1 3
4 11 1 1 1 1 1
3 10 5 1 1
2 4 3 5 1 2
2 3 1 2 7 2 2
3 3 3 5 1 1 2
2 8 5 1 2 3
3 1 2 5 1 2 3
3 1 1 2 3 3 3
7 1 2 1 3 1
1 1 1 1 1 1
1 1 1 2 1 2
5 6 2 3 1
2 7 2 1 1 5 2 1
3 5 3 2 1
9 1 3 4
2 2 4
```

Create `fixtures/clues/booklet-puzzle-05.solution.txt`:

```text
.........#..........#....
........###.........##...
.......#####........###..
.....#########......#.#..
....###.....###.....#.#..
...###.......###.....#.#.
..##...##......##....#.#.
..##..#####....##....#.#.
.##...#..#####..##...#.#.
.##.....#######..#...#.#.
##......#######..#...#.#.
##......####..#..#...#.#.
##......###.#.#..#....##.
##..###..##...#..#...####
##.#####.###.##########.#
##.#####.######.....#.##.
##.####.###############.#
##.###.###.....#....#...#
##.###.#............####.
######.#....#########.##.
#########..#######....##.
.......#########.........
......##..######.........
......#.############.....
....##....###...#..##....
...########.#####...##...
..##.................#...
..#.......###........#...
..#.....##..#####....#...
..#.....#.....########...
.###..###.......##..#....
.#.#####.........#..#####
##...#........###....####
######.....######..#...##
####.....################
```

Create `fixtures/clues/booklet-puzzle-14.txt`:

```text
# Puzzle 14 (30x30), transcribed from fixtures/photos/booklet-puzzle-14.jpg.
rows
1 9
1 1 1 10
3 9
2 16
2 1 2 11
2 2
1 3 1 1 1 1 1
1 4 5
1 1 1 1 4 7
6 1 3 1 3
5 1 2 1 2
1 3 3 3
1 1 1 2 2
3 1 1 4 3 4
2 3 4 3 5
4 1 3 2 1 1 3 2
2 1 4 2 1 3 2
2 2 1 3 6 2
2 3 6 5 3
3 3 3 2 2 4
2 4 3 2 4 1
10 1 1 2 3 3
1 7 1 4 1 3 1
1 1 1 3 1 4 3 3
1 3 3 2 3 3 1 1
2 1 1 3 1 1 2 7
2 4 2 1 1 2 1 1
7 6 7
2 2 1 2 1 2
2 3 5 2 3
columns
1 1
1 3 1 1 2
2 2 3 3
3 1 3 3
2 2 1 1 1
1 3 5 3 7 1
2 2 1 4 2 1 4
1 4 4 9
1 7 5 2 1
2 4 11 3
2 2 13
2 1 3 6
3 2 2
4 1 3 2 10 1
4 2 1 4 3 1 3
4 4 5 6 3 1
4 8 2 3 3
5 2 2 17
2 2 13
2 2
2 1 3 1
2 1 2 3
1 1 3 3
1 1 1 3 7 1
1 4 4 2 3 1 1
1 3 1 6 6 2
3 6 2 1 1 1 1
9 8 3
4 7 1 1 1 3
1 14
```

Create `fixtures/clues/booklet-puzzle-14.solution.txt`:

```text
...#.............#########....
.#.#.#......##########........
..###....#########............
.##.################..........
##.#.##......###########......
.##.##........................
#.###........#.#.#.......#.#..
...#..........####......#####.
...#.#.#.#...####......#######
....######...#.###......#.###.
.....#####...#..##......#..##.
.....#.###....###........###..
.....#..#..#...##.........##..
......###.#.#.####..###..####.
.......##.###.####..###..#####
......####.#.###.##.#.#.###.##
......##.#.####..##..#..###.##
.....##..##.#...###.######..##
.....##.###..######..#####.###
...###..###..###.##...##..####
..##...####..###.##.....####.#
.##########..#.#.##....###.###
..#..#######.#.####....#.###.#
.#...#.#.###.#.####....###.###
..#..###.###.##.###....###.#.#
.##..#.#.###.#.#.##....#######
.##..####.##.#.#.##....#.....#
.....#######.######....#######
......##.##...#.##.......#.##.
.....##.###..#####.....##.###.
```

Create `fixtures/clues/gray-booklet-puzzle-18.txt`:

```text
# Puzzle 18 (30x45), transcribed from fixtures/photos/gray-booklet-puzzle-18.jpg.
rows
2 2 5
7 7 3
1 5 3 2 5
1 3 5 2 4
1 1 3 4 3 4
5 1 7 7
3 2 3 12
1 2 2 1 7 3
1 2 2 6 2
4 3 1 3 3
2 2 2 3 2 2
5 2 2 3 1 2 1
4 3 9 2 1
2 5 4 3 4
2 5 1 1 3 9
2 3 5 2 2 4
4 5 1 2 2 3
2 3 1 2 2
1 1 1 2
2 1 2
2 2 4 1 3 2
7 1 1 2 2 2 2
7 1 5 4 4
5 4 4 2 3
3 2 2 1
1 2 5
18
22
5 7 5 3
4 4 7 2
3 2 7 3
2 6 2 3
1 5 2 4
1 8 8
3 3 2 2 4
4 2 3 1
10 4 1 2
9 4 7
7 3 9
2 5 3 9
9 13
10 12
24
24
16
columns
4 4 3
1 6 4 3
3 3 2 9 3
3 4 2 2 3 4 3
3 2 5 4 3 8
1 1 5 5 2 1 8
2 2 4 5 2 2 8
2 1 1 1 4 5 2 2 8
3 1 1 3 2 4 2 1 9
5 3 4 2 1 1 2 4
5 2 1 4 2 2 4 3
4 2 1 2 4 9 3 1 3
2 1 1 1 2 1 1 4 2 2 3
2 2 1 1 4 2 2 3
3 1 3 3 7 2 3
4 12 1 6 1 4
5 1 5 5 4 1 1 4
5 2 3 3 2 2 5
6 2 3 2 2 3 1 5
1 1 3 6 1 2 4 2 6
1 4 1 3 1 5 2 2 7
2 3 1 2 6 3 7
5 5 1 3 6 2 7
2 9 2 1 2 2 6 2 8
1 1 6 6 2 7 2 7
4 4 4 2 4 3 8
7 4 2 4 5 5 1
7 3 18 2 4 1
9 1 8 4 1 3 1
6 4 1
```

Create `fixtures/clues/gray-booklet-puzzle-18.solution.txt`:

```text
.......##.##..........#####...
......#######....#######.###..
......#.#####...###..##.#####.
.......#.###...#####..##.####.
..#.#...###....####...###.####
.#####...#....#######..#######
..###......##.###.############
...#...##.##..#....#######.###
......#..##....##...######..##
......####.###.#......###..###
.##.##..##...###......##...##.
#####..##.##...###..#..##..#..
####.###...#########....##..#.
##.#####.....####.###..####...
##.#####.#.#..###..#########..
.##.###.#####..##..##...####..
..####..#####..#..##...##.###.
...##....###...#..##.......##.
..........#....#..#........##.
...............##......#...##.
....##.##..####.#.....###..##.
...#######.#..#.##...##.##.##.
...#######.#..#####.####.####.
....#####.####..####...##.###.
.....###..##............##.#..
......#....##..........#####..
..........##################..
.......######################.
....#####..#######..#####.###.
...####......####.#######..##.
..###.........##.#######..###.
..##..........######.##..###..
..#.......#####....##..####...
..#...########......########..
###..###..##.........##...####
####.....##........###.......#
##########.......####....#..##
#########.....####.....#######
..#######...###.....#########.
##..#####..###.....#########..
#########........#############
##########.....############...
..########################....
....########################..
........################......
```

Create `fixtures/clues/magazine-puzzle-09.txt`:

```text
# Puzzle 9 (30x20), transcribed from fixtures/photos/magazine-puzzle-09.jpg.
rows
7
2 5
2 7
2 2 3 2 3
6 3 2 6
5 2 2 10
6 14
17
13 1
12
2 10 1
15
7 6
7 6 2
6 9
4 1 2 3
2 4
3 1
2
1
columns
2
3
1 2
1 2
3 1
6 3
7 1 4
2 3 2 3
2 4 5
2 3 5
3 9
2 8 1
2 7
8
7
7
7
7
7
5 3
1 9
7 4
5 3
3 3 2
4 6
3 1 1 2
3 4
3 3
3 3 1
2 2
```

Create `fixtures/clues/magazine-puzzle-09.solution.txt`:

```text
#######.......................
##..#####.....................
.##.#######...................
..##.##..###........##.....###
...######.###........##.######
.....#####..##.##..##########.
......######.##############...
........#################.....
..........#############..#....
..........############........
......##.##########.#.........
.......###############........
........#######..######.......
......#######......######...##
.....######..........#########
.....####..#...........##.###.
.....##.................####..
........................###.#.
.......................##.....
.......................#......
```

Create `fixtures/clues/magazine-puzzle-31.txt`:

```text
# Puzzle 31 (30x15), transcribed from fixtures/photos/magazine-puzzle-31.jpg.
rows
6 3
4 8 3
8 1 3 3
11 3 3
4 6 3 3
3 3 5 3 3
3 5 3 3 4
2 5 1 3 4
1 4 4 4
4 3 4
4 1 5
2 4 13
7 13
6 10
4
columns
3
4
3
3
4
5 4
5 4
5 4
3 4 1
3 4 3
3 4 4
3 3 3
3 3 3
3 1 3
3 3
1 3 3
2 3 3
3 3 3
2 3 4
2 3 3
3 5
12
10
6
1
3
4
10
9
7
```

Create `fixtures/clues/magazine-puzzle-31.solution.txt`:

```text
................######.....###
.........####..########....###
.......########..#..###....###
......###########....###...###
.....####....######..###...###
.....###..###..#####.###...###
.....###.#####...###.###..####
.....##.#####......#.###.####.
.....#.####.........####.####.
......####..........###.####..
.....####.#.......#####.......
##..####.#############........
#######.#############.........
######...##########...........
.####.........................
```

- [ ] **Step 2: Point the existing fixture at its photo**

Replace the first line of `fixtures/clues/booklet-puzzle-01.txt` with:

```text
# Puzzle 1 (20x20), transcribed from fixtures/photos/booklet-puzzle-01.jpg.
```

- [ ] **Step 3: Solve every sample puzzle in the CLI tests**

In `crates/nonogram-cli/tests/solve_clues.rs`, replace the test `solves_a_real_booklet_puzzle` with:

```rust
#[test]
fn solves_every_sample_puzzle() {
    for name in [
        "booklet-puzzle-01",
        "booklet-puzzle-05",
        "booklet-puzzle-14",
        "gray-booklet-puzzle-18",
        "magazine-puzzle-09",
        "magazine-puzzle-31",
    ] {
        let output = run(&format!("{name}.txt"));
        assert_eq!(output.status.code(), Some(0), "{name}");
        let expected = std::fs::read_to_string(format!("{FIXTURES}/{name}.solution.txt")).unwrap();
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            expected,
            "{name}"
        );
    }
}
```

- [ ] **Step 4: Run the test**

Run: `cargo test -p nonogram-cli --test solve_clues solves_every_sample_puzzle`
Expected: `test result: ok. 1 passed; 0 failed`. The solver already works, so this passes straight away. If it fails with exit code 3, 4 or 5 for one puzzle, a clue was mistyped: compare that file with this step line by line.

- [ ] **Step 5: Commit**

```bash
git add fixtures/clues crates/nonogram-cli/tests/solve_clues.rs
git commit -m "test: add clue fixtures for every sample puzzle"
```

---

### Task 3: Vision crate and photo loading

`load_photo()` decodes a JPEG or PNG and turns it upright using its EXIF orientation, which phones often set instead of rotating the pixels. `darkest_channel()` makes the grayscale image every later step works on: taking the minimum of red, green and blue makes red ink as dark as black ink.

Why `default-features = false`: `image`'s defaults pull in a dozen codecs we don't need, and `imageproc`'s pull in `rayon` and font rendering. Both would bloat the Android build.

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/nonogram-vision/Cargo.toml`
- Create: `crates/nonogram-vision/src/lib.rs`
- Create: `crates/nonogram-vision/src/photo.rs`

- [ ] **Step 1: Add the crate**

Replace `Cargo.toml` with:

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
image = { version = "0.25.10", default-features = false, features = ["jpeg", "png"] }
imageproc = { version = "0.27.0", default-features = false }
```

Create `crates/nonogram-vision/Cargo.toml`:

```toml
[package]
name = "nonogram-vision"
version = "0.1.0"
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
image.workspace = true
imageproc.workspace = true
thiserror.workspace = true
```

- [ ] **Step 2: Write the failing tests**

Create `crates/nonogram-vision/src/photo.rs`:

```rust
#[cfg(test)]
mod tests {
    use image::{ImageFormat, Rgb};

    use super::*;

    #[test]
    fn darkest_channel_makes_red_ink_dark() {
        let photo = RgbImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgb([200, 30, 40])
            } else {
                Rgb([240, 235, 230])
            }
        });
        assert_eq!(darkest_channel(&photo).into_raw(), vec![30, 230]);
    }

    #[test]
    fn loads_a_png() {
        let photo = RgbImage::from_pixel(3, 2, Rgb([10, 20, 30]));
        let mut bytes = Vec::new();
        photo
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        assert_eq!(load_photo(&bytes).unwrap(), photo);
    }

    #[test]
    fn rejects_bytes_that_are_not_an_image() {
        assert!(load_photo(b"not an image").is_err());
    }
}
```

Create `crates/nonogram-vision/src/lib.rs`:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod photo;
```

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib photo::`
Expected: compilation fails because `load_photo` and `darkest_channel` don't exist yet, for example ``cannot find function `darkest_channel` in this scope``.

- [ ] **Step 4: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/photo.rs`, above `#[cfg(test)]`:

```rust
use std::io::Cursor;

use image::{DynamicImage, GrayImage, ImageDecoder, ImageError, ImageReader, RgbImage};

/// The photo bytes aren't an image this crate can decode.
#[derive(Debug, thiserror::Error)]
#[error("can't decode the photo: {0}")]
pub struct ImageDecodeError(#[from] ImageError);

/// Decodes a JPEG or PNG and turns it upright according to its EXIF orientation.
pub fn load_photo(bytes: &[u8]) -> Result<RgbImage, ImageDecodeError> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(ImageError::IoError)?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image.into_rgb8())
}

/// Grayscale from the darkest of the three channels, so red ink turns as dark as black ink.
pub fn darkest_channel(photo: &RgbImage) -> GrayImage {
    let pixels = photo
        .pixels()
        .map(|p| p.0[0].min(p.0[1]).min(p.0[2]))
        .collect();
    GrayImage::from_raw(photo.width(), photo.height(), pixels).expect("one byte per pixel")
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod photo;

pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib photo::`
Expected: `test result: ok. 3 passed; 0 failed`

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock crates/nonogram-vision
git commit -m "feat(vision): add nonogram-vision with photo loading"
```

---

### Task 4: Ink mask

`flatten()` divides each pixel by the mean of its neighborhood, so a shadow or a gray clue background turns white while lines stay dark. `threshold()` then marks as ink every pixel darker than a fraction of its own, smaller neighborhood. Both use a summed-area table, so the mean costs the same for any radius.

**Files:**
- Create: `crates/nonogram-vision/src/ink.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/ink.rs`:

```rust
#[cfg(test)]
mod tests {
    use image::Luma;

    use super::*;

    #[test]
    fn box_mean_clips_at_the_border() {
        let image = GrayImage::from_raw(3, 1, vec![0, 30, 90]).unwrap();
        assert_eq!(box_mean(&image, 1), vec![15.0, 40.0, 60.0]);
    }

    #[test]
    fn flatten_whitens_a_shadow_but_keeps_a_line() {
        // A shadow darkens the right half; a dark line crosses both halves.
        let gray = GrayImage::from_fn(40, 40, |x, y| {
            let paper = if x < 20 { 220.0 } else { 110.0 };
            let ink = if y == 20 { 0.3 } else { 1.0 };
            Luma([(paper * ink) as u8])
        });
        let flat = flatten(&gray, 8);
        assert!(flat.get_pixel(5, 5).0[0] > 240);
        assert!(flat.get_pixel(35, 5).0[0] > 240);
        assert!(flat.get_pixel(5, 20).0[0] < 100);
        assert!(flat.get_pixel(35, 20).0[0] < 100);
    }

    #[test]
    fn threshold_marks_only_the_line() {
        let flat = GrayImage::from_fn(20, 20, |_, y| Luma([if y == 10 { 80 } else { 250 }]));
        let ink = threshold(&flat, 5, 0.8);
        assert_eq!(ink.get_pixel(3, 10).0[0], INK);
        assert_eq!(ink.get_pixel(3, 4).0[0], 0);
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod ink;
mod photo;

pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib ink::`
Expected: compilation fails because `flatten`, `threshold` and `box_mean` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/ink.rs`, above `#[cfg(test)]`:

```rust
use image::GrayImage;

/// Brightness of ink in a mask.
pub const INK: u8 = 255;

/// Divides `gray` by its local mean over a `(2 * radius + 1)` square, so
/// shadows and gray backgrounds turn white and only marks darker than their
/// surroundings stay dark. 255 means "as bright as the neighborhood or brighter".
pub fn flatten(gray: &GrayImage, radius: u32) -> GrayImage {
    let mean = box_mean(gray, radius);
    let pixels = gray
        .pixels()
        .zip(mean)
        .map(|(p, m)| (255.0 * f32::from(p.0[0]) / m.max(1.0)).min(255.0) as u8)
        .collect();
    GrayImage::from_raw(gray.width(), gray.height(), pixels).expect("one byte per pixel")
}

/// Marks a pixel as ink when it's darker than `ratio` times the mean of its
/// `(2 * radius + 1)` square. Ink is 255, everything else 0.
pub fn threshold(flat: &GrayImage, radius: u32, ratio: f32) -> GrayImage {
    let mean = box_mean(flat, radius);
    let pixels = flat
        .pixels()
        .zip(mean)
        .map(|(p, m)| {
            if f32::from(p.0[0]) < ratio * m {
                INK
            } else {
                0
            }
        })
        .collect();
    GrayImage::from_raw(flat.width(), flat.height(), pixels).expect("one byte per pixel")
}

/// Mean of each pixel's `(2 * radius + 1)` square, clipped at the image border.
fn box_mean(image: &GrayImage, radius: u32) -> Vec<f32> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    // sums[(y * (w + 1)) + x] is the sum of all pixels above and left of (x, y).
    let mut sums = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0u64;
        for x in 0..w {
            row += u64::from(image.get_pixel(x as u32, y as u32).0[0]);
            sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + row;
        }
    }
    let r = radius as usize;
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(w));
            let sum = sums[y1 * (w + 1) + x1] + sums[y0 * (w + 1) + x0]
                - sums[y0 * (w + 1) + x1]
                - sums[y1 * (w + 1) + x0];
            out.push(sum as f32 / ((x1 - x0) * (y1 - y0)) as f32);
        }
    }
    out
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib ink::`
Expected: `test result: ok. 3 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): flatten shadows and threshold ink"
```

---

### Task 5: Line masks

Grid lines are long runs of ink; digits and text are short ones. `keep_long_runs()` keeps only runs of at least a given length along one direction, so a horizontal pass keeps the horizontal lines and drops everything else. `close_gaps()` first bridges short breaks along the same direction, so a line with faint spots stays one run.

**Files:**
- Create: `crates/nonogram-vision/src/runs.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/runs.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn row(pixels: &str) -> GrayImage {
        let raw = pixels
            .bytes()
            .map(|b| if b == b'#' { INK } else { 0 })
            .collect();
        GrayImage::from_raw(pixels.len() as u32, 1, raw).unwrap()
    }

    fn text(mask: &GrayImage) -> String {
        mask.pixels()
            .map(|p| if p.0[0] == INK { '#' } else { '.' })
            .collect()
    }

    #[test]
    fn close_gaps_joins_dots_but_not_distant_marks() {
        let closed = close_gaps(&row("#.#..#....#"), Direction::Horizontal, 2);
        assert_eq!(text(&closed), "######....#");
    }

    #[test]
    fn keep_long_runs_drops_short_runs() {
        let kept = keep_long_runs(&row("##.####.###"), Direction::Horizontal, 3);
        assert_eq!(text(&kept), "...####.###");
    }

    #[test]
    fn vertical_runs_follow_columns() {
        let column = GrayImage::from_raw(1, 5, vec![INK, INK, 0, INK, 0]).unwrap();
        let kept = keep_long_runs(&column, Direction::Vertical, 2);
        assert_eq!(kept.into_raw(), vec![INK, INK, 0, 0, 0]);
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod ink;
mod photo;
mod runs;

pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib runs::`
Expected: compilation fails because `close_gaps`, `keep_long_runs` and `Direction` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/runs.rs`, above `#[cfg(test)]`:

```rust
use image::GrayImage;

use crate::ink::INK;

/// The direction a grid line runs in the photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Horizontal,
    Vertical,
}

/// Fills gaps of up to `max_gap` pixels between two ink pixels along `dir`,
/// so dotted lines turn solid.
pub fn close_gaps(mask: &GrayImage, dir: Direction, max_gap: u32) -> GrayImage {
    map_lines(mask, dir, |line| {
        let mut last_ink: Option<usize> = None;
        for i in 0..line.len() {
            if line[i] == INK {
                if let Some(last) = last_ink {
                    let gap = i - last - 1;
                    if gap > 0 && gap <= max_gap as usize {
                        line[last + 1..i].fill(INK);
                    }
                }
                last_ink = Some(i);
            }
        }
    })
}

/// Keeps only ink pixels in runs of at least `min_len` along `dir`. Digits
/// and text are shorter than that and drop out; grid lines stay.
pub fn keep_long_runs(mask: &GrayImage, dir: Direction, min_len: u32) -> GrayImage {
    map_lines(mask, dir, |line| {
        let mut start = 0;
        while start < line.len() {
            if line[start] != INK {
                start += 1;
                continue;
            }
            let end = (start..line.len())
                .find(|&i| line[i] != INK)
                .unwrap_or(line.len());
            if end - start < min_len as usize {
                line[start..end].fill(0);
            }
            start = end;
        }
    })
}

/// Applies `f` to every row (for `Horizontal`) or column (for `Vertical`).
fn map_lines(mask: &GrayImage, dir: Direction, mut f: impl FnMut(&mut [u8])) -> GrayImage {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    let mut out = mask.clone().into_raw();
    match dir {
        Direction::Horizontal => out.chunks_mut(w).for_each(f),
        Direction::Vertical => {
            let mut column = vec![0u8; h];
            for x in 0..w {
                for y in 0..h {
                    column[y] = out[y * w + x];
                }
                f(&mut column);
                for y in 0..h {
                    out[y * w + x] = column[y];
                }
            }
        }
    }
    GrayImage::from_raw(mask.width(), mask.height(), out).expect("same size")
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib runs::`
Expected: `test result: ok. 3 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): close gaps and keep long runs"
```

---

### Task 6: Cubic curves

Each grid line is a `Curve`: a cubic `offset = f(position)` fitted by least squares. Page curvature near the spine bends one end of a line more than the other, which a cubic follows and a straight line or a parabola doesn't. Positions are mapped to [-1, 1] before fitting, so the 4×4 normal equations stay well conditioned for any line length.

**Files:**
- Create: `crates/nonogram-vision/src/curve.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/curve.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_a_cubic_exactly() {
        let f = |x: f64| 3.0 + 0.5 * x - 0.01 * x * x + 0.0001 * x * x * x;
        let samples: Vec<_> = (0..50)
            .map(|x| (f64::from(x) * 4.0, f(f64::from(x) * 4.0)))
            .collect();
        let curve = Curve::fit(&samples).unwrap();
        for x in [0.0, 37.0, 196.0] {
            assert!((curve.at(x) - f(x)).abs() < 1e-6);
        }
        assert!(curve.rms_error(&samples) < 1e-6);
    }

    #[test]
    fn averages_noisy_samples_of_a_straight_line() {
        let samples: Vec<_> = (0..100)
            .map(|x| (f64::from(x), 10.0 + if x % 2 == 0 { 0.5 } else { -0.5 }))
            .collect();
        let curve = Curve::fit(&samples).unwrap();
        assert!((curve.at(50.0) - 10.0).abs() < 0.05);
        assert!((curve.rms_error(&samples) - 0.5).abs() < 0.05);
    }

    #[test]
    fn needs_enough_distinct_positions() {
        assert_eq!(
            Curve::fit(&[(1.0, 1.0), (1.0, 2.0), (2.0, 2.0), (3.0, 3.0)]),
            None
        );
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod curve;
mod ink;
mod photo;
mod runs;

pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib curve::`
Expected: compilation fails because `Curve` doesn't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/curve.rs`, above `#[cfg(test)]`:

```rust
/// Degree of the polynomial fitted to each grid line. Cubic follows page
/// curvature that bends one end of a line more than the other.
const DEGREE: usize = 3;

/// A smooth curve `offset = f(position)`. For a horizontal line, position is
/// x and offset is y; for a vertical line it's the other way round.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    coeffs: [f64; DEGREE + 1],
    center: f64,
    scale: f64,
}

impl Curve {
    /// Least-squares fit through `(position, offset)` samples. Returns `None`
    /// when the samples span fewer than `DEGREE + 1` distinct positions.
    pub fn fit(samples: &[(f64, f64)]) -> Option<Curve> {
        let (min, max) = samples
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &(p, _)| {
                (lo.min(p), hi.max(p))
            });
        let mut positions: Vec<f64> = samples.iter().map(|&(p, _)| p).collect();
        positions.sort_by(f64::total_cmp);
        positions.dedup();
        if positions.len() <= DEGREE {
            return None;
        }
        // Map positions to [-1, 1] so the normal equations stay well conditioned.
        let center = (min + max) / 2.0;
        let scale = ((max - min) / 2.0).max(1.0);
        let n = DEGREE + 1;
        let mut ata = [[0.0; DEGREE + 1]; DEGREE + 1];
        let mut atb = [0.0; DEGREE + 1];
        for &(p, offset) in samples {
            let powers = powers((p - center) / scale);
            for i in 0..n {
                for j in 0..n {
                    ata[i][j] += powers[i] * powers[j];
                }
                atb[i] += powers[i] * offset;
            }
        }
        let coeffs = solve(ata, atb)?;
        Some(Curve {
            coeffs,
            center,
            scale,
        })
    }

    /// The offset of the curve at `position`.
    pub fn at(&self, position: f64) -> f64 {
        let powers = powers((position - self.center) / self.scale);
        self.coeffs.iter().zip(powers).map(|(c, p)| c * p).sum()
    }

    /// Root-mean-square distance between the curve and `samples`.
    pub fn rms_error(&self, samples: &[(f64, f64)]) -> f64 {
        let sum: f64 = samples.iter().map(|&(p, o)| (self.at(p) - o).powi(2)).sum();
        (sum / samples.len() as f64).sqrt()
    }
}

fn powers(t: f64) -> [f64; DEGREE + 1] {
    let mut out = [1.0; DEGREE + 1];
    for i in 1..=DEGREE {
        out[i] = out[i - 1] * t;
    }
    out
}

/// Solves `a * x = b` by Gaussian elimination with partial pivoting.
fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for col in 0..N {
        let pivot = (col..N).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..N {
            let factor = a[row][col] / a[col][col];
            for k in col..N {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = [0.0; N];
    for row in (0..N).rev() {
        let rest: f64 = (row + 1..N).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - rest) / a[row][row];
    }
    Some(x)
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib curve::`
Expected: `test result: ok. 3 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): fit cubic curves"
```

---

### Task 7: `Lattice`

`Lattice` is detection's result: the grid's size, the two clue strips' depths, the orientation, and the photo position of every line crossing. It's numbered in the puzzle's own orientation, from the top-left of the whole lattice, so callers never deal with rotation: `column_clue_cell(c, 0)` is always the top clue cell of column `c`. The corner block above the row clues has no cells, but it keeps its points so the array stays rectangular.

**Files:**
- Create: `crates/nonogram-vision/src/lattice.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/lattice.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// A 2x1 grid with one clue row above and one clue column to the left,
    /// on a 10-pixel square lattice.
    fn small() -> Lattice {
        let points = (0..3)
            .flat_map(|row| {
                (0..4).map(move |column| Point {
                    x: f64::from(column) * 10.0,
                    y: f64::from(row) * 10.0,
                })
            })
            .collect();
        Lattice::new(Orientation::Upright, (2, 1), (1, 1), points)
    }

    #[test]
    fn cells_run_clockwise_from_the_top_left() {
        let p = |x, y| Point { x, y };
        assert_eq!(
            small().cell(0, 1),
            [p(10.0, 0.0), p(20.0, 0.0), p(20.0, 10.0), p(10.0, 10.0)]
        );
    }

    #[test]
    fn clue_and_grid_cells_skip_the_strips() {
        let lattice = small();
        assert_eq!(lattice.grid_cell(0, 1)[0], Point { x: 20.0, y: 10.0 });
        assert_eq!(lattice.column_clue_cell(1, 0)[0], Point { x: 20.0, y: 0.0 });
        assert_eq!(lattice.row_clue_cell(0, 0)[0], Point { x: 0.0, y: 10.0 });
    }

    #[test]
    fn clue_cells_measure_10_pixels() {
        assert_eq!(small().clue_cell_size(), (10.0, 10.0));
    }

    #[test]
    fn scaled_multiplies_every_point() {
        assert_eq!(small().scaled(2.0).point(2, 3), Point { x: 60.0, y: 40.0 });
    }

    #[test]
    #[should_panic(expected = "one point per line crossing")]
    fn new_checks_the_point_count() {
        Lattice::new(Orientation::Upright, (2, 1), (1, 1), vec![]);
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod curve;
mod ink;
mod lattice;
mod photo;
mod runs;

pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib lattice::`
Expected: compilation fails because `Lattice`, `Point` and `Orientation` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/lattice.rs`, above `#[cfg(test)]`:

```rust
/// A point in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// How the puzzle is turned in the photo. `Clockwise90` means the photo
/// shows the puzzle turned a quarter turn clockwise, so its clue corner is
/// at the top right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Orientation {
    Upright,
    Clockwise90,
    Rotated180,
    CounterClockwise90,
}

/// The puzzle's cell lattice: the solving grid plus the two clue strips, in
/// the puzzle's own orientation, with every line crossing's position in the
/// photo.
///
/// Lines are numbered from the top-left of the whole lattice: horizontal
/// lines `0..=top_depth + grid_height`, vertical lines
/// `0..=left_depth + grid_width`. The corner block above the row clues and
/// left of the column clues has no cells, but its points are still filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct Lattice {
    pub orientation: Orientation,
    pub grid_width: usize,
    pub grid_height: usize,
    /// Clue cells above each column, that is, the column clue strip's depth.
    pub top_depth: usize,
    /// Clue cells left of each row, that is, the row clue strip's depth.
    pub left_depth: usize,
    points: Vec<Point>,
}

impl Lattice {
    /// `points` holds `top_depth + grid_height + 1` rows of
    /// `left_depth + grid_width + 1` points each.
    pub fn new(
        orientation: Orientation,
        (grid_width, grid_height): (usize, usize),
        (top_depth, left_depth): (usize, usize),
        points: Vec<Point>,
    ) -> Lattice {
        assert_eq!(
            points.len(),
            (top_depth + grid_height + 1) * (left_depth + grid_width + 1),
            "one point per line crossing"
        );
        Lattice {
            orientation,
            grid_width,
            grid_height,
            top_depth,
            left_depth,
            points,
        }
    }

    /// Where horizontal line `row` crosses vertical line `column`.
    pub fn point(&self, row: usize, column: usize) -> Point {
        let columns = self.left_depth + self.grid_width + 1;
        assert!(column < columns, "column {column} is outside the lattice");
        self.points[row * columns + column]
    }

    /// Corners of the cell below horizontal line `row` and right of vertical
    /// line `column`: top left, top right, bottom right, bottom left.
    pub fn cell(&self, row: usize, column: usize) -> [Point; 4] {
        [
            self.point(row, column),
            self.point(row, column + 1),
            self.point(row + 1, column + 1),
            self.point(row + 1, column),
        ]
    }

    /// The solving grid's cell in grid row `row` and grid column `column`.
    pub fn grid_cell(&self, row: usize, column: usize) -> [Point; 4] {
        self.cell(self.top_depth + row, self.left_depth + column)
    }

    /// The `slot`-th clue cell above grid column `column`, counted from the top.
    pub fn column_clue_cell(&self, column: usize, slot: usize) -> [Point; 4] {
        assert!(
            slot < self.top_depth,
            "slot {slot} is outside the column clues"
        );
        self.cell(slot, self.left_depth + column)
    }

    /// The `slot`-th clue cell left of grid row `row`, counted from the left.
    pub fn row_clue_cell(&self, row: usize, slot: usize) -> [Point; 4] {
        assert!(
            slot < self.left_depth,
            "slot {slot} is outside the row clues"
        );
        self.cell(self.top_depth + row, slot)
    }

    /// Median width and height of the clue cells, in the lattice's pixels.
    pub fn clue_cell_size(&self) -> (f64, f64) {
        let cells = (0..self.grid_width)
            .flat_map(|c| (0..self.top_depth).map(move |k| self.column_clue_cell(c, k)))
            .chain(
                (0..self.grid_height)
                    .flat_map(|r| (0..self.left_depth).map(move |k| self.row_clue_cell(r, k))),
            );
        let distance = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y);
        let (mut widths, mut heights): (Vec<f64>, Vec<f64>) = cells
            .map(|[tl, tr, _, bl]| (distance(tl, tr), distance(tl, bl)))
            .unzip();
        let median = |values: &mut Vec<f64>| {
            values.sort_by(f64::total_cmp);
            values.get(values.len() / 2).copied().unwrap_or(0.0)
        };
        (median(&mut widths), median(&mut heights))
    }

    /// The same lattice with every point multiplied by `factor`.
    pub fn scaled(&self, factor: f64) -> Lattice {
        Lattice {
            points: self
                .points
                .iter()
                .map(|p| Point {
                    x: p.x * factor,
                    y: p.y * factor,
                })
                .collect(),
            ..self.clone()
        }
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod curve;
mod ink;
mod lattice;
mod photo;
mod runs;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib lattice::`
Expected: `test result: ok. 5 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): add Lattice"
```

---

### Task 8: Line tracing

`trace_lines()` turns a line mask into `Line`s. It labels the mask's connected pieces, takes each piece's center at every position along it, and drops pieces that are too short or too thick to be lines. Then it joins pieces, longest first: a piece joins the line it fits best if the gap between them is short, they meet at about the same offset, and one cubic fits both. A thin line often fades for a few pixels next to a thick one, so this join matters.

**Files:**
- Create: `crates/nonogram-vision/src/lines.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/lines.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ink::INK;

    const SETTINGS: TraceSettings = TraceSettings {
        min_segment: 10.0,
        max_thickness: 6.0,
        max_gap: 30.0,
        max_rms_error: 1.0,
        min_line: 40.0,
    };

    fn mask(w: u32, h: u32, ink: impl Fn(u32, u32) -> bool) -> GrayImage {
        GrayImage::from_fn(w, h, |x, y| Luma([if ink(x, y) { INK } else { 0 }]))
    }

    #[test]
    fn traces_a_slanted_line_across_a_gap() {
        // y = 20 + x / 10, two pixels thick, with a gap from x = 40 to x = 59.
        let image = mask(100, 40, |x, y| {
            let center = 20 + x / 10;
            (y == center || y == center + 1) && !(40..60).contains(&x)
        });
        let lines = trace_lines(&image, Direction::Horizontal, SETTINGS);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!((line.start, line.end), (0.0, 99.0));
        assert!((line.curve.at(50.0) - 25.5).abs() < 1.0);
    }

    #[test]
    fn keeps_parallel_lines_apart() {
        let image = mask(100, 40, |_, y| y == 10 || y == 20);
        let mut lines = trace_lines(&image, Direction::Horizontal, SETTINGS);
        lines.sort_by(|a, b| a.curve.at(0.0).total_cmp(&b.curve.at(0.0)));
        assert_eq!(lines.len(), 2);
        assert!((lines[0].curve.at(50.0) - 10.0).abs() < 1e-6);
        assert!((lines[1].curve.at(50.0) - 20.0).abs() < 1e-6);
    }

    #[test]
    fn traces_vertical_lines_along_y() {
        let image = mask(40, 100, |x, _| x == 7);
        let lines = trace_lines(&image, Direction::Vertical, SETTINGS);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].direction, Direction::Vertical);
        assert!((lines[0].curve.at(30.0) - 7.0).abs() < 1e-6);
    }

    #[test]
    fn drops_blobs_and_short_lines() {
        let image = mask(100, 40, |x, y| (y < 20 && x < 50) || (y == 30 && x < 20));
        assert!(trace_lines(&image, Direction::Horizontal, SETTINGS).is_empty());
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod curve;
mod ink;
mod lattice;
mod lines;
mod photo;
mod runs;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib lines::`
Expected: compilation fails because `Line`, `TraceSettings` and `trace_lines` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/lines.rs`, above `#[cfg(test)]`:

```rust
use image::{GrayImage, Luma};
use imageproc::region_labelling::{Connectivity, connected_components};

use crate::curve::Curve;
use crate::lattice::Point;
use crate::runs::Direction;

/// A grid line traced in the working image.
#[derive(Debug, Clone)]
pub struct Line {
    pub direction: Direction,
    pub curve: Curve,
    /// First and last position the line covers, along its direction.
    pub start: f64,
    pub end: f64,
}

impl Line {
    pub fn length(&self) -> f64 {
        self.end - self.start
    }

    /// The point on the line at `position` along its direction.
    pub fn point_at(&self, position: f64) -> Point {
        let offset = self.curve.at(position);
        match self.direction {
            Direction::Horizontal => Point {
                x: position,
                y: offset,
            },
            Direction::Vertical => Point {
                x: offset,
                y: position,
            },
        }
    }
}

/// One connected piece of a line: its center at each position it covers.
#[derive(Debug, Clone)]
struct Segment {
    samples: Vec<(f64, f64)>,
    widths: Vec<u32>,
}

impl Segment {
    fn start(&self) -> f64 {
        self.samples[0].0
    }

    fn end(&self) -> f64 {
        self.samples[self.samples.len() - 1].0
    }

    /// The offset of the sample closest to `position`.
    fn offset_near(&self, position: f64) -> f64 {
        let i = self.samples.partition_point(|&(p, _)| p < position);
        let candidates = [i.saturating_sub(1), i.min(self.samples.len() - 1)];
        let nearest = candidates
            .into_iter()
            .min_by(|&a, &b| {
                (self.samples[a].0 - position)
                    .abs()
                    .total_cmp(&(self.samples[b].0 - position).abs())
            })
            .expect("two candidates");
        self.samples[nearest].1
    }
}

/// Settings for [`trace_lines`], in working-image pixels.
#[derive(Debug, Clone, Copy)]
pub struct TraceSettings {
    /// Shortest connected piece worth keeping.
    pub min_segment: f64,
    /// Widest ink a line may have; wider pieces are blobs, not lines.
    pub max_thickness: f64,
    /// Longest gap bridged between two pieces of one line, such as where a
    /// thin line fades next to a thick one.
    pub max_gap: f64,
    /// How far a piece may stray from the curve through the rest of its line.
    pub max_rms_error: f64,
    /// Shortest line worth keeping.
    pub min_line: f64,
}

/// Traces every line in `mask`, which must hold only lines along `direction`.
/// Pieces that line up are joined into one line, so gaps don't split it.
pub fn trace_lines(mask: &GrayImage, direction: Direction, settings: TraceSettings) -> Vec<Line> {
    let mut segments: Vec<Segment> = segments(mask, direction)
        .into_iter()
        .filter(|s| s.end() - s.start() >= settings.min_segment)
        .filter(|s| median(&s.widths) <= settings.max_thickness)
        .collect();
    segments.sort_by(|a, b| (b.end() - b.start()).total_cmp(&(a.end() - a.start())));

    // Longest pieces first: each later piece joins the line it fits best.
    let mut groups: Vec<(Segment, Curve)> = Vec::new();
    for segment in segments {
        let best = groups
            .iter()
            .enumerate()
            .filter(|(_, (group, _))| {
                // Cheap check before fitting: the pieces must meet at about the same offset.
                let p = segment.start().clamp(group.start(), group.end());
                gap(group, &segment) <= settings.max_gap
                    && (group.offset_near(p) - segment.offset_near(p)).abs()
                        <= 3.0 * settings.max_rms_error
            })
            .filter_map(|(i, (group, _))| {
                let joined = join(group, &segment);
                let curve = Curve::fit(&joined.samples)?;
                Some((i, curve.rms_error(&joined.samples), joined, curve))
            })
            .filter(|(_, error, _, _)| *error <= settings.max_rms_error)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((i, _, joined, curve)) => groups[i] = (joined, curve),
            None => {
                if let Some(curve) = Curve::fit(&segment.samples) {
                    groups.push((segment, curve));
                }
            }
        }
    }

    groups
        .into_iter()
        .map(|(segment, curve)| Line {
            direction,
            curve,
            start: segment.start(),
            end: segment.end(),
        })
        .filter(|line| line.length() >= settings.min_line)
        .collect()
}

/// Splits a mask into connected pieces and finds each piece's center line.
fn segments(mask: &GrayImage, direction: Direction) -> Vec<Segment> {
    let labels = connected_components(mask, Connectivity::Eight, Luma([0u8]));
    // For each label: (position, sum of offsets, ink count) per position.
    let mut columns: Vec<Vec<(u32, u64, u32)>> = Vec::new();
    let (w, h) = labels.dimensions();
    let (positions, offsets) = match direction {
        Direction::Horizontal => (w, h),
        Direction::Vertical => (h, w),
    };
    for position in 0..positions {
        for offset in 0..offsets {
            let (x, y) = match direction {
                Direction::Horizontal => (position, offset),
                Direction::Vertical => (offset, position),
            };
            let label = labels.get_pixel(x, y).0[0] as usize;
            if label == 0 {
                continue;
            }
            if columns.len() < label {
                columns.resize(label, Vec::new());
            }
            let column = &mut columns[label - 1];
            match column.last_mut() {
                Some(last) if last.0 == position => {
                    last.1 += u64::from(offset);
                    last.2 += 1;
                }
                _ => column.push((position, u64::from(offset), 1)),
            }
        }
    }
    columns
        .into_iter()
        .filter(|c| !c.is_empty())
        .map(|c| Segment {
            samples: c
                .iter()
                .map(|&(p, sum, n)| (f64::from(p), sum as f64 / f64::from(n)))
                .collect(),
            widths: c.iter().map(|&(_, _, n)| n).collect(),
        })
        .collect()
}

/// Distance along the line between two pieces; 0 when they overlap.
fn gap(a: &Segment, b: &Segment) -> f64 {
    (b.start() - a.end()).max(a.start() - b.end()).max(0.0)
}

fn join(a: &Segment, b: &Segment) -> Segment {
    let mut pairs: Vec<((f64, f64), u32)> = a
        .samples
        .iter()
        .copied()
        .zip(a.widths.iter().copied())
        .chain(b.samples.iter().copied().zip(b.widths.iter().copied()))
        .collect();
    pairs.sort_by(|x, y| x.0.0.total_cmp(&y.0.0));
    Segment {
        samples: pairs.iter().map(|p| p.0).collect(),
        widths: pairs.iter().map(|p| p.1).collect(),
    }
}

fn median(values: &[u32]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    f64::from(sorted[sorted.len() / 2])
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib lines::`
Expected: `test result: ok. 4 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): trace lines as curves"
```

---

### Task 9: Candidates

A photo can hold several puzzles, page borders and table edges. `candidates()` groups lines that cross, directly or through other lines, so each puzzle becomes its own candidate. Lines that cross only a few others are dropped first, which cuts loose stray lines such as a title's underline. Each candidate's lines are sorted where they meet the busiest line of the other direction, since a line that crosses everything is a safe ruler.

**Files:**
- Create: `crates/nonogram-vision/src/candidates.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/candidates.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Curve;

    /// A straight line at `offset`, from `start` to `end` along `direction`.
    fn line(direction: Direction, offset: f64, start: f64, end: f64) -> Line {
        let samples: Vec<(f64, f64)> = (0..=10)
            .map(|k| (start + (end - start) * f64::from(k) / 10.0, offset))
            .collect();
        Line {
            direction,
            curve: Curve::fit(&samples).unwrap(),
            start,
            end,
        }
    }

    /// A square grid of `n` lines each way, `step` apart, from (`x`, `y`).
    fn grid(n: usize, step: f64, x: f64, y: f64) -> (Vec<Line>, Vec<Line>) {
        let span = step * (n - 1) as f64;
        let at = |k: usize| k as f64 * step;
        (
            (0..n)
                .map(|k| line(Direction::Horizontal, y + at(k), x, x + span))
                .collect(),
            (0..n)
                .map(|k| line(Direction::Vertical, x + at(k), y, y + span))
                .collect(),
        )
    }

    #[test]
    fn intersection_extends_both_curves() {
        let h = line(Direction::Horizontal, 10.0, 0.0, 30.0);
        let v = line(Direction::Vertical, 40.0, 20.0, 50.0);
        let p = intersection(&h, &v);
        assert!(
            (p.x - 40.0).abs() < 1e-6 && (p.y - 10.0).abs() < 1e-6,
            "{p:?}"
        );
    }

    #[test]
    fn crossing_allows_a_tolerance_at_the_ends() {
        let h = line(Direction::Horizontal, 10.0, 0.0, 30.0);
        let v = line(Direction::Vertical, 34.0, 0.0, 50.0);
        assert!(!crosses(&h, &v, 3.0));
        assert!(crosses(&h, &v, 5.0));
    }

    #[test]
    fn separate_grids_become_separate_candidates() {
        let (mut horizontal, mut vertical) = grid(6, 10.0, 0.0, 0.0);
        let (h2, v2) = grid(6, 10.0, 200.0, 0.0);
        horizontal.extend(h2);
        vertical.extend(v2);
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        assert_eq!(found.len(), 2);
        assert!(
            found
                .iter()
                .all(|c| c.horizontal.len() == 6 && c.vertical.len() == 6)
        );
    }

    #[test]
    fn drops_lines_with_few_crossings() {
        let (mut horizontal, vertical) = grid(6, 10.0, 0.0, 0.0);
        // A stray line that only touches the first vertical line.
        horizontal.push(line(Direction::Horizontal, 25.0, -40.0, 0.0));
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].horizontal.len(), 6);
    }

    #[test]
    fn sorts_lines_top_to_bottom_and_left_to_right() {
        let (mut horizontal, mut vertical) = grid(6, 10.0, 0.0, 0.0);
        horizontal.reverse();
        vertical.swap(0, 3);
        let found = candidates(&horizontal, &vertical, 2.0, 3);
        let ys: Vec<f64> = found[0]
            .horizontal
            .iter()
            .map(|l| l.curve.at(0.0).round())
            .collect();
        let xs: Vec<f64> = found[0]
            .vertical
            .iter()
            .map(|l| l.curve.at(0.0).round())
            .collect();
        assert_eq!(ys, [0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
        assert_eq!(xs, [0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod curve;
mod ink;
mod lattice;
mod lines;
mod photo;
mod runs;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib candidates::`
Expected: compilation fails because `intersection`, `crosses` and `candidates` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/candidates.rs`, above `#[cfg(test)]`:

```rust
use crate::lattice::Point;
use crate::lines::Line;
use crate::runs::Direction;

/// Where a horizontal and a vertical line meet, extending their curves if needed.
pub fn intersection(horizontal: &Line, vertical: &Line) -> Point {
    let mut x = vertical.curve.at((vertical.start + vertical.end) / 2.0);
    let mut y = horizontal.curve.at(x);
    // Both curves are nearly axis-aligned, so alternating between them converges fast.
    for _ in 0..20 {
        x = vertical.curve.at(y);
        y = horizontal.curve.at(x);
    }
    Point { x, y }
}

/// Whether two lines cross within `tolerance` pixels of both their ends.
pub fn crosses(horizontal: &Line, vertical: &Line, tolerance: f64) -> bool {
    let p = intersection(horizontal, vertical);
    p.x >= horizontal.start - tolerance
        && p.x <= horizontal.end + tolerance
        && p.y >= vertical.start - tolerance
        && p.y <= vertical.end + tolerance
}

/// Whether two lines of different directions cross, given in either order.
pub fn lines_cross(a: &Line, b: &Line, tolerance: f64) -> bool {
    match a.direction {
        Direction::Horizontal => crosses(a, b, tolerance),
        Direction::Vertical => crosses(b, a, tolerance),
    }
}

/// A set of lines that cross each other: one puzzle, possibly.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// Top to bottom.
    pub horizontal: Vec<Line>,
    /// Left to right.
    pub vertical: Vec<Line>,
}

/// Groups lines into candidates: lines that cross, directly or through other
/// lines, land in the same candidate. Lines that cross fewer than
/// `min_crossings` lines are dropped first, since grid lines cross many.
pub fn candidates(
    horizontal: &[Line],
    vertical: &[Line],
    tolerance: f64,
    min_crossings: usize,
) -> Vec<Candidate> {
    let (nh, nv) = (horizontal.len(), vertical.len());
    let mut crossing = vec![vec![false; nv]; nh];
    for (i, h) in horizontal.iter().enumerate() {
        for (j, v) in vertical.iter().enumerate() {
            crossing[i][j] = crosses(h, v, tolerance);
        }
    }
    // Drop lines with few crossings until none are left to drop.
    let mut keep_h = vec![true; nh];
    let mut keep_v = vec![true; nv];
    loop {
        let mut changed = false;
        for i in 0..nh {
            let count = (0..nv).filter(|&j| keep_v[j] && crossing[i][j]).count();
            if keep_h[i] && count < min_crossings {
                keep_h[i] = false;
                changed = true;
            }
        }
        for j in 0..nv {
            let count = (0..nh).filter(|&i| keep_h[i] && crossing[i][j]).count();
            if keep_v[j] && count < min_crossings {
                keep_v[j] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Union-find over horizontal lines 0..nh and vertical lines nh..nh+nv.
    let mut parent: Vec<usize> = (0..nh + nv).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for i in 0..nh {
        for j in 0..nv {
            if keep_h[i] && keep_v[j] && crossing[i][j] {
                let (a, b) = (root(&mut parent, i), root(&mut parent, nh + j));
                parent[a] = b;
            }
        }
    }

    let mut groups: Vec<(usize, Candidate)> = Vec::new();
    for k in 0..nh + nv {
        let kept = if k < nh { keep_h[k] } else { keep_v[k - nh] };
        if !kept {
            continue;
        }
        let r = root(&mut parent, k);
        let index = match groups.iter().position(|(root, _)| *root == r) {
            Some(index) => index,
            None => {
                groups.push((
                    r,
                    Candidate {
                        horizontal: Vec::new(),
                        vertical: Vec::new(),
                    },
                ));
                groups.len() - 1
            }
        };
        if k < nh {
            groups[index].1.horizontal.push(horizontal[k].clone());
        } else {
            groups[index].1.vertical.push(vertical[k - nh].clone());
        }
    }
    groups
        .into_iter()
        .map(|(_, mut c)| {
            sort_lines(&mut c, tolerance);
            c
        })
        .collect()
}

/// Sorts horizontal lines top to bottom where they meet the vertical line
/// that crosses the most of them, and vertical lines left to right likewise.
fn sort_lines(candidate: &mut Candidate, tolerance: f64) {
    let busiest = |lines: &[Line], others: &[Line]| {
        lines
            .iter()
            .max_by_key(|a| {
                others
                    .iter()
                    .filter(|b| lines_cross(a, b, tolerance))
                    .count()
            })
            .cloned()
    };
    let h = busiest(&candidate.horizontal, &candidate.vertical);
    let v = busiest(&candidate.vertical, &candidate.horizontal);
    if let (Some(h), Some(v)) = (h, v) {
        candidate
            .horizontal
            .sort_by(|a, b| intersection(a, &v).y.total_cmp(&intersection(b, &v).y));
        candidate
            .vertical
            .sort_by(|a, b| intersection(&h, a).x.total_cmp(&intersection(&h, b).x));
    }
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib candidates::`
Expected: `test result: ok. 5 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): group crossing lines into candidates"
```

---

### Task 10: Synthetic puzzles and `trace()`

The structure checks need test input with known answers. `Sketch` draws a printed puzzle: a grid with clue strips, a thick line every 5th cell, and digit-sized marks in the clue cells. Options turn off the rhythm, fill the corner, or move the puzzle off the canvas, one per rejection reason.

`detect.rs` holds every tuned constant in one place, tuned for a working copy 2000 pixels on its long side. Detection never enlarges an image, so a 1000×800 sketch runs at its own size, with 24-pixel cells like a mid-size puzzle's. `trace()` runs steps 1 to 3 and returns the flattened image and the candidates. The next two tasks test their checks on its output.

**Files:**
- Create: `crates/nonogram-vision/src/drawing.rs`
- Create: `crates/nonogram-vision/src/detect.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing test**

Create `crates/nonogram-vision/src/drawing.rs`:

```rust
//! Draws synthetic puzzles for tests.

use image::{Rgb, RgbImage};
use imageproc::drawing::draw_filled_rect_mut;
use imageproc::rect::Rect;

/// A printed puzzle to draw: a grid with clue strips above and to the left.
#[derive(Debug, Clone, Copy)]
pub struct Sketch {
    /// Canvas size in pixels.
    pub canvas: (u32, u32),
    /// Top-left corner of the whole lattice, strips included.
    pub origin: (i32, i32),
    pub cell: i32,
    pub grid: (usize, usize),
    /// Clue cells above the grid and left of it.
    pub depths: (usize, usize),
    /// Every 5th grid line is thick when true.
    pub rhythm: bool,
    /// Lines run through the corner block when true.
    pub fill_corner: bool,
}

impl Sketch {
    pub const fn new(grid: (usize, usize), depths: (usize, usize)) -> Sketch {
        Sketch {
            canvas: (1000, 800),
            origin: (60, 50),
            cell: 24,
            grid,
            depths,
            rhythm: true,
            fill_corner: false,
        }
    }

    /// Pixel position of vertical line `column` and horizontal line `row`.
    pub fn at(&self, row: usize, column: usize) -> (i32, i32) {
        (
            self.origin.0 + column as i32 * self.cell,
            self.origin.1 + row as i32 * self.cell,
        )
    }

    pub fn draw(&self) -> RgbImage {
        let (w, h) = self.grid;
        let (top, left) = self.depths;
        let (rows, columns) = (top + h, left + w);
        let mut image = RgbImage::from_pixel(self.canvas.0, self.canvas.1, Rgb([245, 245, 240]));
        let ink = Rgb([30, 30, 30]);
        let thick = |line: usize, border: usize, size: usize| {
            line == border
                || line == border + size
                || (self.rhythm && line >= border && (line - border).is_multiple_of(5))
        };
        for row in 0..=rows {
            // Lines above the grid stop at the grid's left edge, unless the corner is filled.
            let from = if row < top && !self.fill_corner {
                left
            } else {
                0
            };
            let (x0, y) = self.at(row, from);
            let x1 = self.at(row, columns).0;
            let width = if thick(row, top, h) && row >= top {
                5
            } else {
                2
            };
            draw_filled_rect_mut(
                &mut image,
                Rect::at(x0, y - width / 2).of_size((x1 - x0) as u32 + 2, width as u32),
                ink,
            );
        }
        for column in 0..=columns {
            let from = if column < left && !self.fill_corner {
                top
            } else {
                0
            };
            let (x, y0) = self.at(from, column);
            let y1 = self.at(rows, column).1;
            let width = if thick(column, left, w) && column >= left {
                5
            } else {
                2
            };
            draw_filled_rect_mut(
                &mut image,
                Rect::at(x - width / 2, y0).of_size(width as u32, (y1 - y0) as u32 + 2),
                ink,
            );
        }
        // A digit-sized mark in every other clue cell.
        for row in 0..rows {
            for column in 0..columns {
                let in_strip = (row < top) != (column < left);
                if in_strip && (row + column) % 2 == 0 {
                    let (x, y) = self.at(row, column);
                    let c = self.cell;
                    draw_filled_rect_mut(
                        &mut image,
                        Rect::at(x + c / 3, y + c / 4).of_size((c / 3) as u32, (c / 2) as u32),
                        ink,
                    );
                }
            }
        }
        image
    }
}
```

Create `crates/nonogram-vision/src/detect.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Sketch;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    #[test]
    fn trace_groups_a_drawn_puzzle_into_one_candidate() {
        let traced = trace(&PUZZLE.draw());
        assert_eq!(traced.candidates.len(), 1);
        // 4 + 10 + 1 horizontal lines and 3 + 15 + 1 vertical ones.
        assert_eq!(traced.candidates[0].horizontal.len(), 15);
        assert_eq!(traced.candidates[0].vertical.len(), 19);
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod photo;
mod runs;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p nonogram-vision --lib detect::`
Expected: compilation fails because `trace` doesn't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/detect.rs`, above `#[cfg(test)]`:

```rust
use image::{GrayImage, RgbImage};

use crate::candidates::{Candidate, candidates};
use crate::ink::{flatten, threshold};
use crate::lines::{TraceSettings, trace_lines};
use crate::photo::darkest_channel;
use crate::runs::{Direction, close_gaps, keep_long_runs};

// Detection runs on a copy 2000 pixels on its long side. Every pixel
// setting below is tuned for that size against the fixture photos.
/// Shadows and gray backgrounds wider than this radius flatten out.
const FLATTEN_RADIUS: u32 = 40;
/// Ink is darker than THRESHOLD_RATIO times the mean of this radius, about half a small cell.
const THRESHOLD_RADIUS: u32 = 12;
const THRESHOLD_RATIO: f32 = 0.85;
/// Gaps up to this long close along a line, so faint spots don't split it.
const MAX_GAP: u32 = 3;
/// Runs shorter than this are digits or text, not lines.
const MIN_RUN: u32 = 24;
const TRACE: TraceSettings = TraceSettings {
    min_segment: 30.0,
    max_thickness: 8.0,
    max_gap: 30.0,
    max_rms_error: 1.0,
    min_line: 150.0,
};
/// Line ends this close count as crossing.
const CROSSING_TOLERANCE: f64 = 8.0;
/// Lines that cross fewer lines than this aren't grid lines.
const MIN_CROSSINGS: usize = 5;
/// Candidates with fewer lines than this in either direction aren't grids.
const MIN_LINES: usize = 6;

/// What steps 1 to 3 of detection found in a working image.
pub(crate) struct Traced {
    pub flat: GrayImage,
    pub candidates: Vec<Candidate>,
}

/// Steps 1 to 3: normalize, keep only lines, trace them, and group them into candidates.
pub(crate) fn trace(working: &RgbImage) -> Traced {
    let gray = darkest_channel(working);
    let flat = flatten(&gray, FLATTEN_RADIUS);
    let ink = threshold(&flat, THRESHOLD_RADIUS, THRESHOLD_RATIO);
    let masks = [Direction::Horizontal, Direction::Vertical]
        .map(|d| keep_long_runs(&close_gaps(&ink, d, MAX_GAP), d, MIN_RUN));
    let horizontal = trace_lines(&masks[0], Direction::Horizontal, TRACE);
    let vertical = trace_lines(&masks[1], Direction::Vertical, TRACE);
    let candidates = candidates(&horizontal, &vertical, CROSSING_TOLERANCE, MIN_CROSSINGS)
        .into_iter()
        .filter(|c| c.horizontal.len() >= MIN_LINES && c.vertical.len() >= MIN_LINES)
        .collect();
    Traced { flat, candidates }
}
```

- [ ] **Step 4: Run the test to verify it passes**

Run: `cargo test -p nonogram-vision --lib detect::`
Expected: `test result: ok. 1 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): trace synthetic puzzles into candidates"
```

---

### Task 11: Five-cell blocks

`chains()` finds the grid in one direction. It measures where each line crosses a ruler, drops duplicate pieces, and weighs each line's ink across a narrow band. A line is thick when it carries at least 1.6 times the ink of the lines around it; comparing with neighbors rather than one global threshold copes with shadows and blur. Then it counts the cells between neighboring thick lines. A gap much wider than the block's other gaps hides untraced lines and counts as several cells.

A chain is a run of blocks of exactly 5 cells, except that one end block may be shorter, as in a 23-cell-wide grid. `chains()` returns every such run, short ones included; Task 12 decides which one is the grid. Each chain also records the full-length thin lines inside its blocks, so the lattice can follow them instead of interpolating.

**Files:**
- Create: `crates/nonogram-vision/src/rhythm.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`
- Modify: `crates/nonogram-vision/src/detect.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/rhythm.rs`:

```rust
#[cfg(test)]
mod tests {
    use image::Rgb;
    use imageproc::drawing::draw_filled_rect_mut;
    use imageproc::rect::Rect;

    use super::*;
    use crate::detect::{RHYTHM, trace};
    use crate::drawing::Sketch;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    /// The blocks of the longest chain in each direction: rows, then columns.
    fn chain_cells(sketch: &image::RgbImage) -> (Option<Vec<usize>>, Option<Vec<usize>>) {
        let traced = trace(sketch);
        let candidate = &traced.candidates[0];
        let cells =
            |chains: Vec<Chain>| chains.into_iter().max_by_key(Chain::total).map(|c| c.cells);
        (
            cells(chains(
                &candidate.horizontal,
                &candidate.vertical,
                &traced.flat,
                RHYTHM,
            )),
            cells(chains(
                &candidate.vertical,
                &candidate.horizontal,
                &traced.flat,
                RHYTHM,
            )),
        )
    }

    #[test]
    fn finds_the_blocks_of_a_drawn_grid() {
        let (rows, columns) = chain_cells(&PUZZLE.draw());
        assert_eq!(rows, Some(vec![5, 5]));
        assert_eq!(columns, Some(vec![5, 5, 5]));
    }

    #[test]
    fn counts_cells_across_a_missing_line() {
        // Erase the grid's 7th column line, a thin one.
        let mut image = PUZZLE.draw();
        let (x, y0) = PUZZLE.at(0, 3 + 7);
        let y1 = PUZZLE.at(4 + 10, 3 + 7).1;
        draw_filled_rect_mut(
            &mut image,
            Rect::at(x - 2, y0).of_size(5, (y1 - y0) as u32 + 3),
            Rgb([245, 245, 240]),
        );
        let (_, columns) = chain_cells(&image);
        assert_eq!(columns, Some(vec![5, 5, 5]));
    }

    #[test]
    fn finds_no_blocks_without_thick_lines() {
        let sketch = Sketch {
            rhythm: false,
            ..PUZZLE
        };
        assert_eq!(chain_cells(&sketch.draw()), (None, None));
    }

    #[test]
    fn one_end_block_may_be_short() {
        let sketch = Sketch::new((13, 10), (4, 3));
        let (_, columns) = chain_cells(&sketch.draw());
        assert_eq!(columns, Some(vec![5, 5, 3]));
    }

    #[test]
    fn median_within_ignores_outliers() {
        assert_eq!(median_within(&[10.0, 11.0, 30.0, 2.0], 10.0), Some(11.0));
        assert_eq!(median_within(&[30.0], 10.0), None);
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod photo;
mod rhythm;
mod runs;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib rhythm::`
Expected: compilation fails because `Chain`, `chains` and `RHYTHM` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/rhythm.rs`, above `#[cfg(test)]`:

```rust
use image::GrayImage;

use crate::candidates::{intersection, lines_cross};
use crate::lines::Line;
use crate::runs::Direction;

/// The grid's thick lines in one direction, which border its 5-cell blocks.
#[derive(Debug, Clone)]
pub struct Chain {
    pub borders: Vec<Line>,
    /// Cells in each block, between neighboring borders.
    pub cells: Vec<usize>,
    /// Pixels per cell in each block.
    pub pitches: Vec<f64>,
    /// The borders and every full-length line found between them, each with
    /// its line number counted from the first border.
    pub known: Vec<(usize, Line)>,
}

impl Chain {
    /// Cells from the first border to the last.
    pub fn total(&self) -> usize {
        self.cells.iter().sum()
    }
}

/// Settings for [`chains`], in working-image pixels unless noted.
#[derive(Debug, Clone, Copy)]
pub struct RhythmSettings {
    /// How far apart two line ends may be and still count as crossing.
    pub crossing_tolerance: f64,
    /// A line is thick when it carries this many times the ink of its neighbors.
    pub thick_ratio: f64,
}

/// Finds every run of thick lines among `lines` that borders 5-cell blocks.
/// One end block may hold fewer than 5 cells, as in a 23-cell-wide grid.
/// `across` holds the lines of the other direction; `flat` is the
/// flattened working image, for weighing each line's ink.
pub fn chains(
    lines: &[Line],
    across: &[Line],
    flat: &GrayImage,
    settings: RhythmSettings,
) -> Vec<Chain> {
    let measured = measure(lines, across, settings.crossing_tolerance);
    if measured.len() < 3 {
        return Vec::new();
    }
    let gaps: Vec<f64> = measured.windows(2).map(|w| w[1].0 - w[0].0).collect();
    let rough = median(&gaps);
    let pitch = median_within(&gaps, rough).unwrap_or(rough);
    // Pieces of one line can sit side by side; keep the longest.
    let mut unique: Vec<(f64, &Line)> = Vec::new();
    for (p, line) in measured {
        match unique.last_mut() {
            Some(last) if p - last.0 < 0.4 * pitch => {
                if line.length() > last.1.length() {
                    *last = (p, line);
                }
            }
            _ => unique.push((p, line)),
        }
    }
    let measured = unique;

    // A line is thick when it carries much more ink than the lines around
    // it. Block borders run the whole grid, so short pieces can't be borders.
    let weights: Vec<f64> = measured
        .iter()
        .map(|(_, l)| ink_weight(flat, l, (0.2 * pitch).max(1.5)))
        .collect();
    let longest = measured.iter().map(|(_, l)| l.length()).fold(0.0, f64::max);
    let full_length = |k: usize| measured[k].1.length() >= 0.6 * longest;
    let thick: Vec<usize> = (0..measured.len())
        .filter(|&k| full_length(k))
        .filter(|&k| {
            let around: Vec<f64> = (k.saturating_sub(4)..(k + 5).min(measured.len()))
                .filter(|&i| i != k)
                .map(|i| weights[i])
                .collect();
            weights[k] >= settings.thick_ratio * median(&around)
        })
        .collect();

    // Count each block's cells. A gap much wider than the block's other
    // gaps hides lines that weren't found.
    let blocks: Vec<Block> = thick
        .windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let gaps: Vec<f64> = (a..b).map(|i| measured[i + 1].0 - measured[i].0).collect();
            let mut cells = 0;
            let mut inner = Vec::new();
            for (i, gap) in gaps.iter().enumerate() {
                let others: Vec<f64> = (0..gaps.len())
                    .filter(|&k| k != i)
                    .map(|k| gaps[k])
                    .collect();
                let reference = if others.len() >= 2 {
                    median(&others)
                } else {
                    pitch
                };
                cells += ((gap / reference).round() as usize).max(1);
                let next = a + i + 1;
                if next < b && full_length(next) {
                    inner.push((cells, next));
                }
            }
            Block {
                cells,
                pitch: (measured[b].0 - measured[a].0) / cells as f64,
                inner,
            }
        })
        .collect();

    let mut out = Vec::new();
    for first in 0..blocks.len() {
        for last in first..blocks.len() {
            let run = &blocks[first..=last];
            if !is_rhythm(run) {
                continue;
            }
            let mut known = vec![(0, measured[thick[first]].1.clone())];
            let mut offset = 0;
            for (k, block) in run.iter().enumerate() {
                for &(number, i) in &block.inner {
                    known.push((offset + number, measured[i].1.clone()));
                }
                offset += block.cells;
                known.push((offset, measured[thick[first + k + 1]].1.clone()));
            }
            let chain = Chain {
                borders: (first..=last + 1)
                    .map(|i| measured[thick[i]].1.clone())
                    .collect(),
                cells: run.iter().map(|b| b.cells).collect(),
                pitches: run.iter().map(|b| b.pitch).collect(),
                known,
            };
            if chain.total() >= 5 {
                out.push(chain);
            }
        }
    }
    out
}

/// The cells between two neighboring thick lines.
struct Block {
    cells: usize,
    pitch: f64,
    /// Full-length lines inside the block: (line number within the block, index into the measured lines).
    inner: Vec<(usize, usize)>,
}

/// Every block holds 5 cells, except that one end block may hold fewer.
fn is_rhythm(run: &[Block]) -> bool {
    let full = |b: &Block| b.cells == 5;
    let short = |b: &Block| (1..5).contains(&b.cells);
    match run {
        [] => false,
        [only] => full(only) || short(only),
        [first, inner @ .., last] => {
            inner.iter().all(full)
                && ((full(first) && (full(last) || short(last))) || (short(first) && full(last)))
        }
    }
}

/// The lines that cross the line of the other direction that crosses the
/// most of them, sorted by where they cross it.
fn measure<'a>(lines: &'a [Line], across: &[Line], tolerance: f64) -> Vec<(f64, &'a Line)> {
    let Some(ruler) = across.iter().max_by_key(|r| {
        lines
            .iter()
            .filter(|l| lines_cross(l, r, tolerance))
            .count()
    }) else {
        return Vec::new();
    };
    let mut measured: Vec<(f64, &Line)> = lines
        .iter()
        .filter(|l| lines_cross(l, ruler, tolerance))
        .map(|l| match l.direction {
            Direction::Horizontal => (intersection(l, ruler).y, l),
            Direction::Vertical => (intersection(ruler, l).x, l),
        })
        .collect();
    measured.sort_by(|a, b| a.0.total_cmp(&b.0));
    measured
}

/// Median ink across `line`: at each position, the darkness summed over
/// `half_width` pixels to either side, where 1.0 is one pixel of full ink.
fn ink_weight(flat: &GrayImage, line: &Line, half_width: f64) -> f64 {
    let (w, h) = (i64::from(flat.width()), i64::from(flat.height()));
    let reach = half_width.round() as i64;
    let mut sums = Vec::new();
    let mut position = line.start;
    while position <= line.end {
        let center = line.point_at(position);
        let mut sum = 0.0;
        for d in -reach..=reach {
            let (x, y) = match line.direction {
                Direction::Horizontal => (center.x, center.y + d as f64),
                Direction::Vertical => (center.x + d as f64, center.y),
            };
            let (x, y) = (x.round() as i64, y.round() as i64);
            if (0..w).contains(&x) && (0..h).contains(&y) {
                sum += f64::from(255 - flat.get_pixel(x as u32, y as u32).0[0]) / 255.0;
            }
        }
        sums.push(sum);
        position += 2.0;
    }
    median(&sums)
}

pub fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[sorted.len() / 2]
}

/// Median of the values from 30% below to 40% above `around`, if any.
fn median_within(values: &[f64], around: f64) -> Option<f64> {
    let near: Vec<f64> = values
        .iter()
        .copied()
        .filter(|&v| v >= 0.7 * around && v <= 1.4 * around)
        .collect();
    (!near.is_empty()).then(|| median(&near))
}
```

In `crates/nonogram-vision/src/detect.rs`, add this line after `use crate::photo::darkest_channel;`:

```rust
use crate::rhythm::RhythmSettings;
```

Add this constant after `CROSSING_TOLERANCE`:

```rust
pub(crate) const RHYTHM: RhythmSettings = RhythmSettings {
    crossing_tolerance: CROSSING_TOLERANCE,
    thick_ratio: 1.6,
};
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib rhythm::`
Expected: `test result: ok. 5 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): find the thick lines every 5th cell"
```

---

### Task 12: Clue strips, orientation and the lattice

`find_lattice()` decides which chains are the grid and builds the `Lattice`. First it rejects a candidate with any line ending at the image's edge: that puzzle is cut off. Then it tries each pair of row and column chains, largest grid first:

1. For each side, it takes the grid's lines that run toward that side and measures, in cells, how far past the border they end. The median is the side's strip depth. A curve through those line ends is the strip's outer edge.
2. Exactly two adjacent sides must have strips. Which two sets the orientation.
3. A short block next to a strip fails: printed blocks are counted from the clues, so a short block belongs on the far side. This rejects thick-looking marks 1 to 4 cells out in a strip.
4. Lines inside one strip must stop at the grid's edge. A line that runs on into the corner beside the other strip fails.
5. `Ruler` numbers every line in one direction, found or interpolated: strip lines spread evenly between the border and the strip's edge, grid lines from the nearest known lines. Each crossing comes from alternating between the two rulers' curves.
6. The points are renumbered from the puzzle's own top-left corner, so a turned puzzle comes out upright.

If no pair passes, the largest pair's failure is the reason.

**Files:**
- Create: `crates/nonogram-vision/src/structure.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`
- Modify: `crates/nonogram-vision/src/detect.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/structure.rs`:

```rust
#[cfg(test)]
mod tests {
    use image::{RgbImage, imageops};

    use super::*;
    use crate::detect::{STRUCTURE, trace};
    use crate::drawing::Sketch;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    fn lattice_of(image: &RgbImage) -> Result<Lattice, Reason> {
        let traced = trace(image);
        find_lattice(&traced.candidates[0], &traced.flat, STRUCTURE)
    }

    fn summary(lattice: &Lattice) -> (Orientation, usize, usize, usize, usize) {
        let l = lattice;
        (
            l.orientation,
            l.grid_width,
            l.grid_height,
            l.top_depth,
            l.left_depth,
        )
    }

    #[test]
    fn finds_the_lattice_of_a_drawn_puzzle() {
        let lattice = lattice_of(&PUZZLE.draw()).unwrap();
        assert_eq!(summary(&lattice), (Orientation::Upright, 15, 10, 4, 3));
    }

    #[test]
    fn lattice_points_sit_on_the_drawn_lines() {
        let lattice = lattice_of(&PUZZLE.draw()).unwrap();
        for (row, column) in [(0, 3), (4, 0), (4, 3), (9, 11), (14, 18)] {
            let p = lattice.point(row, column);
            let (x, y) = PUZZLE.at(row, column);
            assert!(
                (p.x - f64::from(x)).abs() < 1.5 && (p.y - f64::from(y)).abs() < 1.5,
                "point ({row}, {column}) is at {p:?}, drawn at ({x}, {y})"
            );
        }
    }

    #[test]
    fn turns_the_lattice_back_upright() {
        let drawn = PUZZLE.draw();
        let (w, h) = (f64::from(drawn.width()), f64::from(drawn.height()));
        let (x, y) = PUZZLE.at(4, 3);
        let (x, y) = (f64::from(x), f64::from(y));
        let turned = [
            (
                imageops::rotate90(&drawn),
                Orientation::Clockwise90,
                (h - 1.0 - y, x),
            ),
            (
                imageops::rotate180(&drawn),
                Orientation::Rotated180,
                (w - 1.0 - x, h - 1.0 - y),
            ),
            (
                imageops::rotate270(&drawn),
                Orientation::CounterClockwise90,
                (y, w - 1.0 - x),
            ),
        ];
        for (image, orientation, corner) in turned {
            let lattice = lattice_of(&image).unwrap();
            assert_eq!(summary(&lattice), (orientation, 15, 10, 4, 3));
            // The grid's top-left corner, wherever the turn moved it.
            let p = lattice.point(4, 3);
            assert!(
                (p.x - corner.0).abs() < 2.0 && (p.y - corner.1).abs() < 2.0,
                "{orientation:?}: corner at {p:?}, expected {corner:?}"
            );
        }
    }

    #[test]
    fn rejects_a_puzzle_cut_off_at_the_edge() {
        let sketch = Sketch {
            origin: (600, 50),
            ..PUZZLE
        };
        assert_eq!(lattice_of(&sketch.draw()), Err(Reason::CutOffAtEdge));
    }

    #[test]
    fn rejects_a_grid_without_thick_lines() {
        let sketch = Sketch {
            rhythm: false,
            ..PUZZLE
        };
        assert_eq!(lattice_of(&sketch.draw()), Err(Reason::NoFiveCellRhythm));
    }

    #[test]
    fn rejects_a_grid_without_clue_strips() {
        let sketch = Sketch::new((15, 10), (0, 0));
        assert_eq!(lattice_of(&sketch.draw()), Err(Reason::NoClueStrips));
    }

    #[test]
    fn rejects_lines_through_the_corner() {
        let sketch = Sketch {
            fill_corner: true,
            ..PUZZLE
        };
        assert_eq!(lattice_of(&sketch.draw()), Err(Reason::CornerNotEmpty));
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod photo;
mod rhythm;
mod runs;
mod structure;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib structure::`
Expected: compilation fails because `find_lattice`, `Reason` and `STRUCTURE` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/structure.rs`, above `#[cfg(test)]`:

```rust
use std::fmt;

use image::GrayImage;

use crate::candidates::Candidate;
use crate::curve::Curve;
use crate::lattice::{Lattice, Orientation, Point};
use crate::lines::Line;
use crate::rhythm::{Chain, RhythmSettings, chains, median};

/// Why no puzzle was accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// Nothing in the photo looks like a grid.
    NoGrid,
    /// A grid line runs into the edge of the photo.
    CutOffAtEdge,
    /// No run of thick lines every 5th cell.
    NoFiveCellRhythm,
    /// The grid's lines don't continue into clue strips on exactly two adjacent sides.
    NoClueStrips,
    /// Lines run through the corner where the clue strips meet.
    CornerNotEmpty,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Reason::NoGrid => "nothing in the photo looks like a grid",
            Reason::CutOffAtEdge => "the puzzle is cut off at the edge of the photo",
            Reason::NoFiveCellRhythm => "the grid has no thick line every 5th cell",
            Reason::NoClueStrips => "the grid has no clue strips on two adjacent sides",
            Reason::CornerNotEmpty => "lines cross the corner where the clue strips meet",
        })
    }
}

/// Settings for [`find_lattice`], in working-image pixels.
#[derive(Debug, Clone, Copy)]
pub struct StructureSettings {
    pub rhythm: RhythmSettings,
    /// A line ending this close to the image's edge is cut off.
    pub edge_margin: f64,
}

/// Finds the puzzle's lattice among a candidate's lines, in the coordinates
/// of `flat`, the flattened working image.
pub fn find_lattice(
    candidate: &Candidate,
    flat: &GrayImage,
    settings: StructureSettings,
) -> Result<Lattice, Reason> {
    let (w, h) = (f64::from(flat.width()), f64::from(flat.height()));
    let m = settings.edge_margin;
    let near_edge = |p: Point| p.x < m || p.y < m || p.x > w - 1.0 - m || p.y > h - 1.0 - m;
    let mut lines = candidate.horizontal.iter().chain(&candidate.vertical);
    if lines.any(|l| near_edge(l.point_at(l.start)) || near_edge(l.point_at(l.end))) {
        return Err(Reason::CutOffAtEdge);
    }

    let row_chains = chains(
        &candidate.horizontal,
        &candidate.vertical,
        flat,
        settings.rhythm,
    );
    let column_chains = chains(
        &candidate.vertical,
        &candidate.horizontal,
        flat,
        settings.rhythm,
    );
    // Try the largest grids first. If none passes, the largest one's failure explains why.
    let mut grids: Vec<Grid> = row_chains
        .iter()
        .flat_map(|rows| {
            column_chains
                .iter()
                .map(move |columns| Grid { rows, columns })
        })
        .collect();
    grids.sort_by_key(|g| std::cmp::Reverse(g.rows.total() * g.columns.total()));
    let mut first_failure = None;
    for grid in &grids {
        match build(candidate, grid) {
            Ok(lattice) => return Ok(lattice),
            Err(reason) => {
                first_failure.get_or_insert(reason);
            }
        }
    }
    Err(first_failure.unwrap_or(Reason::NoFiveCellRhythm))
}

/// One side of the grid, as seen in the photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

const SIDES: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

/// A guess at the grid: one chain of block borders per direction.
struct Grid<'a> {
    rows: &'a Chain,
    columns: &'a Chain,
}

impl Grid<'_> {
    fn border(&self, side: Side) -> &Line {
        let borders = match side {
            Side::Top | Side::Bottom => &self.rows.borders,
            Side::Left | Side::Right => &self.columns.borders,
        };
        match side {
            Side::Top | Side::Left => &borders[0],
            Side::Bottom | Side::Right => &borders[borders.len() - 1],
        }
    }

    /// Pixels per cell in the block next to `side`.
    fn pitch(&self, side: Side) -> f64 {
        let pitches = match side {
            Side::Top | Side::Bottom => &self.rows.pitches,
            Side::Left | Side::Right => &self.columns.pitches,
        };
        match side {
            Side::Top | Side::Left => pitches[0],
            Side::Bottom | Side::Right => pitches[pitches.len() - 1],
        }
    }

    /// How many cells `p` lies beyond the grid's border on `side`; negative inside.
    fn beyond(&self, side: Side, p: Point) -> f64 {
        let border = self.border(side).curve.at(match side {
            Side::Top | Side::Bottom => p.x,
            Side::Left | Side::Right => p.y,
        });
        let outward = match side {
            Side::Top => border - p.y,
            Side::Bottom => p.y - border,
            Side::Left => border - p.x,
            Side::Right => p.x - border,
        };
        outward / self.pitch(side)
    }

    /// Whether `p` lies between the two borders that run toward `side`.
    fn between(&self, side: Side, p: Point) -> bool {
        let (a, b) = match side {
            Side::Top | Side::Bottom => (Side::Left, Side::Right),
            Side::Left | Side::Right => (Side::Top, Side::Bottom),
        };
        self.beyond(a, p) < 0.5 && self.beyond(b, p) < 0.5
    }
}

/// The lines that run toward `side`, each with its end on that side.
fn ends_toward(candidate: &Candidate, side: Side) -> Vec<(&Line, Point)> {
    let lines = match side {
        Side::Top | Side::Bottom => &candidate.vertical,
        Side::Left | Side::Right => &candidate.horizontal,
    };
    let far = matches!(side, Side::Bottom | Side::Right);
    lines
        .iter()
        .map(|l| (l, l.point_at(if far { l.end } else { l.start })))
        .collect()
}

fn midpoint(line: &Line) -> Point {
    line.point_at((line.start + line.end) / 2.0)
}

/// Checks the clue strips and the empty corner, then fills in every crossing.
fn build(candidate: &Candidate, grid: &Grid) -> Result<Lattice, Reason> {
    // How far the grid's lines run past each border, in cells, and the curve
    // through their ends: the strip's outer edge.
    let mut depth = [0usize; 4];
    let mut edge: [Option<Curve>; 4] = [None, None, None, None];
    for (s, &side) in SIDES.iter().enumerate() {
        let ends: Vec<(Point, f64)> = ends_toward(candidate, side)
            .into_iter()
            .filter(|(line, _)| grid.between(side, midpoint(line)))
            .map(|(_, end)| (end, grid.beyond(side, end)))
            .collect();
        let beyond = median(&ends.iter().map(|e| e.1).collect::<Vec<_>>());
        if (0.5..0.75).contains(&beyond) {
            return Err(Reason::NoClueStrips);
        }
        if beyond >= 0.75 {
            depth[s] = beyond.round() as usize;
            edge[s] = Some(strip_edge(grid, side, depth[s], &ends));
        }
    }
    let [top, bottom, left, right] = depth.map(|d| d > 0);
    let orientation = match (top, bottom, left, right) {
        (true, false, true, false) => Orientation::Upright,
        (true, false, false, true) => Orientation::Clockwise90,
        (false, true, false, true) => Orientation::Rotated180,
        (false, true, true, false) => Orientation::CounterClockwise90,
        _ => return Err(Reason::NoClueStrips),
    };

    // Blocks are counted from the clues, so a short block can only sit on the far side.
    let short_first = |chain: &Chain| chain.cells.len() > 1 && chain.cells[0] < 5;
    let short_last =
        |chain: &Chain| chain.cells.len() > 1 && chain.cells[chain.cells.len() - 1] < 5;
    if (top && short_first(grid.rows))
        || (bottom && short_last(grid.rows))
        || (left && short_first(grid.columns))
        || (right && short_last(grid.columns))
    {
        return Err(Reason::NoFiveCellRhythm);
    }

    // Lines inside one strip must stop at the grid's edge, not run on into
    // the corner beside the other strip.
    let strips: Vec<(usize, Side)> = (0..4)
        .filter(|&s| depth[s] > 0)
        .map(|s| (s, SIDES[s]))
        .collect();
    for &(s, side) in &strips {
        let (_, other) = strips
            .iter()
            .copied()
            .find(|&(_, o)| o != side)
            .expect("two strips");
        for (line, end) in ends_toward(candidate, other) {
            let into = grid.beyond(side, midpoint(line));
            let inside_strip = into > 0.5 && into < depth[s] as f64 - 0.5;
            if inside_strip && grid.beyond(other, end) > 0.5 {
                return Err(Reason::CornerNotEmpty);
            }
        }
    }

    let rows = Ruler::new(grid.rows, (depth[0], &edge[0]), (depth[1], &edge[1]));
    let columns = Ruler::new(grid.columns, (depth[2], &edge[2]), (depth[3], &edge[3]));
    let (nh, nv) = (rows.count() + 1, columns.count() + 1);
    let photo: Vec<Point> = (0..nh)
        .flat_map(|i| (0..nv).map(move |j| (i, j)))
        .map(|(i, j)| crossing(&rows, i, &columns, j))
        .collect();
    let at = |i: usize, j: usize| photo[i * nv + j];

    // Renumber the photo's lines from the puzzle's own top-left corner.
    let (height, width) = (grid.rows.total(), grid.columns.total());
    let [d_top, d_bottom, d_left, d_right] = depth;
    let (size, depths, out_rows, out_columns) = match orientation {
        Orientation::Upright => ((width, height), (d_top, d_left), nh, nv),
        Orientation::Clockwise90 => ((height, width), (d_right, d_top), nv, nh),
        Orientation::Rotated180 => ((width, height), (d_bottom, d_right), nh, nv),
        Orientation::CounterClockwise90 => ((height, width), (d_left, d_bottom), nv, nh),
    };
    let points = (0..out_rows)
        .flat_map(|r| (0..out_columns).map(move |c| (r, c)))
        .map(|(r, c)| match orientation {
            Orientation::Upright => at(r, c),
            Orientation::Clockwise90 => at(c, nv - 1 - r),
            Orientation::Rotated180 => at(nh - 1 - r, nv - 1 - c),
            Orientation::CounterClockwise90 => at(nh - 1 - c, r),
        })
        .collect();
    Ok(Lattice::new(orientation, size, depths, points))
}

/// The curve along a strip's outer edge, through the ends of the lines
/// that reach it. With too few ends, it steps out from the grid's border.
fn strip_edge(grid: &Grid, side: Side, depth: usize, ends: &[(Point, f64)]) -> Curve {
    let as_sample = |p: Point| match side {
        Side::Top | Side::Bottom => (p.x, p.y),
        Side::Left | Side::Right => (p.y, p.x),
    };
    let samples: Vec<(f64, f64)> = ends
        .iter()
        .filter(|(_, beyond)| (beyond - depth as f64).abs() < 0.5)
        .map(|&(p, _)| as_sample(p))
        .collect();
    Curve::fit(&samples).unwrap_or_else(|| {
        let border = grid.border(side);
        let step = depth as f64 * grid.pitch(side);
        let outward = if matches!(side, Side::Top | Side::Left) {
            -step
        } else {
            step
        };
        let samples: Vec<(f64, f64)> = (0..=10)
            .map(|k| border.start + (border.end - border.start) * f64::from(k) / 10.0)
            .map(|p| (p, border.curve.at(p) + outward))
            .collect();
        Curve::fit(&samples).expect("11 distinct positions")
    })
}

/// Every line of one direction, found or interpolated, numbered from the
/// outer edge of the strip before the grid.
struct Ruler<'a> {
    chain: &'a Chain,
    before: Option<(usize, &'a Curve)>,
    after: Option<(usize, &'a Curve)>,
}

impl<'a> Ruler<'a> {
    fn new(
        chain: &'a Chain,
        before: (usize, &'a Option<Curve>),
        after: (usize, &'a Option<Curve>),
    ) -> Ruler<'a> {
        let strip = |(depth, edge): (usize, &'a Option<Curve>)| edge.as_ref().map(|e| (depth, e));
        Ruler {
            chain,
            before: strip(before),
            after: strip(after),
        }
    }

    fn before_depth(&self) -> usize {
        self.before.map_or(0, |(depth, _)| depth)
    }

    /// Cells from the first line to the last.
    fn count(&self) -> usize {
        self.before_depth() + self.chain.total() + self.after.map_or(0, |(depth, _)| depth)
    }

    /// The offset of line `index` at `position` along it.
    fn offset(&self, index: usize, position: f64) -> f64 {
        let known = &self.chain.known;
        let before = self.before_depth();
        if index < before {
            // Strip lines are spread evenly between the grid's border and the strip's edge.
            let (depth, edge) = self.before.expect("index is in the strip");
            let t = (before - index) as f64 / depth as f64;
            return (1.0 - t) * known[0].1.curve.at(position) + t * edge.at(position);
        }
        let cell = index - before;
        let total = self.chain.total();
        if cell > total {
            let (depth, edge) = self.after.expect("index is in the strip");
            let t = (cell - total) as f64 / depth as f64;
            return (1.0 - t) * known[known.len() - 1].1.curve.at(position) + t * edge.at(position);
        }
        // Inside the grid, interpolate between the nearest lines found on either side.
        let k = known.partition_point(|(n, _)| *n < cell);
        let (n1, l1) = &known[k];
        if *n1 == cell {
            return l1.curve.at(position);
        }
        let (n0, l0) = &known[k - 1];
        let t = (cell - n0) as f64 / (n1 - n0) as f64;
        (1.0 - t) * l0.curve.at(position) + t * l1.curve.at(position)
    }
}

/// Where horizontal ruler line `i` crosses vertical ruler line `j`.
fn crossing(rows: &Ruler, i: usize, columns: &Ruler, j: usize) -> Point {
    let start = midpoint(&rows.chain.borders[0]);
    let mut x = columns.offset(j, start.y);
    let mut y = rows.offset(i, x);
    for _ in 0..20 {
        x = columns.offset(j, y);
        y = rows.offset(i, x);
    }
    Point { x, y }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod photo;
mod rhythm;
mod runs;
mod structure;

pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
pub use structure::Reason;
```

In `crates/nonogram-vision/src/detect.rs`, add this line after `use crate::runs::{Direction, close_gaps, keep_long_runs};`:

```rust
use crate::structure::StructureSettings;
```

Add this constant after `RHYTHM`:

```rust
pub(crate) const STRUCTURE: StructureSettings = StructureSettings {
    rhythm: RHYTHM,
    edge_margin: 3.0,
};
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib structure::`
Expected: `test result: ok. 7 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): find the clue strips and build the lattice"
```

---

### Task 13: `detect()` and debug images

`detect()` is the crate's entry point. It scales the photo to the working size, runs `trace()`, checks every candidate, keeps the largest lattice, and scales its points back to the photo's pixels. With a `DebugImages`, it also keeps an image of each step: the flattened image, the ink, the line masks, each candidate's curves in its own color, and the lattice.

This task replaces `detect.rs` in two parts: the test module first, then everything above it.

**Files:**
- Modify: `crates/nonogram-vision/src/detect.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Replace the `#[cfg(test)]` module at the bottom of `crates/nonogram-vision/src/detect.rs` with:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Sketch;
    use crate::lattice::Orientation;

    const PUZZLE: Sketch = Sketch::new((15, 10), (4, 3));

    #[test]
    fn trace_groups_a_drawn_puzzle_into_one_candidate() {
        let traced = trace(&PUZZLE.draw());
        assert_eq!(traced.candidates.len(), 1);
        // 4 + 10 + 1 horizontal lines and 3 + 15 + 1 vertical ones.
        assert_eq!(traced.candidates[0].horizontal.len(), 15);
        assert_eq!(traced.candidates[0].vertical.len(), 19);
    }

    #[test]
    fn returns_points_in_photo_pixels() {
        // Twice the working size, so detection runs on a half-size copy.
        let sketch = Sketch {
            canvas: (4000, 3200),
            origin: (240, 200),
            cell: 96,
            ..PUZZLE
        };
        let lattice = detect(&sketch.draw(), None).unwrap();
        assert_eq!((lattice.grid_width, lattice.grid_height), (15, 10));
        assert_eq!(lattice.orientation, Orientation::Upright);
        let p = lattice.point(4, 3);
        let (x, y) = sketch.at(4, 3);
        assert!(
            (p.x - f64::from(x)).abs() < 4.0 && (p.y - f64::from(y)).abs() < 4.0,
            "{p:?}"
        );
    }

    #[test]
    fn rejects_a_blank_page() {
        let blank = RgbImage::from_pixel(800, 600, Rgb([240, 240, 240]));
        assert_eq!(detect(&blank, None), Err(NoPuzzleFound(Reason::NoGrid)));
    }

    #[test]
    fn explains_why_the_largest_candidate_failed() {
        let sketch = Sketch {
            rhythm: false,
            ..PUZZLE
        };
        assert_eq!(
            detect(&sketch.draw(), None),
            Err(NoPuzzleFound(Reason::NoFiveCellRhythm))
        );
    }

    #[test]
    fn adds_a_debug_image_for_each_step() {
        let mut debug = DebugImages::default();
        detect(&PUZZLE.draw(), Some(&mut debug)).unwrap();
        let names: Vec<&str> = debug.images.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "1-flattened",
                "2-ink",
                "3-lines",
                "4-candidates",
                "5-lattice"
            ]
        );
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib detect::`
Expected: compilation fails because `detect`, `DebugImages` and `NoPuzzleFound` don't exist yet.

- [ ] **Step 3: Write the implementation**

Replace everything above `#[cfg(test)]` in `crates/nonogram-vision/src/detect.rs` with:

```rust
use image::{GrayImage, Rgb, RgbImage, imageops};
use imageproc::drawing::draw_line_segment_mut;

use crate::candidates::{Candidate, candidates};
use crate::ink::{flatten, threshold};
use crate::lattice::{Lattice, Point};
use crate::lines::{Line, TraceSettings, trace_lines};
use crate::photo::darkest_channel;
use crate::rhythm::RhythmSettings;
use crate::runs::{Direction, close_gaps, keep_long_runs};
use crate::structure::{Reason, StructureSettings, find_lattice};

// Detection runs on a copy whose long side is WORKING_SIZE pixels. Every
// pixel setting below is tuned for that size against the fixture photos.
const WORKING_SIZE: u32 = 2000;
/// Shadows and gray backgrounds wider than this radius flatten out.
const FLATTEN_RADIUS: u32 = 40;
/// Ink is darker than THRESHOLD_RATIO times the mean of this radius, about half a small cell.
const THRESHOLD_RADIUS: u32 = 12;
const THRESHOLD_RATIO: f32 = 0.85;
/// Gaps up to this long close along a line, so faint spots don't split it.
const MAX_GAP: u32 = 3;
/// Runs shorter than this are digits or text, not lines.
const MIN_RUN: u32 = 24;
const TRACE: TraceSettings = TraceSettings {
    min_segment: 30.0,
    max_thickness: 8.0,
    max_gap: 30.0,
    max_rms_error: 1.0,
    min_line: 150.0,
};
/// Line ends this close count as crossing.
const CROSSING_TOLERANCE: f64 = 8.0;
pub(crate) const RHYTHM: RhythmSettings = RhythmSettings {
    crossing_tolerance: CROSSING_TOLERANCE,
    thick_ratio: 1.6,
};
pub(crate) const STRUCTURE: StructureSettings = StructureSettings {
    rhythm: RHYTHM,
    edge_margin: 3.0,
};
/// Lines that cross fewer lines than this aren't grid lines.
const MIN_CROSSINGS: usize = 5;
/// Candidates with fewer lines than this in either direction aren't grids.
const MIN_LINES: usize = 6;

/// No puzzle in the photo passed the structure checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("no puzzle found: {0}")]
pub struct NoPuzzleFound(pub Reason);

/// Intermediate images from each detection step, for `--debug-dir`.
#[derive(Debug, Default)]
pub struct DebugImages {
    /// Each image's name, numbered in step order, and the image.
    pub images: Vec<(String, RgbImage)>,
}

impl DebugImages {
    /// Adds an image, numbering its name after the ones before it.
    pub fn add(&mut self, name: &str, image: RgbImage) {
        let number = self.images.len() + 1;
        self.images.push((format!("{number}-{name}"), image));
    }
}

/// What steps 1 to 3 of detection found in a working image.
pub(crate) struct Traced {
    pub flat: GrayImage,
    pub ink: GrayImage,
    /// Horizontal and vertical line masks.
    pub masks: [GrayImage; 2],
    pub candidates: Vec<Candidate>,
}

/// Steps 1 to 3: normalize, keep only lines, trace them, and group them into candidates.
pub(crate) fn trace(working: &RgbImage) -> Traced {
    let gray = darkest_channel(working);
    let flat = flatten(&gray, FLATTEN_RADIUS);
    let ink = threshold(&flat, THRESHOLD_RADIUS, THRESHOLD_RATIO);
    let masks = [Direction::Horizontal, Direction::Vertical]
        .map(|d| keep_long_runs(&close_gaps(&ink, d, MAX_GAP), d, MIN_RUN));
    let horizontal = trace_lines(&masks[0], Direction::Horizontal, TRACE);
    let vertical = trace_lines(&masks[1], Direction::Vertical, TRACE);
    let candidates = candidates(&horizontal, &vertical, CROSSING_TOLERANCE, MIN_CROSSINGS)
        .into_iter()
        .filter(|c| c.horizontal.len() >= MIN_LINES && c.vertical.len() >= MIN_LINES)
        .collect();
    Traced {
        flat,
        ink,
        masks,
        candidates,
    }
}

/// Finds the largest puzzle in an upright photo. The lattice's points are in
/// the photo's pixels. With `debug`, adds an image for each step.
pub fn detect(
    photo: &RgbImage,
    mut debug: Option<&mut DebugImages>,
) -> Result<Lattice, NoPuzzleFound> {
    let long_side = photo.width().max(photo.height());
    let scale = (f64::from(WORKING_SIZE) / f64::from(long_side)).min(1.0);
    let size = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    let working = imageops::resize(
        photo,
        size(photo.width()),
        size(photo.height()),
        imageops::FilterType::Triangle,
    );
    let traced = trace(&working);
    // Step 4: check each candidate's structure.
    let results: Vec<Result<Lattice, Reason>> = traced
        .candidates
        .iter()
        .map(|c| find_lattice(c, &traced.flat, STRUCTURE))
        .collect();

    if let Some(debug) = debug.as_deref_mut() {
        debug.add("flattened", gray_to_rgb(&traced.flat));
        debug.add("ink", gray_to_rgb(&traced.ink));
        debug.add("lines", masks_to_rgb(&traced.masks));
        debug.add("candidates", draw_candidates(&working, &traced.candidates));
    }

    // The largest lattice wins. With none, the largest candidate's failure explains why.
    let best = results
        .iter()
        .filter_map(|r| r.as_ref().ok())
        .max_by_key(|l| l.grid_width * l.grid_height);
    let Some(best) = best else {
        let reason = traced
            .candidates
            .iter()
            .zip(&results)
            .max_by_key(|(c, _)| c.horizontal.len() + c.vertical.len())
            .map_or(Reason::NoGrid, |(_, r)| {
                *r.as_ref().expect_err("no lattice passed")
            });
        return Err(NoPuzzleFound(reason));
    };
    if let Some(debug) = debug {
        debug.add("lattice", draw_lattice(&working, best));
    }
    Ok(best.scaled(1.0 / scale))
}

/// Turns a grayscale image into RGB, for debug images.
fn gray_to_rgb(image: &GrayImage) -> RgbImage {
    RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let v = image.get_pixel(x, y).0[0];
        Rgb([v, v, v])
    })
}

/// Horizontal lines in red, vertical lines in blue.
fn masks_to_rgb([horizontal, vertical]: &[GrayImage; 2]) -> RgbImage {
    RgbImage::from_fn(horizontal.width(), horizontal.height(), |x, y| {
        Rgb([
            horizontal.get_pixel(x, y).0[0],
            0,
            vertical.get_pixel(x, y).0[0],
        ])
    })
}

/// The working image, faded, to draw on.
fn faded(working: &RgbImage) -> RgbImage {
    let mut image = working.clone();
    for p in image.pixels_mut() {
        p.0 = p.0.map(|c| c / 2 + 127);
    }
    image
}

const PALETTE: [Rgb<u8>; 6] = [
    Rgb([220, 30, 30]),
    Rgb([30, 90, 230]),
    Rgb([20, 150, 60]),
    Rgb([200, 120, 0]),
    Rgb([150, 40, 180]),
    Rgb([0, 150, 160]),
];

/// Each candidate's lines in its own color.
fn draw_candidates(working: &RgbImage, candidates: &[Candidate]) -> RgbImage {
    let mut image = faded(working);
    for (k, candidate) in candidates.iter().enumerate() {
        for line in candidate.horizontal.iter().chain(&candidate.vertical) {
            draw_curve(&mut image, line, PALETTE[k % PALETTE.len()]);
        }
    }
    image
}

fn draw_curve(image: &mut RgbImage, line: &Line, color: Rgb<u8>) {
    let mut position = line.start;
    while position < line.end {
        let next = (position + 4.0).min(line.end);
        draw_segment(image, line.point_at(position), line.point_at(next), color);
        position = next;
    }
}

fn draw_segment(image: &mut RgbImage, a: Point, b: Point, color: Rgb<u8>) {
    draw_line_segment_mut(
        image,
        (a.x as f32, a.y as f32),
        (b.x as f32, b.y as f32),
        color,
    );
}

/// The grid's cells in green and the clue cells in blue.
fn draw_lattice(working: &RgbImage, lattice: &Lattice) -> RgbImage {
    let mut image = faded(working);
    let (green, blue) = (Rgb([20, 160, 60]), Rgb([30, 90, 230]));
    let mut outline = |cell: [Point; 4], color| {
        for k in 0..4 {
            draw_segment(&mut image, cell[k], cell[(k + 1) % 4], color);
        }
    };
    for row in 0..lattice.grid_height {
        for column in 0..lattice.grid_width {
            outline(lattice.grid_cell(row, column), green);
        }
        for slot in 0..lattice.left_depth {
            outline(lattice.row_clue_cell(row, slot), blue);
        }
    }
    for column in 0..lattice.grid_width {
        for slot in 0..lattice.top_depth {
            outline(lattice.column_clue_cell(column, slot), blue);
        }
    }
    image
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod photo;
mod rhythm;
mod runs;
mod structure;

pub use detect::{DebugImages, NoPuzzleFound, detect};
pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
pub use structure::Reason;
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib detect::`
Expected: `test result: ok. 5 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): add detect() with debug images"
```

---

### Task 14: Clue-cell crops

`crop_clue_cells()` warps every clue cell, empty ones included, into a 32×32 grayscale patch from the full-resolution photo. Because the lattice is numbered in the puzzle's orientation, listing a cell's corners from its puzzle-top-left makes the patch come out upright, whichever way the puzzle is turned. Each patch pixel averages 3×3 bilinear samples, so a 75-pixel magazine cell shrinks without aliasing. `mosaic()` lays the patches out as printed, for the debug images.

**Files:**
- Create: `crates/nonogram-vision/src/crop.rs`
- Modify: `crates/nonogram-vision/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-vision/src/crop.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::lattice::Orientation;

    fn p(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[test]
    fn warps_a_square_cell_onto_the_whole_patch() {
        // A 64x64 cell whose left half is black.
        let gray = GrayImage::from_fn(64, 64, |x, _| Luma([if x < 32 { 0 } else { 255 }]));
        let patch = warp_cell(
            &gray,
            [p(0.0, 0.0), p(64.0, 0.0), p(64.0, 64.0), p(0.0, 64.0)],
        );
        assert_eq!(patch.dimensions(), (PATCH_SIZE, PATCH_SIZE));
        assert_eq!(patch.get_pixel(3, 10).0[0], 0);
        assert_eq!(patch.get_pixel(28, 10).0[0], 255);
    }

    #[test]
    fn corner_order_turns_the_patch_upright() {
        // Top half black; corners listed starting from the bottom left turn it a quarter.
        let gray = GrayImage::from_fn(64, 64, |_, y| Luma([if y < 32 { 0 } else { 255 }]));
        let patch = warp_cell(
            &gray,
            [p(0.0, 64.0), p(0.0, 0.0), p(64.0, 0.0), p(64.0, 64.0)],
        );
        assert_eq!(patch.get_pixel(3, 10).0[0], 255);
        assert_eq!(patch.get_pixel(28, 10).0[0], 0);
    }

    #[test]
    fn crops_one_patch_per_clue_cell() {
        // A 2x1 grid with 2 clue rows above and 1 clue column to the left.
        let points = (0..4)
            .flat_map(|r| (0..4).map(move |c| p(f64::from(c) * 10.0, f64::from(r) * 10.0)))
            .collect();
        let lattice = Lattice::new(Orientation::Upright, (2, 1), (2, 1), points);
        let photo = RgbImage::from_pixel(40, 40, Rgb([255, 255, 255]));
        let cells = crop_clue_cells(&photo, &lattice);
        assert_eq!(cells.columns.len(), 2);
        assert_eq!(cells.columns[0].len(), 2);
        assert_eq!(cells.rows.len(), 1);
        assert_eq!(cells.rows[0].len(), 1);
        // 1 + 2 patches across and 2 + 1 down, each 33 pixels with its gap.
        assert_eq!(mosaic(&cells).dimensions(), (99, 99));
    }
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod crop;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod photo;
mod rhythm;
mod runs;
mod structure;

pub use detect::{DebugImages, NoPuzzleFound, detect};
pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
pub use structure::Reason;
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-vision --lib crop::`
Expected: compilation fails because `warp_cell`, `crop_clue_cells`, `mosaic` and `PATCH_SIZE` don't exist yet.

- [ ] **Step 3: Write the implementation**

Insert this at the top of `crates/nonogram-vision/src/crop.rs`, above `#[cfg(test)]`:

```rust
use image::{GrayImage, Luma, Rgb, RgbImage};
use imageproc::geometric_transformations::Projection;

use crate::lattice::{Lattice, Point};
use crate::photo::darkest_channel;

/// Side of each clue-cell patch, in pixels.
pub const PATCH_SIZE: u32 = 32;
/// Samples per patch pixel along each axis, so small patches from large cells don't alias.
const SUPERSAMPLE: u32 = 3;

/// Every clue cell as an upright `PATCH_SIZE` square patch, empty cells included.
#[derive(Debug, Clone, PartialEq)]
pub struct ClueCells {
    /// `columns[c][k]`: column `c`'s `k`-th clue cell, counted from the top.
    pub columns: Vec<Vec<GrayImage>>,
    /// `rows[r][k]`: row `r`'s `k`-th clue cell, counted from the left.
    pub rows: Vec<Vec<GrayImage>>,
}

/// Warps each clue cell of `lattice` out of `photo` into a grayscale patch.
/// Because the lattice is in the puzzle's orientation, the patches come out
/// upright even when the puzzle is turned in the photo.
pub fn crop_clue_cells(photo: &RgbImage, lattice: &Lattice) -> ClueCells {
    let gray = darkest_channel(photo);
    ClueCells {
        columns: (0..lattice.grid_width)
            .map(|c| {
                (0..lattice.top_depth)
                    .map(|k| warp_cell(&gray, lattice.column_clue_cell(c, k)))
                    .collect()
            })
            .collect(),
        rows: (0..lattice.grid_height)
            .map(|r| {
                (0..lattice.left_depth)
                    .map(|k| warp_cell(&gray, lattice.row_clue_cell(r, k)))
                    .collect()
            })
            .collect(),
    }
}

/// Lays the patches out the way they're printed, for a debug image: column
/// clues along the top, row clues down the left, one pixel apart, with the
/// corner left gray.
pub fn mosaic(cells: &ClueCells) -> RgbImage {
    let top_depth = cells.columns.first().map_or(0, Vec::len) as u32;
    let left_depth = cells.rows.first().map_or(0, Vec::len) as u32;
    let (width, height) = (cells.columns.len() as u32, cells.rows.len() as u32);
    let step = PATCH_SIZE + 1;
    let mut out = RgbImage::from_pixel(
        (left_depth + width) * step,
        (top_depth + height) * step,
        Rgb([128, 128, 128]),
    );
    let mut place = |patch: &GrayImage, column: u32, row: u32| {
        for (x, y, p) in patch.enumerate_pixels() {
            let v = p.0[0];
            out.put_pixel(column * step + x, row * step + y, Rgb([v, v, v]));
        }
    };
    for (c, column) in cells.columns.iter().enumerate() {
        for (k, patch) in column.iter().enumerate() {
            place(patch, left_depth + c as u32, k as u32);
        }
    }
    for (r, row) in cells.rows.iter().enumerate() {
        for (k, patch) in row.iter().enumerate() {
            place(patch, k as u32, top_depth + r as u32);
        }
    }
    out
}

/// Maps the quad `corners` (top left, top right, bottom right, bottom left)
/// onto a `PATCH_SIZE` square.
pub fn warp_cell(gray: &GrayImage, corners: [Point; 4]) -> GrayImage {
    let size = PATCH_SIZE as f32;
    let square = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
    let quad = corners.map(|p| (p.x as f32, p.y as f32));
    let Some(projection) = Projection::from_control_points(square, quad) else {
        // A degenerate quad has no projection; return a white patch.
        return GrayImage::from_pixel(PATCH_SIZE, PATCH_SIZE, Luma([255]));
    };
    GrayImage::from_fn(PATCH_SIZE, PATCH_SIZE, |px, py| {
        let mut sum = 0.0;
        for sy in 0..SUPERSAMPLE {
            for sx in 0..SUPERSAMPLE {
                let x = px as f32 + (sx as f32 + 0.5) / SUPERSAMPLE as f32;
                let y = py as f32 + (sy as f32 + 0.5) / SUPERSAMPLE as f32;
                let (u, v) = projection * (x, y);
                sum += bilinear(gray, u, v);
            }
        }
        Luma([(sum / (SUPERSAMPLE * SUPERSAMPLE) as f32).round() as u8])
    })
}

/// Samples `gray` at a fractional pixel position, with pixel centers at
/// half-integers; positions past the border repeat the edge pixels.
fn bilinear(gray: &GrayImage, x: f32, y: f32) -> f32 {
    let (w, h) = (gray.width() as i64, gray.height() as i64);
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let at = |x: i64, y: i64| {
        let p = gray.get_pixel(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32);
        f32::from(p.0[0])
    };
    let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1, y0) * tx;
    let bottom = at(x0, y0 + 1) * (1.0 - tx) + at(x0 + 1, y0 + 1) * tx;
    top * (1.0 - ty) + bottom * ty
}
```

Replace `crates/nonogram-vision/src/lib.rs` with:

```rust
//! Finds a nonogram's cell lattice in a photo and crops its clue cells.

mod candidates;
mod crop;
mod curve;
mod detect;
#[cfg(test)]
mod drawing;
mod ink;
mod lattice;
mod lines;
mod photo;
mod rhythm;
mod runs;
mod structure;

pub use crop::{ClueCells, PATCH_SIZE, crop_clue_cells, mosaic};
pub use detect::{DebugImages, NoPuzzleFound, detect};
pub use lattice::{Lattice, Orientation, Point};
pub use photo::{ImageDecodeError, load_photo};
pub use structure::Reason;
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p nonogram-vision --lib crop::`
Expected: `test result: ok. 3 passed; 0 failed`

- [ ] **Step 5: Commit**

```bash
git add crates/nonogram-vision/src
git commit -m "feat(vision): crop clue cells"
```

---

### Task 15: Golden tests on the fixture photos

These tests pin down what detection finds in each fixture photo: the grid size, both strip depths and the orientation, which the clue fixtures from Task 2 confirm. Two more cover a photo turned a quarter turn, and the lower part of the magazine page, where puzzle 10 runs off the bottom and must be rejected as cut off.

Detection already works, so these tests pass straight away. They guard against regressions when constants or steps change.

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/nonogram-vision/tests/detect_photos.rs`

- [ ] **Step 1: Optimize dependencies in test builds**

Unoptimized, `image` takes several seconds to decode each 12-megapixel photo.

Append this to `Cargo.toml`:

```toml
# Decoding a 12-megapixel JPEG unoptimized takes seconds; optimize dependencies even in test builds.
[profile.dev.package."*"]
opt-level = 3
```

- [ ] **Step 2: Write the tests**

Create `crates/nonogram-vision/tests/detect_photos.rs`:

```rust
use image::{RgbImage, imageops};
use nonogram_vision::{Lattice, NoPuzzleFound, Orientation, Reason, detect, load_photo};

const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/photos");

fn photo(name: &str) -> RgbImage {
    let bytes = std::fs::read(format!("{PHOTOS}/{name}.jpg")).expect("fixture photo exists");
    load_photo(&bytes).expect("fixture photo decodes")
}

fn summary(lattice: &Lattice) -> (Orientation, usize, usize, usize, usize) {
    (
        lattice.orientation,
        lattice.grid_width,
        lattice.grid_height,
        lattice.top_depth,
        lattice.left_depth,
    )
}

fn check(name: &str, expected: (usize, usize, usize, usize)) {
    let lattice = detect(&photo(name), None).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (w, h, top, left) = expected;
    assert_eq!(
        summary(&lattice),
        (Orientation::Upright, w, h, top, left),
        "{name}"
    );
}

#[test]
fn booklet_puzzle_01() {
    check("booklet-puzzle-01", (20, 20, 6, 5));
}

#[test]
fn booklet_puzzle_05() {
    check("booklet-puzzle-05", (25, 35, 8, 6));
}

#[test]
fn booklet_puzzle_14() {
    check("booklet-puzzle-14", (30, 30, 7, 8));
}

#[test]
fn magazine_puzzle_09() {
    check("magazine-puzzle-09", (30, 20, 4, 5));
}

#[test]
fn magazine_puzzle_31() {
    check("magazine-puzzle-31", (30, 15, 3, 5));
}

#[test]
fn gray_booklet_puzzle_18() {
    check("gray-booklet-puzzle-18", (30, 45, 11, 7));
}

#[test]
fn turned_photo() {
    let turned = imageops::rotate270(&photo("booklet-puzzle-01"));
    let lattice = detect(&turned, None).unwrap();
    assert_eq!(
        summary(&lattice),
        (Orientation::CounterClockwise90, 20, 20, 6, 5)
    );
}

#[test]
fn puzzle_cut_off_at_the_bottom_of_the_photo() {
    // The lower half of the page holds only puzzle 10, which runs off the photo.
    let full = photo("magazine-puzzle-09");
    let (w, h) = full.dimensions();
    let lower = imageops::crop_imm(&full, 0, h * 3 / 4, w, h / 4).to_image();
    assert_eq!(
        detect(&lower, None),
        Err(NoPuzzleFound(Reason::CutOffAtEdge))
    );
}
```

- [ ] **Step 3: Run the tests**

Run: `cargo test -p nonogram-vision --test detect_photos`
Expected: `test result: ok. 8 passed; 0 failed`, in about 5 seconds once built.

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml crates/nonogram-vision/tests
git commit -m "test(vision): detect the puzzle in every fixture photo"
```

---

### Task 16: `nonogram detect`

`nonogram detect PHOTO` prints the grid size, the orientation, both strip depths and the median clue-cell size in photo pixels. With `--debug-dir DIR`, it writes the debug images there, plus `6-clue-cells.png`, the mosaic of every crop. It writes them even when detection fails, since they show where it went wrong. A photo it can't read, decode or find a puzzle in exits with 1, the spec's code for bad input.

**Files:**
- Modify: `Cargo.toml`
- Modify: `crates/nonogram-cli/Cargo.toml`
- Modify: `crates/nonogram-cli/src/main.rs`
- Create: `crates/nonogram-cli/tests/detect.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/nonogram-cli/tests/detect.rs`:

```rust
use std::path::Path;
use std::process::{Command, Output};

const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/photos");

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nonogram"))
        .arg("detect")
        .args(args)
        .output()
        .expect("the nonogram binary runs")
}

#[test]
fn prints_the_lattice_of_a_photo() {
    let output = run(&[&format!("{PHOTOS}/booklet-puzzle-01.jpg")]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[0], "grid 20x20, upright");
    assert_eq!(
        lines[1],
        "clue cells: 6 above each column, 5 left of each row"
    );
    assert!(lines[2].starts_with("clue cell size: "), "{stdout}");
}

#[test]
fn writes_debug_images() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("detect-debug");
    let _ = std::fs::remove_dir_all(&dir);
    let output = run(&[
        &format!("{PHOTOS}/magazine-puzzle-31.jpg"),
        "--debug-dir",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(0));
    for name in [
        "1-flattened",
        "2-ink",
        "3-lines",
        "4-candidates",
        "5-lattice",
        "6-clue-cells",
    ] {
        assert!(
            dir.join(format!("{name}.png")).exists(),
            "{name}.png is missing"
        );
    }
}

#[test]
fn exits_1_for_a_file_that_is_not_a_photo() {
    let clues = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/clues/letter-a-5x5.txt"
    );
    let output = run(&[clues]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("can't decode the photo")
    );
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p nonogram-cli --test detect`
Expected: 3 tests fail. The binary has no `detect` command yet, so clap exits with code 2, for example ``left: Some(2)``.

- [ ] **Step 3: Add the dependency**

Replace `Cargo.toml` with:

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
nonogram-vision = { path = "crates/nonogram-vision" }
# solve.rs depends on how this version's search stops early.
nonogrid = { version = "=0.7.3", default-features = false }
thiserror = "2.0"
clap = { version = "4.6", features = ["derive"] }
image = { version = "0.25.10", default-features = false, features = ["jpeg", "png"] }
imageproc = { version = "0.27.0", default-features = false }

# Decoding a 12-megapixel JPEG unoptimized takes seconds; optimize dependencies even in test builds.
[profile.dev.package."*"]
opt-level = 3
```

Replace `crates/nonogram-cli/Cargo.toml` with:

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
nonogram-vision.workspace = true
clap.workspace = true
```

- [ ] **Step 4: Write the implementation**

Replace `crates/nonogram-cli/src/main.rs` with:

```rust
use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use nonogram_core::{ClueFile, SolveOutcome, check, solve};
use nonogram_vision::{
    DebugImages, Lattice, Orientation, crop_clue_cells, detect, load_photo, mosaic,
};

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
    /// Find the puzzle in a photo and print its size.
    Detect {
        /// Path to the photo, a JPEG or PNG.
        photo: PathBuf,
        /// Write an image of each detection step into this directory.
        #[arg(long)]
        debug_dir: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::SolveClues { path } => solve_clues(&path),
        Command::Detect { photo, debug_dir } => detect_puzzle(&photo, debug_dir.as_deref()),
    }
}

fn detect_puzzle(path: &Path, debug_dir: Option<&Path>) -> ExitCode {
    let photo = match fs::read(path) {
        Ok(bytes) => match load_photo(&bytes) {
            Ok(photo) => photo,
            Err(err) => {
                eprintln!("error: {}: {err}", path.display());
                return ExitCode::from(EXIT_BAD_INPUT);
            }
        },
        Err(err) => {
            eprintln!("error: can't read {}: {err}", path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    let mut debug = debug_dir.map(|_| DebugImages::default());
    let result = detect(&photo, debug.as_mut());
    // Write the debug images even when detection fails: they show where it went wrong.
    if let (Some(dir), Some(mut debug)) = (debug_dir, debug) {
        if let Ok(lattice) = &result {
            debug.add("clue-cells", mosaic(&crop_clue_cells(&photo, lattice)));
        }
        if let Err(err) = write_images(dir, &debug) {
            eprintln!(
                "error: can't write debug images to {}: {err}",
                dir.display()
            );
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    }
    match result {
        Ok(lattice) => {
            print!("{}", describe(&lattice));
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {}: {err}", path.display());
            ExitCode::from(EXIT_BAD_INPUT)
        }
    }
}

fn write_images(dir: &Path, debug: &DebugImages) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(dir)?;
    for (name, image) in &debug.images {
        image.save(dir.join(format!("{name}.png")))?;
    }
    Ok(())
}

fn describe(lattice: &Lattice) -> String {
    let turned = match lattice.orientation {
        Orientation::Upright => "upright",
        Orientation::Clockwise90 => "turned clockwise",
        Orientation::Rotated180 => "upside down",
        Orientation::CounterClockwise90 => "turned counterclockwise",
    };
    let (width, height) = lattice.clue_cell_size();
    format!(
        "grid {}x{}, {turned}\nclue cells: {} above each column, {} left of each row\nclue cell size: {:.0}x{:.0} px\n",
        lattice.grid_width,
        lattice.grid_height,
        lattice.top_depth,
        lattice.left_depth,
        width,
        height
    )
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

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p nonogram-cli --test detect`
Expected: `test result: ok. 3 passed; 0 failed`

- [ ] **Step 6: Try it by hand**

Run: `cargo run -q -p nonogram-cli -- detect fixtures/photos/gray-booklet-puzzle-18.jpg --debug-dir target/debug-images`
Expected: these three lines, then open `target/debug-images/5-lattice.png` and `6-clue-cells.png`. Every clue cell sits in its box, except the last column at the spine, which drifts by a few pixels.

```text
grid 30x45, upright
clue cells: 11 above each column, 7 left of each row
clue cell size: 40x39 px
```

- [ ] **Step 7: Commit**

```bash
git add Cargo.toml Cargo.lock crates/nonogram-cli
git commit -m "feat(cli): add nonogram detect"
```

---

### Task 17: Update the spec and verify

The spec still describes detection as planned before the prototype. Record what changed, answer one open question, and check the whole workspace.

**Files:**
- Modify: `docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md`

- [ ] **Step 1: Update the spec**

In `What the sample photos show`, replace the first sentence with:

```markdown
There are six photos in `samples/`, taken in 2018–2026 on Samsung, Fairphone and Pixel phones. `fixtures/photos/` holds GPS-stripped copies, named after the complete puzzle each one shows.
```

Replace the **Grid sizes** bullet with:

```markdown
- **Grid sizes:** from 30×15 to 30×45, 15 to 45 cells per side, not always square. A thick line marks every 5th cell. The clue strips are 3 to 11 cells deep.
```

In `Finding the puzzle`, replace steps 2 to 5 and the paragraph after them with:

```markdown
2. **Keep only lines.** Close gaps of up to 3 pixels along each direction, then keep only runs of ink at least 24 pixels long. Digits and text drop out. So do most dotted and faint clue-strip lines, which the later steps don't need.
3. **Trace each line as a curve.** Fit every line with a cubic curve, joining pieces that line up. Lines that cross, directly or through other lines, form one candidate.
4. **Check the structure.** Accept a candidate only if:
   - none of its lines runs into the photo's edge;
   - its thick lines border 5-cell blocks, with at most one shorter block, on the side away from the clues;
   - the grid's lines continue past exactly two adjacent borders into clue strips. How far they continue, in cells, is each strip's depth;
   - no line crosses the corner block where the strips meet.

   The strips' sides set the orientation. When several candidates pass, the largest grid wins.
5. **Fill in the lattice.** Inside the grid, each line comes from its traced curve, or is interpolated between the nearest traced lines. Strip lines are spread evenly between the grid's border and the strip's outer edge, a curve through the ends of the grid's lines. This handles page curvature without a global dewarp.
6. **Crop the clue cells.** Warp each clue cell into a fixed 32×32 grayscale patch. The lattice is numbered in the puzzle's own orientation, so the patches come out upright.

If no candidate passes, detection returns `NoPuzzleFound` with the largest candidate's reason: `NoGrid`, `CutOffAtEdge`, `NoFiveCellRhythm`, `NoClueStrips` or `CornerNotEmpty`. With `--debug-dir`, each step writes its intermediate image.

A finger that hides the middle of a thick line can split it into pieces too short to border a block, and detection then fails with `NoFiveCellRhythm`. Thin lines hidden the same way are interpolated.
```

Replace the two bullets under `Open questions` with:

```markdown
- Does this publisher print `0` for an empty line, or leave the strip blank? None of the six sample puzzles has an empty line, so Plan 2 couldn't tell. Look for one while collecting photos in Plan 3.

**Resolved in Plan 2:** 32×32 patches are big enough. The smallest clue cells, in the 30×45 gray-booklet puzzle, measure about 40×39 pixels in the photo, and two-digit clues stay legible after the warp.
```

In `Roadmap`, replace item 2 with:

```markdown
2. **Plan 2, finding the puzzle:** `nonogram-vision` detection, crops and debug images; `nonogram detect`; GPS-stripped photo fixtures; clue files for every sample puzzle. Planned in `docs/superpowers/plans/2026-11-30-plan-2-finding-the-puzzle.md`.
```

In `Testing`, replace the **Detection golden tests** bullet with:

```markdown
- **Detection golden tests:** for each fixture photo, the expected grid size, clue-strip depths and orientation.
- **Synthetic puzzles:** drawn lattices test each detection step and each rejection reason without photos.
```

- [ ] **Step 2: Check formatting**

Run: `cargo fmt --check`
Expected: no output, exit code 0.

- [ ] **Step 3: Run clippy with warnings as errors**

Run: `cargo clippy --all-targets -- -D warnings`
Expected: ends with `Finished`, with no warnings.

- [ ] **Step 4: Run the whole test suite**

Run: `cargo test`
Expected: nothing fails. `nonogram-core` reports `27 passed` and `1 passed` as in Plan 1. `nonogram-vision` reports `46 passed` for its unit tests and `8 passed` for `detect_photos`. `nonogram-cli` reports `3 passed` for `detect` and `5 passed` for `solve_clues`.

- [ ] **Step 5: Confirm that only the stripped fixture photos are tracked**

Run: `git ls-files '*.jpg' '*.jpeg' '*.png'`
Expected: exactly the six files under `fixtures/photos/`. If `exiftool -a -gps:all fixtures/photos/*.jpg` prints any GPS tag, go back to Task 1, Step 2.

- [ ] **Step 6: Commit**

```bash
git add docs/superpowers/specs/2026-11-16-nonogram-photo-solver-design.md
git commit -m "docs: record what Plan 2 found in the spec"
```

---

Plan 2 is complete when Task 17's checks pass. Plan 3 builds the clue reader on `crop_clue_cells()` and the clue fixtures.
