package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.recyclerview.widget.RecyclerView
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

private const val PAGES = 10

private const val BLOCK = 3_000L

@RunWith(AndroidJUnit4::class)
class PagerTest {
	@Test
	fun aPageFillsThePagerAndAFlingSettlesOnTheNextPageOnly() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val size = started(scenario, vertical = false)
			assertEquals("page 0 fills the pager", Rect(0, 0, size.width, size.height), settled(scenario, "Page 0"))

			flingAlong(scenario, vertical = false)

			assertEquals("a fling goes on to page 1 and no further", Rect(0, 0, size.width, size.height), settled(scenario, "Page 1"))
			texts(scenario) { texts -> texts.any { it.text == "Page 1 of $PAGES" } }
		}
	}

	@Test
	fun aFlingSettlesOnAPageWhileTheAppThreadIsBlocked() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val size = started(scenario, vertical = false)

			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			// The app takes the click, and then sleeps.
			SystemClock.sleep(300)
			flingAlong(scenario, vertical = false)
			await("the pager to settle on page 1") { onActivity(scenario) { frameOf(it, "Page 1")?.left == 0 } }
			val blocked = SystemClock.uptimeMillis() - clicked < BLOCK

			assertEquals("page 1 fills the pager", Rect(0, 0, size.width, size.height), onActivity(scenario) { frameOf(it, "Page 1") })
			assertTrue("the pager settled while the app thread was blocked", blocked)
		}
	}

	@Test
	fun aVerticalPagerSettlesOnThePageBelow() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val size = started(scenario, vertical = true)
			assertEquals("page 0 fills the pager", Rect(0, 0, size.width, size.height), settled(scenario, "Page 0"))

			flingAlong(scenario, vertical = true)

			assertEquals("a fling goes on to page 1", Rect(0, 0, size.width, size.height), settled(scenario, "Page 1"))
		}
	}

	@Test
	fun theLastPageIsRevealedWithThePagerToItselfThoughItIsOnlyAsWideAsItsText() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val size = started(scenario, vertical = false)

			onActivity(scenario) { click(it, "Last") }

			val last = PAGES - 1
			val page = settled(scenario, "Page $last")
			assertTrue("the last page is only as wide as its text", page.width() < size.width)
			assertEquals("the last page is at the start of the pager", 0, page.left)
			assertEquals("the last page has the pager to itself", listOf(Rect(0, 0, size.width, size.height)), onActivity(scenario) { slotsInSight(it) })
			texts(scenario) { texts -> texts.any { it.text == "Page $last of $PAGES" } }
		}
	}

	@Test
	fun thePagerComesToRestWhenTheAppMovesItWhileItSettles() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val size = started(scenario, vertical = false)

			// A pager let go of half way to the next page settles this way.
			onActivity(scenario) { (list(it) as RecyclerView).smoothScrollBy(size.width / 2, 0) }
			onActivity(scenario) { click(it, "Last") }

			assertEquals("the last page is at the start of the pager", 0, settled(scenario, "Page ${PAGES - 1}").left)
			assertEquals(
				"the pager is at rest, so a touch on a page is not taken to stop it",
				RecyclerView.SCROLL_STATE_IDLE,
				onActivity(scenario) { (list(it) as RecyclerView).scrollState },
			)
		}
	}

	private data class Size(val width: Int, val height: Int)

	private fun started(scenario: ActivityScenario<GpuiActivity>, vertical: Boolean): Size {
		val turn = if (vertical) "Side by side" else "One above another"
		val other = if (vertical) "One above another" else "Side by side"
		val label = texts(scenario) { texts -> texts.any { it.text == turn || it.text == other } }.first { it.text == turn || it.text == other }
		if (label.text != turn) tap(label)
		texts(scenario) { texts -> texts.any { it.text == turn } }
		scenario.onActivity { list(it).scrollBy(-3_000_000, -3_000_000) }
		settled(scenario, "Page 0")
		return onActivity(scenario) { Size(list(it).width, list(it).height) }
	}

	private fun flingAlong(scenario: ActivityScenario<GpuiActivity>, vertical: Boolean) {
		val bounds = onActivity(scenario) { activity ->
			val at = IntArray(2).also { list(activity).getLocationOnScreen(it) }
			Rect(at[0], at[1], at[0] + list(activity).width, at[1] + list(activity).height)
		}
		val (from, to) = if (vertical) {
			Rect(bounds.centerX(), bounds.bottom - 100, bounds.centerX(), bounds.bottom - 100) to
				Rect(bounds.centerX(), bounds.top + 100, bounds.centerX(), bounds.top + 100)
		} else {
			Rect(bounds.right - 100, bounds.centerY(), bounds.right - 100, bounds.centerY()) to
				Rect(bounds.left + 100, bounds.centerY(), bounds.left + 100, bounds.centerY())
		}
		fling(Text("", from), Text("", to))
	}

	private fun settled(scenario: ActivityScenario<GpuiActivity>, text: String): Rect {
		var frame: Rect? = null
		await("the pager to show $text at rest") {
			val before = onActivity(scenario) { if (rowsShown(it)) frameOf(it, text) else null }
			SystemClock.sleep(100)
			frame = onActivity(scenario) { frameOf(it, text) }
			before != null && before == frame
		}
		return checkNotNull(frame)
	}

	private fun slotsInSight(activity: GpuiActivity): List<Rect> {
		val list = list(activity)
		return slots(activity).map { Rect(it.left, it.top, it.right, it.bottom) }.filter { it.intersects(0, 0, list.width, list.height) }
	}

	private fun frameOf(activity: GpuiActivity, text: String): Rect? {
		val page = boxOrNull(activity, text) ?: return null
		val list = IntArray(2).also { list(activity).getLocationOnScreen(it) }
		val hostAt = IntArray(2).also { page.host.getLocationOnScreen(it) }
		val left = hostAt[0] + page.left - list[0]
		val top = hostAt[1] + page.top - list[1]
		return Rect(left, top, left + page.width, top + page.height)
	}
}
