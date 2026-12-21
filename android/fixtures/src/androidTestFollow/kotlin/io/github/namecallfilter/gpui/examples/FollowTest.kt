package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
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

@RunWith(AndroidJUnit4::class)
class FollowTest {
	@Test
	fun aFewLinesStartAtTheTopAndTheLastStaysAtTheEndOnceLinesFillTheLog() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			assertTrue("the log follows its end", start.following)
			assertTrue("line 0 is at the top of the log", onActivity(scenario) { firstAtTop(it) })

			var count = START
			var filling = 0
			while (filling < 3) {
				check(count < START + MANY) { "$count lines do not fill the log" }
				tap(start[ADD])
				count += 1
				val shown = shown(scenario) { it.count == count }
				assertTrue("the log with $count lines follows its end", shown.following)
				val (fills, atTop, atEnd) = onActivity(scenario) { Triple(fills(it), firstAtTop(it), lastAtEnd(it)) }
				if (fills) {
					filling += 1
					assertTrue("line ${count - 1} is at the end of the log", atEnd)
				} else {
					assertTrue("line 0 is at the top of the log with $count lines", atTop)
				}
			}
		}
	}

	@Test
	fun theLastLineStaysAtTheEndInEveryFrameAsTheLogGetsShorterAndTaller() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			filled(scenario)
			val height = onActivity(scenario) { log(it).height }

			val shorter = frames({ lastAtEnd(it) to log(it).height }) { content(it).setPadding(0, 0, 0, height / 2) }
			val taller = frames({ lastAtEnd(it) to log(it).height }) { content(it).setPadding(0, 0, 0, 0) }

			assertTrue("the log got shorter, through $shorter", shorter.last().second < height)
			assertEquals("the log got taller again, through $taller", height, taller.last().second)
			val frames = shorter + taller
			assertEquals("the last line is at the end of the log in every frame", frames.map { true }, frames.map { it.first })
			assertTrue("the log follows its end", shown(scenario) { true }.following)
		}
	}

	@Test
	fun theLastLineStaysAtTheEndInEveryFrameAsALineComesAboveAndAsItGrows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			filled(scenario)
			val length = onActivity(scenario) { lastLength(it) }

			val above = frames({ lastAtEnd(it) }) { click(it, "Add above") }
			val grown = frames({ lastAtEnd(it) to lastLength(it) }) { click(it, "Grow") }

			assertEquals("the log has the line that came above", START + MANY + 1, shown(scenario) { true }.count)
			assertTrue("the last line grew, through $grown", grown.last().second > length)
			assertEquals("the last line is at the end of the log in every frame", above.map { true }, above)
			assertEquals("the last line is at the end of the log in every frame", grown.map { true }, grown.map { it.first })
		}
	}

	@Test
	fun scrollingAwayStopsFollowingAndKeepsTheLinesInSightWhereTheyAreUntilTheLogIsBackAtItsEnd() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = filled(scenario)
			scenario.onActivity { log(it).scrollBy(0, -300) }
			val reading = shown(scenario) { !it.following }.rows

			tap(start[ADD])
			val added = shown(scenario) { it.count == START + MANY + 1 }
			assertEquals(reading, added.rows)
			assertFalse("the log follows its end", added.following)

			scenario.onActivity { log(it).scrollBy(0, 3_000_000) }
			shown(scenario) { it.following }
			tap(start[ADD])
			val back = shown(scenario) { it.count == START + MANY + 2 }
			assertTrue("the log follows its end", back.following)
			assertTrue("the last line is at the end of the log", onActivity(scenario) { lastAtEnd(it) })
		}
	}

	@Test
	fun aLineThatGrowsWhileTheLogIsPausedLeavesTheLinesInSightWhereTheyAre() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = filled(scenario)
			val reading = shown(scenario) { true }.rows
			val length = onActivity(scenario) { lastLength(it) }

			tap(start[GROW_PAUSED])

			await("the last line to grow") { onActivity(scenario) { lastLength(it) > length } }
			val paused = shown(scenario) { true }
			assertEquals(reading, paused.rows)
			assertFalse("the log follows its end", paused.following)
			assertFalse("the last line is at the end of the log", onActivity(scenario) { lastAtEnd(it) })

			scenario.onActivity { log(it).scrollBy(0, 3_000_000) }
			assertTrue("the log follows its end", shown(scenario) { it.following }.following)
			val grown = frames({ lastAtEnd(it) }) { click(it, "Grow") }
			assertEquals("the last line is at the end of the log in every frame", grown.map { true }, grown)
		}
	}

	@Test
	fun aLogThatFollowsNothingKeepsItsFirstLinesInSightWhereTheyAre() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start[MODE])
			shown(scenario) { it[MODE].text == "Normal" && !it.following }

			tap(start[ADD_MANY])
			val added = shown(scenario) { it.count == START + MANY }
			assertFalse("the log follows its end", added.following)
			assertTrue("line 0 is at the top of the log", onActivity(scenario) { firstAtTop(it) })

			scenario.onActivity { log(it).scrollBy(0, 3_000_000) }
			val reading = shown(scenario) { rows -> rows.rows.last().text == "Line ${START + MANY - 1}" }
			assertFalse("the log follows its end", reading.following)
			val height = onActivity(scenario) { log(it).height }
			scenario.onActivity { content(it).setPadding(0, 0, 0, height / 2) }
			await("the log to get shorter") { onActivity(scenario) { log(it).height < height } }

			val after = shown(scenario) { true }.rows
			assertEquals("the first line in sight stays where it is", reading.rows.first(), after.first())
			assertFalse("the last line is at the end of the log", onActivity(scenario) { lastAtEnd(it) })
		}
	}

	@Test
	fun aLogThatFollowsItsEndIsBackAtItsEndAfterItWasHiddenAndAfterLinesCameAndItsSizeChangedWhileItWasHidden() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = filled(scenario)

			assertBackAtItsEndAfterItWasHidden(scenario, start)

			assertTrue("the log follows its end", shown(scenario) { true }.following)
		}
	}

	@Test
	fun aLogAlignedToItsBottomIsBackAtItsEndAfterItWasHiddenAndAfterLinesCameAndItsSizeChangedWhileItWasHidden() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start[MODE])
			shown(scenario) { it[MODE].text == "Normal" }
			tap(start[ALIGNMENT])
			shown(scenario) { it[ALIGNMENT].text == "Bottom" }
			tap(start[ADD_MANY])
			shown(scenario) { it.count == START + MANY }
			assertTrue("the last line is at the end of the log", onActivity(scenario) { lastAtEnd(it) })

			assertBackAtItsEndAfterItWasHidden(scenario, start)
		}
	}

	@Test
	fun aLogThatStartsFollowingItsEndWhileItIsHiddenIsAtItsEndWhenItIsShown() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start[MODE])
			shown(scenario) { it[MODE].text == "Normal" }
			tap(start[ADD_MANY])
			shown(scenario) { it.count == START + MANY }
			assertTrue("line 0 is at the top of the log", onActivity(scenario) { firstAtTop(it) })
			tap(start[HIDE])
			await("the log to be hidden") { onActivity(scenario) { elementOrNull(it, "Show") != null && !log(it).isShown } }

			tap(start[MODE])
			await("the log to follow its end") { onActivity(scenario) { elementOrNull(it, "Tail") != null } }
			tap(start[HIDE])

			val shown = shown(scenario) { it[HIDE].text == "Hide" }
			assertEquals("Line ${START + MANY - 1}", shown.rows.last().text)
			assertTrue("the last line is at the end of the log", onActivity(scenario) { lastAtEnd(it) })
			assertTrue("the log follows its end", shown(scenario) { true }.following)
		}
	}

	// Hides the log and shows it again, then hides it, adds more lines than it shows, makes the screen shorter and shows it
	// again.
	private fun assertBackAtItsEndAfterItWasHidden(scenario: ActivityScenario<GpuiActivity>, start: List<Text>) {
		val count = shown(scenario) { true }.count
		tap(start[HIDE])
		await("the log to be hidden") { onActivity(scenario) { elementOrNull(it, "Show") != null && !log(it).isShown } }
		tap(start[HIDE])
		val shown = shown(scenario) { it[HIDE].text == "Hide" }
		assertEquals("Line ${count - 1}", shown.rows.last().text)
		assertTrue("the last line is at the end of the log", onActivity(scenario) { lastAtEnd(it) })

		val told = shown(scenario) { true }.let { it[STATUS].text.substringAfter(", ") to it[SCROLLED].text }
		tap(start[HIDE])
		await("the log to be hidden") { onActivity(scenario) { elementOrNull(it, "Show") != null && !log(it).isShown } }
		tap(start[ADD_MANY])
		await("lines to come") {
			onActivity(scenario) { activity -> listOf("following", "not following").any { elementOrNull(activity, "${count + MANY} lines, $it") != null } }
		}
		// A list that told the app where it is while hidden would do so within a few frames.
		SystemClock.sleep(500)
		assertTrue(
			"the app is told nothing of where the hidden log is",
			onActivity(scenario) { elementOrNull(it, "${count + MANY} lines, ${told.first}") != null && elementOrNull(it, told.second) != null },
		)
		val height = onActivity(scenario) { content(it).height }
		scenario.onActivity { content(it).setPadding(0, 0, 0, height / 4) }
		await("the screen to get shorter") { onActivity(scenario) { gpuiView(it).height < height } }
		tap(start[HIDE])

		val back = shown(scenario) { it[HIDE].text == "Hide" }
		assertEquals("Line ${count + MANY - 1}", back.rows.last().text)
		assertTrue("the last line is at the end of the log", onActivity(scenario) { lastAtEnd(it) })
	}

	private val List<Text>.count: Int get() = this[STATUS].text.substringBefore(" lines").toInt()

	private val List<Text>.following: Boolean get() = this[STATUS].text.endsWith(", following")

	private val List<Text>.rows: List<Text> get() = filter { it.text.startsWith("Line ") }

	// The app keeps its window, and the log in it, from one test to the next.
	private fun started(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		val before = texts(scenario) { it.size >= ROWS }
		if (!atItsStart(before)) tap(before[RESET])
		return shown(scenario, ::atItsStart)
	}

	private fun atItsStart(texts: List<Text>): Boolean =
		texts.count == START && texts.rows.size == START && texts[MODE].text == "Tail" && texts[ALIGNMENT].text == "Top" &&
			texts[HIDE].text == "Hide"

	// The log as it starts, with MANY lines added and its last line at its end.
	private fun filled(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		val start = started(scenario)
		tap(start[ADD_MANY])
		assertTrue("the log follows its end", shown(scenario) { it.count == START + MANY }.following)
		assertTrue("the last line is at the end of the log", onActivity(scenario) { lastAtEnd(it) })
		return start
	}

	private fun shown(scenario: ActivityScenario<GpuiActivity>, ready: (List<Text>) -> Boolean): List<Text> =
		texts(scenario, ::settled) { it.size > ROWS && ready(it) }

	// The log's rows are shown and it is not scrolling or waiting for a layout.
	private fun settled(activity: GpuiActivity): Boolean {
		if (!given(activity)) return false
		val log = log(activity)
		val slots = (0 until log.childCount).map { log.getChildAt(it) as ViewGroup }
		return slots.all { it.childCount > 0 || !it.willNotDraw() } && log.scrollState == RecyclerView.SCROLL_STATE_IDLE && !log.isLayoutRequested
	}

	// The log is in an element that the app can hide, so it is not always the last child of the app's root.
	private fun log(activity: GpuiActivity): RecyclerView = checkNotNull(find(activity.findViewById(android.R.id.content))) { "the app shows no log" }

	private fun find(view: View): RecyclerView? = view as? RecyclerView
		?: (view as? ViewGroup)?.let { group -> (0 until group.childCount).firstNotNullOfOrNull { find(group.getChildAt(it)) } }

	private fun firstAtTop(activity: GpuiActivity): Boolean {
		val log = log(activity)
		return log.findViewHolderForAdapterPosition(0)?.itemView?.top == log.paddingTop
	}

	private fun lastAtEnd(activity: GpuiActivity): Boolean {
		val log = log(activity)
		return log.findViewHolderForAdapterPosition(log.adapter!!.itemCount - 1)?.itemView?.bottom == log.height - log.paddingBottom
	}

	private fun lastLength(activity: GpuiActivity): Int {
		val log = log(activity)
		return checkNotNull(log.findViewHolderForAdapterPosition(log.adapter!!.itemCount - 1)) { "the last line is not laid out" }.itemView.height
	}

	private fun fills(activity: GpuiActivity): Boolean = log(activity).let { it.canScrollVertically(-1) || it.canScrollVertically(1) }

	private fun content(activity: GpuiActivity): ViewGroup = activity.findViewById(android.R.id.content)

	private companion object {
		const val STATUS = 0
		const val SCROLLED = 1
		const val ADD = 2
		const val ADD_MANY = 3
		const val GROW_PAUSED = 6
		const val MODE = 7
		const val ALIGNMENT = 8
		const val HIDE = 9
		const val RESET = 10

		// The texts above the log's lines: its status, whether it is scrolled and its nine buttons.
		const val ROWS = 11

		// The follow fixture's START and MANY.
		const val START = 3
		const val MANY = 30
	}
}
