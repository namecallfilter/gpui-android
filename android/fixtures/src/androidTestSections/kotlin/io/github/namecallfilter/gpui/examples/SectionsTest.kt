package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.accessibility.AccessibilityEvent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

private const val ROWS = 49

private const val BLOCK = 3_000L

@RunWith(AndroidJUnit4::class)
class SectionsTest {
	@Test
	fun aHeaderStaysAtTheTopOfTheListUntilTheNextHeaderPushesItOut() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (header, row) = started(scenario, lanes = 1)

			scenario.onActivity { list(it).scrollBy(0, 5 * row) }
			assertEquals("section 0's header stays at the top", Span(0, header), span(scenario, "Section 0"))

			scenario.onActivity { list(it).scrollBy(0, (ROWS - 6) * row) }
			val next = span(scenario, "Section 1")
			scenario.onActivity { list(it).scrollBy(0, next.top - header / 2) }
			val pushed = span(scenario, "Section 1")
			val out = onActivity(scenario) { span(it, "Section 0") }
			assertEquals("section 0's header is half way out", -header / 2, out.top, 1)
			assertEquals("section 1's header pushes section 0's out", pushed.top, out.bottom)

			scenario.onActivity { list(it).scrollBy(0, header) }
			assertEquals("section 1's header takes its place", Span(0, header), span(scenario, "Section 1"))
			scenario.onActivity { list(it).requestLayout() }
			span(scenario, "1.1")
			scenario.onActivity { list(it).scrollBy(0, -header) }
			assertEquals("section 1's header is back where it was, laid out again meanwhile", pushed, span(scenario, "Section 1"))
		}
	}

	@Test
	fun aHeaderStaysAtTheTopAndIsPushedOutWhileTheAppThreadIsBlocked() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (header, row) = started(scenario, lanes = 1)
			scenario.onActivity { list(it).scrollBy(0, (ROWS - 2) * row) }
			val next = span(scenario, "Section 1")

			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			// The app takes the click, and then sleeps.
			SystemClock.sleep(300)
			val (out, pushed) = onActivity(scenario) {
				list(it).scrollBy(0, next.top - header / 2)
				span(it, "Section 0") to span(it, "Section 1")
			}
			val pinned = onActivity(scenario) {
				list(it).scrollBy(0, header)
				span(it, "Section 1")
			}
			val blocked = SystemClock.uptimeMillis() - clicked < BLOCK

			assertEquals("section 0's header is half way out", -header / 2, out.top, 1)
			assertEquals("section 1's header pushes section 0's out", pushed.top, out.bottom)
			assertEquals("section 1's header takes its place", Span(0, header), pinned)
			assertTrue("the list was scrolled while the app thread was blocked", blocked)
		}
	}

	@Test
	fun aRowFarDownTheListIsRevealedUnderTheHeaderOfItsSection() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (header) = started(scenario, lanes = 1)

			onActivity(scenario) { click(it, "Reveal") }

			val row = span(scenario, "10.24")
			val length = onActivity(scenario) { list(it).height }
			assertEquals("the row is in the middle of the list", length, row.top + row.bottom, 1)
			assertEquals("the header of the row's section is at the top", Span(0, header), span(scenario, "Section 10"))
		}
	}

	@Test
	fun aTapOnTheHeaderAtTheTopReachesIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (_, row) = started(scenario, lanes = 1)
			scenario.onActivity { list(it).scrollBy(0, 5 * row) }
			span(scenario, "Section 0")

			tap(texts(scenario) { true }.first { it.text == "Section 0" })

			texts(scenario) { texts -> texts.any { it.text == "Tapped section 0" } }
		}
	}

	@Test
	fun anAccessibilityEventOfTheListTellsOfTheRowsUnderTheHeaderAtTheTop() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (_, row) = started(scenario, lanes = 1)
			scenario.onActivity { list(it).scrollBy(0, 5 * row) }
			span(scenario, "Section 0")

			val (event, slots) = onActivity(scenario) { activity ->
				val list = list(activity)
				@Suppress("DEPRECATION") // `AccessibilityEvent()` is API 30, and the tests run on API 29 too.
				val event = AccessibilityEvent.obtain()
				list.onInitializeAccessibilityEvent(event)
				(event.fromIndex to event.toIndex) to slots(activity)
			}

			val (from, to) = event
			assertTrue("the event tells of rows $from to $to, past the header", from > 0 && to > from)
			assertEquals("the list has each of its slots once", slots.size, slots.toSet().size)
		}
	}

	@Test
	fun inLanesAHeaderTakesTheWidthOfTheListAndStaysAtTheTop() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (header, row) = started(scenario, lanes = 3)
			val (width, headerWidth, rowWidth) = onActivity(scenario) {
				Triple(list(it).width, element(it, "Section 0").width, element(it, "0.1").width)
			}
			assertEquals("a header takes the list's width", width, headerWidth)
			assertEquals("a row takes a lane's width", width / 3, rowWidth)

			scenario.onActivity { list(it).scrollBy(0, 5 * row) }

			assertEquals("section 0's header stays at the top", Span(0, header), span(scenario, "Section 0"))
			assertEquals("section 0's header still takes the list's width", width, onActivity(scenario) { element(it, "Section 0").width })
		}
	}

	private data class Span(val top: Int, val bottom: Int)

	private fun started(scenario: ActivityScenario<GpuiActivity>, lanes: Int): Pair<Int, Int> {
		val other = if (lanes == 1) 3 else 1
		val label = texts(scenario) { texts -> texts.any { it.text.endsWith(" lanes") } }.first { it.text.endsWith(" lanes") }
		if (label.text != "$other lanes") tap(label)
		texts(scenario) { texts -> texts.any { it.text == "$other lanes" } }
		scenario.onActivity { list(it).scrollBy(0, -3_000_000) }
		val header = span(scenario, "Section 0")
		assertEquals("the list is at its start", 0, header.top)
		val row = span(scenario, "0.1")
		return header.bottom - header.top to row.bottom - row.top
	}

	private fun span(scenario: ActivityScenario<GpuiActivity>, text: String): Span {
		await("the list to show $text at rest") {
			onActivity(scenario) { shown(it) && atRest(it) && textNodeOrNull(it, text) != null }
		}
		return onActivity(scenario) { span(it, text) }
	}

	private fun span(activity: GpuiActivity, text: String): Span {
		val list = IntArray(2).also { list(activity).getLocationOnScreen(it) }
		val element = element(activity, text)
		val at = IntArray(2).also { element.getLocationOnScreen(it) }
		val top = at[1] - list[1]
		return Span(top, top + element.height)
	}

	private fun shown(activity: GpuiActivity): Boolean = given(activity) && slots(activity).all { it.childCount > 0 || !it.willNotDraw() || it.top < 0 }

	private fun assertEquals(message: String, expected: Int, actual: Int, tolerance: Int) =
		assertTrue("$message: $actual, not $expected", abs(actual - expected) <= tolerance)
}
