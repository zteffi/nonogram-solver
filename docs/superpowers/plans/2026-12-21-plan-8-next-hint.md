# Next hint Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A **Next hint** button on the app's hint screen that gives the next step from the same photo, as if every hint so far had been followed.

**Architecture:** `nonogram-vision` gets two faint drawing helpers. The `nonogram` facade gets a `Page` that keeps the upright photo, lattice, clues, solution and marks after the first check; `Page::next_hint` marks the current hint as done, runs `check_page` again and redraws. `check_photo` becomes a thin wrapper over `Page`. `nonogram-ffi` exports `Page` as a BoltFFI class, and the app keeps one `Page` per result screen.

**Tech Stack:** Rust 2024 workspace, `image`, BoltFFI 0.32.1; Kotlin, Jetpack Compose.

**Spec:** `docs/superpowers/specs/2026-12-21-next-hint-design.md`. It extends `docs/superpowers/specs/2026-12-15-hints-and-android-app-design.md`.

## Global Constraints

- `check_photo` and `nonogram hint` keep their behavior; every existing test keeps its expected values.
- A hint is followed as: `HintKind::Fill` → `Mark::Filled`, `HintKind::Dot` → `Mark::Dotted`.
- Only a `Hint` verdict can be followed. `next_hint` on any other verdict returns the current check unchanged.
- Earlier hints: fills blended at 25% with blue `RGB(0, 80, 240)`; dots opaque `RGB(140, 175, 250)`. The newest hint is drawn as today: its line tinted, a fill blended at 50%, a dot opaque `RGB(0, 80, 240)`. Only the newest hint's line is tinted.
- Every redraw starts from a clean copy of the upright photo.
- When the steps reach the solution, the verdict is `Solved` and the caption is `Solved.`
- Button label, verbatim: `Next hint`. It shows only for a `Hint` verdict, above `Take another photo`.
- The app closes its `Page` when it leaves the result screen and when the `ViewModel` is cleared.
- Commit straight to `main`. End every commit message with a blank line and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Gradle runs with `JAVA_HOME=~/.local/opt/android-studio/jbr`. After changing `nonogram-ffi`'s types, run `boltffi pack android --release --deny-skipped` in `crates/nonogram-ffi` before `cargo test`: BoltFFI refuses to compile when the bindings are stale.

## Review Focus

1. **A hint that isn't a logical step** (no line) is followed like any other, and the next step still agrees with the solution. Pinned by `following_hints_reaches_the_solution` (Task 2), whose puzzle needs a fallback hint.
2. **Two hints on the same line:** only the newest is tinted, and the earlier cell stays faint. Pinned by `earlier_hints_are_faint_and_only_the_newest_line_is_tinted` (Task 2).
3. **Tapping Next hint twice quickly** follows one hint per completed tap, never the same hint twice. Pinned by `next_hint_ignores_taps_while_one_runs` (Task 4).
4. **Take another photo after several next hints** starts clean: no faint hints from the last page. Pinned by `starting_over_closes_the_page` (Task 4).
5. **Rotating the phone while a next hint runs** keeps the page and the steps so far, since they live in the `ViewModel`. Checked by hand in Task 5.

---

### Task 1: Faint fills and dots

**Files:**
- Modify: `crates/nonogram-vision/src/overlay.rs`, `crates/nonogram-vision/src/lib.rs`

**Interfaces:**
- Produces: `pub fn fill_cells_faint(photo: &mut RgbImage, lattice: &Lattice, filled: &[bool])` and `pub fn faint_dot_cell(photo: &mut RgbImage, lattice: &Lattice, row: usize, column: usize)`, both exported from `nonogram_vision`.

- [ ] **Step 1: Write the failing tests** in `overlay.rs`'s `tests`, next to `fills_solved_cells_with_translucent_blue`:

```rust
#[test]
fn fills_earlier_hints_with_faint_blue() {
    let mut photo = canvas();
    fill_cells_faint(&mut photo, &lattice(50.0), &[true, false, false, false]);
    assert_eq!(photo[(85, 85)], Rgb([150, 170, 210]));
    assert_eq!(photo[(135, 85)], Rgb([200, 200, 200]));
}

#[test]
fn dots_an_earlier_hint_in_light_blue() {
    let mut photo = canvas();
    faint_dot_cell(&mut photo, &lattice(50.0), 0, 0);
    assert_eq!(photo[(85, 85)], Rgb([140, 175, 250]));
    assert_eq!(photo[(85, 100)], Rgb([200, 200, 200]));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p nonogram-vision --lib overlay`
