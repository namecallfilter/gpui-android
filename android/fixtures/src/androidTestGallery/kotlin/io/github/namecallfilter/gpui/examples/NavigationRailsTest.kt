package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class NavigationRailsTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun aCollapsedRailHasEachIconAboveItsLabelAndAnExpandedOneHasItBesideAndIsAsWideAsItsWidestItem() {
		show {
			now { activity ->
				val dp = activity.resources.displayMetrics.density
				near("the collapsed rail's width", 96, rail(activity).width, dp)
				val add = item(activity, "Add")
				near("a collapsed item's height", 64, add.height, dp)
				val pill = pill(add)
				near("the indicator's left in its item", 20, left(pill) - left(add), dp)
				near("the indicator's width", 56, pill.width, dp)
				near("the indicator's height", 32, pill.height, dp)
				near("the icon's middle in its item", 48, left(icon(activity, add)) + icon(activity, add).width / 2 - left(add), dp)
				near("the space between the indicator and the label", 4, top(under(activity, add)) - top(pill) - pill.height, dp)
			}
			now { toggle(it, "Expand") }
			await("the rail to be expanded") { now(::expanded) }
			now { activity ->
				val dp = activity.resources.displayMetrics.density
				val add = item(activity, "Add")
				near("an expanded item's height", 56, add.height, dp)
				near("the label's left in its item", 68, left(beside(activity, add)) - left(add), dp)
				near("the indicator's left in its item", 20, left(pill(add)) - left(add), dp)
				val widest = LABELS.maxOf { item(activity, it).width }
				assertTrue("the rail is ${rail(activity).width} px wide, 20 dp past its widest item, $widest px", abs(rail(activity).width - widest - dp(activity, 20)) <= 1)
			}
		}
	}

	@Test
	fun theRailsWidthMovesBetweenItsEndsWithoutPassingEither() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val collapsed = now { rail(it).width }
			val expanding = widths(::rail) { toggle(it, "Expand") }
			val expanded = now { rail(it).width }
			assertTrue("the expanded rail, $expanded px, is wider than its least width", expanded > now { dp(it, 220) })
			assertTrue("the rail is between its ends through $expanding", expanding.all { it in collapsed..expanded })
			assertTrue("the rail only widens through $expanding", expanding.zipWithNext().all { (before, after) -> before <= after })
			assertTrue("the rail widens through widths between its ends: $expanding", expanding.any { it in collapsed + 1 until expanded })
			assertEquals("the rail's last frame as it moves is as wide as at rest", expanded, expanding.last())

			val collapsing = widths(::rail) { toggle(it, "Collapse") }
			assertEquals("the rail is as wide as it was collapsed", collapsed, now { rail(it).width })
			assertTrue("the rail is between its ends through $collapsing", collapsing.all { it in collapsed..expanded })
			assertTrue("the rail only narrows through $collapsing", collapsing.zipWithNext().all { (before, after) -> before >= after })
			assertTrue("the rail narrows through widths between its ends: $collapsing", collapsing.any { it in collapsed + 1 until expanded })
		}
	}

	@Test
	fun aServiceReadsEachItemsLabelOnceWhetherTheRailIsCollapsedOrExpanded() = asAScreenReader {
		show {
			await("a service to read each label once in the collapsed rail") { LABELS.all { label -> read().count { it == label } == 1 } }
			now { toggle(it, "Expand") }
			await("the rail to be expanded") { now(::expanded) }
			await("a service to read each label once in the expanded rail") { LABELS.all { label -> read().count { it == label } == 1 } }
		}
	}

	@Test
	fun aTapOnAnItemSelectsItAndClicksItAndOneOnTheDisabledItemDoesNot() {
		show { scenario ->
			tap(text(scenario, DISABLED))
			tap(text(scenario, "Close"))
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 1, the last on Close" } }
			now { activity ->
				assertTrue("Close is selected", item(activity, "Close").createAccessibilityNodeInfo().isSelected)
				assertFalse("Add is not selected", item(activity, "Add").createAccessibilityNodeInfo().isSelected)
				assertFalse("the disabled item is told it is disabled", item(activity, DISABLED).createAccessibilityNodeInfo().isEnabled)
			}
		}
	}

	@Test
	fun aModalRailExpandsOverAScrimFromTheCollapsedRailAndCollapsesBackIntoIt() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val collapsed = now { rail(it, "Visible").width }
			now { activity -> near("the collapsed modal rail's width", 96, collapsed, activity.resources.displayMetrics.density) }
			val expanding = paneWidths(MODAL) { toggle(it, "Expand the modal rail") }
			val expanded = now { checkNotNull(pane(it, MODAL)).width }
			now { activity -> near("the expanded modal rail's width, its least with its short labels", 220, expanded, activity.resources.displayMetrics.density) }
			assertTrue("the modal rail expands from the collapsed rail's width: $expanding", abs(expanding.first() - collapsed) <= 1)
			assertTrue("the modal rail is between its ends through $expanding", expanding.all { it in collapsed..expanded })
			assertTrue("the modal rail only widens through $expanding", expanding.zipWithNext().all { (before, after) -> before <= after })
			assertTrue("the modal rail widens through widths between its ends: $expanding", expanding.any { it in collapsed + 1 until expanded })

			val collapsing = paneWidths(MODAL) { toggle(it, "Collapse the modal rail") }
			assertTrue("the modal rail is between its ends through $collapsing", collapsing.all { it in collapsed..expanded })
			assertTrue("the modal rail only narrows through $collapsing", collapsing.zipWithNext().all { (before, after) -> before >= after })
			assertTrue("the modal rail narrows through widths between its ends: $collapsing", collapsing.any { it in collapsed + 1 until expanded })
			assertEquals("the modal rail leaves its layer as wide as the collapsed rail", collapsed, collapsing.last())
			// The spring passes collapsed and comes back while the rail's width holds at its end, and the rail stays in
			// its layer until the spring settles.
			await("the modal rail to leave its layer") { now { pane(it, MODAL) == null } }
			now { activity -> assertEquals("its items are back in the collapsed rail", collapsed, rail(activity, "Visible").width) }
		}
	}

	@Test
	fun aTapOnTheRailDoesNotCollapseTheModalRailAndBackATapOnTheScrimAndAClickOnAnItemDo() = show { scenario ->
		expand(scenario)
		// The app collapses the rail itself after the tap, which leaves the line as it was unless the tap asked.
		tap(belowItems(MODAL, "Hidden"))
		now { toggle(it, "Collapse the modal rail") }
		collapsed(scenario, MODAL, "nothing yet")

		expand(scenario)
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
		collapsed(scenario, MODAL, "back")

		expand(scenario)
		val (x, y) = now { activity ->
			val rail = onScreen(checkNotNull(pane(activity, MODAL)))
			(rail.right + onScreen(activity.findViewById(android.R.id.content)).right) / 2 to rail.centerY()
		}
		tap(x, y)
		collapsed(scenario, MODAL, "a tap outside")

		expand(scenario)
		tap(Text("", now { onScreen(item(it, "Hidden")) }))
		texts(scenario, { pane(it, MODAL) == null }) { texts -> texts.any { it.text == "Clicks: 1, the last on Hidden" } }
		now { activity -> assertTrue("Hidden is selected", item(activity, "Hidden").createAccessibilityNodeInfo().isSelected) }
	}

	@Test
	fun aSlowDragPastHalfwayAndAFlingTowardItsEdgeHideTheHidingRailAndAShorterSlowDragDoesNot() = show { scenario ->
		tap(text(scenario, "Show hiding rail"))
		awaitShown(HIDING)
		val width = now { checkNotNull(pane(it, HIDING)).width }
		dragSlowly(middle(HIDING), -width / 3)
		awaitShown(HIDING)
		texts(scenario) { texts -> texts.any { it.text == "Collapse asked by: nothing yet" } }

		dragSlowly(middle(HIDING), -width * 2 / 3)
		collapsed(scenario, HIDING, "a drag")

		tap(text(scenario, "Show hiding rail"))
		awaitShown(HIDING)
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
		collapsed(scenario, HIDING, "back")

		tap(text(scenario, "Show hiding rail"))
		awaitShown(HIDING)
		val from = middle(HIDING)
		fling(from, Text("", Rect(from.bounds).apply { offset(-now { dp(it, FLUNG) }, 0) }))
		collapsed(scenario, HIDING, "a drag")
	}

	// Android shows a gesture's progress to a callback from Android 14 on.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureFromTheLeftWidensAndShortensTheModalRailAndCollapsesItOnceItCompletes() = byGestures { scenario ->
		choose("Navigation rails")
		texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
		expand(scenario)
		EdgeFinger(scenario, fromRight = false).use { finger ->
			finger.moveTo(1 / 3f)
			await("the gesture to widen the modal rail and shorten it") {
				now { activity -> checkNotNull(pane(activity, MODAL)).let { it.scaleX > 1f && it.scaleY < 1f } }
			}
			now { activity ->
				val left = onScreen(checkNotNull(pane(activity, MODAL))).left
				assertTrue("the rail scales about its left edge, at $left px", abs(left - onScreen(activity.findViewById(android.R.id.content)).left) <= 1)
			}
		}
		collapsed(scenario, MODAL, "back")
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureFromTheRightNarrowsTheModalRailAndOneThatIsCancelledLeavesItAsItWas() = byGestures { scenario ->
		choose("Navigation rails")
		texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
		expand(scenario)
		EdgeFinger(scenario, fromRight = true).use { finger ->
			finger.moveTo(1 / 3f)
			await("the gesture to narrow the modal rail and shorten it") {
				now { activity -> checkNotNull(pane(activity, MODAL)).let { it.scaleX < 1f && it.scaleY < 1f } }
			}
			finger.moveTo(0f)
		}
		await("the modal rail to come back to its size") {
			now { activity -> checkNotNull(pane(activity, MODAL)).let { it.scaleX == 1f && it.scaleY == 1f } }
		}
		texts(scenario) { texts -> texts.any { it.text == "Collapse asked by: nothing yet" } }
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Navigation rails")
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
			check(scenario)
		}
	}

	private fun expanded(activity: GpuiActivity): Boolean {
		val add = item(activity, "Add")
		return abs(left(beside(activity, add)) - left(add) - dp(activity, 68)) <= 1
	}

	private fun expand(scenario: ActivityScenario<GpuiActivity>) {
		now { toggle(it, "Expand the modal rail") }
		await("the modal rail to be expanded") { now { activity -> (pane(activity, MODAL)?.width ?: 0) >= dp(activity, 220) - 1 } }
	}

	private fun awaitShown(title: String) {
		await("the rail titled $title to be shown") {
			now { activity ->
				val rail = pane(activity, title) ?: return@now false
				onScreen(rail).left == onScreen(activity.findViewById(android.R.id.content)).left
			}
		}
	}

	private fun collapsed(scenario: ActivityScenario<GpuiActivity>, title: String, by: String) {
		texts(scenario, { pane(it, title) == null }) { texts -> texts.any { it.text == "Collapse asked by: $by" } }
	}

	private fun pane(activity: GpuiActivity, title: String): View? =
		views(activity.findViewById(android.R.id.content)).firstOrNull { it.accessibilityPaneTitle?.toString() == title }

	private fun middle(title: String): Text = now { Text("", onScreen(checkNotNull(pane(it, title)))) }

	private fun belowItems(title: String, last: String): Text = now { activity ->
		val pane = onScreen(checkNotNull(pane(activity, title)))
		Text("", Rect(pane.left, onScreen(item(activity, last)).bottom, pane.right, pane.bottom))
	}

	private fun paneWidths(title: String, start: (GpuiActivity) -> Unit): List<Int> =
		frames({ pane(it, title)?.width }, start).filterNotNull()

	private fun dragSlowly(from: Text, dx: Int) {
		val down = SystemClock.uptimeMillis()
		val at = { moved: Int -> Text("", Rect(from.bounds).apply { offset(moved, 0) }) }
		touch(at(0), MotionEvent.ACTION_DOWN, down)
		for (step in 1..DRAG_STEPS) {
			SystemClock.sleep(25)
			touch(at(dx * step / DRAG_STEPS), MotionEvent.ACTION_MOVE, down)
		}
		SystemClock.sleep(150)
		touch(at(dx), MotionEvent.ACTION_MOVE, down)
		touch(at(dx), MotionEvent.ACTION_UP, down)
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label }

	private fun toggle(activity: GpuiActivity, label: String) {
		check(described(activity, label).performAccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, null)) { "$label cannot be clicked" }
	}

	private fun item(activity: GpuiActivity, label: String): View =
		generateSequence(element(activity, label)) { it.parent as View }.first { it.createAccessibilityNodeInfo().collectionItemInfo != null }

	private fun pill(item: View): View = views(item).first { it !== item && it.background != null }

	private fun isInside(view: View, ancestor: View): Boolean =
		generateSequence(view) { it.parent as? View }.any { it === ancestor }

	private fun icon(activity: GpuiActivity, item: View): GpuiView.FlatInspection =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_SVG).first { isInside(it.host, item) }

	private fun labelsIn(activity: GpuiActivity, item: View): List<GpuiView.FlatInspection> =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT).filter { isInside(it.host, item) }

	private fun under(activity: GpuiActivity, item: View): GpuiView.FlatInspection = labelsIn(activity, item)[0]

	private fun beside(activity: GpuiActivity, item: View): GpuiView.FlatInspection = labelsIn(activity, item)[1]

	private fun rail(activity: GpuiActivity, label: String = "Add"): View = item(activity, label).parent as View

	private fun left(view: View): Int = IntArray(2).also(view::getLocationOnScreen)[0]

	private fun left(node: GpuiView.FlatInspection): Int = onScreen(node).left

	private fun top(view: View): Int = IntArray(2).also(view::getLocationOnScreen)[1]

	private fun top(node: GpuiView.FlatInspection): Int = onScreen(node).top

	private fun dp(activity: GpuiActivity, dp: Int): Int = (dp * activity.resources.displayMetrics.density).roundToInt()

	private fun near(what: String, dp: Int, px: Int, density: Float) {
		assertTrue("$what is $px px, not $dp dp", abs(px - dp * density) <= 1f)
	}

	private fun read(): List<String> {
		val texts = ArrayList<String>()
		fun collect(node: AccessibilityNodeInfo) {
			node.text?.let { texts += it.toString() }
			for (index in 0 until node.childCount) node.getChild(index)?.let(::collect)
		}
		InstrumentationRegistry.getInstrumentation().uiAutomation.rootInActiveWindow?.let(::collect)
		return texts
	}

	private companion object {
		val LABELS = listOf("Add", "Search all your files", "Close", "Disabled")

		const val DISABLED = "Disabled"

		const val MODAL = "Modal rail"
		const val HIDING = "Hiding rail"

		const val FLUNG = 96

		const val DRAG_STEPS = 20

		// Scale duration so slow emulator frames (100–300 ms apart) still observe mid-animation state.
		const val SLOW = 10
	}
}
