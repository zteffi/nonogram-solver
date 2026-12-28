package dev.nonogram

import dev.nonogram.ffi.GridCell
import dev.nonogram.ffi.HintKind
import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PageVerdict
import dev.nonogram.ffi.PhotoError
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

    /** Gives hint after hint, captioned "hint 1", "hint 2", ... */
    private class FakePage : HintSource {
        var nextHints = 0
        var closes = 0

        private fun hint(n: Int) =
            PageCheck(PageVerdict.Hint(GridCell(0u, n.toUInt()), HintKind.FILL, null), "hint $n", byteArrayOf())

        override fun current() = hint(nextHints + 1)

        override fun nextHint(): PageCheck {
            nextHints += 1
            return current()
        }

        override fun solve() = PageCheck(PageVerdict.Solved, "solution", byteArrayOf())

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

    private fun fill(caption: String) =
        PageCheck(PageVerdict.Hint(GridCell(0u, 0u), HintKind.FILL, null), caption, byteArrayOf())

    private fun dot(caption: String) =
        PageCheck(PageVerdict.Hint(GridCell(0u, 0u), HintKind.DOT, null), caption, byteArrayOf())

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
        assertEquals("hint 1", caption())

        model.nextHint()
        advanceUntilIdle()

        assertEquals("hint 2", caption())
    }

    @Test
    fun next_hint_ignores_taps_while_one_runs() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.nextHint()
        model.nextHint()
        advanceUntilIdle()

        assertEquals(1, page.nextHints)
        assertEquals("hint 2", caption())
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
        val scripted = ScriptedPage(listOf(fill("fill 1"), dot("dot 1"), dot("dot 2"), fill("fill 2")))
        val model = CheckViewModel(open = { scripted }, worker = dispatcher)
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.nextHint()
        advanceUntilIdle()

        assertEquals("fill 2", (model.screen as Screen.Result).caption)
        assertEquals(3, scripted.nextHints)
    }

    @Test
    fun the_first_check_skips_dot_hints() = runTest(dispatcher) {
        val scripted = ScriptedPage(listOf(dot("dot 1"), fill("fill 1")))
        val model = CheckViewModel(open = { scripted }, worker = dispatcher)

        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        assertEquals("fill 1", (model.screen as Screen.Result).caption)
    }

    @Test
    fun skipping_dots_stops_when_the_puzzle_is_solved() = runTest(dispatcher) {
        val solved = PageCheck(PageVerdict.Solved, "Solved.", byteArrayOf())
        val scripted = ScriptedPage(listOf(fill("fill 1"), dot("dot 1"), solved))
        val model = CheckViewModel(open = { scripted }, worker = dispatcher)
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.nextHint()
        advanceUntilIdle()

        val screen = model.screen as Screen.Result
        assertEquals("Solved.", screen.caption)
        assertEquals(false, screen.canGoOn)
    }

    @Test
    fun solve_shows_the_whole_solution() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.solve()
        advanceUntilIdle()

        assertEquals("solution", caption())
        assertFalse(model.busy)
    }

    @Test
    fun solve_is_ignored_while_a_next_hint_runs() = runTest(dispatcher) {
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        model.nextHint()
        model.solve()
        advanceUntilIdle()

        assertEquals("hint 2", caption())
    }

    /** A model whose pages fail to open with `error`, and whose metadata removal negates each byte. */
    private fun failingModel(error: Exception) =
        CheckViewModel(open = { throw error }, clean = ::negated, worker = dispatcher)

    private fun negated(bytes: ByteArray) = ByteArray(bytes.size) { (-bytes[it]).toByte() }

    @Test
    fun a_checked_photo_is_sent_without_its_metadata_and_with_what_the_app_said() = runTest(dispatcher) {
        val unreadable = PageCheck(PageVerdict.Unreadable(emptyList()), "Couldn't read the outlined clues.", byteArrayOf())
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
        assertEquals("Couldn't read the outlined clues.", problem.appSaid)
    }

    @Test
    fun a_photo_without_a_puzzle_can_be_sent() = runTest(dispatcher) {
        val model = failingModel(PhotoError.NoPuzzleFound("no puzzle found"))
        model.check { byteArrayOf(1) }
        advanceUntilIdle()

        assertTrue(model.canSend)
        assertEquals("no puzzle found", model.problemPhoto()!!.appSaid)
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
        model.check { error("couldn't open the photo") }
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
