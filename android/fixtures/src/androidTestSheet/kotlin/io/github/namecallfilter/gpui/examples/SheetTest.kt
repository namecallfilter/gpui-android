package io.github.namecallfilter.gpui.examples

import android.view.View
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class SheetTest {
	@Test
	fun aListIsAsTallAsItsRowsAndScrollsOnceTheSheetHasNoMoreRoom() = growsAndScrolls(uniform = false)

	@Test
	fun aUniformListIsAsTallAsItsRowsAndScrollsOnceTheSheetHasNoMoreRoom() = growsAndScrolls(uniform = true)

	private fun growsAndScrolls(uniform: Boolean) = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		start(scenario, uniform)
		assertHeight(scenario, START * ROW_HEIGHT)

		change(scenario, "Add")
		assertHeight(scenario, (START + 1) * ROW_HEIGHT)
		change(scenario, "Grow")
		assertHeight(scenario, (START + 1.5f) * ROW_HEIGHT)
		change(scenario, "Remove")
		assertHeight(scenario, (START + 0.5f) * ROW_HEIGHT)

		change(scenario, "Add many")
		val (height, scrolls, views) = onActivity(scenario) { rows(it).run { Triple(height, scrolls(this), childCount) } }
		assertTrue("the sheet has room for more than $height px of rows", abs(height - dp(scenario, MAX_HEIGHT - TITLE_HEIGHT)) <= 1f)
		assertTrue("the list scrolls", scrolls)
		assertTrue("the list has $views views for its rows", views <= 10)
	}

	@Test
	fun aListThatFollowsItsEndStaysThereInEveryFrameAsItGrowsToItsLargestHeight() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			start(scenario, uniform = false)
			var count = START
			var scrolling = 0
			while (scrolling < 3) {
				check(count < 20) { "$count rows do not fill the sheet" }
				count += 1
				val ends = frames({ lastEnd(it) }) { click(it, "Add") }
				assertEquals("the end of the last row is that of the list in every frame, with $count rows", ends.map { 0 }, ends)
				assertEquals(count, onActivity(scenario) { rows(it).adapter!!.itemCount })
				if (onActivity(scenario) { scrolls(rows(it)) }) scrolling += 1
			}
		}
	}

	@Test
	fun aListThatGrowsWhileItsSheetIsHiddenIsAsTallAsItsRowsOnceItIsShown() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			start(scenario, uniform = false)
			hide(scenario)
			click(scenario, "Add")
			click(scenario, "Show")
			await(scenario) { settled(it) && rows(it).isShown && rows(it).adapter!!.itemCount == START + 1 }
			assertHeight(scenario, (START + 1) * ROW_HEIGHT)

			hide(scenario)
			click(scenario, "Add many")
			click(scenario, "Show")
			await(scenario) { settled(it) && rows(it).isShown && scrolls(rows(it)) }
			assertEquals("the last row is at the end of the list", 0, onActivity(scenario, ::lastEnd))
		}
	}

	// The app keeps its window, and the sheet in it, from one test to the next.
	private fun start(scenario: ActivityScenario<GpuiActivity>, uniform: Boolean) {
		await(scenario, ::given)
		click(scenario, "Reset")
		await(scenario) { settled(it) && rows(it).adapter!!.itemCount == START && elementOrNull(it, "List") != null }
		if (!uniform) return
		click(scenario, "List")
		await(scenario) { settled(it) && elementOrNull(it, "Uniform") != null }
	}

	private fun hide(scenario: ActivityScenario<GpuiActivity>) {
		click(scenario, "Hide")
		await(scenario) { !rows(it).isShown }
	}

	private fun click(scenario: ActivityScenario<GpuiActivity>, label: String) {
		await(scenario) { elementOrNull(it, label) != null }
		scenario.onActivity { click(it, label) }
	}

	private fun change(scenario: ActivityScenario<GpuiActivity>, label: String) {
		val before = onActivity(scenario) { total(rows(it)) to rows(it).height }
		click(scenario, label)
		await(scenario) { settled(it) && total(rows(it)) to rows(it).height != before }
	}

	private fun assertHeight(scenario: ActivityScenario<GpuiActivity>, dp: Float) {
		val rows = onActivity(scenario, ::rows)
		val expected = dp(scenario, dp)
		assertTrue("the list is ${rows.height} px tall, not $expected px", abs(rows.height - expected) <= rows.childCount)
		assertEquals("the list ends where its last row does", 0, onActivity(scenario, ::lastEnd))
		assertFalse("the list has room for its rows", onActivity(scenario) { scrolls(rows(it)) })
	}

	private fun await(scenario: ActivityScenario<GpuiActivity>, done: (GpuiActivity) -> Boolean) =
		await("the sheet") { onActivity(scenario, done) }

	private fun rows(activity: GpuiActivity): RecyclerView =
		checkNotNull(find(activity.findViewById(android.R.id.content))) { "the sheet has no list" }

	private fun find(view: View): RecyclerView? = view as? RecyclerView
		?: (view as? ViewGroup)?.let { group -> (0 until group.childCount).firstNotNullOfOrNull { find(group.getChildAt(it)) } }

	private fun settled(activity: GpuiActivity): Boolean {
		val rows = rows(activity)
		val slots = (0 until rows.childCount).map { rows.getChildAt(it) as ViewGroup }
		return !rows.isLayoutRequested && slots.all { it.childCount > 0 || !it.willNotDraw() }
	}

	private fun total(rows: RecyclerView): Int = rows.adapter!!.itemCount

	private fun scrolls(rows: RecyclerView): Boolean = rows.canScrollVertically(-1) || rows.canScrollVertically(1)

	// How far the end of the last row is from that of the list, in pixels.
	private fun lastEnd(activity: GpuiActivity): Int? {
		val rows = rows(activity)
		return rows.findViewHolderForAdapterPosition(total(rows) - 1)?.itemView?.let { rows.height - it.bottom }
	}

	private fun dp(scenario: ActivityScenario<GpuiActivity>, dp: Float): Float = onActivity(scenario) { dp * it.resources.displayMetrics.density }

	private companion object {
		// The sheet fixture's START, TITLE_HEIGHT, ROW_HEIGHT and MAX_HEIGHT.
		const val START = 3
		const val TITLE_HEIGHT = 60f
		const val ROW_HEIGHT = 40f
		const val MAX_HEIGHT = 300f
	}
}
