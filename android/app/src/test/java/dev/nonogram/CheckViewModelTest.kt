package dev.nonogram

import dev.nonogram.ffi.Axis
import dev.nonogram.ffi.GridCell
import dev.nonogram.ffi.GridLine
import dev.nonogram.ffi.HintKind
import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PageVerdict
import dev.nonogram.ffi.PhotoError
import dev.nonogram.ffi.Reason
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class CheckViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    /** Gives hint after hint: a fill proved by row 1, then by row 2, ... */
    private inner class FakePage : HintSource {
        var nextHints = 0
        var closes = 0

        override fun current() = fill(nextHints + 1)

        override fun nextHint(): PageCheck {
            nextHints += 1
            return current()
        }

        override fun solve() = PageCheck(PageVerdict.Solution(emptyList()), "", byteArrayOf())

        override fun close() {
            closes += 1
        }
    }

    /** Plays back `steps`: `current()` is the step reached, and `nextHint()` moves to the next one. */
    private class ScriptedPage(private val steps: List<PageCheck>) : HintSource {
        var nextHints = 0

        override fun current() = steps[nextHints]

        override fun nextHint(): PageCheck {
            nextHints += 1
            return current()
        }

        override fun solve() = error("not solved in these tests")

        override fun close() {}
    }

    private fun hint(kind: HintKind, row: Int) =
        PageCheck(
            PageVerdict.Hint(GridCell(0u, 0u), kind, GridLine(Axis.ROW, (row - 1).toUInt(), uintArrayOf(1u))),
            "",
            byteArrayOf(),
        )

    private fun fill(row: Int) = hint(HintKind.FILL, row)

    private fun dot(row: Int) = hint(HintKind.DOT, row)

    /** The caption of `fill(row)`. */
    private fun fillCaption(row: Int) = sentence(R.string.hint_row_fill, row, "1")

    private val page = FakePage()
    private val model = CheckViewModel(open = { page }, worker = dispatcher)

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun caption() = (model.screen as Screen.Result).caption

    @Test
    fun next_hint_shows_the_next_check() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()
        assertEquals(fillCaption(1), caption())

        model.nextHint()
        advanceUntilIdle()

        assertEquals(fillCaption(2), caption())
    }

    @Test
    fun next_hint_ignores_taps_while_one_runs() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.nextHint()
        model.nextHint()
        advanceUntilIdle()

        assertEquals(1, page.nextHints)
        assertEquals(fillCaption(2), caption())
    }

    @Test
    fun starting_over_closes_the_page() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.startOver()
        advanceUntilIdle()

        assertEquals(1, page.closes)
        assertEquals(Screen.Start, model.screen)
    }

    @Test
    fun next_hint_skips_dot_hints_until_a_fill() = runTest(dispatcher) {
        val scripted = ScriptedPage(listOf(fill(1), dot(2), dot(3), fill(4)))
        val model = CheckViewModel(open = { scripted }, worker = dispatcher)
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.nextHint()
        advanceUntilIdle()

        assertEquals(fillCaption(4), (model.screen as Screen.Result).caption)
        assertEquals(3, scripted.nextHints)
    }

    @Test
    fun the_first_check_skips_dot_hints() = runTest(dispatcher) {
        val scripted = ScriptedPage(listOf(dot(1), fill(2)))
        val model = CheckViewModel(open = { scripted }, worker = dispatcher)

        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        assertEquals(fillCaption(2), (model.screen as Screen.Result).caption)
    }

    @Test
    fun skipping_dots_stops_when_the_puzzle_is_solved() = runTest(dispatcher) {
        val solved = PageCheck(PageVerdict.Solved, "", byteArrayOf())
        val scripted = ScriptedPage(listOf(fill(1), dot(2), solved))
        val model = CheckViewModel(open = { scripted }, worker = dispatcher)
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.nextHint()
        advanceUntilIdle()

        val screen = model.screen as Screen.Result
        assertEquals(sentence(R.string.solved), screen.caption)
        assertEquals(false, screen.canGoOn)
    }

    @Test
    fun solve_shows_the_whole_solution() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.solve()
        advanceUntilIdle()

        assertEquals(sentence(R.string.solution), caption())
        assertFalse(model.busy)
    }

    @Test
    fun solve_is_ignored_while_a_next_hint_runs() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.nextHint()
        model.solve()
        advanceUntilIdle()

        assertEquals(fillCaption(2), caption())
    }

    /** A model whose pages fail to open with `error`, and whose metadata removal negates each byte. */
    private fun failingModel(error: Exception) =
        CheckViewModel(open = { throw error }, clean = ::negated, worker = dispatcher)

    private fun negated(bytes: ByteArray) = ByteArray(bytes.size) { (-bytes[it]).toByte() }

    @Test
    fun a_checked_photo_is_sent_without_its_metadata_and_with_what_the_app_said() = runTest(dispatcher) {
        val unreadable = PageCheck(PageVerdict.Unreadable(emptyList()), "", byteArrayOf())
        val model = CheckViewModel(
            open = { ScriptedPage(listOf(unreadable)) },
            clean = ::negated,
            worker = dispatcher,
        )
        model.check { byteArrayOf(1, 2) }
        advanceUntilIdle()

        assertTrue(model.canSend)
        val problem = model.problemPhoto()!!
        assertEquals(listOf<Byte>(-1, -2), problem.photo.toList())
        assertEquals(sentence(R.string.unreadable), problem.appSaid)
    }

    @Test
    fun a_photo_without_a_puzzle_can_be_sent() = runTest(dispatcher) {
        val model = failingModel(PhotoError.NoPuzzleFound(Reason.NO_GRID, ""))
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        assertTrue(model.canSend)
        assertEquals(sentence(R.string.no_grid), model.problemPhoto()!!.appSaid)
    }

    /** Its metadata can't be removed, so it could give away where it was taken. */
    @Test
    fun a_file_that_isnt_a_readable_photo_cant_be_sent() = runTest(dispatcher) {
        val model = failingModel(PhotoError.ImageDecode("can't decode the photo"))
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        assertFalse(model.canSend)
        assertNull(model.problemPhoto())
    }

    @Test
    fun nothing_can_be_sent_when_the_photo_couldnt_be_opened() = runTest(dispatcher) {
        model.check { throw IOException("couldn't open the photo") }
        advanceUntilIdle()

        assertFalse(model.canSend)
    }

    @Test
    fun starting_over_forgets_the_photo() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.startOver()

        assertFalse(model.canSend)
    }
}
