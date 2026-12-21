# The Android app Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An Android app on the owner's Pixel that takes or picks a photo, runs `check_photo`, and shows the overlay and caption.

**Spec:** `docs/superpowers/specs/2026-12-15-hints-and-android-app-design.md` ("Android", "Testing").

**Note:** Tasks 3–6 depend on what the BoltFFI spike (Task 2) finds. Their steps get exact types and code after Task 2.

## Global Constraints

- Commit straight to `main`. End every commit message with a blank line and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Only `check_photo` crosses the FFI boundary.
- Generated bindings and `.so` files stay out of git.
- Gradle runs with `JAVA_HOME=~/.local/opt/android-studio/jbr`: the system OpenJDK 25 has no `javac`.
- The tools installed on this machine: Android Studio in `~/.local/opt/android-studio`, the SDK in `~/Android/Sdk` (platforms `android-37.0` and `android-37.2`, build-tools `36.0.0`, NDK `30.0.16248370`), `cargo-ndk` 4.1.2, `boltffi` 0.32.1.

## Task 1: tooling on this machine (human-assisted)
- [x] 1. Owner installs Android Studio and the SDK packages, following the instructions in the conversation. The 32-bit libraries (`zlib.i686 ncurses-libs.i686 bzip2-libs.i686`) are skipped for now; if a build tool fails to start with a missing `.so`, install them then.
- [x] 2. Check: `adb --version`, `sdkmanager --list_installed` shows API 37, build-tools 36 (what the Standard wizard installed), an NDK, and `ANDROID_HOME`/`ANDROID_NDK_HOME` are set in a new shell.
- [x] 3. Install `cargo-ndk`, and check `rustup target list --installed` shows `aarch64-linux-android`.
- [x] 4. Generate the Gradle wrapper (pinned version), so no system Gradle is needed afterward.
- [x] 5. Owner enables USB debugging on the Pixel; `adb devices` lists it.
- [ ] 6. Check: a throwaway "hello" Compose app builds and installs with `adb install`. It isn't committed. Built with Gradle 9.9.4, AGP 9.5.3, Kotlin 2.5.0 and Compose BOM 2026.12.00; the install waits for the Pixel to reconnect.

## Task 2: BoltFFI spike
- [x] 1. In a scratch crate, export an enum with data, an `Option` of a struct, a `Vec<u8>`, a `Vec` of structs, a `u32`, and a `Result` with an error enum.
- [x] 2. Run `boltffi pack android`, and read the generated Kotlin to see what it carries.
- [x] 3. Record the findings in the spec's Android section, then delete the scratch crate.

## Task 3: `crates/nonogram-ffi`
- [x] 1. Define its own FFI types (`PageCheck`, `PageVerdict`, `GridCell`, `GridLine`, `Clue`, `PhotoError`, `Axis`, `HintKind`; no `Ffi` prefix, since Kotlin sees only these), flattened to whatever the spike showed BoltFFI carries, and `From` conversions from the `nonogram` types.
- [x] 2. Export one function, `check_photo(photo: Vec<u8>) -> Result<PageCheck, PhotoError>`; every `PhotoError` variant carries `message`.
- [x] 3. Because only FFI types cross, `Puzzle::lattice()` stays public; `crates/nonogram/tests/check_photo.rs` uses it. This departs from the spec, which I'll update.
- [x] 4. Tests (TDD): conversion of every verdict and error variant, plus one fixture photo through the exported function on the host.
- [x] 5. Optional: build with `--release` and `strip`, and record the `.so` size.

## Task 4: the Gradle project in `android/`
- [x] 1. Kotlin, Jetpack Compose, one activity, `minSdk 29`, `compileSdk` 37.2 (`release(37) { minorApiLevel = 2 }`, which Compose BOM 2026.12.00 needs), `targetSdk 37`, `arm64-v8a` only.
- [x] 2. A Gradle task runs `boltffi pack android` before `preBuild`, and the app's source sets read the bindings and `libnonogram_ffi.so` straight from `crates/nonogram-ffi/dist/android/`, with no copy. Generated files stay out of git.
- [x] 3. Check: `./gradlew assembleDebug` builds from a clean checkout with one command.

## Task 5: the screens
- [x] 1. Start: **Take photo** (camera intent to a temporary `FileProvider` file) and **Pick from gallery** (system photo picker).
- [x] 2. Working: a spinner while `check_photo` runs on `Dispatchers.Default`.
- [x] 3. Result: the overlay with pinch-to-zoom, the caption, and **Take another photo**.
- [x] 4. Error: the `PhotoError` message and **Take another photo**.
- [x] 5. Delete the temporary photo after each check; nothing is saved.
- [x] 6. A JVM unit test maps each verdict to what the result screen shows. No UI tests.

## Task 6: on the Pixel
- [ ] 1. Install the debug build, and run every partly solved fixture photo, shown on a screen or printed.
- [ ] 2. Time photo-to-result with a log line; target about 3 seconds. If slower, check double decoding and building the model per call first.
- [ ] 3. Record results and timings in the spec, and update the README with build and install steps.
