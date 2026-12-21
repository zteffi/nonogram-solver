package dev.nonogram

import android.os.SystemClock
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.nonogram.ffi.HintKind
import dev.nonogram.ffi.PageCheck
import dev.nonogram.ffi.PageVerdict
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

class CheckViewModel(
    private val open: (ByteArray) -> HintSource = ::PageSource,
    private val worker: CoroutineDispatcher = Dispatchers.Default,
) : ViewModel() {
    var screen by mutableStateOf<Screen>(Screen.Start)
        private set

    /** True while a next hint runs. */
    var busy by mutableStateOf(false)
        private set

    private var page: HintSource? = null

    /** Bumped whenever the page is dropped, so late results for it are ignored. */
    private var generation = 0

    /** Calls on pages, closing included, run one at a time. */
    private val native = Mutex()

    /** Reads the photo with `read` and checks it, off the main thread. */
    fun check(read: () -> ByteArray) {
        drop()
        val checked = generation
        screen = Screen.Working
        viewModelScope.launch {
            var opened: HintSource? = null
            val shown = withContext(worker) {
                native.withLock {
                    timed("photo checked") { screenFor { open(read()).also { opened = it }.untilFill() } }
                }
            }
            if (checked == generation) {
                page = opened
                screen = shown
            } else {
                opened?.let(::closeLater)
            }
        }
    }

    /** Follows the hint on screen and shows the next step. Ignored while one runs. */
    fun nextHint() {
        val page = page ?: return
        if (busy) return
        busy = true
        val checked = generation
        viewModelScope.launch {
            val shown = withContext(worker) {
                native.withLock { timed("next hint") { screenFor { page.nextHint().let { page.untilFill(it) } } } }
            }
            if (checked == generation) {
                screen = shown
                busy = false
            }
        }
    }

    fun startOver() {
        drop()
        screen = Screen.Start
    }

    override fun onCleared() {
        drop()
    }

    private fun drop() {
        generation += 1
        busy = false
        page?.let(::closeLater)
        page = null
    }

    /** Closes the page once no call on it is running. Outlives viewModelScope, for onCleared. */
    private fun closeLater(page: HintSource) {
        CoroutineScope(worker).launch { native.withLock { page.close() } }
    }

    /**
     * Follows dot hints until the step is a fill or no hint at all, so each
     * step shown adds a filled cell. The followed dots stay drawn faintly.
     */
    private fun HintSource.untilFill(start: PageCheck = current()): PageCheck {
        var check = start
        while ((check.verdict as? PageVerdict.Hint)?.kind == HintKind.DOT) {
            check = nextHint()
        }
        return check
    }

    private inline fun <T> timed(what: String, block: () -> T): T {
        val start = SystemClock.elapsedRealtime()
        return block().also { Log.i(TAG, "$what in ${SystemClock.elapsedRealtime() - start} ms") }
    }

    private companion object {
        const val TAG = "Nonogram"
    }
}
