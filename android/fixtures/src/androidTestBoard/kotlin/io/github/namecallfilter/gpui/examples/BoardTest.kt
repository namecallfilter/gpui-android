package io.github.namecallfilter.gpui.examples

import android.content.res.Resources
import android.graphics.Rect
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.ViewConfiguration
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BoardTest {
	@Test
	fun aHeldCardFollowsTheFingerToTheOtherColumnAndNothingScrollsUnderIt() {
		show { scenario ->
			val card = card(scenario, 2)
			val target = card(scenario, CARDS + 4)
			val finger = Finger(card)
			said(scenario, "Holding Card 2")
			finger.moveTo(target)
			assertFollows(scenario, 2, target)
			finger.lift()
			said(scenario, "Moved Card 2 to Done at 4")
			titled(scenario, "To do: ${CARDS - 1}", "Done: ${CARDS + 1}")
			assertEquals("the column stays where it was", target.top, card(scenario, 2).top)
			assertEquals("the card below moved up", card, card(scenario, 3))
			saysNoMore(scenario, "Moved Card 2 to Done at 4")
		}
	}

	@Test
	fun aFingerThatMovesBeforeTheHoldScrollsTheColumnItIsOn() {
		show { scenario ->
			for (first in listOf(0, CARDS)) {
				val card = card(scenario, first + 4)
				val finger = Finger(card)
				finger.moveBy(0f, -3 * CARD_HEIGHT * DP)
				finger.rest()
				SystemClock.sleep(ViewConfiguration.getLongPressTimeout().toLong())
				finger.lift()
				await("the column of Card ${first + 4} to scroll") { card(scenario, first + 4).top < card.top - CARD_HEIGHT * DP }
			}
			saysNoMore(scenario, "Nothing yet")
		}
	}

	@Test
	fun aTapOpensACardAndAHoldThatLiftsWithoutMovingPutsItWhereItWas() {
		show { scenario ->
			val card = card(scenario, 1)
			val at = Text("", card)
			tap(at)
			said(scenario, "Opened Card 1")
			val finger = Finger(card)
			said(scenario, "Holding Card 1")
			finger.lift()
			saysNoMore(scenario, "Moved Card 1 to To do at 1")
		}
	}

	@Test
	fun aCardHeldAtTheEdgeOfItsListScrollsItsOwnRowAwayAndStillFollowsTheFinger() {
		show { scenario ->
			val card = card(scenario, 0)
			val screen = onActivity(scenario) { activity -> Rect().also(gpuiView(activity)::getGlobalVisibleRect) }
			val finger = Finger(card)
			said(scenario, "Holding Card 0")
			// The list ends above the navigation bar, which is less than half of a card high.
			val edge = Rect(card).apply { offsetTo(left, screen.bottom - 3 * height() / 2) }
			finger.moveTo(edge)
			// By then the row that the finger picked the card up from is long out of view.
			await("the list to scroll to its end") { texts(scenario).any { it.text == "Card ${CARDS - 1}" } }
			assertFollows(scenario, 0, edge)
			val back = Rect(edge).apply { offset(0, -4 * height()) }
			finger.moveTo(back)
			assertFollows(scenario, 0, back)
			finger.lift()
			val moved = Regex("Moved Card 0 to To do at (\\d+)")
			val (line) = texts(scenario) { it.isNotEmpty() && moved.matches(it[0].text) }
			val place = moved.matchEntire(line.text)!!.groupValues[1].toInt()
			assertTrue("Card 0 is at $place, near the end", place in CARDS / 2 until CARDS)
		}
	}

	@Test
	fun aCancelledTouchPutsTheHeldCardBack() {
		show { scenario ->
			val card = card(scenario, 2)
			val finger = Finger(card)
			said(scenario, "Holding Card 2")
			finger.moveTo(card(scenario, CARDS + 4))
			finger.cancel()
			saysNoMore(scenario, "Put Card 2 back")
			assertEquals(card, card(scenario, 2))
		}
	}

	@Test
	fun aSecondFingerEndsTheHold() {
		show { scenario ->
			val down = SystemClock.uptimeMillis()
			val card = Text("", card(scenario, 1))
			// Its long press is the other card's.
			val other = Text("", shown(scenario, "\u2606${CARDS + 1}"))
			fingers(MotionEvent.ACTION_DOWN, down, 0 to card)
			fingers(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to card, 1 to other)
			SystemClock.sleep(2L * ViewConfiguration.getLongPressTimeout())
			said(scenario, "Nothing yet")
			fingers(second(MotionEvent.ACTION_POINTER_UP), down, 0 to card, 1 to other)
			fingers(MotionEvent.ACTION_UP, down, 0 to card)
		}
	}

	@Test
	fun aHoldOnAButtonThatTakesNoLongPressPicksUpTheCardItIsIn() {
		show { scenario ->
			val star = shown(scenario, "\u26062")
			tap(Text("", star))
			said(scenario, "Starred Card 2")
			val finger = Finger(star)
			said(scenario, "Holding Card 2")
			finger.moveBy(0f, 2 * CARD_HEIGHT * DP)
			finger.lift()
			saysNoMore(scenario, "Moved Card 2 to To do at 4")
		}
	}

	@Test
	fun aLongPressOfAChildOrOfTheListsRowIsNotTheCards() {
		show { scenario ->
			val menu = Finger(shown(scenario, "Menu ${CARDS + 3}"))
			said(scenario, "Menu of Card ${CARDS + 3}")
			menu.moveBy(0f, 2 * CARD_HEIGHT * DP)
			menu.lift()
			saysNoMore(scenario, "Menu of Card ${CARDS + 3}")

			val number = Finger(shown(scenario, "#1"))
			SystemClock.sleep(2L * ViewConfiguration.getLongPressTimeout())
			repeat(8) { number.moveBy(0f, CARD_HEIGHT * DP / 4) }
			number.lift()
			said(scenario, "Reordered Card 1")
		}
	}

	private fun show(test: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			// The app outlives the activity, with what the last test did. That may be to scroll, of which it says nothing.
			val (last, card) = texts(scenario) { texts -> texts.any { it.text.startsWith("Card ") } }.let { texts ->
				texts[0].text to texts.first { it.text.startsWith("Card ") }.text
			}
			if (last == "Nothing yet") {
				onActivity(scenario) { click(it, card) }
				said(scenario, "Opened $card")
			}
			val line = texts(scenario)[0].text
			onActivity(scenario) { click(it, line) }
			said(scenario, "Nothing yet")
			titled(scenario, "To do: $CARDS", "Done: $CARDS")
			await("the cards to be shown") { texts(scenario).any { it.text == "Card 0" } }
			test(scenario)
		}
	}

	private fun said(scenario: ActivityScenario<GpuiActivity>, line: String) {
		texts(scenario) { it.isNotEmpty() && it[0].text == line }
	}

	private fun saysNoMore(scenario: ActivityScenario<GpuiActivity>, line: String) {
		said(scenario, line)
		SystemClock.sleep(2L * ViewConfiguration.getLongPressTimeout())
		assertEquals(line, texts(scenario) { it.isNotEmpty() }[0].text)
	}

	private fun titled(scenario: ActivityScenario<GpuiActivity>, vararg titles: String) {
		texts(scenario) { texts -> titles.all { title -> texts.any { it.text == title } } }
	}

	private fun texts(scenario: ActivityScenario<GpuiActivity>): List<Text> = texts(scenario) { it.isNotEmpty() }

	private fun shown(scenario: ActivityScenario<GpuiActivity>, text: String): Rect =
		texts(scenario) { texts -> texts.any { it.text == text } }.last { it.text == text }.bounds

	private fun card(scenario: ActivityScenario<GpuiActivity>, card: Int): Rect = shown(scenario, "Card $card")

	// The held card is drawn last, over the one that it was picked up from. It is a little larger than that one.
	private fun assertFollows(scenario: ActivityScenario<GpuiActivity>, card: Int, target: Rect) {
		val held = card(scenario, card)
		assertEquals("across", target.exactCenterX(), held.exactCenterX(), 8 * DP)
		assertEquals("down", target.exactCenterY(), held.exactCenterY(), 4 * DP)
	}
}

private class Finger(at: Rect) {
	private val down = SystemClock.uptimeMillis()
	private var x = at.exactCenterX()
	private var y = at.exactCenterY()

	init {
		send(MotionEvent.ACTION_DOWN)
	}

	// 25 ms spacing avoids Android's 20 ms touch-resampling window.
	fun moveBy(dx: Float, dy: Float) {
		repeat(STEPS) {
			SystemClock.sleep(25)
			x += dx / STEPS
			y += dy / STEPS
			send(MotionEvent.ACTION_MOVE)
		}
	}

	fun moveTo(to: Rect) = moveBy(to.exactCenterX() - x, to.exactCenterY() - y)

	fun rest() {
		SystemClock.sleep(150)
		send(MotionEvent.ACTION_MOVE)
	}

	fun lift() = send(MotionEvent.ACTION_UP)

	fun cancel() = send(MotionEvent.ACTION_CANCEL)

	private fun send(action: Int) {
		val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
		event.source = InputDevice.SOURCE_TOUCHSCREEN
		inject(event)
		event.recycle()
	}
}

private val DP = Resources.getSystem().displayMetrics.density

private const val CARDS = 30

private const val CARD_HEIGHT = 56

private const val STEPS = 5
