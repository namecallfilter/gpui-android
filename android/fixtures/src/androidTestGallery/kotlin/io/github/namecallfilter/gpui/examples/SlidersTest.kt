package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.view.accessibility.AccessibilityNodeInfo.RangeInfo
import android.widget.SeekBar
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor

@RunWith(AndroidJUnit4::class)
class SlidersTest {
	@Test
	fun eachSliderIsToldASeekBarWithItsLabelItsRangeAndItsValueToTwoDecimals() {
		show { scenario ->
			for ((label, told) in TOLD) {
				val info = onActivity(scenario) { described(it, label).createAccessibilityNodeInfo() }
				assertEquals(SeekBar::class.java.name, info.className)
				assertEquals(label, info.contentDescription?.toString())
				val range = checkNotNull(info.rangeInfo) { "$label tells no range" }
				assertEquals(RangeInfo.RANGE_TYPE_FLOAT, range.type)
				assertEquals("$label's range and value", listOf(0f, told.max, told.value), listOf(range.min, range.max, range.current))
				assertEquals(told.state, stateDescription(info))
				val enabled = label != DISABLED
				assertEquals("$label is enabled unless disabled", enabled, info.isEnabled)
				assertEquals("$label can be set unless disabled", enabled, AccessibilityAction.ACTION_SET_PROGRESS in info.actionList)
			}
		}
	}

	@Test
	fun aSliderIsAsWideAsItsParentAnd48DpTallAndTakesTouchesAlongItsTrackBut2DpInFromEachEnd() {
		show { scenario ->
			for (label in TOLD.keys) {
				onActivity(scenario) { activity ->
					val touches = described(activity, label)
					val parent = touches.parent as View
					val inset = listOf(touches.left - 2 * DP, touches.width - (parent.width - 4 * DP), touches.height - 48 * DP)
					assertTrue("$label takes touches 48 dp tall, 2 dp in from each end of its parent: $inset", inset.all { abs(it) <= 1 } && parent.width > 300 * DP)
				}
			}
			val touches = onActivity(scenario) { onScreen(described(it, SLIDER)) }
			tap((touches.left - DP).toInt(), touches.centerY())
			tap((touches.right + DP).toInt(), touches.centerY())
			val track = track(scenario, STEPS)
			tap(at(track, 0.75f))
			changed(scenario, 1, STEPS) { it == 80f }
		}
	}

	@Test
	fun aTapSetsTheValueWhereTheFingerLiftsAndThePressedSliderNarrowsItsThumbTo2Dp() {
		inBaseline(::show) { scenario ->
			val track = track(scenario, SLIDER)
			awaitThumb(track, x(track, 0.5f), 4f)
			val finger = Finger(x(track, 0.25f), track.exactCenterY())
			awaitThumb(track, x(track, 0.5f), 2f)
			finger.moveBy(TOUCH_SLOP * 0.75f)
			finger.lift()
			// The line has the value to two decimals, and the finger came down more than 0.01 before it lifted.
			val lifted = (finger.x - track.left) / track.width()
			changed(scenario, 1, SLIDER) { abs(it - lifted) <= 0.006f }
			awaitThumb(track, finger.x, 4f)
		}
	}

	@Test
	fun aDraggedSliderHasItsThumbUnderTheFingerWhileTheAppThreadIsBlocked() {
		inBaseline(::show) { scenario ->
			val track = track(scenario, SLIDER)
			awaitThumb(track, x(track, 0.5f), 4f)
			val block = texts(scenario) { texts -> texts.any { it.text == "Block" } }.first { it.text == "Block" }
			val clicked = SystemClock.uptimeMillis()
			tap(block)
			// The app takes the click, and then sleeps for three seconds.
			SystemClock.sleep(300)

			val finger = Finger(x(track, 0.2f), track.exactCenterY())
			finger.moveBy(SLOP)
			awaitThumb(track, finger.x, 2f)
			repeat(3) {
				finger.moveBy(track.width() * 0.15f)
				awaitThumb(track, finger.x, 2f)
			}
			assertTrue("the thumb followed while the app thread was blocked", SystemClock.uptimeMillis() - clicked < 3_000)
			val line = texts(scenario) { true }.first { it.text.startsWith("Changes") }.text
			assertEquals("the app thread was blocked", "Changes: 0", line)
			finger.lift()

			val at = (finger.x - track.left) / track.width()
			changed(scenario, null, SLIDER) { abs(it - at) <= 0.01f }
			awaitThumb(track, finger.x, 4f)
		}
	}

