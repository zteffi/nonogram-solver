# Solve puzzle and Send photo: design

**Status:** Requested by the owner on 2026-12-28 and built the same day. It extends the Android app in `2026-12-15-hints-and-android-app-design.md`. The owner asked for both buttons and for **Send photo** on the "Couldn't read the outlined clues" screen. The other choices here are Claude's calls.

## Why

- The owner sometimes wants the whole answer, not one step. This reverses the earlier non-goal "Showing the full solution in the app".
- When the app can't read a photo, that photo is what's needed to fix it. The app may go to the Play Store later, so other people should be able to send one.

## What the user sees

- **Solve puzzle** shows on a hint and on a correction, where the solution is known and not all on the page. It tints every filled cell of the solution blue and removes **Next hint**. A cell that the page fills by mistake also gets a red ✕, because the pen can't be told from the solution otherwise.
- **Send photo** shows on every result, since the app can't tell when it misread a mark, and on errors. It opens the email app with the photo attached, along with what the app said, the app version, the phone model and the Android version. Nothing is sent until the user sends the email.
- A file that can't be decoded gets no **Send photo**: its metadata can't be removed.

## Approaches for sending

- **A. The user's email app (picked).** No server, no account and no network permission, and the user sees what they send. It costs one more tap, and the user's address is visible to the developers.
- **B. A server that takes uploads.** One tap, but it needs hosting, protection against abuse, and a policy for keeping other people's photos.
- **C. A GitHub issue.** Dropped: a link can't attach a photo, and most players have no account.

## Privacy

`without_metadata` copies a JPEG without its EXIF, XMP and comments, and stops at the end of the picture, which drops the video in a Pixel Motion Photo. Only the orientation is kept. The pixels stay identical, so the photo fails for the developers the way it failed for the user. The email says that the photo is used to fix problems and to improve and test how the app reads puzzles.