Expected: compile error, `fill_cells_faint` and `faint_dot_cell` not found.

- [ ] **Step 3: Implement both.** Share the blend with `fill_cells` through a private helper that takes the blend share (0.5 and 0.25), and the dot with `dot_cell` through one that takes the color. Add a `FAINT_DOT: Rgb<u8> = Rgb([140, 175, 250])` constant. Export both from `lib.rs`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p nonogram-vision --lib overlay`
Expected: all pass, including the existing `fills_solved_cells_with_translucent_blue` and `dots_the_middle_of_a_cell`.

- [ ] **Step 5: Commit** — `feat(vision): draw earlier hints faintly`

### Task 2: `Page` in the facade

**Files:**
- Modify: `crates/nonogram/src/check.rs`, `crates/nonogram/src/lib.rs`
- Test: `crates/nonogram/src/check.rs` (unit), `crates/nonogram/tests/next_hint.rs` (new)

**Interfaces:**
- Consumes: Task 1's `fill_cells_faint`, `faint_dot_cell`.
- Produces, exported from `nonogram`:
  - `pub struct Page` (private fields).
  - `Page::check(photo: &[u8]) -> Result<Page, PhotoError>`
  - `Page::current(&self) -> &PageCheck`
  - `Page::next_hint(&mut self) -> Result<&PageCheck, PhotoError>` (`Err` only when JPEG encoding fails).
  - `Page::into_current(self) -> PageCheck`
  - `check_photo(photo)` is `Page::check(photo).map(Page::into_current)`.

`Page` holds the clean upright `RgbImage`, the `Lattice`, the `Clues`, and, when the outcome was unique with no doubtful clues, the `Solution` and the `Marks` read from the photo. It also holds the followed hints (`Vec<nonogram_core::Hint>`) and the current `PageCheck`.

- [ ] **Step 1: Write the failing unit test** in `check.rs`'s `tests`, for a private `fn follow(marks: &mut Marks, hint: &nonogram_core::Hint)`:

```rust
/// Starting from a blank page, following every hint reaches `Solved`, and every hint agrees with the solution.
#[test]
fn following_hints_reaches_the_solution() {
    // The diagonal from check_page.rs's fallback test: no line proves a cell on a blank page,
    // so the first hint is a fallback with no line.
    let clues = Clues {
        rows: vec![vec![1], vec![1]],
        columns: vec![vec![1], vec![1]],
    };
    let solution = Solution::new(2, 2, vec![true, false, false, true]);
    let mut marks = Marks::blank(2, 2);
    let mut steps = 0;
    loop {
        match check_page(&clues, &solution, &marks) {
            Verdict::Solved => break,
            Verdict::Hint(hint) => {
                assert_eq!(solution.is_filled(hint.row, hint.column), hint.kind == HintKind::Fill);
                follow(&mut marks, &hint);
            }
            other => panic!("{other:?}"),
        }
        steps += 1;
        assert!(steps <= 4, "more steps than cells");
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test -p nonogram --lib following_hints`
Expected: compile error, `follow` not found.

- [ ] **Step 3: Implement `follow`,** using the mapping in Global Constraints.

- [ ] **Step 4: Run it**

Run: `cargo test -p nonogram --lib following_hints`
Expected: PASS.

- [ ] **Step 5: Write the failing photo tests** in `crates/nonogram/tests/next_hint.rs`, with the `partly_solved`, `solution`, `upright`, `pixel_at` and `lattice` helpers copied from `tests/check_photo.rs`:

```rust
#[test]
fn next_hint_follows_the_previous_hint() {
    let name = "booklet-puzzle-03";
    let mut page = Page::check(&partly_solved(name)).unwrap();
    let PageVerdict::Hint { cell: first, .. } = page.current().verdict else { panic!() };
    let next = page.next_hint().unwrap().clone();
    let PageVerdict::Hint { cell, kind, .. } = next.verdict else { panic!("{:?}", next.verdict) };
    assert_ne!(cell, first);
    assert_eq!(solution(name)[cell.row as usize][cell.column as usize], kind == HintKind::Fill);
}

#[test]
fn the_first_check_matches_check_photo() {
    let bytes = partly_solved("booklet-puzzle-03");
    assert_eq!(Page::check(&bytes).unwrap().into_current(), check_photo(&bytes).unwrap());
}

#[test]
fn next_hint_on_a_correction_changes_nothing() {
    let mut page = Page::check(&partly_solved("booklet-puzzle-32-d")).unwrap();
    let before = page.current().clone();
    assert!(matches!(before.verdict, PageVerdict::Correction { .. }));
    assert_eq!(page.next_hint().unwrap(), &before);
}

#[test]
fn earlier_hints_are_faint_and_only_the_newest_line_is_tinted() {
    // On booklet-puzzle-03, step until a hint lands on the same line as the one before it (cap at 30 steps).
    // Then, at the earlier hint's cell center:
    //   a fill: red dropped from the upright photo by more than 15, and by at least 25 less than the newest fill's drop;
    //   a dot: within 40 of RGB(140, 175, 250) per channel.
    // And at the center of a cell on the previous hint's line that is on neither the newest line nor any hint,
    // the pixel is within 12 per channel of the upright photo's.
}
```

Write the last test's body from its comment, with `pixel_at(&lattice.grid_cell(..))` as in `check_photo.rs`.

- [ ] **Step 6: Run them to see them fail**

Run: `cargo test -p nonogram --release --test next_hint`
Expected: compile error, `Page` not found.

- [ ] **Step 7: Implement `Page`.** Move `check_photo`'s body into `Page::check`. Draw through one private method that takes the verdict and the followed hints and returns the overlay JPEG: start from a clone of the clean photo, draw every followed hint faintly, then the verdict as `check_photo` does today. `next_hint` returns the current check when the verdict isn't `Hint`. Otherwise it pushes the hint, calls `follow`, runs `check_page`, and redraws. Captions come from the existing `caption`.

- [ ] **Step 8: Run the facade's tests**

Run: `cargo test -p nonogram --release`
Expected: all pass, including every test in `tests/check_photo.rs` unchanged.

- [ ] **Step 9: Commit** — `feat: follow a hint and give the next one`

### Task 3: Export `Page` through BoltFFI

**Files:**
- Modify: `crates/nonogram-ffi/src/lib.rs`
- Test: `crates/nonogram-ffi/tests/check_photo.rs`

**Interfaces:**
- Consumes: Task 2's `nonogram::Page`.
- Produces, in Kotlin package `dev.nonogram.ffi`: class `Page` with a constructor `Page(photo: ByteArray)` that throws `PhotoError`, `fun current(): PageCheck`, `fun nextHint(): PageCheck` that throws `PhotoError`, and `close()`.

- [ ] **Step 1: Write the failing test** in `tests/check_photo.rs`:

```rust
#[test]
fn a_page_gives_the_facades_checks() {
    let bytes = partly_solved("booklet-puzzle-03");
    let mut expected = nonogram::Page::check(&bytes).unwrap();
    let mut page = Page::new(bytes).expect("checks the photo");

    assert_eq!(page.current().verdict, PageVerdict::from(expected.current().verdict.clone()));
    let next = page.next_hint().expect("next hint");
    assert_eq!(next.verdict, PageVerdict::from(expected.next_hint().unwrap().verdict.clone()));
    assert_eq!(next.overlay, expected.current().overlay);
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test -p nonogram-ffi --test check_photo`
Expected: compile error, `Page` not found in `nonogram_ffi`.

- [ ] **Step 3: Implement `#[export] pub struct Page { inner: nonogram::Page }` and `#[export] impl Page`** with `new(photo: Vec<u8>) -> Result<Page, PhotoError>`, `current(&self) -> PageCheck` and `next_hint(&mut self) -> Result<PageCheck, PhotoError>`. Wrap the `new` and `next_hint` bodies in `guarded`, and add a `From<nonogram::PageCheck> for PageCheck` that `check_photo` uses too. Then run `boltffi pack android --release --deny-skipped` and check the generated `NonogramFfi.kt` for the Kotlin API listed under Interfaces.
  - If BoltFFI refuses a fallible constructor, export `#[export] pub fn open_page(photo: Vec<u8>) -> Result<Page, PhotoError>` instead, and record the ruling.
  - If it refuses `&mut self`, keep `inner` in a `std::sync::Mutex`, and record the ruling.

- [ ] **Step 4: Run the crate's tests**

Run: `cargo test -p nonogram-ffi`
Expected: all pass.

- [ ] **Step 5: Commit** — `feat(ffi): export Page for next hints`

### Task 4: The Next hint button

**Files:**
- Modify: `android/app/src/main/java/dev/nonogram/Screen.kt`, `CheckViewModel.kt`, `MainActivity.kt`
- Test: `android/app/src/test/java/dev/nonogram/ScreenTest.kt`, `android/app/src/test/java/dev/nonogram/CheckViewModelTest.kt` (new)

**Interfaces:**
- Consumes: Task 3's Kotlin `Page`.
- Produces: `Screen.Result(overlay: ByteArray, caption: String, canGoOn: Boolean)`, where `canGoOn` is true only for a `PageVerdict.Hint`. In `CheckViewModel`: `fun nextHint()` and `startOver()`, which closes the page.

To unit-test the `ViewModel` without the native library, give `CheckViewModel` a constructor parameter `open: (ByteArray) -> HintSource`, defaulting to the real `Page`. `HintSource` is a small interface with `current()`, `nextHint()` and `close()`. Fake it in tests. Add `kotlinx-coroutines-test` 1.11.0 as a `testImplementation` dependency for `Dispatchers.setMain` and `runTest`.

- [ ] **Step 1: Write the failing tests**
  - In `ScreenTest`: `a_hint_offers_a_next_hint`, which asserts `canGoOn` is true for a `Hint`, and `other_verdicts_offer_no_next_hint`, which asserts it's false for `Correction`, `Solved`, `Unreadable` and `NoSingleSolution`.
  - In `CheckViewModelTest`, with a fake `HintSource` that counts calls:
    - `next_hint_shows_the_next_check`: after `check { bytes }` and `nextHint()`, the screen shows the fake's second caption.
    - `next_hint_ignores_taps_while_one_runs`: two `nextHint()` calls before the dispatcher runs call the fake's `nextHint()` once.
    - `starting_over_closes_the_page`: `startOver()` calls `close()` once, and the screen is `Screen.Start`.

- [ ] **Step 2: Run them to see them fail**

Run: `cd android && ./gradlew testDebugUnitTest`
Expected: compile errors for `canGoOn`, `HintSource` and `nextHint`.

- [ ] **Step 3: Implement.**
  - `check` opens the page off the main thread and shows `current()`.
  - `nextHint` keeps the result on screen while it runs and ignores calls while one is in flight.
  - `onCleared` closes the page.
  - In `ResultScreen`, show a `Button` labeled `Next hint` above `Take another photo` when `canGoOn` is true. Disable it while a next hint runs.

- [ ] **Step 4: Run the tests and lint**

Run: `cd android && ./gradlew assembleDebug testDebugUnitTest lintDebug`
Expected: `BUILD SUCCESSFUL`, all unit tests pass, and lint reports no errors.

- [ ] **Step 5: Commit** — `feat(android): add the Next hint button`

### Task 5: On the Pixel

**Files:**
- Modify: `docs/superpowers/specs/2026-12-21-next-hint-design.md`

- [ ] **Step 1: Install and try it.** Run `./gradlew installDebug`. On `booklet-puzzle-03` from the NonogramFixtures album, tap **Next hint** five times. Each step shows a new cell; earlier cells are faint; only the newest line is tinted.
- [ ] **Step 2: Rotate during a next hint.** The steps so far survive.
- [ ] **Step 3: Time it.** Log each `nextHint` duration from `CheckViewModel`, as `check` does. Read it with `adb logcat -d -s Nonogram:I`.
- [ ] **Step 4: Record** the timings and anything that differed from the design under an "As built" heading in the design doc.
- [ ] **Step 5: Commit** — `docs: record the next hint on the Pixel`
