package dev.nonogram

import dev.nonogram.ffi.Page
import dev.nonogram.ffi.PageCheck

/** A checked photo that gives the step after each hint. */
interface HintSource : AutoCloseable {
    fun current(): PageCheck

    /** Follows the current hint and returns the next step. */
    fun nextHint(): PageCheck

    /** Shows the whole solution, when it's known. */
    fun solve(): PageCheck
}

/** The Rust page behind [HintSource]. Its constructor checks the photo. */
class PageSource(photo: ByteArray) : HintSource {
    private val page = Page(photo)

    override fun current() = page.current()

    override fun nextHint() = page.nextHint()

    override fun solve() = page.solve()

    override fun close() = page.close()
}
