package dev.nonogram

import android.content.res.Resources
import androidx.annotation.StringRes
import dev.nonogram.ffi.Axis
import dev.nonogram.ffi.GridLine
import dev.nonogram.ffi.HintKind
import dev.nonogram.ffi.PageVerdict
import dev.nonogram.ffi.PhotoError
import dev.nonogram.ffi.Reason
import java.io.IOException

/** Something the app says. Its words come from the string resources, so they follow the app's language. */
data class Sentence(@param:StringRes val id: Int, val args: List<Any>) {
    fun text(resources: Resources): String = resources.getString(id, *args.toTypedArray())
}

fun sentence(@StringRes id: Int, vararg args: Any) = Sentence(id, args.toList())

fun PageVerdict.sentence(): Sentence = when (this) {
    is PageVerdict.Correction -> sentence(R.string.correction)
    is PageVerdict.Hint -> line?.let { it.sentence(kind) } ?: sentence(R.string.hint_from_solution)
    is PageVerdict.Solved -> sentence(R.string.solved)
    is PageVerdict.Solution ->
        sentence(if (wrong.isEmpty()) R.string.solution else R.string.solution_with_mistakes)
    is PageVerdict.Unreadable -> sentence(R.string.unreadable)
    is PageVerdict.NoSingleSolution -> sentence(R.string.no_single_solution)
}

/** Why the line fills its cell or leaves it empty. */
private fun GridLine.sentence(kind: HintKind): Sentence {
    val id = when (axis) {
        Axis.ROW -> if (kind == HintKind.FILL) R.string.hint_row_fill else R.string.hint_row_dot
        Axis.COLUMN -> if (kind == HintKind.FILL) R.string.hint_column_fill else R.string.hint_column_dot
    }
    val clues = if (numbers.isEmpty()) "0" else numbers.joinToString(" ")
    return sentence(id, index.toInt() + 1, clues)
}

/** What to say when a check fails with this exception. */
fun Exception.sentence(): Sentence = when (this) {
    is PhotoError.NoPuzzleFound -> sentence(
        when (reason) {
            Reason.NO_GRID -> R.string.no_grid
            Reason.CUT_OFF_AT_EDGE -> R.string.cut_off_at_edge
            Reason.NO_FIVE_CELL_RHYTHM -> R.string.no_five_cell_rhythm
            Reason.NO_CLUE_STRIPS -> R.string.no_clue_strips
            Reason.CORNER_NOT_EMPTY -> R.string.corner_not_empty
        },
    )
    is PhotoError.ImageDecode, is IOException -> sentence(R.string.photo_not_opened)
    else -> sentence(R.string.something_went_wrong, message ?: toString())
}
