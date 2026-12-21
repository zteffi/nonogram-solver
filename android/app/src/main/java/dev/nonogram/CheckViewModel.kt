package dev.nonogram

import android.os.SystemClock
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.nonogram.ffi.checkPhoto
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class CheckViewModel : ViewModel() {
    var screen by mutableStateOf<Screen>(Screen.Start)
        private set

    /** Reads the photo with `read` and checks it, off the main thread. */
    fun check(read: () -> ByteArray) {
        screen = Screen.Working
        viewModelScope.launch {
            screen = withContext(Dispatchers.Default) {
                val start = SystemClock.elapsedRealtime()
                screenFor { checkPhoto(read()) }.also {
                    Log.i(TAG, "photo checked in ${SystemClock.elapsedRealtime() - start} ms")
                }
            }
        }
    }

    fun startOver() {
        screen = Screen.Start
    }

    private companion object {
        const val TAG = "Nonogram"
    }
}
