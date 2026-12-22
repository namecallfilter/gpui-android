package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Test

class DashedBorderTest {
	@Test
	fun anEdgeStartsAndEndsWithADashAndItsGapsAreMadeLongerToFit() {
		assertDashes(5f, fromEndToEnd = true, 0f, 13f / 12, 26f / 12, 39f / 12, 52f / 12)
	}

	@Test
	fun aShortEdgeHasADashAtEachEndWithAShorterGap() {
		assertDashes(1.5f, fromEndToEnd = true, 0f, 1.5f - 2f / 3)
	}

	@Test
	fun aWholeBoxHasAWholeNumberOfDashesAndGapsAroundIt() {
		assertDashes(4.5f, fromEndToEnd = false, 0f, 1.125f, 2.25f, 3.375f)
	}

	@Test
	fun aLineTooShortForAGapIsOneDash() {
		for ((length, fromEndToEnd) in listOf(1.2f to true, 0.9f to false)) {
			val dashes = mutableListOf<Pair<Float, Float>>()
			forEachDash(length, fromEndToEnd) { from, to -> dashes += from to to }
			assertEquals(listOf(0f to length), dashes)
		}
	}

	private fun assertDashes(length: Float, fromEndToEnd: Boolean, vararg starts: Float) {
		val dashes = mutableListOf<Pair<Float, Float>>()
		forEachDash(length, fromEndToEnd) { from, to -> dashes += from to to }
		assertEquals("$dashes", starts.size, dashes.size)
		for ((dash, start) in dashes.zip(starts.toList())) {
			assertEquals("$dashes", start, dash.first, 0.0001f)
			assertEquals("$dashes", start + 2f / 3, dash.second, 0.0001f)
		}
	}
}
