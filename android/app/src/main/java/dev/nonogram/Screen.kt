package dev.nonogram

import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PageVerdict
import dev.nonogram.ffi.PhotoError
import java.io.IOException

sealed interface Screen {
    data object Start : Screen
    data object Working : Screen
    /**
     * `canGoOn` is true when the verdict is a hint, which Next hint can follow.
     * `canSolve` is true when the solution is known and not all on the page.
     */
    class Result(
        val overlay: ByteArray,
        val caption: Sentence,
        val canGoOn: Boolean,
        val canSolve: Boolean,
    ) : Screen
    /** `decoded` is false when the file isn't a photo the app can read. */
    data class Error(val message: Sentence, val decoded: Boolean = true) : Screen
}

/** Runs `check` and returns the screen that shows its outcome. */
fun screenFor(check: () -> PageCheck): Screen =
    try {
        val result = check()
        val isHint = result.verdict is PageVerdict.Hint
        Screen.Result(
            result.overlay,
            result.verdict.sentence(),
            canGoOn = isHint,
            canSolve = isHint || result.verdict is PageVerdict.Correction,
        )
    } catch (error: Exception) {
        Screen.Error(error.sentence(), decoded = error !is PhotoError.ImageDecode && error !is IOException)
    }
