package io.github.namecallfilter.gpui

import org.junit.Assert.assertArrayEquals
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
		val (positions, colors) = phased(floatArrayOf(0f, 0.5f, 1f), intArrayOf(0, 100, 200), 0.25f)
		assertArrayEquals(floatArrayOf(0f, 0.25f, 0.75f, 0.75f, 1f), positions, 0.0001f)
		assertArrayEquals(intArrayOf(50, 100, 200, 0, 50), colors)
	}

	private fun assertLine(line: FloatArray, angle: Float, width: Float = 120f, height: Float = 60f) =
		assertArrayEquals("$angle degrees in $width by $height", line, gradientLine(angle, width, height), 0.001f)
}
