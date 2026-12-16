package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.Build
import android.os.SystemClock
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.sin

@RunWith(AndroidJUnit4::class)
class WavyProgressIndicatorsTest {
	@Test
	fun eachLinearIndicatorStrokesItsProgressAsAWaveFromItsLeftAndItsTrackApartFromItToAStop() {
		ActivityScenario.launch(GpuiActivity::class.java).use {
			choose("Wavy progress")
			val indicators = awaitIndicators().take(PROGRESSES.size)
			val track = indicators.first().at(WIDTH / 2, MIDDLE)
			val progress = indicators.last().at(WIDTH / 2, MIDDLE)
			assertNotEquals("the track and the progress are one color", track, progress)
			indicators.zip(PROGRESSES).forEach { (indicator, shown) ->
				val end = (shown * WIDTH).toInt()
				if (shown > 0) assertTrue("the progress of $shown", progress in indicator.column(end / 2))
				if (shown < 1) assertEquals("the track of $shown", track, indicator.at((end + WIDTH) / 2, MIDDLE))
				assertEquals("the stop of $shown", progress, indicator.at(STOP, MIDDLE))
			}
		}
	}

	@Test
	fun eachCircularIndicatorStrokesItsProgressClockwiseFromItsTopAndItsTrackApartFromIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use {
			choose("Wavy progress")
			val indicators = awaitIndicators().drop(PROGRESSES.size + 1).take(PROGRESSES.size)
			val track = indicators.first().on(0.5f)
			val progress = indicators.last().on(0.5f)
			assertNotEquals("the track and the progress are one color", track, progress)
			indicators.zip(PROGRESSES).forEach { (indicator, shown) ->
				if (shown > 0) assertTrue("the progress of $shown", progress in indicator.across(shown / 2))
				if (shown < 1) assertEquals("the track of $shown", track, indicator.on((1 + shown) / 2))
				if (shown > 0 && shown < 1) {
					for (gap in listOf(shown + GAP / 2, 1 - GAP / 2)) {
						assertEquals("the gap at $gap of $shown", Color.TRANSPARENT, indicator.on(gap))
					}
				}
			}
		}
	}

	@Test
	fun theWavesMoveAlongEachIndicatorAndAreFlatAtTheFullProgress() = ActivityScenario.launch(GpuiActivity::class.java).use {
		withAnimators(it) {
			choose("Wavy progress")
			val progress = awaitIndicators()[PROGRESSES.size - 1].at(WIDTH / 2, MIDDLE)
			val linear = HashSet<Int>()
			val circular = HashSet<Int>()
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (!linear.containsAll(listOf(progress, Color.TRANSPARENT)) || !circular.containsAll(listOf(progress, Color.TRANSPARENT))) {
				check(SystemClock.uptimeMillis() < deadline) {
					"the waves show only ${linear.map(Integer::toHexString)} near the top of the linear indicator and " +
						"${circular.map(Integer::toHexString)} inside the circular one"
				}
				val drawn = now { activity -> canvases(activity).map(::Drawn) }
				val (half, full) = drawn[2] to drawn[PROGRESSES.size - 1]
				val (circularHalf, circularFull) = drawn[PROGRESSES.size + 3] to drawn[2 * PROGRESSES.size]
				for (x in 0 until WIDTH) {
					assertEquals("the full line at $x", listOf(Color.TRANSPARENT, Color.TRANSPARENT), full.at(x to EDGE, x to HEIGHT - 1 - EDGE))
				}
				for (step in 0 until 64) {
					assertEquals("the full circle at $step / 64", Color.TRANSPARENT, circularFull.on(step / 64f, INSIDE))
				}
				linear.add(half.at(WIDTH / 4, EDGE))
				circular.add(circularHalf.on(0.25f, INSIDE))
				SystemClock.sleep(50)
			}
		}
	}

	@Test
	fun theIndeterminateIndicatorsMoveTheirWavesOverTheirTracks() = ActivityScenario.launch(GpuiActivity::class.java).use {
		withAnimators(it) {
			choose("Wavy progress")
			val indicators = awaitIndicators()
			val shades = listOf(indicators.first().at(WIDTH / 2, MIDDLE), indicators[PROGRESSES.size - 1].at(WIDTH / 2, MIDDLE))
			val linear = HashSet<Int>()
			val circular = HashSet<Int>()
			val turns = HashSet<Float>()
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (!linear.containsAll(shades) || !circular.containsAll(shades) || turns.size < 2) {
				check(SystemClock.uptimeMillis() < deadline) {
					"the linear indicator shows only ${linear.map(Integer::toHexString)} down its middle, the circular one " +
						"${circular.map(Integer::toHexString)} halfway around and is turned to $turns degrees"
				}
				now { activity ->
					val canvases = canvases(activity)
					linear.addAll(Drawn(canvases[PROGRESSES.size]).column(WIDTH / 2))
					val turning = canvases.last()
					turns.add((turning.parent as View).rotation)
					circular.addAll(Drawn(turning).across(0.5f))
				}
				SystemClock.sleep(50)
			}
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	fun theLinearIndicatorsAreTurnedHalfATurnInAnAppShownFromRightToLeftAndTheCircularOnesAreNot() = inArabic {
		ActivityScenario.launch(GpuiActivity::class.java).use {
			choose("Wavy progress")
			awaitIndicators()
			val turns = now { activity -> canvases(activity).map(View::getRotation) }
			assertEquals(List(PROGRESSES.size + 1) { 180f } + List(PROGRESSES.size + 1) { 0f }, turns)
		}
	}

	@Test
	fun accessibilityServicesAreToldThatTheIndeterminateIndicatorsAreInProgress() {
		ActivityScenario.launch(GpuiActivity::class.java).use {
			choose("Wavy progress")
			awaitIndicators()
			val labels = listOf("Linear", "Linear indeterminate", "Circular", "Circular indeterminate")
			val states = now { activity -> labels.map { stateDescription(described(activity, it).createAccessibilityNodeInfo()) } }
			assertEquals(listOf(null, "In progress", null, "In progress"), states)
		}
	}

	private fun awaitIndicators(): List<Drawn> = awaitDrawn(2 * (PROGRESSES.size + 1)) { it.opaque() != null }

	private fun Drawn.across(fraction: Float): List<Int> = (17..23).map { on(fraction, it.toDouble()) }

	private fun Drawn.column(x: Int): List<Int> = (0 until HEIGHT).map { at(x, it) }

	private fun Drawn.on(fraction: Float, radius: Double = CIRCLE): Int {
		val angle = 2 * PI * fraction
		return at(floor(CENTER + radius * sin(angle)).toInt(), floor(CENTER - radius * cos(angle)).toInt())
	}

	private companion object {
		val PROGRESSES = listOf(0f, 0.25f, 0.5f, 0.75f, 1f)

		const val WIDTH = 240

		const val HEIGHT = 10

		const val MIDDLE = 5

		const val EDGE = 1

		const val STOP = 237

		const val CENTER = 24.0

		// Slightly under 22 dp because Compose fits the Bézier control box inside 44 dp.
		const val CIRCLE = 21.45

		const val INSIDE = 18.0

		val GAP = (8 / (PI * 42.9)).toFloat()
	}
}
