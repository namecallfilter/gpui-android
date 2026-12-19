package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SvgNodeViewTest {
	@Test
	fun anSvgWithNoFitIsAsWideAsTheNodeInTheMiddleOfItsHeight() {
		assertEquals(SvgPlacement(0f, -2f, 8f, 4f), placeSvg(null, 4f, 2f, 8, 0, 2f))
		assertEquals(SvgPlacement(0f, -20f, 40f, 80f), placeSvg(null, 10f, 20f, 40, 40, 2f))
	}

	@Test
	fun anSvgIsFittedAsAnImageIs() {
		val place = { fit: Int -> placeSvg(fit, 20f, 10f, 100, 100, 2f) }
		assertEquals(SvgPlacement(0f, 0f, 100f, 100f), place(Wire.ObjectFit.FILL))
		assertEquals(SvgPlacement(0f, 25f, 100f, 50f), place(Wire.ObjectFit.CONTAIN))
		assertEquals(SvgPlacement(-50f, 0f, 200f, 100f), place(Wire.ObjectFit.COVER))
		assertEquals(SvgPlacement(30f, 40f, 40f, 20f), place(Wire.ObjectFit.SCALE_DOWN))
		assertEquals(SvgPlacement(0f, 0f, 40f, 20f), place(Wire.ObjectFit.NONE))
	}

	@Test
	fun anSvgOrANodeWithNoSizeIsPlacedNowhere() {
		assertNull(placeSvg(null, 4f, 2f, 0, 8, 1f))
		assertNull(placeSvg(Wire.ObjectFit.CONTAIN, 0f, 2f, 8, 8, 1f))
		assertNull(placeSvg(null, 4f, Float.NaN, 8, 8, 1f))
	}

	@Test
	fun aRasterHasRoomForAtMostFourMegapixels() {
		assertTrue(rasterFits(2048, 2048))
		assertFalse(rasterFits(2048, 2049))
		assertFalse(rasterFits(0, 8))
		assertFalse(rasterFits(MAX_SVG_RASTER_DIMENSION + 1, 1))
	}
}
