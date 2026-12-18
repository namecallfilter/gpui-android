package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ChatTest {
	@Test
	fun theLogStartsAtItsLastMessageAndHasViewsForFewOfItsMessages() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val rows = started(scenario).rows

			assertInOrder(rows)
			assertAtItsEnd(scenario)
			val slots = onActivity(scenario) { list(it).childCount }
			assertTrue("the log has $slots views for its ten thousand messages", slots < 100)
		}
	}

	@Test
	fun olderMessagesComeAboveTheFirstAndTheOnesInSightStayWhereTheyAre() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			scenario.onActivity { list(it).scrollBy(0, -5_000) }
			val reading = shown(scenario) { it.rows.last().text != "Message ${START - 1}" }.rows

			tap(start[OLDER])

			val after = shown(scenario) { it.count == START + BROUGHT }.rows
			assertEquals(reading, after)

			scenario.onActivity { list(it).scrollBy(0, 1_000) }
			val below = shown(scenario) { it.rows.first().number > reading.first().number }.rows
			assertInOrder(below)

			scenario.onActivity { list(it).scrollBy(0, -3_000_000) }
			shown(scenario) { it.rows.first().text.startsWith("Earlier") }
			scenario.onActivity { list(it).scrollBy(0, -3_000_000) }
			val oldest = shown(scenario) { it.rows.first().text == "Earlier message $BROUGHT" }.rows
			assertEquals((BROUGHT downTo BROUGHT - 2).map { "Earlier message $it" }, oldest.take(3).map { it.text })
		}
	}

	@Test
	fun aLogAtItsLastMessageStaysThereAndIsNotScrolledAsMessagesCome() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)

			tap(start[STREAM])
			var seen = ""
			texts(scenario, { activity ->
				seen = sight(activity)
				!list(activity).isLayoutRequested
			}) {
				check(it.rows.isNotEmpty()) { "no message is in sight: $seen" }
				// Each message comes as a blank that its view then takes the place of, and every third is taller than a blank.
				assertEquals("the last message that came is the last in sight", "Message ${it.count - 1}", it.rows.last().text)
				assertTrue("the log is not scrolled", it.none { text -> text.text == "Latest" })
				it.count >= START + 40
			}
			tap(start[STREAM])

			val rows = shown(scenario) { it[STREAM].text == "Stream" }
			assertEquals("Message ${rows.count - 1}", rows.rows.last().text)
			assertInOrder(rows.rows)
			assertAtItsEnd(scenario)
		}
	}

	@Test
	fun aLogAtItsLastMessageStaysThereAndIsNotScrolledAsItShrinksAndGrows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			val height = onActivity(scenario) { list(it).height }

			val shrunk = frames({ pinned(it) to list(it).height }) { content(it).setPadding(0, 0, 0, height / 2) }
			val grown = frames({ pinned(it) to list(it).height }) { content(it).setPadding(0, 0, 0, 0) }

			assertTrue("the log shrank, through $shrunk", shrunk.last().second < height)
			assertEquals("the log grew back, through $grown", height, grown.last().second)
			assertEquals("the log is at its last message in every frame", (shrunk + grown).map { true }, (shrunk + grown).map { it.first })
			assertAtItsEnd(scenario)
		}
	}

	@Test
	fun aLogThatIsScrolledAwayAndBackToItsLastMessageStaysThereAsMessagesCome() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			scenario.onActivity { list(it).scrollBy(0, -500) }
			shown(scenario) { texts -> texts.any { it.text == "Latest" } }
			scenario.onActivity { list(it).scrollBy(0, 3_000_000) }
			shown(scenario) { texts -> texts.none { it.text == "Latest" } }

			tap(start[SEND])

			val rows = shown(scenario) { it.count == START + 1 }
			assertEquals("Message $START", rows.rows.last().text)
			assertTrue("the log is not scrolled", rows.none { it.text == "Latest" })
			assertAtItsEnd(scenario)
		}
	}

	@Test
	fun aLogThatIsFlungWhileMessagesComeStaysWhereItWasFlungTo() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start[STREAM])
			texts(scenario) { it.count > START }

			fling(start.rows.first(), start.rows.last())

			val flung = shown(scenario) { true }
			val last = flung.rows.last().number
			assertTrue("the log was flung to message $last", last < START - start.rows.size)
			assertInOrder(flung.rows)

			val later = shown(scenario) { it.count >= flung.count + 10 }
			assertEquals(flung.rows, later.rows)
			tap(start[STREAM])
		}
	}

	@Test
	fun aLogThatIsAwayFromItsLastMessageGoesBackToIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			scenario.onActivity { list(it).scrollBy(0, -30) }
			val latest = shown(scenario) { texts -> texts.any { it.text == "Latest" } }.first { it.text == "Latest" }
			scenario.onActivity { list(it).scrollBy(0, -5_000) }
			shown(scenario) { it.rows.last().text != start.rows.last().text }

			// The log is still going the way it was flung when it is asked to go back.
			fling(start.rows.first(), start.rows.last())
			tap(latest)

			val back = shown(scenario) { texts -> texts.none { it.text == "Latest" } }.rows
			assertEquals("Message ${START - 1}", back.last().text)
			assertInOrder(back)
			assertAtItsEnd(scenario)
		}
	}

	@Test
	fun aLogThatStartsOverShowsItsLastMessagesFromTheFirstFrameThatShowsItStartedOver() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start[OLDER])
			shown(scenario) { it.count == START + BROUGHT }

			// For each frame: whether it shows the log started over, and whether each message in sight is shown.
			val frames = frames({ activity -> (elementOrNull(activity, "$START messages") != null) to rowsShown(activity) }) {
				click(it, "Reset")
			}

			val first = frames.indexOfFirst { it.first }
			assertTrue("a frame shows the log started over", first >= 0)
			assertEquals("the frames from the first that shows the log started over show each message in sight", frames.drop(first).map { true to true }, frames.drop(first))
			assertAtItsEnd(scenario)
		}
	}

	@Test
	fun aNewActivityShowsTheLogWhereItWasScrolledTo() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			scenario.onActivity { list(it).scrollBy(0, -5_050) }
			shown(scenario) { it.rows.last().text != "Message ${START - 1}" }
			// All but a little of the highest message in sight goes above the top of the log, which is
			// more of it than a blank is high. The log then goes a little way on and less of it back,
			// which leaves it with the messages in sight that it had on the way.
			scenario.onActivity { activity ->
				val log = list(activity)
				log.scrollBy(0, slots(activity).maxBy { it.height }.bottom - 20)
				log.scrollBy(0, 5)
				log.scrollBy(0, -2)
			}
			val reading = shown(scenario) { it.rows.last().text != "Message ${START - 1}" }.rows

			scenario.recreate()

			val after = texts(scenario, { rowsShown(it) && !list(it).isLayoutRequested }) { it.rows.isNotEmpty() }.rows
			assertEquals(reading, after)
		}
	}

	@Test
	fun aNewActivityShowsTheLogFromItsLastMessage() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)

			scenario.recreate()

			val rows = shown(scenario) { it.rows.last().text == "Message ${START - 1}" }.rows
			assertInOrder(rows)
			assertAtItsEnd(scenario)
		}
	}

	private val List<Text>.count: Int get() = this[0].text.removeSuffix(" messages").toInt()

	private val List<Text>.rows: List<Text>
		get() = filter { it.text.startsWith("Message ") || it.text.startsWith("Earlier message ") }

	private val Text.number: Int get() = text.removePrefix("Message ").toInt()

	private fun assertInOrder(rows: List<Text>) {
		val first = rows.first().number
		assertEquals(rows.indices.map { "Message ${first + it}" }, rows.map { it.text })
		rows.zipWithNext { above, below ->
			assertTrue("${below.text} is under ${above.text}", above.bounds.bottom <= below.bounds.top)
		}
	}

	private fun assertAtItsEnd(scenario: ActivityScenario<GpuiActivity>) {
		val (bottom, height) = onActivity(scenario) { slots(it).last().bottom to list(it).height }
		assertEquals("the last message ends where the log does", height, bottom)
	}

	// The last message ends where the log does, and the app has not been told that the log is scrolled.
	private fun pinned(activity: GpuiActivity): Boolean {
		val log = list(activity) as RecyclerView
		val last = log.findViewHolderForAdapterPosition(log.adapter!!.itemCount - 1)?.itemView
		return last?.bottom == log.height && elementOrNull(activity, "Latest") == null
	}

	private fun content(activity: GpuiActivity): ViewGroup = activity.findViewById(android.R.id.content)

	private fun sight(activity: GpuiActivity): String {
		val log = list(activity) as RecyclerView
		val slots = slots(activity).joinToString("; ") { slot ->
			val row = slot.getChildAt(0)
			val shows = if (row == null) {
				"a blank"
			} else {
				val inSight = if (row.getGlobalVisibleRect(Rect())) "in sight" else "out of sight"
				"its row at ${row.top} to ${row.bottom} px in it, $inSight"
			}
			"${slot.top} to ${slot.bottom} px with $shows"
		}
		return "the log has ${log.adapter?.itemCount} rows and is ${log.height} px high, with slots at $slots"
	}

	private fun started(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		val before = shown(scenario) { it.size >= 5 }
		if (atItsStart(before)) return before
		tap(before[RESET])
		return shown(scenario, ::atItsStart)
	}

	private fun atItsStart(texts: List<Text>): Boolean =
		texts.count == START &&
			texts[STREAM].text == "Stream" &&
			texts.rows.last().text == "Message ${START - 1}" &&
			texts.none { it.text == "Latest" }

	private fun shown(scenario: ActivityScenario<GpuiActivity>, ready: (List<Text>) -> Boolean): List<Text> =
		texts(scenario, { rowsShown(it) && atRest(it) }) { it.rows.isNotEmpty() && ready(it) }

	private companion object {
		const val START = 10_000

		const val BROUGHT = 50

		const val OLDER = 1
		const val SEND = 2
		const val STREAM = 3
		const val RESET = 4
	}
}
