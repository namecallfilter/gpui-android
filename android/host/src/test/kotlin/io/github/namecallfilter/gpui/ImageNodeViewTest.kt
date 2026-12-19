package io.github.namecallfilter.gpui

import coil3.size.Dimension
import coil3.size.Scale
import coil3.size.Size
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ImageNodeViewTest {
	@Test
	fun definiteSizedViewsDeferUntilLaidOutAndDecodeAtTargetBounds() {
		assertNull(
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.DP,
				styledWidth = 96f,
				styledHeightTag = Wire.LengthTag.DP,
				styledHeight = 96f,
				viewWidth = 0,
				viewHeight = 0,
				density = 2.625f,
				fit = Wire.ObjectFit.COVER,
				hasSourceRect = false,
			),
		)
		assertEquals(
			ImageLoadSpec(Size(252, 252), Scale.FILL),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.DP,
				styledWidth = 96f,
				styledHeightTag = Wire.LengthTag.DP,
				styledHeight = 96f,
				viewWidth = 252,
				viewHeight = 252,
				density = 2.625f,
				fit = Wire.ObjectFit.COVER,
				hasSourceRect = false,
			),
		)
		assertEquals(
			ImageLoadSpec(Size(996, 622), Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.FRACTION,
				styledWidth = 1f,
				styledHeightTag = Wire.LengthTag.FRACTION,
				styledHeight = 1f,
				viewWidth = 996,
				viewHeight = 622,
				density = 2.625f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
			),
		)
	}

	@Test
	fun sourceRectObjectFitNoneAndNaturalAutoSizeUseOriginalResolution() {
		assertEquals(
			ImageLoadSpec(Size.ORIGINAL, Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.DP,
				styledWidth = 40f,
				styledHeightTag = Wire.LengthTag.DP,
				styledHeight = 40f,
				viewWidth = 105,
				viewHeight = 105,
				density = 2.625f,
				fit = Wire.ObjectFit.COVER,
				hasSourceRect = true,
			),
		)
		assertEquals(
			ImageLoadSpec(Size.ORIGINAL, Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.DP,
				styledWidth = 40f,
				styledHeightTag = Wire.LengthTag.DP,
				styledHeight = 40f,
				viewWidth = 105,
				viewHeight = 105,
				density = 2.625f,
				fit = Wire.ObjectFit.NONE,
				hasSourceRect = false,
			),
		)
		assertEquals(
			ImageLoadSpec(Size.ORIGINAL, Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.AUTO,
				styledWidth = 0f,
				styledHeightTag = Wire.LengthTag.AUTO,
				styledHeight = 0f,
				viewWidth = 0,
				viewHeight = 0,
				density = 2.625f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
			),
		)
		assertEquals(
			ImageLoadSpec(Size.ORIGINAL, Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.FRACTION,
				styledWidth = 0.5f,
				styledHeightTag = Wire.LengthTag.AUTO,
				styledHeight = 0f,
				viewWidth = 200,
				viewHeight = 0,
				density = 2.625f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
			),
		)
	}

	@Test
	fun singleDpAxisUsesLargerOfStyledLengthAndLaidOutDimension() {
		assertEquals(
			ImageLoadSpec(Size(Dimension.Pixels(210), Dimension.Undefined), Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.DP,
				styledWidth = 80f,
				styledHeightTag = Wire.LengthTag.AUTO,
				styledHeight = 0f,
				viewWidth = 0,
				viewHeight = 0,
				density = 2.625f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
			),
		)
		assertEquals(
			ImageLoadSpec(Size(Dimension.Pixels(400), Dimension.Undefined), Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.DP,
				styledWidth = 40f,
				styledHeightTag = Wire.LengthTag.AUTO,
				styledHeight = 0f,
				viewWidth = 400,
				viewHeight = 200,
				density = 2.625f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
			),
		)
		assertEquals(
			ImageLoadSpec(Size(Dimension.Undefined, Dimension.Pixels(27)), Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.AUTO,
				styledWidth = 0f,
				styledHeightTag = Wire.LengthTag.DP,
				styledHeight = 10f,
				viewWidth = 0,
				viewHeight = 0,
				density = 2.625f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
			),
		)
	}

	@Test
	fun zoomScaleEnlargesTargetWithoutShrinkingBelowOne() {
		assertEquals(
			ImageLoadSpec(Size(2500, 1500), Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.FRACTION,
				styledWidth = 1f,
				styledHeightTag = Wire.LengthTag.FRACTION,
				styledHeight = 1f,
				viewWidth = 1000,
				viewHeight = 600,
				density = 2.625f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
				scaleX = 2.5f,
				scaleY = 2.5f,
			),
		)
		assertEquals(
			ImageLoadSpec(Size(1000, 600), Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.FRACTION,
				styledWidth = 1f,
				styledHeightTag = Wire.LengthTag.FRACTION,
				styledHeight = 1f,
				viewWidth = 1000,
				viewHeight = 600,
				density = 2.625f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
				scaleX = 0.25f,
				scaleY = -0.5f,
			),
		)
		assertEquals(
			ImageLoadSpec(Size.ORIGINAL, Scale.FIT),
			targetLoadSpec(
				styledWidthTag = Wire.LengthTag.DP,
				styledWidth = 100f,
				styledHeightTag = Wire.LengthTag.DP,
				styledHeight = 100f,
				viewWidth = 200,
				viewHeight = 200,
				density = 2f,
				fit = Wire.ObjectFit.CONTAIN,
				hasSourceRect = false,
				scaleX = Float.POSITIVE_INFINITY,
				scaleY = Float.POSITIVE_INFINITY,
			),
		)
	}

	@Test
	fun reloadsOnlyWhenSampledImageGrowsMateriallyOrNeedsHigherResolution() {
		val small = ImageLoadSpec(Size(200, 200), Scale.FIT)
		val slightlyLarger = ImageLoadSpec(Size(240, 240), Scale.FIT)
		val muchLarger = ImageLoadSpec(Size(300, 200), Scale.FIT)
		val smaller = ImageLoadSpec(Size(100, 100), Scale.FIT)
		val coverSameSize = ImageLoadSpec(Size(200, 200), Scale.FILL)
		val original = ImageLoadSpec(Size.ORIGINAL, Scale.FIT)

		assertFalse(needsReload(small, smaller, fullResolution = false))
		assertFalse(needsReload(small, slightlyLarger, fullResolution = false))
		assertTrue(needsReload(small, muchLarger, fullResolution = false))
		assertTrue(needsReload(small, coverSameSize, fullResolution = false))
		assertTrue(needsReload(small, original, fullResolution = false))
		assertFalse(needsReload(small, muchLarger, fullResolution = true))
		assertFalse(needsReload(small, original, fullResolution = true))
		assertFalse(needsReload(original, muchLarger, fullResolution = false))
	}
}
