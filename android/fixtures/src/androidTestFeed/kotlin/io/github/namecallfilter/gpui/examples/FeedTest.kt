package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class FeedTest {
	@Test
	fun aNewPostComesInSightAtTheTopOfAFeedThatIsAtItsTop() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)

			tap(start[NEW])

			val rows = shown(scenario) { it.count == start.count + 1 }.rows
			assertTrue("${rows[0].text} is newer than ${start.rows[0].text}", rows[0].number > start.rows[0].number)
			assertEquals(start.rows[0].text, rows[1].text)
			assertFalse(onActivity(scenario) { list(it).canScrollVertically(-1) })
		}
	}

	@Test
	fun aNewPostLeavesAFeedThatIsScrolledALittleWhereItIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			scenario.onActivity { list(it).scrollBy(0, 30) }
			val reading = shown(scenario) { it.rows[0].bounds != start.rows[0].bounds }.rows

			tap(start[NEW])

			val after = shown(scenario) { it.count == start.count + 1 }.rows
			assertEquals(reading, after)
		}
	}

	@Test
	fun thePostAtTheTopOfThoseInSightIsHiddenAndTheOnesUnderItStayWhereTheyAre() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			scenario.onActivity { list(it).scrollBy(0, 2_050) }
			shown(scenario) { it.rows[0].text != start.rows[0].text }
			// The post that goes is a tall one, and the one before it is not: a feed that kept that one
			// where the tall one was would move the ones under it.
			scenario.onActivity { activity ->
				val slots = slots(activity)
				val tall = slots.maxOf { it.height }
				list(activity).scrollBy(0, slots.first { it.top > 0 && it.height == tall }.top)
			}
			val reading = shown(scenario) { true }.rows

			tap(start[HIDE])

			val after = shown(scenario) { it.count == start.count - 1 }.rows
			assertFalse("${reading[0].text} is hidden", after.any { it.text == reading[0].text })
			assertEquals(reading.drop(1), after.filter { it.bounds.top >= reading[1].bounds.top })
		}
	}

	@Test
	fun postsThatAreShownStayWhereTheyAreAsTheOnesAboveThemComeToBeShown() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			scenario.onActivity { list(it).scrollBy(0, 20_000) }
			shown(scenario) { it.rows[0].text != start.rows[0].text }

			// The feed has views for about as many posts above the ones in sight as it has in sight.
			val (blanks, post, top) = onActivity(scenario) { activity ->
				val list = list(activity)
				list.scrollBy(0, -list.height * 3 / 2)
				val slots = slots(activity)
				val shown = slots.first { it.childCount > 0 }
				Triple(slots.count { it.childCount == 0 }, shown.getChildAt(0), shown.top)
			}
			assertTrue("the feed shows a blank for a post it has no views for", blanks > 0)

			shown(scenario) { true }
			assertEquals(top, onActivity(scenario) { (post.parent as View).top })
		}
	}

	@Test
	fun aPostFarDownComesToTheBottomOfTheFeedOneCutOffAtTheTopComesToTheTopAndOneInSightStays() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)

			tap(start[REVEAL])
			shown(scenario) { rows -> rows.any { it.text == POST } }
			val (bottom, end) = onActivity(scenario) { slotOf(it).bottom to list(it).height }
			assertEquals("the post comes in full sight at the bottom of the feed", end, bottom)

			scenario.onActivity { activity -> list(activity).scrollBy(0, slotOf(activity).let { it.top + it.height / 2 }) }
			shown(scenario) { true }
			tap(start[REVEAL])
			await("the post to come to the top") { onActivity(scenario) { slotOf(it).top == 0 } }

			scenario.onActivity { list(it).scrollBy(0, -list(it).height / 3) }
			val top = onActivity(scenario) { slotOf(it).top }
			tap(start[REVEAL])
			// A post that the host was told to reveal would move within a few frames.
			SystemClock.sleep(500)
			assertEquals("a post in full sight stays where it is", top, onActivity(scenario) { slotOf(it).top })
		}
	}

	private fun slotOf(activity: GpuiActivity): View {
		val list = list(activity)
		var view = textView(activity, POST)
		while (view.parent !== list) view = view.parent as View
		return view
	}

	@Test
	fun aPullFarEnoughDownFromTheTopBringsANewPostAndAShortOneDoesNot() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val density = onActivity(scenario) { it.resources.displayMetrics.density }

			pull(start.rows[0], (240 * density).toInt())

			val rows = shown(scenario) { it.count == start.count + 1 }.rows
			assertTrue("${rows[0].text} is newer than ${start.rows[0].text}", rows[0].number > start.rows[0].number)

			pull(rows[0], (40 * density).toInt())
			// A pull that the host told the app of would bring a post within a few frames.
			SystemClock.sleep(500)
			assertEquals("a short pull brings no post", start.count + 1, shown(scenario) { true }.count)
		}
	}

	@Test
	fun aPullShowsThatTheFeedRefreshesInItsColorsBelowItsOffset() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val density = onActivity(scenario) { it.resources.displayMetrics.density }
			val by = (240 * density).toInt()

			val down = hold(start.rows[0], by)
			val (drawn, middle) = onActivity(scenario) { Drawn(list(it)) to (list(it).width / density / 2).toInt() }
			lift(start.rows[0], by, down)

			// A pull this far takes the indicator to its lowest, 96 dp down, so its 40 dp circle is centered 76 dp lower.
			val center = REFRESH_OFFSET + 76
			assertEquals(hex(REFRESH_CONTAINER_COLOR), hex(drawn.at(middle, center)))
			val circle = (-10..10).flatMap { dx -> (-10..10).map { dy -> drawn.at(middle + dx, center + dy) } }
			assertTrue("the spinner is drawn in ${hex(REFRESH_COLOR)}", REFRESH_COLOR in circle)
			assertNotEquals("the circle comes down from the offset", hex(REFRESH_CONTAINER_COLOR), hex(drawn.at(middle, 76)))
		}
	}

	private fun hex(color: Int) = Integer.toHexString(color)

	private val List<Text>.count: Int get() = this[0].text.removeSuffix(" posts").toInt()

	private val List<Text>.rows: List<Text> get() = drop(4)

	private val Text.number: Int get() = text.removePrefix("Post ").toInt()

	private fun started(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		texts(scenario) { it.size >= 4 }
		scenario.onActivity { list(it).scrollBy(0, -3_000_000) }
		return texts(scenario, { rowsShown(it) && !list(it).isLayoutRequested && !list(it).canScrollVertically(-1) }) {
			it.size > 4
		}
	}

	private fun shown(scenario: ActivityScenario<GpuiActivity>, ready: (List<Text>) -> Boolean): List<Text> =
		texts(scenario, { rowsShown(it) && atRest(it) }) { it.size > 4 && ready(it) }

	private fun pull(from: Text, by: Int) = lift(from, by, hold(from, by))

	// Returns when the finger went down.
	private fun hold(from: Text, by: Int): Long {
		val down = SystemClock.uptimeMillis()
		touch(from, MotionEvent.ACTION_DOWN, down)
		val x = from.bounds.exactCenterX()
		val y = from.bounds.exactCenterY()
		val steps = 10
		for (step in 1..steps) {
			SystemClock.sleep(25)
			val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), MotionEvent.ACTION_MOVE, x, y + by * step / steps, 0)
			event.source = InputDevice.SOURCE_TOUCHSCREEN
			inject(event)
			event.recycle()
		}
		return down
	}

	private fun lift(from: Text, by: Int, down: Long) {
		val x = from.bounds.exactCenterX()
		val y = from.bounds.exactCenterY()
		val up = MotionEvent.obtain(down, SystemClock.uptimeMillis(), MotionEvent.ACTION_UP, x, y + by, 0)
		up.source = InputDevice.SOURCE_TOUCHSCREEN
		inject(up)
		up.recycle()
	}

	private companion object {
		const val NEW = 1
		const val HIDE = 2
		const val REVEAL = 3

		const val POST = "Post 150"

		// The feed fixture's REFRESH_OFFSET in dp, REFRESH_COLOR and REFRESH_CONTAINER_COLOR.
		const val REFRESH_OFFSET = 48
		const val REFRESH_COLOR = 0xFF5865F2.toInt()
		const val REFRESH_CONTAINER_COLOR = 0xFF2B2D31.toInt()
	}
}
