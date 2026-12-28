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
import dev.nonogram.ffi.withoutMetadata
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** A photo to send to the developers, and what the app said about it. */
class ProblemPhoto(val photo: ByteArray, val appSaid: Sentence)

class CheckViewModel(
    private val open: (ByteArray) -> HintSource = ::PageSource,
    private val clean: (ByteArray) -> ByteArray = ::withoutMetadata,
    private val worker: CoroutineDispatcher = Dispatchers.Default,
) : ViewModel() {
    var screen by mutableStateOf<Screen>(Screen.Start)
        private set

    /** True while a next hint or the solution runs. */
    var busy by mutableStateOf(false)
        private set

    /** The photo on screen, as it was read. Null when its metadata couldn't be removed. */
    private var photo by mutableStateOf<ByteArray?>(null)

    val canSend get() = photo != null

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
            var bytes: ByteArray? = null
            var opened: HintSource? = null
            val shown = withContext(worker) {
                native.withLock {
                    timed("photo checked") {
                        screenFor { open(read().also { bytes = it }).also { opened = it }.untilFill() }
                    }
                }
            }
            if (checked == generation) {
                page = opened
                photo = bytes.takeUnless { shown is Screen.Error && !shown.decoded }
                screen = shown
            } else {
                opened?.let(::closeLater)
            }
        }
    }

    /** Follows the hint on screen and shows the next step. Ignored while a step runs. */
    fun nextHint() = step("next hint") { it.untilFill(it.nextHint()) }

    /** Shows the whole solution. Ignored while a step runs. */
    fun solve() = step("solution") { it.solve() }

    /** The photo on screen without its metadata, or null when there's none to send. */
    suspend fun problemPhoto(): ProblemPhoto? {
        val photo = photo ?: return null
        val appSaid = when (val screen = screen) {
            is Screen.Result -> screen.caption
            is Screen.Error -> screen.message
            else -> return null
        }
        return ProblemPhoto(withContext(worker) { clean(photo) }, appSaid)
    }

    private fun step(what: String, take: (HintSource) -> PageCheck) {
        val page = page ?: return
        if (busy) return
        busy = true
        val checked = generation
        viewModelScope.launch {
            val shown = withContext(worker) {
                native.withLock { timed(what) { screenFor { take(page) } } }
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
        photo = null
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
