# Slovak in the app: design

**Status:** Requested by the owner on 2026-12-28 and built the same day. It extends the Android app in `2026-12-15-hints-and-android-app-design.md`. The choices here are Claude's calls.

## What the user sees

- The app is in Slovak on a phone set to Slovak, and in English otherwise.
- On Android 13 and later, the system settings can set the language for this app alone, so the app has no switch of its own.
- Everything is translated: buttons, hints, errors, and the email that **Send photo** opens. The app's name is "Maľované krížovky" in both languages.
- **Something went wrong** ends with a technical detail that stays in English, because it's for the developers.

## How it works

The sentences used to come from Rust. Now Rust returns the facts and Kotlin words them:

- `GridLine` carries the line's clue numbers.
- `PageVerdict::Solution { wrong }` tells the whole solution apart from a solved page, and lists the wrongly filled cells.
- `PhotoError::NoPuzzleFound` carries a `Reason`.

`Sentence` holds a string resource and its arguments, so the view model needs no Android context and a language change rewords what's on screen. The strings are in `res/values/strings.xml` and `res/values-sk/strings.xml`. `./gradlew lintDebug` fails when a translation is missing.

Rust keeps its English `caption`, which the `nonogram` command prints.

## Approaches considered

- **A. Facts from Rust, words from Android resources (picked).** Android chooses the language, and its tools check the translations.
- **B. Pass a language to Rust.** One place for all sentences, but the buttons still need Android resources, so translations would live in two places.
- **C. Match the English captions in Kotlin.** Least code, but any rewording in Rust breaks it silently.
