package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.SystemClock
import android.view.KeyEvent
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class VisibilityTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun aHiddenBoxKeepsItsPlaceAndIsNotDrawn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			hide(scenario, true)
			val (middle, last) = onActivity(scenario) { activity ->
				val first = Frame(element(activity, "First"))
				listOf(Frame(middle(activity)), Frame(box(activity, "Last"))).map { it.copy(x = it.x - first.x, y = it.y - first.y) }
			}
			assertTrue("the middle box's frame, from the first box, is $middle", middle.isDp(96, 0, 80, 80))
			assertTrue("the last box's frame, from the first box, is $last", last.isDp(192, 0, 80, 80))
			awaitShown(scenario, Color.WHITE, 60, 60, view = ::middle)

			hide(scenario, false)
			awaitShown(scenario, RED, 60, 60, view = ::middle)
		}
	}

	@Test
	fun aTouchOnAHiddenBoxReachesNothingInIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val hidden = hide(scenario, true)
			val (clicks, downs, firstClicks) = counts(hidden)
			// The app hears of the touches in turn, so it has heard of the first once it has heard of
			// the second.
			tap(hidden[MIDDLE])
			tap(hidden[FIRST])
			awaitStatus(scenario, "Middle hidden, clicked $clicks times, down on $downs times, First clicked ${firstClicks + 1} times")
			val visibility = onActivity(scenario) { middle(it).visibility }
			assertEquals("the middle box stays hidden when the click lays it out in another display", View.INVISIBLE, visibility)

			tap(hide(scenario, false)[MIDDLE])
			awaitStatus(
				scenario,
				"Middle shown, clicked ${clicks + 1} times, down on ${downs + 1} times, First clicked ${firstClicks + 1} times",
			)
		}
	}

	@Test
	fun accessibilityServicesDoNotSeeAHiddenBox() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			hide(scenario, true)
			awaitAccessible(shown = listOf("First", "Last"), hidden = "Middle")

			hide(scenario, false)
			awaitAccessible(shown = listOf("First", "Middle", "Last"), hidden = null)
		}
	}

	@Test
	fun aBoxInNoDisplayStaysOutOfItAsTheToggleHidesAndShowsIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			for (hidden in listOf(true, false)) {
				hide(scenario, hidden)
				val visibility = onActivity(scenario) { element(it, "Gone").visibility }
				assertEquals("the box in no display, with the middle box hidden: $hidden", View.GONE, visibility)
			}
		}
	}

	@Test
	fun aHiddenBoxTakesNoFocus() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val texts = hide(scenario, false)
			val focusings = Regex("""focused (\d+) times""").find(texts[FOCUS_STATUS].text)!!.groupValues[1].toInt()
			// Android focuses no view of the app's in touch mode.
			leaveTouchMode(scenario)
			scenario.onActivity { click(it, "Focus middle") }
			awaitFocus(scenario, "Middle", "Middle focused: yes, focused ${focusings + 1} times")

			hide(scenario, true)
			awaitFocus(scenario, null, "Middle focused: no, focused ${focusings + 1} times")

			// Tab gives the focus to the first box, which the app's focus then takes. It is sent through
			// Android, whose routing of a key moves focus.
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
			awaitFocus(scenario, "First", "Middle focused: no, focused ${focusings + 1} times")
			scenario.onActivity { click(it, "Focus middle") }
			awaitFocus(scenario, null, "Middle focused: no, focused ${focusings + 2} times")

			// A touch puts the window back in touch mode, which the other tests start in.
			tap(texts[FOCUS_STATUS])
		}
	}

	private fun middle(activity: GpuiActivity): View = element(activity, "Middle").parent as View

	private fun hide(scenario: ActivityScenario<GpuiActivity>, hidden: Boolean): List<Text> {
		val state = if (hidden) "Middle hidden" else "Middle shown"
		if (!texts(scenario) { it.size == TEXTS }[STATUS].text.startsWith(state)) scenario.onActivity { click(it, "Toggle") }
		return texts(scenario) { it.size == TEXTS && it[STATUS].text.startsWith(state) }
	}

	private fun counts(texts: List<Text>): Triple<Int, Int, Int> {
		val pattern = Regex("""clicked (\d+) times, down on (\d+) times, First clicked (\d+) times""")
		val (clicks, downs, first) = pattern.find(texts[STATUS].text)!!.destructured
		return Triple(clicks.toInt(), downs.toInt(), first.toInt())
	}

	private fun awaitStatus(scenario: ActivityScenario<GpuiActivity>, status: String) {
		texts(scenario) { it.size == TEXTS && it[STATUS].text == status }
	}

	private fun awaitFocus(scenario: ActivityScenario<GpuiActivity>, label: String?, status: String) {
		texts(scenario, { activity -> activity.currentFocus === label?.let { element(activity, it) } }) {
			it.size == TEXTS && it[FOCUS_STATUS].text == status
		}
	}

	private fun awaitAccessible(shown: List<String>, hidden: String?) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val seen = accessibleTexts()
			if (seen.containsAll(shown) && hidden !in seen) return
			check(SystemClock.uptimeMillis() < deadline) { "accessibility services see $seen" }
			SystemClock.sleep(50)
		}
	}

	private companion object {
		const val TEXTS = 7
		const val FIRST = 0
		const val MIDDLE = 1
		const val STATUS = 5
		const val FOCUS_STATUS = 6

		val RED = 0xffc03030.toInt()
	}
}
