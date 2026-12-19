package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ToolbarsTest {
	@Test
	fun aTapOnAFloatingToolbarBesideItsItemsClicksNothingUnderItAndOneOnAnItemClicksIt() = show { scenario ->
		val (empty, beside) = onActivity(scenario) { activity ->
			val search = onScreen(described(activity, "Search"))
			// The toolbar's padding is 8 dp wide, before the 48 dp place of its first item, whose 40 dp button is in its
			// middle: 8 dp before the button is 4 dp into the padding.
			point(search.left - dp(activity, 8), search.centerY()) to point(beside(activity, "Floating"), search.centerY())
		}
		tap(empty)
		// What the tap told the app has been shown by then.
		SystemClock.sleep(500)
		assertEquals("the line under the toolbar is not clicked", "Clicked: nothing", clicked(scenario))
		tap(beside)
		texts(scenario) { texts -> texts.any { it.text.startsWith("Clicked: Floating line ") } }
		tap(onScreen(scenario, "Search"))
		texts(scenario) { texts -> texts.any { it.text == "Clicked: Search" } }
		tap(onScreen(scenario, "Add"))
		texts(scenario) { texts -> texts.any { it.text == "Clicked: Add" } }
	}

	@Test
	fun eachFabIs56DpWhileItsToolbarIsExpandedAnd80DpWhileItIsCollapsedWithTheToolbarsItemsHidden() = show {
		now { activity ->
			for (fab in FABS) near("$fab expanded", 56, described(activity, fab).width, activity)
			assertTrue("Search is shown", described(activity, "Search").isShown)
		}
		now(::toggle)
		// The items are hidden once the toolbars come to rest, a frame or more after their FABs grow to 80 dp.
		await("the FABs to be collapsed and the items hidden") {
			now { activity ->
				FABS.all { abs(described(activity, it).width - dp(activity, 80)) <= 1 } &&
					listOf("Search", "Down").none { anyLabelled(activity, it).isShown }
			}
		}
		now { activity -> for (fab in FABS) near("$fab's height, collapsed", 80, described(activity, fab).height, activity) }
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun whileTouchExplorationIsOnTheFloatingToolbarsStayExpandedWithTheSwitchOff() = show {
		withTouchExploration {
			now(::toggle)
			await("the switch to be off") { now { !described(it, "Expanded").createAccessibilityNodeInfo().isChecked } }
			// A toolbar that collapses has its FAB grow off 56 dp long before half a second is up.
			val until = SystemClock.uptimeMillis() + 500
			while (SystemClock.uptimeMillis() < until) {
				now { activity -> for (fab in FABS) near("$fab with the switch off", 56, described(activity, fab).width, activity) }
				SystemClock.sleep(16)
			}
			now { activity -> assertTrue("Search is shown", described(activity, "Search").isShown) }
		}
		await("the FABs to collapse once touch exploration is off") {
			now { activity -> FABS.all { abs(described(activity, it).width - dp(activity, 80)) <= 1 } }
		}
	}

	@Test
	fun theVerticalToolbarShortensItsColumnTowardItsFabWhoseBottomStaysWhereItIs() = show {
		val bottom = now { activity ->
			// Its padding, 8 dp at each end, and two 48 dp items.
			near("the expanded column's height", 112, column(activity).height, activity)
			onScreen(described(activity, "New")).bottom
		}
		now(::toggle)
		await("the vertical toolbar to be collapsed") {
			now { activity -> abs(described(activity, "New").height - dp(activity, 80)) <= 1 && !anyLabelled(activity, "Down").isShown }
		}
		now { activity ->
			assertEquals("the collapsed column's height", 0, column(activity).height)
			assertTrue("the FAB's bottom stays where it was", abs(onScreen(described(activity, "New")).bottom - bottom) <= 1)
		}
	}

	@Test
	fun theToolbarWithEndsNarrowsAndWidensBetweenItsWidthsAsItCollapsesAndExpands() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val expanded = now { toolbar(it).width }
			// Its padding, 8 dp at each end, and four 48 dp items.
			now { near("the expanded toolbar's width", 208, expanded, it) }
			val collapsing = widths(::toolbar) { toggle(it) }
			val collapsed = now { toolbar(it).width }
			// Its padding and its two items between its ends.
			now { near("the collapsed toolbar's width", 112, collapsed, it) }
			assertTrue("the toolbar is between its widths through $collapsing", collapsing.all { it in collapsed..expanded })
			assertTrue("the toolbar narrows through widths between them: $collapsing", collapsing.any { it in collapsed + 1 until expanded })
			assertEquals("the toolbar's last frame as it moves is as wide as at rest", collapsed, collapsing.last())
			assertFalse("its leading item is hidden", now { anyLabelled(it, "Menu").isShown })

			val expanding = widths(::toolbar) { toggle(it) }
			assertEquals("the toolbar is as wide as it was expanded", expanded, now { toolbar(it).width })
			assertTrue("the toolbar is never narrower than collapsed through $expanding", expanding.all { it >= collapsed })
			assertTrue("the toolbar widens through widths between them: $expanding", expanding.any { it in collapsed + 1 until expanded })
			assertTrue("its trailing item is shown", now { anyLabelled(it, "Close").isShown })
		}
	}

	@Test
	fun theFloatingToolbarLeavesItsListAsTheListScrollsUpAndComesBackAsItScrollsDown() = show { scenario ->
		val (shown, out) = now { activity -> top(activity, "Add") to dp(activity, 96) }
		flingUntil(scenario, "Floating", down = false, "the toolbar to be out by 96 dp") { now { abs(top(it, "Add") - shown - out) <= 1 } }
		flingUntil(scenario, "Floating", down = true, "the toolbar to be back") { now { abs(top(it, "Add") - shown) <= 1 } }
	}

	@Test
	fun theDockedToolbarCollapsesAsItsListScrollsUpAndComesBackAsItScrollsDown() = show { scenario ->
		val (shown, height) = now { activity ->
			val content = activity.findViewById<View>(android.R.id.content)
			val safe = insets(content, WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
			// The bar is 64 dp tall above the safe area, and its top moves down as it collapses from its top.
			top(activity, "Look up") to dp(activity, 64) + safe.bottom
		}
		flingUntil(scenario, "Docked", down = false, "the bar to be collapsed") { now { abs(top(it, "Look up") - shown - height) <= 1 } }
		flingUntil(scenario, "Docked", down = true, "the bar to be back") { now { abs(top(it, "Look up") - shown) <= 1 } }
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Toolbars")
			texts(scenario) { texts -> texts.any { it.text == "Clicked: nothing" } }
			check(scenario)
		}
	}

	private fun clicked(scenario: ActivityScenario<GpuiActivity>): String =
		texts(scenario) { true }.first { it.text.startsWith("Clicked: ") }.text

	private fun lines(scenario: ActivityScenario<GpuiActivity>, list: String): List<Text> =
		texts(scenario) { true }.filter { it.text.startsWith("$list line ") }.sortedBy { it.bounds.top }

	private fun flingUntil(scenario: ActivityScenario<GpuiActivity>, list: String, down: Boolean, what: String, done: () -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!done()) {
			check(SystemClock.uptimeMillis() < deadline) { "waited ten seconds for $what" }
			val lines = lines(scenario, list)
			val x = now { beside(it, list) }
			val (from, to) = if (down) lines.first() to lines.last() else lines.last() to lines.first()
			fling(point(x, from.bounds.centerY()), point(x, to.bounds.centerY()))
			// The list flings on for a while after the finger lifts.
			SystemClock.sleep(500)
		}
	}

	private fun beside(activity: GpuiActivity, list: String): Int = onScreen(element(activity, "$list line 1")).left + dp(activity, 4)

	private fun top(activity: GpuiActivity, label: String): Int = onScreen(described(activity, label)).top

	private fun toggle(activity: GpuiActivity) {
		check(described(activity, "Expanded").performAccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, null)) { "the switch cannot be clicked" }
	}

	private fun toolbar(activity: GpuiActivity): View =
		generateSequence(described(activity, "Find").parent as? View) { it.parent as? View }.first { it.background != null }

	private fun column(activity: GpuiActivity): View =
		generateSequence(anyLabelled(activity, "Down").parent as? View) { it.parent as? View }.first { it.background != null }

	// findViewsWithText skips hidden views, so walk the view tree directly.
	private fun anyLabelled(activity: GpuiActivity, label: String): View =
		views(activity.findViewById(android.R.id.content)).single { it.contentDescription?.toString() == label }

	private fun point(x: Int, y: Int): Text = Text("", Rect(x, y, x, y))

	private fun dp(activity: GpuiActivity, dp: Int): Int = (dp * activity.resources.displayMetrics.density).roundToInt()

	private fun near(what: String, dp: Int, px: Int, activity: GpuiActivity) {
		assertTrue("$what is $px px, not $dp dp", abs(px - dp * activity.resources.displayMetrics.density) <= 1f)
	}

	private companion object {
		val FABS = listOf("Add", "New")

		// Scale duration so slow emulator frames (100–300 ms apart) still observe mid-animation state.
		const val SLOW = 10
	}
}
