package io.github.namecallfilter.gpui

import kotlin.math.hypot
import kotlin.math.sqrt
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class GradientsTest {
	@Test
	fun aGradientAlongASideSpansTheBoxFromThatSideToTheOther() {
		assertLine(floatArrayOf(60f, 60f, 60f, 0f), 0f)
		assertLine(floatArrayOf(0f, 30f, 120f, 30f), 90f)
		assertLine(floatArrayOf(60f, 0f, 60f, 60f), 180f)
		assertLine(floatArrayOf(120f, 30f, 0f, 30f), 270f)
		assertLine(floatArrayOf(0f, 30f, 120f, 30f), 450f)
	}

	@Test
	fun aGradientTowardACornerIsTurnedAsItsBoxIsStretched() {
		assertLine(floatArrayOf(6.334f, 56.833f, 113.666f, 3.167f), 45f)
		assertLine(floatArrayOf(56.833f, 6.334f, 3.167f, 113.666f), 225f, width = 60f, height = 120f)
	}

	@Test
	fun aRepeatThatStartsPartWayThroughItsStopsHasTheColorThereAtBothEndsAndBreaksWhereTheStopsStartAgain() {
		val (positions, colors) = phased(floatArrayOf(0f, 0.5f, 1f), intArrayOf(gray(0), gray(100), gray(200)), 0.25f)
		assertArrayEquals(floatArrayOf(0f, 0.25f, 0.75f, 0.75f, 1f), positions, 0.0001f)
		assertArrayEquals(intArrayOf(gray(50), gray(100), gray(200), gray(0), gray(50)), colors)
	}

	@Test
	fun aColorHalfwayFromClearToBlueIsBlueAtHalfItsAlpha() {
		assertEquals(0x800000ff.toInt(), mix(0, 0xff0000ff.toInt(), 0.5f))
		assertEquals(0, mix(0, 0x000000ff, 0.5f))
	}

	private fun gray(level: Int) = 0xff000000.toInt() or level * 0x010101

	@Test
	fun radialRadiiScaleBoxCircleAndEllipseOnWideRuns() {
		assertRadii(
			floatArrayOf(20f, 20f),
			width = 120f,
			height = 20f,
			centerX = 0.5f,
			centerY = 0.5f,
			radius = 1f,
			shape = Wire.RadialShape.CIRCLE,
			size = Wire.RadialSize.BOX,
		)
		assertRadii(
			floatArrayOf(60f, 10f),
			width = 120f,
			height = 20f,
			centerX = 0.5f,
			centerY = 0.5f,
			radius = 0.5f,
			shape = Wire.RadialShape.ELLIPSE,
			size = Wire.RadialSize.BOX,
		)
	}

	@Test
	fun radialRadiiFarthestCornerCoversWideRunsAndOffCenterOrigins() {
		val centeredCircle = hypot(60f, 10f)
		assertRadii(
			floatArrayOf(centeredCircle, centeredCircle),
			width = 120f,
			height = 20f,
			centerX = 0.5f,
			centerY = 0.5f,
			radius = 1f,
			shape = Wire.RadialShape.CIRCLE,
			size = Wire.RadialSize.FARTHEST_CORNER,
		)

		val offCenterCircle = hypot(90f, 15f)
		assertRadii(
			floatArrayOf(offCenterCircle, offCenterCircle),
			width = 120f,
			height = 20f,
			centerX = 0.25f,
			centerY = 0.25f,
			radius = 1f,
			shape = Wire.RadialShape.CIRCLE,
			size = Wire.RadialSize.FARTHEST_CORNER,
		)

		val sqrt2 = sqrt(2.0).toFloat()
		val centeredEllipse = radialRadii(
			width = 120f,
			height = 20f,
			centerX = 0.5f,
			centerY = 0.5f,
			radius = 1f,
			shape = Wire.RadialShape.ELLIPSE,
			size = Wire.RadialSize.FARTHEST_CORNER,
		)
		assertArrayEquals(floatArrayOf(60f * sqrt2, 10f * sqrt2), centeredEllipse, 0.001f)
		// Every corner of a centered box lies exactly on the unit farthest-corner ellipse.
		assertEquals(1f, hypot(60f / centeredEllipse[0], 10f / centeredEllipse[1]), 0.0001f)

		val offCenterEllipse = radialRadii(
			width = 120f,
			height = 20f,
			centerX = 0.25f,
			centerY = 0.75f,
			radius = 1f,
			shape = Wire.RadialShape.ELLIPSE,
			size = Wire.RadialSize.FARTHEST_CORNER,
		)
		assertArrayEquals(floatArrayOf(90f * sqrt2, 15f * sqrt2), offCenterEllipse, 0.001f)
		// Farthest corner (120, 0) lies on the unit ellipse, with aspect ratio matching dx/dy.
		assertEquals(1f, hypot(90f / offCenterEllipse[0], 15f / offCenterEllipse[1]), 0.0001f)
		assertEquals(90f / 15f, offCenterEllipse[0] / offCenterEllipse[1], 0.001f)

		// On a centered square, circle and ellipse farthest-corner produce identical radii.
		val squareCircle = radialRadii(100f, 100f, 0.5f, 0.5f, 1f, Wire.RadialShape.CIRCLE, Wire.RadialSize.FARTHEST_CORNER)
		val squareEllipse = radialRadii(100f, 100f, 0.5f, 0.5f, 1f, Wire.RadialShape.ELLIPSE, Wire.RadialSize.FARTHEST_CORNER)
		assertArrayEquals(squareCircle, squareEllipse, 0.001f)

		// Radius scales farthest-corner extents proportionally.
		assertRadii(
			floatArrayOf(offCenterCircle * 0.5f, offCenterCircle * 0.5f),
			width = 120f,
			height = 20f,
			centerX = 0.25f,
			centerY = 0.25f,
			radius = 0.5f,
			shape = Wire.RadialShape.CIRCLE,
			size = Wire.RadialSize.FARTHEST_CORNER,
		)
	}

	private fun assertLine(line: FloatArray, angle: Float, width: Float = 120f, height: Float = 60f) =
		assertArrayEquals("$angle degrees in $width by $height", line, gradientLine(angle, width, height), 0.001f)

	private fun assertRadii(
		expected: FloatArray,
		width: Float,
		height: Float,
		centerX: Float,
		centerY: Float,
		radius: Float,
		shape: Int,
		size: Int,
	) = assertArrayEquals(expected, radialRadii(width, height, centerX, centerY, radius, shape, size), 0.001f)
}
