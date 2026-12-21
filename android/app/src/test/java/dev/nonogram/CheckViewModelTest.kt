package dev.nonogram

import dev.nonogram.ffi.GridCell
import dev.nonogram.ffi.HintKind
import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PageVerdict
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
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

        override fun close() {
            closes += 1
        }
    }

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
}
