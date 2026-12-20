package io.github.namecallfilter.gpui

import android.animation.TimeInterpolator
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs
import kotlin.math.exp

class MotionTest {
	@Test
	fun aSpringOfEachDampingStartsAtRestAndMovesAsADampedSpringOfMassOne() {
		for (ratio in RATIOS) {
			assertEquals("ratio $ratio starts where it was", -TARGET, springAt(ratio, 0), 0f)
			// From rest, only the spring's pull has moved it yet: ω² times its distance, times half the time squared.
			val pulled = (OMEGA * OMEGA * TARGET * STEP * STEP / 2e6).toFloat()
			assertEquals("ratio $ratio starts at rest", -TARGET + pulled, springAt(ratio, STEP), 0.01f)
			for (ms in longArrayOf(50, 150, 300)) {
				val before = springAt(ratio, ms - STEP).toDouble()
				val x = springAt(ratio, ms).toDouble()
				val after = springAt(ratio, ms + STEP).toDouble()
				val seconds = STEP / 1000.0
				val speed = (after - before) / (2 * seconds)
				val acceleration = (after - 2 * x + before) / (seconds * seconds)
				val damping = 2 * ratio * OMEGA * speed
				val pull = OMEGA * OMEGA * x
				val scale = abs(acceleration) + abs(damping) + abs(pull)
				assertTrue(
					"ratio $ratio at $ms ms: x'' $acceleration, 2ζωx' $damping, ω²x $pull",
					abs(acceleration + damping + pull) <= 0.02 * scale,
				)
			}
		}
	}

	@Test
	fun aSpringStartedAgainTowardItsTargetKeepsToItsPath() {
		for (ratio in RATIOS) {
			val restarted = motion()
			restarted.start(spring(ratio), floatArrayOf(TARGET), START)
			restarted.advance(START + 150)
			restarted.start(spring(ratio), floatArrayOf(TARGET), START + 150)
			restarted.advance(START + 200)
			restarted.advance(START + 250)
			assertEquals("ratio $ratio", springAt(ratio, 250), restarted.value[0] - TARGET, 1e-3f)
		}
	}

	@Test
	fun aSpringRestsAtItsTargetOnlyOnceItIsNearItAndSlow() {
		// Rests within 0.5 of its target and slower than 5 a second. In its first 400 ms it passes that near, fast, and is
		// that slow far from it, but is never both at once.
		val motion = Motion(1, 0.5f, { 1f }) { QUADRATIC }
		motion.start(spring(0.4f), floatArrayOf(TARGET), START)
		for (ms in 1L..400L) {
			motion.advance(START + ms)
			assertFalse("rests after $ms ms at ${motion.value[0]}", motion.done)
		}
		var ms = 400L
		while (!motion.done) {
			ms += 16
			check(ms < 10_000) { "the spring never rests" }
			motion.advance(START + ms)
		}
		assertEquals(TARGET, motion.value[0], 0f)
	}

	@Test
	fun aTweenMovesEachChannelAlongItsEasingAndEndsAtItsDuration() {
		val motion = motion(channels = 2)
		motion.start(tween(1_000f), floatArrayOf(10f, -4f), START)
		motion.advance(START + 500)
		assertArrayEquals(floatArrayOf(2.5f, -1f), motion.value, 1e-4f)
		assertFalse(motion.done)

		motion.advance(START + 1_000)
		assertArrayEquals(floatArrayOf(10f, -4f), motion.value, 0f)
		assertTrue(motion.done)
	}

	@Test
	fun aSpringThatTakesOverFromATweenStartsAtTheTweensSpeed() {
		val motion = motion()
		motion.start(tween(2_000f), floatArrayOf(TARGET), START)
		// Halfway through its time the tween is at a quarter of the way and moving at 5 a second.
		motion.advance(START + 1_000)
		val at = motion.value[0]
		motion.start(spring(1f), floatArrayOf(at), START + 1_000)
		motion.advance(START + 1_000 + STEP)

		// A critically damped spring that leaves its target at speed v is v t e^(-ω t) from it after t.
		val seconds = STEP / 1000.0
		val expected = (5 * seconds * exp(-OMEGA * seconds)).toFloat()
		assertEquals(expected, motion.value[0] - at, expected * 0.02f)
	}

