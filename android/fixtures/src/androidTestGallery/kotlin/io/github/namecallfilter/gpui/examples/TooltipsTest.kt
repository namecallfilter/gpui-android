package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class TooltipsTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun aLongPressOnTheAddButtonShowsItsPlainTooltipAboveItForAWhileAndMakesNoClick() = show { scenario ->
		val add = button(scenario, "Add")
		longPress(scenario, add, PLAIN_SHOWN)
		await("the tooltip has grown to its size") { now { activity -> tooltip(activity, PLAIN)?.let(::entered) == true } }
		now { activity ->
			val pane = checkNotNull(tooltip(activity, PLAIN))
			val tooltip = onScreen(box(activity, PLAIN))
			// The button's 40 dp container is centered in its 48 dp box, which the tooltip is 4 dp above.
			val above = 8 * activity.resources.displayMetrics.density
			assertTrue(
				"the tooltip ends ${add.bounds.top - tooltip.bottom} px above the button",
				abs(add.bounds.top - tooltip.bottom - above) <= 2,
			)
			assertTrue("the tooltip is centered over the button", abs(tooltip.centerX() - add.bounds.centerX()) <= 1)
			assertEquals("the tooltip is a pane titled Tooltip", "Tooltip", pane.accessibilityPaneTitle?.toString())
		}
		awaitHidden(scenario)
	}

	@Test
	fun aMouseOverTheAddButtonShowsItsPlainTooltipUntilItLeaves() = show { scenario ->
		val add = button(scenario, "Add").bounds
		hover(scenario, MotionEvent.ACTION_HOVER_ENTER, add.centerX(), add.centerY())
		hover(scenario, MotionEvent.ACTION_HOVER_MOVE, add.centerX(), add.centerY())
		line(scenario, PLAIN_SHOWN)
		// Longer than a tooltip that a long press shows stays.
		SystemClock.sleep(2_000)
		line(scenario, PLAIN_SHOWN)
		hover(scenario, MotionEvent.ACTION_HOVER_EXIT, add.centerX(), add.centerY())
		awaitHidden(scenario)
	}

	@Test
	fun theButtonShowsThePlainTooltipWhichHidesItselfAfterAWhile() = show { scenario ->
		tap(text(scenario, "Show the plain tooltip"))
		line(scenario, PLAIN_SHOWN)
		SystemClock.sleep(800)
		line(scenario, PLAIN_SHOWN)
		awaitHidden(scenario)
	}

	@Test
	fun aTapOutsideThePlainTooltipDismissesItAsItGoesDownAndStillClicksWhatItIsOn() = show { scenario ->
		val add = button(scenario, "Add")
		longPress(scenario, add, PLAIN_SHOWN)
		// Lifting the finger that showed the tooltip leaves it shown.
		SystemClock.sleep(500)
		line(scenario, PLAIN_SHOWN)
		tap(add)
		// The tooltip hides as the tap goes down, so no line shows it with the note that the tap adds.
		val added = texts(scenario) { texts -> texts.any { it.text.startsWith(ONE_NOTE) } }.first { it.text.startsWith(ONE_NOTE) }
		assertEquals(ADDED, added.text)
		texts(scenario, { tooltip(it, PLAIN) == null }) { texts -> texts.any { it.text == ADDED } }
	}

	@Test
	fun aScrollThatStartsOutsideThePlainTooltipDismissesItAsItGoesDownAndScrollsThePage() = show { scenario ->
		val add = button(scenario, "Add")
		longPress(scenario, add, PLAIN_SHOWN)
		val shown = SystemClock.uptimeMillis()
		val density = onActivity(scenario) { it.resources.displayMetrics.density }
		val x = add.bounds.centerX()
		val from = add.bounds.centerY() + (150 * density).roundToInt()
		val drag = (100 * density).roundToInt()
		val at = { y: Int -> Text("", Rect(x, y, x, y)) }
		val down = SystemClock.uptimeMillis()
		touch(at(from), MotionEvent.ACTION_DOWN, down)
		await("the tooltip hides as the scroll goes down") { now { activity -> textNodeOrNull(activity, HIDDEN) != null } }
		val hid = SystemClock.uptimeMillis() - shown
		// It hides itself 1.5 s after it is shown.
		assertTrue("the tooltip hid $hid ms after it was shown, late enough to have hidden itself", hid < 1_000)
		for (step in 1..DRAG_STEPS) {
			SystemClock.sleep(25)
			touch(at(from - drag * step / DRAG_STEPS), MotionEvent.ACTION_MOVE, down)
		}
		touch(at(from - drag), MotionEvent.ACTION_UP, down)
		await("the page scrolls") { now { activity -> page(activity).scrollY > 0 } }
		await("the tooltip is gone") { now { activity -> tooltip(activity, PLAIN) == null } }
	}

	@Test
	fun theRichTooltipStaysUntilATapOutsideBackOrItsActionDismissesIt() = show { scenario ->
		val search = button(scenario, "Search")
		longPress(scenario, search, RICH_SHOWN)
		text(scenario, "Find notes by their words.")
		SystemClock.sleep(2_000)
		line(scenario, RICH_SHOWN)
		// The tooltip takes the tap outside it, so Add adds no note.
		tap(button(scenario, "Add"))
		awaitHidden(scenario)

		longPress(scenario, search, RICH_SHOWN)
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
		awaitHidden(scenario)

		longPress(scenario, search, RICH_SHOWN)
		tap(text(scenario, "Got it"))
		awaitHidden(scenario)
	}

	@Test
	fun showingTheRichTooltipHidesThePlainOne() = show { scenario ->
		// A mouse's hover shows the plain tooltip for as long as the mouse stays, and a touch outside it would hide it,
		// so only the rich one, shown without a touch, hides it.
		val add = button(scenario, "Add").bounds
		hover(scenario, MotionEvent.ACTION_HOVER_ENTER, add.centerX(), add.centerY())
		line(scenario, PLAIN_SHOWN)
		now { activity -> assertTrue(described(activity, "Search").performAccessibilityAction(AccessibilityNodeInfo.ACTION_LONG_CLICK, null)) }
		line(scenario, RICH_SHOWN)
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
		awaitHidden(scenario)
		hover(scenario, MotionEvent.ACTION_HOVER_EXIT, add.centerX(), add.centerY())
	}

	@Test
	fun keyboardFocusOnTheAddButtonShowsItsPlainTooltipUntilFocusLeavesOrEscapeDismissesIt() = show { scenario ->
		// The first key leaves touch mode, out of which a button keeps the focus that it is given.
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
		now { activity -> assertTrue("Add takes focus", described(activity, "Add").requestFocus()) }
		line(scenario, PLAIN_SHOWN)
		// Longer than a tooltip that a long press shows stays.
		SystemClock.sleep(2_000)
		line(scenario, PLAIN_SHOWN)
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
		awaitHidden(scenario)
		now { activity -> assertTrue("Tab moved focus to Search", described(activity, "Search").isFocused) }

		now { activity -> assertTrue("Add takes focus", described(activity, "Add").requestFocus()) }
		line(scenario, PLAIN_SHOWN)
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_ESCAPE)
		awaitHidden(scenario)
		// Escape went to the tooltip and not on to Android as back, which would leave the gallery's tooltips.
		SystemClock.sleep(500)
		line(scenario, HIDDEN)
	}

	@Test
	fun aServicesLongClickOnTheAddButtonIsLabelledShowTooltipAndShowsItsTooltip() = show { scenario ->
		now { activity ->
			val add = described(activity, "Add")
			val info = add.createAccessibilityNodeInfo()
			assertTrue("services are offered a long click", info.isLongClickable)
			val longClick = info.actionList.single { it.id == AccessibilityNodeInfo.ACTION_LONG_CLICK }
			assertEquals("Show tooltip", longClick.label?.toString())
			assertTrue(add.performAccessibilityAction(AccessibilityNodeInfo.ACTION_LONG_CLICK, null))
		}
		line(scenario, PLAIN_SHOWN)
		awaitHidden(scenario)
	}

	@Test
	fun theBoxAroundTheAddButtonIsOfferedALongClickAndNoClickWhileTheButtonIsOfferedBoth() = show { scenario ->
		now { activity ->
			val add = described(activity, "Add")
			val button = add.createAccessibilityNodeInfo()
			assertTrue("the button is offered a click and a long click", button.isClickable && button.isLongClickable)
			val box = box(add)
			val info = box.createAccessibilityNodeInfo()
			assertFalse(
				"a click on the box does nothing, so services are offered none",
				info.isClickable || info.actionList.any { it.id == AccessibilityNodeInfo.ACTION_CLICK },
			)
			val longClick = info.actionList.single { it.id == AccessibilityNodeInfo.ACTION_LONG_CLICK }
			assertEquals("Show tooltip", longClick.label?.toString())
			assertTrue(box.performAccessibilityAction(AccessibilityNodeInfo.ACTION_LONG_CLICK, null))
		}
		line(scenario, PLAIN_SHOWN)
		awaitHidden(scenario)
	}

	@Test
	fun aShortEnterOnTheBoxAroundTheSearchButtonShowsNoTooltipAndLeavesTheBoxUnpressed() = show { scenario ->
		leaveTouchMode(scenario)
		val box = now { activity -> box(described(activity, "Search")) }
		now { activity ->
			assertTrue("the box takes focus", box.requestFocus())
			press(activity, KeyEvent.KEYCODE_ENTER)
		}
		SystemClock.sleep(ViewConfiguration.getLongPressTimeout() * 2L)
		line(scenario, HIDDEN)
		now { assertFalse("the box is left pressed", box.isPressed) }
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Tooltips")
			line(scenario, HIDDEN)
			check(scenario)
		}
	}

	private fun longPress(scenario: ActivityScenario<GpuiActivity>, button: Text, shown: String) {
		val down = SystemClock.uptimeMillis()
		touch(button, MotionEvent.ACTION_DOWN, down)
		line(scenario, shown)
		touch(button, MotionEvent.ACTION_UP, down)
	}

	private fun awaitHidden(scenario: ActivityScenario<GpuiActivity>) {
		texts(scenario, { tooltip(it, PLAIN) == null && tooltip(it, RICH) == null }) { texts -> texts.any { it.text == HIDDEN } }
	}

	private fun line(scenario: ActivityScenario<GpuiActivity>, said: String) {
		texts(scenario) { texts -> texts.any { it.text == said } }
	}

	private fun button(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		Text("", onActivity(scenario) { onScreen(described(it, label)) })

	private fun page(activity: GpuiActivity): NestedScrollView =
		generateSequence(described(activity, "Add").parent) { it.parent }.filterIsInstance<NestedScrollView>().first()

	private fun box(button: View): View = generateSequence(button.parent as? View) { it.parent as? View }.first { it.isLongClickable }

	private fun tooltip(activity: GpuiActivity, text: String): View? {
		val view = textNodeOrNull(activity, text) ?: return null
		return generateSequence<View>(view.host) { it.parent as? View }.firstOrNull { it.accessibilityPaneTitle != null }?.takeIf { it.isShown }
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label }

	private companion object {
		const val PLAIN = "Add a note"
		const val RICH = "Find notes by their words."

		const val HIDDEN = "Notes: 0, the plain tooltip hidden, the rich tooltip hidden"
		const val PLAIN_SHOWN = "Notes: 0, the plain tooltip shown, the rich tooltip hidden"
		const val RICH_SHOWN = "Notes: 0, the plain tooltip hidden, the rich tooltip shown"
		const val ONE_NOTE = "Notes: 1,"
		const val ADDED = "Notes: 1, the plain tooltip hidden, the rich tooltip hidden"

		const val DRAG_STEPS = 8
	}
}
