package dev.nonogram

import dev.nonogram.ffi.Axis
import dev.nonogram.ffi.GridCell
import dev.nonogram.ffi.GridLine
import dev.nonogram.ffi.HintKind
import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PageVerdict
import dev.nonogram.ffi.PhotoError
import dev.nonogram.ffi.Reason
import java.io.FileNotFoundException
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ScreenTest {
    private val overlay = byteArrayOf(1, 2, 3)
    private val cell = GridCell(3u, 4u)

    /** The Rust caption is English, so no screen may show it. */
    private fun resultFor(verdict: PageVerdict): Screen.Result =
        screenFor { PageCheck(verdict, "English", overlay) } as Screen.Result

    private fun hint(kind: HintKind, axis: Axis, index: Int, vararg numbers: Int) =
        PageVerdict.Hint(cell, kind, GridLine(axis, index.toUInt(), numbers.map(Int::toUInt).toUIntArray()))

    @Test
    fun a_result_shows_the_overlay() {
        assertArrayEquals(overlay, resultFor(PageVerdict.Solved).overlay)
    }

    @Test
    fun a_hint_names_its_line_from_1_and_the_lines_numbers() {
        val captions = mapOf(
            hint(HintKind.FILL, Axis.ROW, 3, 8, 1) to sentence(R.string.hint_row_fill, 4, "8 1"),
            hint(HintKind.FILL, Axis.COLUMN, 0, 12) to sentence(R.string.hint_column_fill, 1, "12"),
            hint(HintKind.DOT, Axis.ROW, 1, 2) to sentence(R.string.hint_row_dot, 2, "2"),
            hint(HintKind.DOT, Axis.COLUMN, 9, 3) to sentence(R.string.hint_column_dot, 10, "3"),
        )

        for ((verdict, caption) in captions) {
            assertEquals(caption, resultFor(verdict).caption)
        }
    }

    @Test
    fun a_line_with_no_filled_cells_shows_0() {
        assertEquals(
            sentence(R.string.hint_row_dot, 3, "0"),
            resultFor(hint(HintKind.DOT, Axis.ROW, 2)).caption,
        )
    }

    @Test
    fun every_other_verdict_has_its_own_caption() {
        val captions = mapOf(
            PageVerdict.Correction(listOf(cell)) to R.string.correction,
            PageVerdict.Hint(cell, HintKind.FILL, null) to R.string.hint_from_solution,
            PageVerdict.Solved to R.string.solved,
            PageVerdict.Solution(emptyList()) to R.string.solution,
            PageVerdict.Solution(listOf(cell)) to R.string.solution_with_mistakes,
            PageVerdict.Unreadable(emptyList()) to R.string.unreadable,
            PageVerdict.NoSingleSolution to R.string.no_single_solution,
        )

        for ((verdict, caption) in captions) {
            assertEquals("$verdict", sentence(caption), resultFor(verdict).caption)
        }
    }

    @Test
    fun only_a_hint_offers_a_next_hint() {
        assertTrue(resultFor(PageVerdict.Hint(cell, HintKind.FILL, null)).canGoOn)

        val others = listOf(
            PageVerdict.Correction(listOf(cell)),
            PageVerdict.Solved,
            PageVerdict.Solution(emptyList()),
            PageVerdict.Unreadable(emptyList()),
            PageVerdict.NoSingleSolution,
        )
        for (verdict in others) {
            assertFalse("$verdict", resultFor(verdict).canGoOn)
        }
    }

    @Test
    fun a_page_with_a_known_solution_left_to_fill_can_be_solved() {
        val verdicts = listOf(
            PageVerdict.Hint(cell, HintKind.FILL, null),
            PageVerdict.Correction(listOf(cell)),
        )

        for (verdict in verdicts) {
            assertTrue("$verdict", resultFor(verdict).canSolve)
        }
    }

    @Test
    fun other_verdicts_cant_be_solved() {
        val verdicts = listOf(
            PageVerdict.Solved,
            PageVerdict.Solution(emptyList()),
            PageVerdict.Unreadable(emptyList()),
            PageVerdict.NoSingleSolution,
        )

        for (verdict in verdicts) {
            assertFalse("$verdict", resultFor(verdict).canSolve)
        }
    }

    @Test
    fun no_puzzle_found_says_why() {
        val messages = mapOf(
            Reason.NO_GRID to R.string.no_grid,
            Reason.CUT_OFF_AT_EDGE to R.string.cut_off_at_edge,
            Reason.NO_FIVE_CELL_RHYTHM to R.string.no_five_cell_rhythm,
            Reason.NO_CLUE_STRIPS to R.string.no_clue_strips,
            Reason.CORNER_NOT_EMPTY to R.string.corner_not_empty,
        )

        assertEquals(Reason.entries.toSet(), messages.keys)
        for ((reason, message) in messages) {
            val screen = screenFor { throw PhotoError.NoPuzzleFound(reason, "English") }
            assertEquals(Screen.Error(sentence(message)), screen)
        }
    }

    @Test
    fun a_photo_that_cant_be_read_shows_an_error() {
        val failures = listOf(PhotoError.ImageDecode("English"), FileNotFoundException("gone"))

        for (failure in failures) {
            val screen = screenFor { throw failure }
            assertEquals(Screen.Error(sentence(R.string.photo_not_opened), decoded = false), screen)
        }
    }

    @Test
    fun an_unexpected_failure_shows_an_error_with_its_details() {
        val failures = listOf(
            IllegalStateException("null buffer returned"),
            PhotoError.Internal("null buffer returned"),
        )

        for (failure in failures) {
            val screen = screenFor { throw failure }
            assertEquals(Screen.Error(sentence(R.string.something_went_wrong, "null buffer returned")), screen)
        }
    }
}
