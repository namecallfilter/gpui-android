package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class TransformTest {
	@Test
	fun aBoxMovedByItsOwnWidthIsDrawnThatFarFromItsFrameAsItsWidthChanges() {
		show { scenario ->
			val wide = texts(scenario) { true }.any { it.text == "Narrow" }
			if (wide) toggle(scenario, "Narrow", "Widen")
			awaitShownNode(scenario, GRAY, 20, 20) { stage(it, "Moved") }
			awaitShownNode(scenario, BLUE, 60, 20) { stage(it, "Moved") }
			awaitShownNode(scenario, GRAY, 100, 20) { stage(it, "Moved") }

			toggle(scenario, "Widen", "Narrow")
			awaitShownNode(scenario, GRAY, 50, 20) { stage(it, "Moved") }
			awaitShownNode(scenario, BLUE, 100, 20) { stage(it, "Moved") }

			if (!wide) toggle(scenario, "Narrow", "Widen")
		}
	}

	@Test
	fun aTouchPressesAndClicksTheBoxWhereItIsDrawnAndNotWhereItIsLaidOut() {
		show { scenario ->
			val counts = counts(scenario)
			touch(scenario, 60, 20) { stage(it, "Moved") }
			awaitCounts(scenario, counts.copy(box = counts.box + 1, stage = counts.stage + 1, clicks = counts.clicks + 1))
			touch(scenario, 20, 20) { stage(it, "Moved") }
			awaitCounts(scenario, counts.copy(box = counts.box + 1, stage = counts.stage + 2, clicks = counts.clicks + 1))
		}
	}

	@Test
	fun aBoxIsTurnedAndGrownAboutItsCenter() {
		show { scenario ->
			// The turned box's corners are 28 dp straight up, right, down and left of its center, at (40, 40).
			awaitShownNode(scenario, RED, 40, 14) { stage(it, "Turned") }
			awaitShownNode(scenario, RED, 64, 40) { stage(it, "Turned") }
			awaitShownNode(scenario, GRAY, 22, 22) { stage(it, "Turned") }
			// The grown box is 60 dp square about the same center.
			awaitShownNode(scenario, GREEN, 12, 40) { stage(it, "Grown") }
			awaitShownNode(scenario, GREEN, 68, 68) { stage(it, "Grown") }
			awaitShownNode(scenario, GRAY, 8, 40) { stage(it, "Grown") }
		}
	}

	@Test
	fun aShadowIsDrawnUnderItsBoxWhereTheBoxIsDrawn() {
		show { scenario ->
			val lowered = texts(scenario) { true }.any { it.text == "Raise" }
			if (lowered) toggle(scenario, "Raise", "Lower")
			awaitShownNode(scenario, GRAY, 20, 10) { stage(it, "Shadowed") }
			awaitShownNode(scenario, BLUE, 20, 45) { stage(it, "Shadowed") }
			awaitShownNode(scenario, Color.BLACK, 20, 65) { stage(it, "Shadowed") }
			awaitShownNode(scenario, GRAY, 20, 75) { stage(it, "Shadowed") }
			// Moved only down, the box is drawn where it is laid out along x.
			awaitShownNode(scenario, BLUE, 0, 45) { stage(it, "Shadowed") }
			awaitShownNode(scenario, GRAY, 40, 45) { stage(it, "Shadowed") }

			// Moved further down once it is drawn, the box is drawn with its shadow where it is now.
			toggle(scenario, "Lower", "Raise")
			awaitShownNode(scenario, BLUE, 20, 65) { stage(it, "Shadowed") }
			awaitShownNode(scenario, Color.BLACK, 20, 75) { stage(it, "Shadowed") }

			if (!lowered) toggle(scenario, "Raise", "Lower")
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { it.size == TEXTS }
			check(scenario)
		}
	}

	private fun stage(activity: GpuiActivity, label: String): GpuiView.FlatInspection = parentBox(activity, box(activity, label))

	private fun toggle(scenario: ActivityScenario<GpuiActivity>, label: String, other: String) {
		onActivity(scenario) { click(it, label) }
		texts(scenario) { texts -> texts.any { it.text == other } }
	}

	private data class Counts(val box: Int, val stage: Int, val clicks: Int)

	private fun counts(scenario: ActivityScenario<GpuiActivity>): Counts {
		val texts = texts(scenario) { true }.map { it.text }
		val pressed = texts.first { it.startsWith("Pressed:") }
		val (box, stage) = checkNotNull(PRESSES.matchEntire(pressed)) { "the app says $pressed" }.destructured
		val clicks = texts.first { it.startsWith("Clicked: ") }.removePrefix("Clicked: ").toInt()
		return Counts(box.toInt(), stage.toInt(), clicks)
	}

	private fun awaitCounts(scenario: ActivityScenario<GpuiActivity>, counts: Counts) {
		texts(scenario) { texts ->
			texts.any { it.text == "Pressed: box ${counts.box}, stage ${counts.stage}" } &&
				texts.any { it.text == "Clicked: ${counts.clicks}" }
		}
	}

	private fun touch(scenario: ActivityScenario<GpuiActivity>, x: Int, y: Int, view: (GpuiActivity) -> GpuiView.FlatInspection) {
		val (left, top) = onActivity(scenario) { activity ->
			val shown = view(activity)
			val origin = IntArray(2).also { shown.locationOnScreen(it) }
			val density = shown.density
			origin[0] + (x + 0.5f) * density to origin[1] + (y + 0.5f) * density
		}
		val down = SystemClock.uptimeMillis()
		for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
			val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, left, top, 0)
			event.source = InputDevice.SOURCE_TOUCHSCREEN
			inject(event)
			event.recycle()
		}
	}

	private companion object {
		const val TEXTS = 8

		val PRESSES = Regex("""Pressed: box (\d+), stage (\d+)""")

		val GRAY = 0xffdddddd.toInt()
		val BLUE = 0xff3b6ea5.toInt()
		val RED = 0xffc03030.toInt()
		val GREEN = 0xff30a050.toInt()
	}
}
