# Next hint: design

**Status:** Agreed with the owner on 2026-12-21. It extends the Android app in `2026-12-15-hints-and-android-app-design.md`.

## Why

A hint shows one cell. To get the step after it, the owner has to mark the cell on paper and take a new photo. **Next hint** gives the next step from the same photo, as if the owner had followed every hint so far, so one photo can walk them through several moves.

## What the owner sees

When the result is a hint, the result screen gets a **Next hint** button above **Take another photo**. Each tap:

- Treats every hint so far as done: a fill hint as a filled cell, a dot hint as a dotted cell.
- Picks the next step from the page in the photo plus those cells, with the same rules as the first hint.
- Redraws the overlay. The earlier hints are drawn in a fainter blue, and the new hint is drawn as a first hint is. The caption is the new hint's caption. As built, no line is tinted: the owner found the tinted row or column confusing, and the caption already names it.

As built, the app follows dot hints on its own: after the first check and after each tap, it keeps asking for the next step while the step is a dot, so every step shown adds a filled cell. The skipped dots stay drawn faintly. This lives in the app only; the facade still returns dot hints.

When the steps reach a solved puzzle, the verdict is `Solved`, the caption reads "Solved." and the button disappears. Only hints get the button: corrections, unreadable clues and puzzles without a single solution don't.

```
┌──────────────────────────┐
│  [photo with hints]      │
│   earlier: faint blue    │
│   newest: blue           │
│                          │
│ Row 4 · 8: every way to  │
│ place these numbers ...  │
│ [      Next hint       ] │
│ [  Take another photo  ] │
└──────────────────────────┘
```

## Goals, non-goals and anti-goals

- **Goal:** each tap feels instant. It runs only `check_page` and the overlay drawing, not detection or the clue reader.
- **Non-goal:** the CLI. `nonogram hint` stays as it is.
- **Non-goal:** undoing a hint or going back a step.
- **Anti-goal:** a hint that rests on a mistake. A page with a mistake gets a correction and no **Next hint**, as today. Hints that build on each other never need correcting, because each one agrees with the solution.

## Approaches

- **A. A page object that remembers the photo (picked).** Checking a photo returns an object that holds the decoded photo, the lattice, the clues, the solution and the marks. A `next_hint` method adds the last hint to the marks and returns a new `PageCheck`. It's fast after the first check, but holds about 36 MB while the result is on screen, and it needs a BoltFFI class.
- **B. Check the photo again with the followed hints.** `check_photo` takes the list of followed hints, and the app keeps the photo's bytes. It's stateless and simple, but each tap costs the full check of about 1.4 s.
- **C. Compute the whole chain up front.** Dropped: it needs one overlay JPEG per step, or hint drawing duplicated in Kotlin.

The owner picked A, because instant taps make walking through several steps pleasant. B is the fallback if BoltFFI classes turn out to be awkward.

## Constraints

- The facade keeps `check_photo` for the CLI, and it behaves as today.
- `nonogram-ffi` exports the page object as a BoltFFI class. Check first that BoltFFI 0.32.1 carries a class with a constructor that can fail and a method that returns `PageCheck`.
- The app drops the page object when it leaves the result screen.

## Left to the builder

- Type and method names.
- The fainter blue: its opacity, and whether earlier dots get it too.
- Whether the overlay is redrawn from a clean copy of the upright photo or drawn on top of the previous overlay.
