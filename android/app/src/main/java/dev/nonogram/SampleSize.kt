package dev.nonogram

/** The longest side of the overlay bitmap: enough for 8× zoom, and well under Android's bitmap draw limit. */
const val MAX_OVERLAY_SIDE = 4096

/** The smallest power-of-two `inSampleSize` that fits both sides within [MAX_OVERLAY_SIDE]. */
fun sampleSize(width: Int, height: Int): Int {
    var size = 1
    while (maxOf(width, height) / size > MAX_OVERLAY_SIDE) size *= 2
    return size
}
