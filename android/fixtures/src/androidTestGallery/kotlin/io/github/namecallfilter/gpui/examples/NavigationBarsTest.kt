package io.github.namecallfilter.gpui.examples

import android.graphics.drawable.RippleDrawable
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class NavigationBarsTest {
	@Test
	fun aTapOnAnItemSelectsItAndClicksItAndOneOnADisabledItemDoesNot() {
		show { scenario ->
			tap(text(scenario, DISABLED))
			for ((index, label) in listOf("Search", "Close", "Add", "Find", "New").withIndex()) {
				tap(text(scenario, label))
				clicked(scenario, index + 1, label)
				assertTrue("$label is selected", onActivity(scenario) { item(it, label).createAccessibilityNodeInfo().isSelected })
			}
			val disabled = onActivity(scenario) { item(it, DISABLED).createAccessibilityNodeInfo() }
			assertFalse("the disabled item is not selected", disabled.isSelected)
			assertFalse("the disabled item is told it is disabled", disabled.isEnabled)
		}
	}

	@Test
	fun theSelectedItemsIndicatorGrowsFromItsMiddleAndTheOneBeforeShrinksAway() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val full = (INDICATOR_WIDTH * now { it.resources.displayMetrics.density }).roundToInt()
			await("Add's indicator to be $full px wide and Search's none") { now { indicators(it) } == (full to 0) }
			tap(text(scenario, "Search"))
			val seen = ArrayList<Pair<Int, Int>>()
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (true) {
				// The indicators move on every frame, which leaves a slow device no idle time to wait for.
				val (widths, centered) = now { indicators(it) to listOf("Add", "Search").all { label -> centered(indicator(it, label)) } }
				seen += widths
				assertTrue("each indicator is in the middle of its item as they go through $seen", centered)
				if (widths == (0 to full)) break
				check(SystemClock.uptimeMillis() < deadline) { "the indicators went through $seen" }
				SystemClock.sleep(16)
			}
			assertTrue("Search's indicator grows through $seen", seen.any { (_, search) -> search in 1 until full })
			assertTrue("Add's indicator shrinks through $seen", seen.any { (add, _) -> add in 1 until full })
		}
	}

	@Test
	fun aFingerOnAnItemPressesItsIndicatorAndClicksItAsItLiftsUnlessItIsDisabled() {
		show { scenario ->
			val disabled = text(scenario, DISABLED)
			val held = SystemClock.uptimeMillis()
			touch(disabled, MotionEvent.ACTION_DOWN, held)
			SystemClock.sleep(5L * ViewConfiguration.getTapTimeout())
			assertFalse("the disabled item's indicator shows no press", now { pressShown(it, DISABLED) })
			touch(disabled, MotionEvent.ACTION_UP, held)
			val label = text(scenario, "Close")
			val down = SystemClock.uptimeMillis()
			touch(label, MotionEvent.ACTION_DOWN, down)
			// A press in a view that scrolls shows once the finger has stayed down for a tap's time.
			await("Close's indicator to show the press") { now { pressShown(it, "Close") } }
			assertFalse("Add's indicator shows no press", now { pressShown(it, "Add") })
			touch(label, MotionEvent.ACTION_UP, down)
			clicked(scenario, 1, "Close")
		}
	}

	@Test
	fun aServiceReadsEachItemsPlaceInItsBar() = asAScreenReader {
		show {
			for (bar in listOf(TOP, START)) {
				awaitItems(bar, bar.indices.map { place(0, it, it == 0, 1, bar.size) }, ::place)
			}
		}
	}

	@EmulatorOnly(Needs.SYSTEM_BARS)
	@Test
	fun eachBarIsPaddedAtItsBottomByTheSafeArea() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val content = activity.findViewById<View>(android.R.id.content)
				val safe = insets(content, WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
				assertTrue("the system bars cover the bottom of the window", safe.bottom > 0)
				for (label in listOf("Add", "New")) {
					val row = item(activity, label).parent as View
					val bar = row.parent as View
					// The bar is laid out in dp, which can round a pixel away from the safe area's.
					val below = bar.height - row.height
					assertTrue("$label's bar reaches $below px below its items, not ${safe.bottom}", abs(below - safe.bottom) <= 1)
				}
			}
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Navigation bars")
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
			check(scenario)
		}
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label }

	private fun item(activity: GpuiActivity, label: String): View = element(activity, label)

	private fun indicator(activity: GpuiActivity, label: String): View = (item(activity, label) as ViewGroup).getChildAt(0)

	// Android propagates pressed state to non-clickable descendants, so also verify the ripple foreground.
	private fun pressShown(activity: GpuiActivity, label: String): Boolean =
		views(item(activity, label)).any { it.isPressed && it.foreground is RippleDrawable }

	private fun indicators(activity: GpuiActivity): Pair<Int, Int> =
		indicator(activity, "Add").width to indicator(activity, "Search").width

	private fun centered(indicator: View): Boolean {
		val item = indicator.parent as View
		return abs(indicator.left + indicator.right - item.width) <= 2
	}

	private fun clicked(scenario: ActivityScenario<GpuiActivity>, clicks: Int, label: String) {
		texts(scenario) { texts -> texts.any { it.text == "Clicks: $clicks, the last on $label" } }
	}

	private companion object {
		val TOP = listOf("Add", "Search", "Close")

		val START = listOf("New", "Find", "Disabled")

		const val DISABLED = "Disabled"

		const val INDICATOR_WIDTH = 56

		// Scale duration so slow emulator frames (100–300 ms apart) still observe mid-animation state.
		const val SLOW = 10
	}
}
