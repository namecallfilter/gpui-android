package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.sin

@RunWith(AndroidJUnit4::class)
class LoadingIndicatorsTest {
	@Test
	fun eachIndicatorFillsItsShapeOverItsMiddleAndAContainedOneIsOnACircle() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Loading")
			val indicators = awaitDrawn(CANVASES, MIDDLE)
			val shape = indicators.first().at(MIDDLE, MIDDLE)
			val onContainer = indicators[ROW].at(MIDDLE, MIDDLE)
			assertNotEquals("a contained indicator is in the color of its container's content", shape, onContainer)
			indicators.forEachIndexed { index, indicator ->
				assertEquals("indicator $index", if (index in ROW until 2 * ROW) onContainer else shape, indicator.at(MIDDLE, MIDDLE))
			}
			val (turns, roots) = onActivity(scenario) { activity ->
				val canvases = canvases(activity)
				canvases.take(PROGRESSES.size).map { it.rotation } to listOf(0, ROW).map { Drawn(canvases[it].parent as View) }
			}
			PROGRESSES.zip(turns).forEach { (progress, turned) ->
				assertEquals("the turn at $progress", -180 * progress, turned, 0.01f)
			}
			val circle = indicators.first().ring()
			val burst = indicators[PROGRESSES.size - 1].ring()
			assertTrue("the circle at none of the way covers the ring only at $circle", circle.all { it })
			assertFalse("the soft burst at all of the way covers all of the ring", burst.all { it })
			val (bare, contained) = roots
			assertEquals("past the shape of a bare indicator", Color.TRANSPARENT, bare.at(MIDDLE, 1))
			val container = contained.at(MIDDLE, 1)
			assertNotEquals("past the shape of a contained indicator", Color.TRANSPARENT, container)
			assertNotEquals("past the shape of a contained indicator", onContainer, container)
			assertEquals("outside a contained indicator's circle", Color.TRANSPARENT, contained.at(0, 0))
		}
	}

	@Test
	fun eachIndeterminateIndicatorMorphsAndTurns() = ActivityScenario.launch(GpuiActivity::class.java).use {
		withAnimators(it) {
			choose("Loading")
			awaitDrawn(CANVASES, MIDDLE)
			for (index in listOf(ROW - 1, 2 * ROW - 1)) {
				val steps = HashSet<Float>()
				val turns = HashSet<Float>()
				val shapes = HashSet<List<Boolean>>()
				val deadline = SystemClock.uptimeMillis() + 10_000
				while (steps.size < 2 || turns.size < 2 || shapes.size < 2) {
					check(SystemClock.uptimeMillis() < deadline) {
						"indicator $index is turned to $steps with its morphs and to $turns steadily, in ${shapes.size} shapes"
					}
					val (step, turn, drawn) = now { activity ->
						val canvas = canvases(activity)[index]
						val stepping = canvas.parent as View
						Triple(stepping.rotation, (stepping.parent as View).rotation, Drawn(canvas))
					}
					steps.add(step)
					turns.add(turn)
					shapes.add(drawn.ring())
					SystemClock.sleep(50)
				}
			}
		}
	}

	@Test
	fun aDrivenIndicatorMorphsAndTurnsBackAsAHeldPressMovesItsValueAndBackOnceLetGo() =
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			withAnimators(scenario) {
				choose("Loading")
				awaitDrawn(CANVASES, MIDDLE)
				assertTrue("at rest the indicator is a circle", driven().second.all { it })
				val hold = texts(scenario) { texts -> texts.any { it.text == HOLD } }.first { it.text == HOLD }
				val down = SystemClock.uptimeMillis()
				val turns = HashSet<Float>()
				touch(hold, MotionEvent.ACTION_DOWN, down)
				try {
					await("the held press to turn the indicator half a turn back, through $turns") {
						val (turn, ring) = driven()
						turns.add(turn)
						turn == -180f && !ring.all { it }
					}
				} finally {
					touch(hold, MotionEvent.ACTION_UP, down)
				}
				assertTrue("the indicator turns with each frame of the value: $turns", turns.any { it > -170f && it < -10f })
				await("the indicator to come back to a circle once let go") {
					val (turn, ring) = driven()
					turn == 0f && ring.all { it }
				}
			}
		}

	private fun driven(): Pair<Float, List<Boolean>> = now { activity ->
		val canvas = canvases(activity)[CANVASES - 1]
		(canvas.parent as View).rotation to Drawn(canvas).ring()
	}

	private fun Drawn.ring(): List<Boolean> = RING.map { (x, y) -> Color.alpha(at(x, y)) == 0xff }

	private companion object {
		val PROGRESSES = listOf(0f, 0.5f, 1f)

		val ROW = PROGRESSES.size + 1

		// Two rows of indicators, and the one that holding a press drives.
		val CANVASES = 2 * ROW + 1

		const val HOLD = "Hold to load"

		const val MIDDLE = 24

		val RING = (0 until 24).map { step ->
			val angle = 2 * PI * step / 24
			floor(MIDDLE + 14 * sin(angle)).toInt() to floor(MIDDLE - 14 * cos(angle)).toInt()
		}
	}
}
