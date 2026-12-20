package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewTreeObserver
import android.view.accessibility.AccessibilityEvent
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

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
				val shown = slots.first { it.childCount > 0 || !it.willNotDraw() }
				Triple(slots.count { it.childCount == 0 && it.willNotDraw() }, shown, shown.top)
			}
			assertTrue("the feed shows a blank for a post it has no views for", blanks > 0)

			shown(scenario) { true }
			assertEquals(top, onActivity(scenario) { post.top })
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
		var view: View = textNode(activity, POST).host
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

			// A pull this far takes the indicator to its lowest, 96 dp down, so its 48 dp circle is centered 72 dp lower.
			val center = REFRESH_OFFSET + 72
			assertEquals(hex(REFRESH_COLOR), hex(drawn.at(middle, center)))
			assertEquals("the circle is drawn around the indicator", hex(REFRESH_CONTAINER_COLOR), hex(drawn.at(middle, center + 21)))
			// Pulled half again as far as letting go refreshes from, the indicator is a soft burst turned back three quarters of
			// a turn: its ten points, 18 dp out, every 36 degrees from its right, and its valleys, 13 dp out, between them.
			val around = (0 until 360 step 18).map { degrees ->
				val angle = Math.toRadians(degrees.toDouble())
				hex(drawn.at(middle + (16 * cos(angle)).roundToInt(), center + (16 * sin(angle)).roundToInt()))
			}
			assertEquals(List(10) { listOf(hex(REFRESH_COLOR), hex(REFRESH_CONTAINER_COLOR)) }.flatten(), around)
			assertNotEquals("the circle comes down from the offset", hex(REFRESH_CONTAINER_COLOR), hex(drawn.at(middle, 72)))
		}
	}

	@Test
	fun theIndicatorGoesOnceThePullIsAnsweredAndThenTheFeedIsDrawnNoMore() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val density = onActivity(scenario) { it.resources.displayMetrics.density }

			pull(start.rows[0], (240 * density).toInt())

			shown(scenario) { it.count == start.count + 1 }
			// While the feed refreshes, the indicator rests 64 dp down, so its 48 dp circle spans the 48 dp above that.
			await("the indicator to go and the new post to come in") {
				onActivity(scenario) { activity ->
					val list = list(activity) as RecyclerView
					val drawn = Drawn(list)
					val middle = (list.width / density / 2).toInt()
					!list.isAnimating &&
						(REFRESH_OFFSET + 16..REFRESH_OFFSET + 64).none { drawn.at(middle, it) in listOf(REFRESH_COLOR, REFRESH_CONTAINER_COLOR) }
				}
			}
			var draws = 0
			val counting = ViewTreeObserver.OnDrawListener { draws++ }
			scenario.onActivity { list(it).viewTreeObserver.addOnDrawListener(counting) }
			SystemClock.sleep(500)
			scenario.onActivity { list(it).viewTreeObserver.removeOnDrawListener(counting) }
			assertTrue("the window was drawn $draws times in half a second after the indicator went", draws < 5)
		}
	}

	@Test
	fun aFeedThatDrawsItsOwnIndicatorDrawsNoneOfTheHostsAndIsToldHowFarItIsPulled() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val density = onActivity(scenario) { it.resources.displayMetrics.density }
			val by = (240 * density).toInt()
			tap(start[INDICATOR])
			val own = shown(scenario) { it[INDICATOR].text == "Own" }
			try {
				val down = hold(own.rows[0], by)
				val (drawn, middle, mark) = onActivity(scenario) { activity ->
					Triple(Drawn(list(activity)), (list(activity).width / density / 2).toInt(), element(activity, PULL_MARK).alpha)
				}
				lift(own.rows[0], by, down)

				// Pulled this far, the host's indicator would be at its lowest, its 48 dp circle spanning the 96 dp under the offset.
				val hosts = (REFRESH_OFFSET..REFRESH_OFFSET + 96).filter { drawn.at(middle, it) in listOf(REFRESH_COLOR, REFRESH_CONTAINER_COLOR) }
				assertEquals("the host draws no indicator", emptyList<Int>(), hosts)
				assertEquals("pulled half again as far as letting go refreshes from, the mark is opaque", 1f, mark, 0.01f)
				shown(scenario) { it.count == own.count + 1 }
				await("the mark to fade once the pull is answered") { onActivity(scenario) { element(it, PULL_MARK).alpha == 0f } }
			} finally {
				tap(texts(scenario) { it.size > INDICATOR }[INDICATOR])
				texts(scenario) { it[INDICATOR].text == "Material" }
			}
		}
	}

	@Test
	fun aFlingTellsTheAppThatTheFeedIsDraggedThenSettlesThenStops() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val told = start[SCROLL_STATES].text.removePrefix("Scroll states: ").substringBefore(",").toInt()

			fling(start.rows[4], start.rows[0])

			texts(scenario) { it[SCROLL_STATES].text == "Scroll states: ${told + 3}, the last [Dragging, Settling, Idle]" }
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun servicesAreToldOnceThatTheFeedRefreshesEachTimeItIsPulled() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val by = (240 * onActivity(scenario) { it.resources.displayMetrics.density }).toInt()
			val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
			val announced = CopyOnWriteArrayList<String>()
			automation.setOnAccessibilityEventListener { event ->
				if (event.eventType == AccessibilityEvent.TYPE_ANNOUNCEMENT) announced += event.text.joinToString()
			}
			try {
				servicesOn(scenario)
				pull(start.rows[0], by)
				val rows = shown(scenario) { it.count == start.count + 1 }.rows
				pull(rows[0], by)
				shown(scenario) { it.count == start.count + 2 }

				await("the second refresh to be announced") { announced.size >= 2 }
				// A refresh that went on being announced would be heard again within a few frames.
				SystemClock.sleep(500)
				assertEquals(listOf(REFRESH_LABEL, REFRESH_LABEL), announced.toList())
			} finally {
				automation.setOnAccessibilityEventListener(null)
			}
		}
	}

	private fun hex(color: Int) = Integer.toHexString(color)

	private val List<Text>.count: Int get() = this[0].text.removeSuffix(" posts").toInt()

	private val List<Text>.rows: List<Text> get() = drop(ROWS)

	private val Text.number: Int get() = text.removePrefix("Post ").toInt()

	private fun started(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		texts(scenario) { it.size >= ROWS }
		scenario.onActivity { list(it).scrollBy(0, -3_000_000) }
		return texts(scenario, { rowsShown(it) && !list(it).isLayoutRequested && !list(it).canScrollVertically(-1) }) {
			it.size > ROWS
		}
	}

	private fun shown(scenario: ActivityScenario<GpuiActivity>, ready: (List<Text>) -> Boolean): List<Text> =
		texts(scenario, { rowsShown(it) && atRest(it) }) { it.size > ROWS && ready(it) }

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
		const val INDICATOR = 4
		const val SCROLL_STATES = 5

		// The texts above the feed's rows: its count, its four buttons', its scroll states and its pull mark.
		const val ROWS = 7

		const val POST = "Post 150"

		// The feed fixture's REFRESH_OFFSET in dp, REFRESH_COLOR, REFRESH_CONTAINER_COLOR, REFRESH_LABEL and PULL_MARK.
		const val REFRESH_OFFSET = 48
		const val REFRESH_COLOR = 0xFF5865F2.toInt()
		const val REFRESH_CONTAINER_COLOR = 0xFF2B2D31.toInt()
		const val REFRESH_LABEL = "Bringing new posts"
		const val PULL_MARK = "Pull mark"
	}
}
