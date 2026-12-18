package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LoadingIndicatorTest {
	@Test
	fun aSpinStartsWithTheSoftBurstTurnedAsFarAsThePullLeftIt() {
		val spin = Spin(0f, pulled = 1.3f)

		assertEquals(0, spin.shape)
		assertEquals(0f, spin.progress, 0f)
		assertTurned(-180 * 1.3f, spin.degrees)
	}

	@Test
	fun eachStepMorphsIntoTheNextShapeAndTurnsAQuarterTurnOnASpringThatOvershootsAndSettlesWithin300Ms() {
		for (step in 0 until 14) {
			val start = 650f * step
			val begun = Spin(start, pulled = 0f)
			assertEquals("step $step morphs from shape ${step % 7}", step % 7, begun.shape)
			assertEquals(0f, begun.progress, 0f)

			assertTrue("the spring overshoots in step $step", Spin(start + 280, pulled = 0f).progress > 1.09f)

			for (into in listOf(300f, 649f)) {
				val ended = Spin(start + into, pulled = 0f)
				assertEquals(step % 7, ended.shape)
				assertEquals("step $step has morphed into the next shape $into ms in", 1f, ended.progress, 0f)
				assertTurned(begun.degrees + 90 + 360 * into / 4666, ended.degrees)
			}
		}
	}

	private fun assertTurned(expected: Float, actual: Float) = assertEquals(0f, ((actual - expected) % 360 + 540) % 360 - 180, 0.01f)
}
