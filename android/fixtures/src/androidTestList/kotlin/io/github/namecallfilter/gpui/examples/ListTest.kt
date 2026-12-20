package io.github.namecallfilter.gpui.examples

import android.view.Choreographer
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class ListTest {
	@Test
	fun theListShowsTheRowsInSightAndHasViewsForFewOfItsRows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val rows = started(scenario).rows

			assertEquals(rows.indices.map { "Row $it" }, rows.map { it.text })
			rows.zipWithNext { above, below ->
				assertTrue("${below.text} is under ${above.text}", above.bounds.bottom <= below.bounds.top)
			}
			val slots = onActivity(scenario) { list(it).childCount }
			assertTrue("the list has $slots views for its ten thousand rows", slots < 100)
		}
	}

	@Test
	fun aFlingGoesFarDownTheListAndEveryRowInSightIsShown() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario).rows

			fling(start.last(), start.first())

			val rows = shown(scenario) { true }.rows
			val first = rows.first().text.removePrefix("Row ").toInt()
			assertTrue("the list was flung to row $first", first > start.size)
			assertEquals(rows.indices.map { "Row ${first + it}" }, rows.map { it.text })
		}
	}

	@Test
	fun aRowFarDownTheListIsClicked() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			scenario.onActivity { list(it).scrollBy(0, 20_000) }
			val rows = shown(scenario) { it.rows.first().text != "Row 0" }.rows
			val row = rows[rows.size / 2]

			tap(row)

			shown(scenario) { it[0].text == "Clicked ${row.text.lowercase()}" }
			val color = onActivity(scenario) { color(it, row.text) }
			assertEquals("the row that was clicked is drawn as the last one clicked", 0xFF4752C4.toInt(), color)
		}
	}

	@Test
	fun theListKeepsWhatRecyclerViewTellsOfItAndOffersItsOwnActionBesideItsScrolls() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			val info = onActivity(scenario) { list(it).createAccessibilityNodeInfo() }
			assertEquals(RecyclerView::class.java.name, info.className)
			assertNotNull(info.collectionInfo)
			assertTrue(AccessibilityAction.ACTION_SCROLL_FORWARD in info.actionList)
			assertEquals("rows", info.viewIdResourceName)
			assertEquals("Feed", AccessibilityNodeInfoCompat.wrap(info).roleDescription?.toString())
			val top = info.actionList.single { it.label?.toString() == "Back to top" }

			assertTrue(onActivity(scenario) { list(it).performAccessibilityAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD, null) })
			shown(scenario) { it.rows.first().text != "Row 0" }
			assertTrue(onActivity(scenario) { list(it).performAccessibilityAction(top.id, null) })
			shown(scenario) { it.rows.first().text == "Row 0" }
		}
	}

	@Test
	fun theListLosesMostOfItsRowsAndGetsThemBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)

			tap(start[1])
			val few = shown(scenario) { it[1].text == "Show 10000 rows" }.rows
			assertEquals((0 until 5).map { "Row $it" }, few.map { it.text })

			tap(start[1])
			val many = shown(scenario) { it[1].text == "Show 5 rows" }.rows
			assertEquals(start.rows.map { it.text }, many.map { it.text })
		}
	}

	@Test
	fun aListThatIsScrolledFarDownShowsTheRowsItIsLeftWith() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			scenario.onActivity { list(it).scrollBy(0, 20_000) }
			shown(scenario) { it.rows.first().text != "Row 0" }

			tap(start[1])

			val few = shown(scenario) { it[1].text == "Show 10000 rows" }.rows
			assertEquals((0 until 5).map { "Row $it" }, few.map { it.text })
		}
	}

	@Test
	fun aNewActivityIsGivenTheRowsItShows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val row = started(scenario).rows[2]
			tap(row)
			val clicked = "Clicked ${row.text.lowercase()}"
			shown(scenario) { it[0].text == clicked }

			scenario.recreate()

			val rows = shown(scenario) { it[0].text == clicked }.rows
			assertTrue("the list shows rows", rows.size > 5)
		}
	}

	@Test
	fun aNewActivityShowsTheListWhereItWasScrolledTo() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			scenario.onActivity { list(it).scrollBy(0, 20_050) }
			val before = shown(scenario) { it.rows.first().text != "Row 0" }.rows

			scenario.recreate()

			val after = texts(scenario, { rowsShown(it) && !list(it).isLayoutRequested }) { it.size > 4 }.rows
			assertEquals(before, after)
		}
	}

	@Test
	fun aNewActivityShowsTheRowsFromItsFirstLayoutAndAListScrolledRightAfterStaysWhereItIsScrolledTo() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			scenario.onActivity { list(it).scrollBy(0, 20_050) }
			shown(scenario) { it.rows.first().text != "Row 0" }

			var shownFirst: Boolean? = null
			scenario.onActivity { old ->
				whenNewListIsLaidOut(old) { activity ->
					shownFirst = slots(activity).all { it.childCount > 0 }
					list(activity).scrollBy(0, -3_000_000)
				}
			}
			scenario.recreate()

			shown(scenario) { it.rows.first().text == "Row 0" }
			assertEquals("the new list showed every row in sight as it was first laid out", true, shownFirst)
			scenario.recreate()
			shown(scenario) { it.rows.first().text == "Row 0" }
		}
	}

	@Test
	fun theMiddleRowFarDownTheListComesToTheMiddleOfTheList() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)

			tap(start[2])

			shown(scenario) { rows -> rows.any { it.text == "Row 5000" } }
			val (twiceItsMiddle, length) = onActivity(scenario) { activity ->
				val list = list(activity)
				var slot: View = textNode(activity, "Row 5000").host
				while (slot.parent !== list) slot = slot.parent as View
				(slot.top + slot.bottom) to list.height
			}
			assertTrue("the row is in the middle of the list: $twiceItsMiddle / 2 of $length", abs(twiceItsMiddle - length) <= 1)
		}
	}

	@Test
	fun aGlideTakesTheListFromFarDownBackToItsTopAFrameAtATime() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			farDown(scenario)
			withAnimators(scenario) {
				val frames = frames(::scrolled) { click(it, "Top") }

				assertEquals("the list glides to its top, through $frames", 0, frames.last())
				assertTrue("the list never turns back, through $frames", frames.zipWithNext().all { (from, to) -> to <= from })
				assertTrue("the list passes through more than a jump would, through $frames", frames.count { it in 1 until frames.first() } >= 3)
			}
			assertEquals("Row 0", shown(scenario) { true }.rows.first().text)
		}
	}

	@Test
	fun whileAnimationsAreOffAGlideToTheTopJumpsThere() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			farDown(scenario)
			withAnimators(scenario, durationScale = 0) {
				val far = onActivity(scenario, ::scrolled)
				val frames = frames(::scrolled) { click(it, "Top") }

				assertEquals("the list is at its top, through $frames", 0, frames.last())
				assertTrue("the list jumps, through $frames", frames.all { it == far || it == 0 })
			}
		}
	}

	private fun farDown(scenario: ActivityScenario<GpuiActivity>) {
		started(scenario)
		scenario.onActivity { list(it).scrollBy(0, 20_000) }
		shown(scenario) { it.rows.first().text != "Row 0" }
	}

	private fun scrolled(activity: GpuiActivity) = (list(activity) as RecyclerView).computeVerticalScrollOffset()

	private fun whenNewListIsLaidOut(old: GpuiActivity, act: (GpuiActivity) -> Unit) {
		Choreographer.getInstance().postFrameCallback(object : Choreographer.FrameCallback {
			override fun doFrame(frameTimeNanos: Long) {
				val activity = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).singleOrNull()
				if (activity is GpuiActivity && activity !== old && given(activity) && list(activity).childCount > 0) {
					act(activity)
				} else {
					Choreographer.getInstance().postFrameCallback(this)
				}
			}
		})
	}

	private val List<Text>.rows: List<Text> get() = drop(4)

	private fun started(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		val start = texts(scenario) { it.size >= 4 }
		if (start[1].text != "Show 5 rows") tap(start[1])
		scenario.onActivity { list(it).scrollBy(0, -3_000_000) }
		return shown(scenario) { it[1].text == "Show 5 rows" && it.rows.first().text == "Row 0" }
	}

	private fun shown(scenario: ActivityScenario<GpuiActivity>, ready: (List<Text>) -> Boolean): List<Text> =
		texts(scenario, { rowsShown(it) && atRest(it) }) { it.size > 4 && ready(it) }
}
