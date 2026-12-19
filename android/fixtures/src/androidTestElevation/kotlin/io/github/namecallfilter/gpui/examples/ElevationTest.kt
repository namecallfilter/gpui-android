package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.SystemClock
import android.view.MotionEvent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.roundToInt

@RunWith(AndroidJUnit4::class)
class ElevationTest {
	@Test
	fun aRaisedBoxCastsAShadowUnderItAndOneThatIsNotRaisedDoesNot() {
		show { scenario ->
			for (label in listOf("Raised", "Corner", "Bare")) awaitShadow(scenario, label, GRAY)
			awaitShownNode(scenario, GRAY, MIDDLE, BELOW, tolerance = 2) { box(it, "Flat") }
		}
	}

	@Test
	fun aLaterSiblingIsDrawnOverARaisedBoxAndItsShadow() {
		show { scenario ->
			awaitShownNode(scenario, BLUE, 44, 24, tolerance = 2) { box(it, "Covered") }
			awaitShownNode(scenario, BLUE, 50, BELOW, tolerance = 2) { box(it, "Covered") }
		}
	}

	@Test
	fun aBoxRisesWhileItIsPressedAndSettlesOnceItIsLetGo() {
		show { scenario ->
			val resting = awaitShadow(scenario, "Pressed", GRAY)
			val pressed = texts(scenario) { true }.first { it.text == "Pressed" }
			val down = SystemClock.uptimeMillis()
			touch(pressed, MotionEvent.ACTION_DOWN, down)
			try {
				awaitShadow(scenario, "Pressed", resting)
			} finally {
				touch(pressed, MotionEvent.ACTION_UP, down)
			}
			awaitShownNode(scenario, resting, MIDDLE, BELOW, tolerance = 2) { box(it, "Pressed") }
		}
	}

	@Test
	fun aBoxThatTheAppRaisesCastsAShadowOnceItIsRaised() {
		show { scenario ->
			lower(scenario)
			awaitShownNode(scenario, GRAY, MIDDLE, BELOW, tolerance = 2) { box(it, "Lifted") }
			// The button is outside the gray area: a new label in the area would lay it out, which draws it again
			// whether or not the box's change does.
			toggle(scenario, "Lift", "Lower")
			awaitShadow(scenario, "Lifted", GRAY)
		}
	}

	@Test
	fun aRaisedBoxThatTheAppMovesTakesItsShadowAlong() {
		show { scenario ->
			lower(scenario)
			awaitShadow(scenario, "Moved", GRAY)
			toggle(scenario, "Lift", "Lower")
			awaitShadow(scenario, "Moved", GRAY)
			awaitShownNode(scenario, GRAY, MIDDLE - MOVED, BELOW, tolerance = 2) { box(it, "Moved") }
		}
	}

	@Test
	fun aCanvasThatDrawsIntoABitmapShowsNoShadowOfARaisedBox() {
		show { scenario ->
			val (drawn, x, y) = onActivity(scenario) { activity ->
				val raised = box(activity, "Raised")
				val density = raised.density
				Triple(Drawn(raised.host), (raised.left / density).roundToInt(), (raised.top / density).roundToInt())
			}
			assertEquals(GRAY, drawn.at(x + MIDDLE, y + BELOW))
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Pressed" } }
			// Until then the screen shows the theme's background, or the window fading in over it, where a shadow reads
			// lighter or darker than it is. A dark background is far from white, and a light one from blue.
			awaitShownNode(scenario, Color.WHITE, MIDDLE, 2) { box(it, "Pressed") }
			awaitShownNode(scenario, BLUE, 8, 8, tolerance = 2) { box(it, "Over") }
			check(scenario)
		}
	}

	private fun lower(scenario: ActivityScenario<GpuiActivity>) {
		if (texts(scenario) { true }.any { it.text == "Lower" }) toggle(scenario, "Lower", "Lift")
	}

	private fun toggle(scenario: ActivityScenario<GpuiActivity>, label: String, then: String) {
		onActivity(scenario) { click(it, label) }
		texts(scenario) { texts -> texts.any { it.text == then } }
	}

	private fun awaitShadow(scenario: ActivityScenario<GpuiActivity>, label: String, than: Int): Int {
		var shadow = 0
		awaitScreenNode(scenario, MIDDLE, BELOW, "a shadow darker than #${Integer.toHexString(than)} under $label", { box(it, label) }) { shown ->
			shadow = shown
			(0 until 24 step 8).all { (shown shr it and 0xff) <= (than shr it and 0xff) - SHADED }
		}
		return shadow
	}

	private companion object {
		const val GRAY = 0xffdddddd.toInt()

		const val BLUE = 0xff3b6ea5.toInt()

		const val MIDDLE = 40

		const val BELOW = 41

		const val MOVED = 80

		const val SHADED = 6
	}
}
