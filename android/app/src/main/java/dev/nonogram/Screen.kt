package dev.nonogram

import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PhotoError

sealed interface Screen {
    data object Start : Screen
    data object Working : Screen
    class Result(val overlay: ByteArray, val caption: String) : Screen
    data class Error(val message: String) : Screen
}

/** Runs `check` and returns the screen that shows its outcome. */
fun screenFor(check: () -> PageCheck): Screen =
    try {
        val result = check()
        Screen.Result(result.overlay, result.caption)
    } catch (error: PhotoError) {
        Screen.Error(error.message ?: error.toString())
    } catch (error: Exception) {
        Screen.Error("Something went wrong: ${error.message}")
    }
