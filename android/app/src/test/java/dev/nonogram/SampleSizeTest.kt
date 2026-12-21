package dev.nonogram

import org.junit.Assert.assertEquals
import org.junit.Test

class SampleSizeTest {
    @Test
    fun a_photo_within_the_limit_decodes_at_full_size() {
        assertEquals(1, sampleSize(width = 4000, height = 3000))
        assertEquals(1, sampleSize(width = 4096, height = 4096))
    }

    @Test
    fun a_50_megapixel_photo_decodes_at_half_size() {
        assertEquals(2, sampleSize(width = 8160, height = 6120))
    }

    @Test
    fun the_longer_side_decides() {
        assertEquals(2, sampleSize(width = 3000, height = 5000))
        assertEquals(4, sampleSize(width = 9000, height = 1000))
    }
}
