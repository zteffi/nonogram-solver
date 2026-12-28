package dev.nonogram

import dev.nonogram.ffi.GridCell
import dev.nonogram.ffi.GridLine
import dev.nonogram.ffi.Axis
import dev.nonogram.ffi.HintKind
import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PageVerdict
import dev.nonogram.ffi.PhotoError
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ScreenTest {
    private val overlay = byteArrayOf(1, 2, 3)

    private fun resultFor(verdict: PageVerdict, caption: String): Screen.Result =
        screenFor { PageCheck(verdict, caption, overlay) } as Screen.Result

    @Test
    fun a_hint_shows_the_overlay_and_its_caption() {
        val verdict = PageVerdict.Hint(GridCell(3u, 4u), HintKind.FILL, GridLine(Axis.ROW, 3u))

        val screen = resultFor(verdict, "Row 4 · 8: every way to place these numbers fills this cell.")

        assertArrayEquals(overlay, screen.overlay)
        assertEquals("Row 4 · 8: every way to place these numbers fills this cell.", screen.caption)
    }

    @Test
    fun every_verdict_shows_a_result() {
        val verdicts = listOf(
            PageVerdict.Correction(listOf(GridCell(0u, 1u))),
            PageVerdict.Hint(GridCell(0u, 0u), HintKind.DOT, null),
            PageVerdict.Solved,
            PageVerdict.Unreadable(emptyList()),
            PageVerdict.NoSingleSolution,
        )

        for (verdict in verdicts) {
            assertEquals("caption", resultFor(verdict, "caption").caption)
        }
    }

    @Test
    fun a_hint_offers_a_next_hint() {
        val verdict = PageVerdict.Hint(GridCell(0u, 0u), HintKind.FILL, null)

        assertTrue(resultFor(verdict, "caption").canGoOn)
    }

    @Test
    fun other_verdicts_offer_no_next_hint() {
        val verdicts = listOf(
            PageVerdict.Correction(listOf(GridCell(0u, 1u))),
            PageVerdict.Solved,
            PageVerdict.Unreadable(emptyList()),
            PageVerdict.NoSingleSolution,
        )

        for (verdict in verdicts) {
            assertFalse("$verdict", resultFor(verdict, "caption").canGoOn)
        }
    }

    @Test
    fun a_page_with_a_known_solution_left_to_fill_can_be_solved() {
        val verdicts = listOf(
            PageVerdict.Hint(GridCell(0u, 0u), HintKind.FILL, null),
            PageVerdict.Correction(listOf(GridCell(0u, 1u))),
        )

        for (verdict in verdicts) {
            assertTrue("$verdict", resultFor(verdict, "caption").canSolve)
        }
    }

    @Test
    fun other_verdicts_cant_be_solved() {
        val verdicts = listOf(
            PageVerdict.Solved,
            PageVerdict.Unreadable(emptyList()),
            PageVerdict.NoSingleSolution,
        )

        for (verdict in verdicts) {
            assertFalse("$verdict", resultFor(verdict, "caption").canSolve)
        }
    }

    @Test
    fun no_puzzle_found_shows_the_error_message() {
        val screen = screenFor {
            throw PhotoError.NoPuzzleFound("no puzzle found: nothing in the photo looks like a grid")
        }

        assertEquals(
            Screen.Error("no puzzle found: nothing in the photo looks like a grid"),
            screen,
        )
    }

    @Test
    fun an_unexpected_failure_shows_an_error_too() {
        val screen = screenFor { throw IllegalStateException("null buffer returned") }

        assertEquals(Screen.Error("Something went wrong: null buffer returned"), screen)
    }
}
