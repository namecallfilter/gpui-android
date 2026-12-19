package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SvgNodeViewTest {
	@Test
	fun scaledMaskHeightPreservesAspectRatioAndRejectsInvalidInputs() {
		assertEquals(4, scaledMaskHeight(4f, 2f, 8))
		assertEquals(80, scaledMaskHeight(10f, 20f, 40))
		assertEquals(1, scaledMaskHeight(100f, 1f, 10))
		assertNull(scaledMaskHeight(4f, 2f, 0))
		assertNull(scaledMaskHeight(4f, 2f, -4))
		assertNull(scaledMaskHeight(0f, 2f, 8))
		assertNull(scaledMaskHeight(4f, 0f, 8))
		assertNull(scaledMaskHeight(Float.NaN, 2f, 8))
		assertNull(scaledMaskHeight(4f, 2f, MAX_SVG_MASK_DIMENSION + 1))
		assertNull(scaledMaskHeight(1f, 100_000f, 1000))
	}
}