	@Test
	fun aMotionStartedAgainOnceDoneStartsAtRestAndIsNotDone() {
		val motion = motion()
		motion.start(tween(100f), floatArrayOf(TARGET), START)
		motion.advance(START + 50)
		motion.advance(START + 100)
		motion.start(spring(1f), floatArrayOf(TARGET), START + 100)
		motion.advance(START + 150)
		assertEquals(TARGET, motion.value[0], 0f)

		motion.start(spring(1f), floatArrayOf(2 * TARGET), START + 150)
		motion.advance(START + 150 + STEP)
		assertFalse(motion.done)
	}

	@Test
	fun aMotionIsAtItsTargetOnceTheScaleIsZero() {
		var scale = 1f
		val motion = Motion(1, PRECISION, { scale }) { QUADRATIC }
		motion.start(spring(0.4f), floatArrayOf(TARGET), START)
		motion.advance(START + 100)
		assertFalse(motion.done)

		scale = 0f
		motion.advance(START + 116)
		assertEquals(TARGET, motion.value[0], 0f)
		assertTrue(motion.done)
	}

	@Test
	fun aTweenAndASpringTakeAsManyTimesAsLongAsTheScaleSays() {
		val tween = Motion(1, PRECISION, { 2f }) { QUADRATIC }
		tween.start(tween(1_000f), floatArrayOf(TARGET), START)
		tween.advance(START + 1_000)
		assertEquals("halfway through its time", TARGET / 4, tween.value[0], 1e-4f)
		tween.advance(START + 1_999)
		assertFalse(tween.done)
		tween.advance(START + 2_000)
		assertTrue(tween.done)

		for (ratio in RATIOS) {
			val spring = Motion(1, PRECISION, { 2f }) { QUADRATIC }
			spring.start(spring(ratio), floatArrayOf(TARGET), START)
			spring.advance(START + 300)
			assertEquals("ratio $ratio", springAt(ratio, 150), spring.value[0] - TARGET, 1e-5f)
		}
	}

	@Test
	fun aChangeOfTheScaleTakesEffectFromTheFrameItIsSeenInAndRestartsNothing() {
		var scale = 1f
		val motion = Motion(1, PRECISION, { scale }) { QUADRATIC }
		motion.start(tween(1_000f), floatArrayOf(TARGET), START)
		motion.advance(START + 500)
		assertEquals(TARGET / 4, motion.value[0], 1e-4f)

		scale = 2f
		motion.advance(START + 500)
		assertEquals("where it was", TARGET / 4, motion.value[0], 1e-4f)
		// 500 ms at the real rate and 500 at half of it are three quarters of its time.
		motion.advance(START + 1_000)
		assertEquals(TARGET * 9 / 16, motion.value[0], 1e-4f)
	}

	@Test
	fun aFrameFromBeforeAMotionStartedShowsItWhereItStarted() {
		val motion = motion()
		motion.start(spring(0.4f), floatArrayOf(TARGET), START)
		motion.advance(START - 16)
		assertEquals(0f, motion.value[0], 0f)
	}

	@Test
	fun aCoastSlowsExponentiallyAndRestsWhereItsSpeedRunsOut() {
		val motion = motion()
		motion.velocity[0] = 42f
		motion.coast(1f, -100f, 100f, START)
		// At friction 1 the speed falls by e every 1 / 4.2 s, so a coast from 42 a second goes 10 in all.
		assertEquals(TARGET, motion.target[0], 1e-4f)
		motion.advance(START + 250)
		val falloff = exp(-4.2 * 0.25).toFloat()
		assertEquals(TARGET * (1 - falloff), motion.value[0], 1e-4f)
		assertEquals(42f * falloff, motion.velocity[0], 1e-3f)
		assertFalse(motion.done)

		var ms = 250L
		while (!motion.done) {
			ms += 16
			check(ms < 10_000) { "the coast never rests" }
			motion.advance(START + ms)
		}
		assertEquals(TARGET, motion.value[0], 0f)
		assertEquals(0f, motion.velocity[0], 0f)
	}

