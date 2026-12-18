package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Test

class DrivenValuesTest {
	@Test
	fun aMovementValueAddsUpTheDistancesScrolledWithinItsRange() {
		assertEquals(30f, movedNumber(10f, 20f, 30f, 0f..120f), 0f)
		assertEquals("down again as the content comes back", 90f, movedNumber(120f, -30f, 500f, 0f..120f), 0f)
		assertEquals("up to the end of its range", 120f, movedNumber(110f, 40f, 500f, 0f..120f), 0f)
		assertEquals("down to its start", -8f, movedNumber(-5f, -40f, 500f, -8f..0f), 0f)
	}

	@Test
	fun aMovementValueIsNoFurtherFromItsStartThanTheContentIsWithNoDistanceScrolled() {
		assertEquals("at the content's start", 0f, movedNumber(120f, 0f, 0f, 0f..120f), 0f)
		assertEquals("from a start that is not 0", -8f, movedNumber(0f, 0f, 0f, -8f..0f), 0f)
		assertEquals("part of the way", 30f, movedNumber(120f, 0f, 30f, 0f..120f), 0f)
		assertEquals("content that is still scrolled further", 120f, movedNumber(120f, 0f, 500f, 0f..120f), 0f)
		assertEquals("a list with its first row out of sight", 120f, movedNumber(120f, 0f, Float.MAX_VALUE, 0f..120f), 0f)
		assertEquals("a value less far than the content", 10f, movedNumber(10f, 0f, 30f, 0f..120f), 0f)
	}

	@Test
	fun aMovementRangeThatFollowsAFrameRunsFromZeroToItsLengthEitherWay() {
		assertEquals(0f..56f, movementRangeTo(56f))
		assertEquals("a length below 0", -8f..0f, movementRangeTo(-8f))
	}
}