	@Test
	fun theThumbOfASliderThatTheAppDoesNotMoveFollowsTheFingerAndGoesBackWhenItLifts() {
		inBaseline(::show) { scenario ->
			val track = track(scenario, FIXED)
			awaitThumb(track, x(track, 0.3f), 4f)
			val finger = Finger(x(track, 0.3f), track.exactCenterY())
			finger.moveBy(SLOP)
			finger.moveBy(x(track, 0.7f) - finger.x)
			awaitThumb(track, x(track, 0.7f), 2f)
			finger.lift()
			changed(scenario, null, FIXED) { abs(it - 0.7f) <= 0.01f }
			awaitThumb(track, x(track, 0.3f), 4f)
		}
	}

	@Test
	fun aSliderWithStopsPutsItsThumbOnTheStopNearestToTheFinger() {
		inBaseline(::show) { scenario ->
			val track = track(scenario, STEPS)
			awaitThumb(track, stop(track, 0.4f), 4f)
			tap(at(track, 0.55f))
			changed(scenario, 1, STEPS) { it == 60f }
			awaitThumb(track, stop(track, 0.6f), 4f)

			val finger = Finger(x(track, 0.6f), track.exactCenterY())
			finger.moveBy(SLOP)
			finger.moveBy(x(track, 0.77f) - finger.x)
			awaitThumb(track, stop(track, 0.8f), 2f)
			finger.lift()
			changed(scenario, null, STEPS) { it == 80f }
			awaitThumb(track, stop(track, 0.8f), 4f)
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	fun aSliderFillsFromItsRightInAnAppShownFromRightToLeft() = inArabic {
		inBaseline(::show) { scenario ->
			val track = track(scenario, STEPS)
			awaitThumb(track, stop(track, 0.6f), 4f, left = SECONDARY_CONTAINER, right = PRIMARY)
			tap(at(track, 0.2f))
			changed(scenario, 1, STEPS) { it == 80f }
			awaitThumb(track, stop(track, 0.2f), 4f, left = SECONDARY_CONTAINER, right = PRIMARY)
		}
	}

	@Test
	fun aDisabledSliderTakesNoTouches() {
		show { scenario ->
			tap(at(track(scenario, DISABLED), 0.25f))
			tap(at(track(scenario, SLIDER), 0.75f))
			changed(scenario, 1, SLIDER) { abs(it - 0.75f) <= 0.01f }
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Sliders")
			texts(scenario) { texts -> texts.any { it.text == "Changes: 0" } }
			check(scenario)
		}
	}

	private fun track(scenario: ActivityScenario<GpuiActivity>, label: String): Rect = onActivity(scenario) { onScreen(described(it, label)) }

	private fun x(track: Rect, fraction: Float): Float = track.left + track.width() * fraction

	private fun stop(track: Rect, fraction: Float): Float =
		if (fraction == 0f || fraction == 1f) x(track, fraction) else track.left + 8 * DP + (track.width() - 16 * DP) * fraction

	private fun at(track: Rect, fraction: Float): Text {
		val x = x(track, fraction).toInt()
		return Text("", Rect(x, track.centerY(), x, track.centerY()))
	}

	private fun changed(scenario: ActivityScenario<GpuiActivity>, changes: Int?, label: String, value: (Float) -> Boolean) {
		texts(scenario) { texts ->
			texts.any { text ->
				val (count, last) = text.text.removePrefix("Changes: ").split(", the last to ", limit = 2).takeIf { it.size == 2 } ?: return@any false
				(changes == null || count == changes.toString()) && last.endsWith(" on $label") && value(last.removeSuffix(" on $label").toFloat())
			}
		}
	}

	private fun awaitThumb(track: Rect, x: Float, width: Float, left: Int = PRIMARY, right: Int = SECONDARY_CONTAINER) {
		val y = floor(track.exactCenterY()).toInt()
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
			val shown = { at: Float -> screen.getPixel(floor(at).toInt(), y) }
			var covered = 0f
			var moment = 0f
			for (pixel in floor(x - GAP * DP).toInt()..ceil(x + GAP * DP).toInt() - 1) {
				val red = Color.red(screen.getPixel(pixel, y))
				val coverage = ((Color.red(SURFACE) - red).toFloat() / (Color.red(SURFACE) - Color.red(PRIMARY))).coerceIn(0f, 1f)
				covered += coverage
				moment += coverage * (pixel + 0.5f)
			}
			val before = if (x - track.left > 20 * DP) shown(x - 12 * DP) else left
			val after = if (track.right - x > 20 * DP) shown(x + 12 * DP) else right
			val gaps = listOf(shown(x - GAP * DP), shown(x + GAP * DP))
			val row = (track.left until track.right).map { screen.getPixel(it, y) }
			screen.recycle()
			val middle = moment / covered
			val found = abs(middle - x) <= 0.75f * DP && abs(covered / DP - width) <= 0.5f && near(before, left) &&
				near(after, right) && gaps.all { near(it, SURFACE) }
			if (found) return
			check(SystemClock.uptimeMillis() < deadline) {
				"the screen shows a thumb ${covered / DP} dp wide at $middle, where one $width dp wide at $x should be, between " +
					"#${Integer.toHexString(before)}, ${gaps.map(Integer::toHexString)} and #${Integer.toHexString(after)}; along the track " +
					runs(track.left, row)
			}
			SystemClock.sleep(50)
		}
	}

	private fun runs(left: Int, row: List<Int>): String {
		val runs = ArrayList<String>()
		var start = 0
		for (index in 1..row.size) {
			if (index == row.size || row[index] != row[start]) {
				runs.add("${left + start}-${left + index - 1} ${Integer.toHexString(row[start])}")
				start = index
			}
		}
		return runs.joinToString()
	}

	private fun near(shown: Int, color: Int): Boolean = (0 until 32 step 8).all { abs((shown shr it and 0xff) - (color shr it and 0xff)) <= 2 }

	private class Finger(x: Float, private val y: Float) {
		private val down = SystemClock.uptimeMillis()

		var x = x
			private set

		init {
			send(MotionEvent.ACTION_DOWN)
		}

		// Moves are spaced 25 ms apart to stay above Android's 20 ms touch-resampling window.
		fun moveBy(dx: Float) {
			x += dx
			SystemClock.sleep(25)
			send(MotionEvent.ACTION_MOVE)
		}

		fun lift() = send(MotionEvent.ACTION_UP)

		private fun send(action: Int) {
			val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
			event.source = InputDevice.SOURCE_TOUCHSCREEN
			inject(event)
			event.recycle()
		}
	}

	private data class Told(val max: Float, val value: Float, val state: String)

	private companion object {
		const val SLIDER = "Slider"
		const val STEPS = "Slider with stops"
		const val FIXED = "Unmoved slider"
		const val DISABLED = "Disabled slider"

		val TOLD = linkedMapOf(
			SLIDER to Told(1f, 0.5f, "0.5"),
			STEPS to Told(100f, 40f, "40.0"),
			FIXED to Told(1f, 0.3f, "0.3"),
			DISABLED to Told(1f, 0.7f, "0.7"),
		)

		const val SURFACE = 0xfffef7ff.toInt()

		const val PRIMARY = 0xff6750a4.toInt()

		const val SECONDARY_CONTAINER = 0xffe8def8.toInt()

		const val GAP = 5f

		val DP = InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics.density

		val TOUCH_SLOP = ViewConfiguration.get(InstrumentationRegistry.getInstrumentation().targetContext).scaledTouchSlop.toFloat()

		val SLOP = TOUCH_SLOP * 1.5f
	}
}
