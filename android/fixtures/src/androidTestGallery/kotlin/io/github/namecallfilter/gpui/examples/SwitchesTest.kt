package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class SwitchesTest {
	@Test
	fun aTapOnASwitchChecksOrUnchecksItUnlessItIsDisabled() {
		show { scenario ->
			tap(onScreen(scenario, "Disabled switch"))
			tap(onScreen(scenario, "Switch"))
			changed(scenario, 1, "checked", "Switch")
			tap(onScreen(scenario, "Checked switch"))
			changed(scenario, 2, "unchecked", "Checked switch")
			tap(onScreen(scenario, "Switch"))
			changed(scenario, 3, "unchecked", "Switch")
		}
	}

	@Test
	fun aTouchInTheBox48DpTallAroundASwitchTogglesItAndOneBesideItDoesNot() {
		show { scenario ->
			val track = onScreen(scenario, "Switch").bounds
			val outside = onActivity(scenario) { (2 * it.resources.displayMetrics.density).toInt() }
			tap(track.left - outside, track.centerY())
			tap(onScreen(scenario, "Checked switch"))
			changed(scenario, 1, "unchecked", "Checked switch")
			tap(track.centerX(), track.top - outside)
			changed(scenario, 2, "checked", "Switch")
			tap(track.centerX(), track.bottom + outside)
			changed(scenario, 3, "unchecked", "Switch")
		}
	}

	@Test
	fun accessibilityServicesAreToldEachSwitchIsASwitchWithItsLabelAndStateInItsBox() {
		show { scenario ->
			val density = onActivity(scenario) { it.resources.displayMetrics.density }
			for ((label, checked) in CHECKED) {
				val info = onActivity(scenario) { described(it, label).createAccessibilityNodeInfo() }
				assertEquals("android.widget.Switch", info.className)
				assertEquals(label, info.contentDescription?.toString())
				assertTrue("$label is checkable", info.isCheckable)
				assertEquals("$label is told checked if it is", checked, info.isChecked)
				assertEquals("$label's state", if (checked) "On" else "Off", stateDescription(info))
				val enabled = !label.startsWith("Disabled")
				assertEquals("$label is enabled and clickable unless disabled", enabled to enabled, info.isEnabled to info.isClickable)
				val bounds = Rect().also { info.getBoundsInScreen(it) }
				assertTrue("$label's bounds are 52 by 48 dp: $bounds", abs(bounds.width() - 52 * density) <= 1 && abs(bounds.height() - 48 * density) <= 1)
			}
			tap(onScreen(scenario, "Switch"))
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (!onActivity(scenario) { described(it, "Switch").createAccessibilityNodeInfo().isChecked }) {
				check(SystemClock.uptimeMillis() < deadline) { "the switch is not told checked once it is tapped" }
				SystemClock.sleep(50)
			}
		}
	}

	@Test
	fun aCheckedSwitchIsAPrimaryTrackWithItsThumbAtTheEndAndAnUncheckedOneAnOutlinedTrackWithItsThumbAtTheStart() {
		inBaseline(::show) { scenario ->
			awaitShown(scenario, PRIMARY, BEFORE_END, MIDDLE) { track(it, "Checked switch") }
			awaitShown(scenario, PRIMARY, EDGE, 0) { track(it, "Checked switch") }
			awaitShown(scenario, ON_PRIMARY, END, MIDDLE) { track(it, "Checked switch") }
			awaitShown(scenario, ON_PRIMARY, CHECKED_EDGE, MIDDLE) { track(it, "Checked switch") }
			awaitShown(scenario, SURFACE_CONTAINER_HIGHEST, AFTER_START, MIDDLE) { track(it, "Switch") }
			awaitShown(scenario, OUTLINE, EDGE, 0) { track(it, "Switch") }
			awaitShown(scenario, OUTLINE, START, MIDDLE) { track(it, "Switch") }
			awaitShown(scenario, DISABLED_TRACK, BEFORE_END, MIDDLE, tolerance = 2) { track(it, "Disabled checked switch") }
			awaitShown(scenario, SURFACE, END, MIDDLE) { track(it, "Disabled checked switch") }
			awaitShown(scenario, DISABLED_UNCHECKED_TRACK, AFTER_START, MIDDLE, tolerance = 2) { track(it, "Disabled switch") }
			awaitShown(scenario, DISABLED_TRACK, EDGE, 0, tolerance = 2) { track(it, "Disabled switch") }
			awaitShown(scenario, DISABLED_UNCHECKED_THUMB, START, MIDDLE, tolerance = 2) { track(it, "Disabled switch") }
			tap(onScreen(scenario, "Switch"))
			awaitShown(scenario, ON_PRIMARY, END, MIDDLE) { track(it, "Switch") }
			awaitShown(scenario, PRIMARY, BEFORE_END, MIDDLE) { track(it, "Switch") }
			tap(onScreen(scenario, "Checked switch"))
			awaitShown(scenario, OUTLINE, START, MIDDLE) { track(it, "Checked switch") }
			awaitShown(scenario, SURFACE_CONTAINER_HIGHEST, AFTER_START, MIDDLE) { track(it, "Checked switch") }
		}
	}

	@Test
	fun aHeldSwitchGrowsItsThumbInALayerThatGoesOnceItIsLetGo() {
		inBaseline(::show) { scenario ->
			awaitShown(scenario, SURFACE_CONTAINER_HIGHEST, PRESSED_EDGE, MIDDLE) { track(it, "Switch") }
			awaitShown(scenario, SURFACE, START, ABOVE) { track(it, "Switch") }
			val track = onScreen(scenario, "Switch")
			val down = SystemClock.uptimeMillis()
			touch(track, MotionEvent.ACTION_DOWN, down)
			awaitShown(scenario, PRESSED_THUMB, PRESSED_EDGE, MIDDLE, tolerance = 2) { track(it, "Switch") }
			awaitShown(scenario, LAYER, START, ABOVE, tolerance = 2) { track(it, "Switch") }
			touch(track, MotionEvent.ACTION_UP, down)
			changed(scenario, 1, "checked", "Switch")
			awaitShown(scenario, SURFACE, END, ABOVE) { track(it, "Switch") }
			awaitShown(scenario, ON_PRIMARY, END, MIDDLE) { track(it, "Switch") }
			awaitShown(scenario, PRIMARY, HELD_CHECKED_EDGE, MIDDLE) { track(it, "Switch") }
		}
	}

	@Test
	fun aTapOnTheListItemChecksTheSwitchThatItShows() {
		inBaseline(::show) { scenario ->
			awaitShownNode(scenario, OUTLINE, START, MIDDLE) { item(it) }
			tap(texts(scenario) { texts -> texts.any { it.text == ITEM } }.first { it.text == ITEM })
			changed(scenario, 1, "checked", ITEM)
			awaitShownNode(scenario, PRIMARY, BEFORE_END, MIDDLE) { item(it) }
			awaitShownNode(scenario, ON_PRIMARY, END, MIDDLE) { item(it) }
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Switches")
			texts(scenario) { texts -> texts.any { it.text == "Changes: 0" } }
			check(scenario)
		}
	}

	private fun track(activity: GpuiActivity, label: String): View = described(activity, label)

	private fun item(activity: GpuiActivity): GpuiView.FlatInspection =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_CONTAINER).last { Size(it).isDp(52, 32) }

	private fun changed(scenario: ActivityScenario<GpuiActivity>, changes: Int, state: String, label: String) {
		texts(scenario) { texts -> texts.any { it.text == "Changes: $changes, the last to $state on $label" } }
	}

	private companion object {
		val CHECKED = linkedMapOf(
			"Switch" to false,
			"Checked switch" to true,
			"Disabled switch" to false,
			"Disabled checked switch" to true,
		)

		const val ITEM = "Item with a switch"

		const val SURFACE = 0xfffef7ff.toInt()

		const val PRIMARY = 0xff6750a4.toInt()

		const val ON_PRIMARY = 0xffffffff.toInt()

		const val SURFACE_CONTAINER_HIGHEST = 0xffe6e0e9.toInt()

		const val OUTLINE = 0xff79747e.toInt()

		const val DISABLED_TRACK = 0xffe3dde4.toInt()

		const val DISABLED_UNCHECKED_TRACK = 0xfffbf4fc.toInt()

		const val DISABLED_UNCHECKED_THUMB = 0xffa9a3aa.toInt()

		const val PRESSED_THUMB = 0xff706b74.toInt()

		const val LAYER = 0xffe7e1e8.toInt()

		const val START = 16

		const val END = 36

		const val BEFORE_END = 8

		const val AFTER_START = 40

		const val PRESSED_EDGE = 26

		const val HELD_CHECKED_EDGE = 23

		const val CHECKED_EDGE = 27

		const val EDGE = 26

		const val MIDDLE = 16

		const val ABOVE = -2
	}
}
