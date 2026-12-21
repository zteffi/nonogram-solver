package dev.nonogram

import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PageVerdict
import dev.nonogram.ffi.PhotoError

sealed interface Screen {
    data object Start : Screen
    data object Working : Screen
    /** `canGoOn` is true when the verdict is a hint, which Next hint can follow. */
    class Result(val overlay: ByteArray, val caption: String, val canGoOn: Boolean) : Screen
    data class Error(val message: String) : Screen
}

/** Runs `check` and returns the screen that shows its outcome. */
fun screenFor(check: () -> PageCheck): Screen =
    try {
        val result = check()
        Screen.Result(result.overlay, result.caption, result.verdict is PageVerdict.Hint)
    } catch (error: PhotoError) {
        Screen.Error(error.message ?: error.toString())
    } catch (error: Exception) {
        Screen.Error("Something went wrong: ${error.message}")
    }