	@Test
	fun aCoastStopsAtTheBoundItComesTo() {
		val motion = motion()
		motion.velocity[0] = -84f
		motion.coast(1f, -5f, 100f, START)
		assertEquals(-5f, motion.target[0], 0f)
		// It would go 20 down, and gets 5 down once e^(-4.2 t) is 3/4, at about 68 ms.
		motion.advance(START + 60)
		assertFalse(motion.done)
		motion.advance(START + 80)
		assertTrue(motion.done)
		assertEquals(-5f, motion.value[0], 0f)
	}

	@Test
	fun aCoastOfMoreFrictionGoesLessFarAndStartedAtRestStaysWhereItIs() {
		val motion = motion()
		motion.velocity[0] = 42f
		motion.coast(2f, -100f, 100f, START)
		assertEquals(TARGET / 2, motion.target[0], 1e-4f)

		val resting = motion()
		resting.value[0] = 3f
		resting.coast(1f, -100f, 100f, START)
		resting.advance(START + STEP)
		assertTrue(resting.done)
		assertEquals(3f, resting.value[0], 0f)
	}

	@Test
	fun aTimingStartedAfterACoastStartsAtItsSpeed() {
		val motion = motion()
		motion.velocity[0] = 42f
		motion.coast(1f, -100f, 100f, START)
		motion.advance(START + 100)
		val at = motion.value[0]
		val speed = motion.velocity[0]
		motion.start(spring(1f), floatArrayOf(at), START + 100)
		motion.advance(START + 100 + STEP)

		val seconds = STEP / 1000.0
		val expected = (speed * seconds * exp(-OMEGA * seconds)).toFloat()
		assertEquals(expected, motion.value[0] - at, expected * 0.02f)
	}

	@Test
	fun aTimingMovesUnlessItIsATweenOfNoTimeOrTheScaleIsZero() {
		assertTrue(Motion.moves(tween(300f)) { 1f })
		assertTrue(Motion.moves(spring(0.4f)) { 0.5f })
		assertFalse(Motion.moves(tween(0f)) { 1f })
		assertFalse(Motion.moves(tween(300f)) { 0f })
		assertFalse(Motion.moves(spring(0.4f)) { 0f })
	}

	@Test
	fun aDelayedTimingHoldsTheNumberAtRestUntilItsDelayHasPassedAndThenMovesIt() {
		val motion = motion()
		motion.start(spring(1f), floatArrayOf(TARGET), START)
		motion.advance(START + 100)
		val held = motion.value[0]
		motion.start(tween(100f, delay = 200f), floatArrayOf(0f), START + 100)
		motion.advance(START + 299)
		assertEquals(held, motion.value[0], 0f)
		assertEquals(0f, motion.velocity[0], 0f)
		assertFalse(motion.done)
		motion.advance(START + 350)
		assertTrue("moves once its delay has passed, to ${motion.value[0]}", motion.value[0] < held)
		motion.advance(START + 400)
		assertTrue(motion.done)
		assertEquals(0f, motion.value[0], 0f)
	}

	@Test
	fun aTweenOfNoDurationMovesOnlyAfterADelay() {
		assertFalse(Motion.moves(tween(0f)) { 1f })
		assertTrue(Motion.moves(tween(0f, delay = 100f)) { 1f })
	}

	private fun springAt(ratio: Float, ms: Long): Float {
		val motion = motion()
		motion.start(spring(ratio), floatArrayOf(TARGET), START)
		motion.advance(START + ms)
		return motion.value[0] - TARGET
	}

	private fun motion(channels: Int = 1) = Motion(channels, PRECISION, { 1f }) { QUADRATIC }

	private fun spring(ratio: Float, delay: Float = 0f) =
		Wire.Timing(Wire.TimingKind.SPRING, 0f, 0f, 0f, 0f, 0f, STIFFNESS, ratio, delay)

	private fun tween(duration: Float, delay: Float = 0f) =
		Wire.Timing(Wire.TimingKind.TWEEN, duration, 0f, 0f, 1f, 1f, 0f, 0f, delay)

	companion object {
		// Non-zero start time catches code that assumes t0 = 0.
		private const val START = 1_000L
		private const val STEP = 10L
		private const val TARGET = 10f
		private const val PRECISION = 0.01f
		private const val STIFFNESS = 100f
		private const val OMEGA = 10.0

		// Underdamped, critically damped, overdamped.
		private val RATIOS = floatArrayOf(0.4f, 1f, 2f)

		private val QUADRATIC = TimeInterpolator { it * it }
	}
}
