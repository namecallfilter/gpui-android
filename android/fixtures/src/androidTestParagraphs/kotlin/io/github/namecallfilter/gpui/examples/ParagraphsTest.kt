package io.github.namecallfilter.gpui.examples

import android.accessibilityservice.AccessibilityServiceInfo
import android.app.Activity
import android.content.ClipboardManager
import android.os.SystemClock
import android.text.Spanned
import android.text.style.ClickableSpan
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityNodeInfo
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ParagraphsTest {
	@Test
	fun aTapOnAMentionClicksItAndATapOnTheRestOfTheCardOpensTheCard() {
		show { scenario, texts ->
			val mention = texts.of(MENTION)
			tapAt(mention.bounds.left + 4 * DP, mention.bounds.exactCenterY())
			clicked(scenario, "Mention")
			tapAt(mention.bounds.right - 4 * DP, mention.bounds.exactCenterY())
			clicked(scenario, "Mention, Card opened")
		}
	}

	@Test
	fun aTapOnTheLastLineOfALinkClicksItAndATapOnTheWordsBeforeItOrBesideItsFirstLineDoesNot() {
		show { scenario, texts ->
			val terms = texts.of(TERMS)
			val line = texts.of(MENTION).bounds.height()
			assertTrue("the link runs over more than one line", terms.bounds.height() > line)
			tapAt(terms.bounds.left + 4 * DP, terms.bounds.top + 4 * DP)
			// The first line ends at a line break, short of the edge.
			tapAt(terms.bounds.right - 4 * DP, terms.bounds.top + 4 * DP)
			tapAt(terms.bounds.left + 4 * DP, terms.bounds.bottom - 4 * DP)
			clickedAndNoMore(scenario, "Terms")
		}
	}

	@Test
	fun aTapOnAnImageInAParagraphClicksItAndATapOnTheWordsAfterItDoesNot() {
		show { scenario, texts ->
			val wave = texts.of(WAVE)
			tapAt(wave.bounds.right - 4 * DP, wave.bounds.exactCenterY())
			tapAt(wave.bounds.left + 12 * DP, wave.bounds.exactCenterY())
			clickedAndNoMore(scenario, "Wave")
		}
	}

	@Test
	fun aTapOnTheStartOfAParagraphFromRightToLeftClicksItsLinkThere() {
		show { scenario, texts ->
			val hebrew = texts.of(HEBREW)
			tapAt(hebrew.bounds.left + 4 * DP, hebrew.bounds.exactCenterY())
			tapAt(hebrew.bounds.right - 4 * DP, hebrew.bounds.exactCenterY())
			clickedAndNoMore(scenario, "Hebrew link")
		}
	}

	@Test
	fun aFingerThatScrollsThePageFromALinkClicksNothing() {
		show { scenario, texts ->
			val terms = texts.of(TERMS)
			scrollFrom(scenario, terms.bounds.left + 4 * DP, terms.bounds.bottom - 4 * DP)
			onActivity(scenario) { page(it).scrollTo(0, 0) }
			val mention = texts(scenario) { it.any { text -> text.text == MENTION } }.of(MENTION)
			tapAt(mention.bounds.left + 4 * DP, mention.bounds.exactCenterY())
			clicked(scenario, "Mention")
		}
	}

	@Test
	fun anAccessibilityServiceClicksAMentionByItsSpan() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		show { scenario, _ ->
			servicesOn(scenario)
			var node: AccessibilityNodeInfo? = null
			await("a service to see $MENTION") {
				node = find(automation.rootInActiveWindow, MENTION)
				node != null
			}
			val text = checkNotNull(node).text as Spanned
			val spans = text.getSpans(0, text.length, ClickableSpan::class.java)
			assertTrue("the mention is the one span", spans.size == 1 && text.getSpanStart(spans[0]) == 0 && text.getSpanEnd(spans[0]) == 4)
			spans[0].onClick(View(InstrumentationRegistry.getInstrumentation().targetContext))
			clicked(scenario, "Mention")
		}
	}

	@Test
	fun theViewOfAMentionIsDescribedByItsWordsAndItsNodeTellsThemOnlyWithTheirSpan() {
		show { scenario, _ ->
			val (description, info) = onActivity(scenario) { textView(it, MENTION).run { contentDescription to createAccessibilityNodeInfo() } }
			assertEquals(MENTION, description?.toString())
			assertEquals(1, (info.text as Spanned).getSpans(0, info.text.length, ClickableSpan::class.java).size)
			assertNull(info.contentDescription)
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun aLongPressSelectsTheWordUnderTheFingerAndATapOnTheTextEndsTheSelection() {
		show { scenario, texts ->
			menusOn(scenario)
			val quote = texts.of(QUOTE)
			longPress(quote.bounds.right - 4 * DP, quote.bounds.bottom - 4 * DP)
			awaitMenu(android.R.string.copy)
			// The menu is over the line above the selection.
			tapAt(quote.bounds.left + 4 * DP, quote.bounds.bottom - 4 * DP)
			await("the menu to go") { menuItem(android.R.string.copy) == null }
			longPress(quote.bounds.right - 4 * DP, quote.bounds.bottom - 4 * DP)
			clickMenu(android.R.string.copy)
			copied(scenario, "it")
			await("the menu to go once it copies") { menuItem(android.R.string.copy) == null }
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun anActionOfTheAppInTheMenuOfASelectionIsGivenTheSelectedText() {
		show { scenario, texts ->
			menusOn(scenario)
			val quote = texts.of(QUOTE)
			longPress(quote.bounds.right - 4 * DP, quote.bounds.bottom - 4 * DP)
			clickMenu("Shout")
			clicked(scenario, "IT")
			await("the menu to go once the action is chosen") { menuItem(android.R.string.copy) == null }
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun theStartHandleOfASelectionMovesItsStartToTheLineAbove() {
		show { scenario, texts ->
			menusOn(scenario)
			val quote = texts.of(QUOTE)
			longPress(quote.bounds.left + 4 * DP, quote.bounds.bottom - 4 * DP)
			awaitMenu(android.R.string.copy)
			// The start handle hangs from the bottom of the line under where the selection starts, and points left.
			val x = quote.bounds.left - 4 * DP
			val y = quote.bounds.bottom + 10 * DP
			val line = quote.bounds.height() / 2f
			val down = SystemClock.uptimeMillis()
			send(MotionEvent.ACTION_DOWN, down, x, y)
			for (step in 1..5) send(MotionEvent.ACTION_MOVE, down, x, y - step * line / 5)
			send(MotionEvent.ACTION_UP, down, x, y - line)
			clickMenu(android.R.string.copy)
			copied(scenario, "Hold a word\nto")
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun selectAllCopiesAnImageAsTheTextOfItsRange() {
		show { scenario, texts ->
			menusOn(scenario)
			val wave = texts.of(WAVE)
			longPress(wave.bounds.right - 4 * DP, wave.bounds.exactCenterY())
			clickMenu(android.R.string.selectAll)
			clickMenu(android.R.string.copy)
			copied(scenario, WAVE)
		}
	}

	@Test
	fun aFingerThatScrollsThePageFromASelectableTextSelectsNothing() {
		show { scenario, texts ->
			menusOn(scenario)
			val quote = texts.of(QUOTE)
			scrollFrom(scenario, quote.bounds.exactCenterX(), quote.bounds.exactCenterY())
			SystemClock.sleep(ViewConfiguration.getLongPressTimeout() + 200L)
			assertNull("a menu over a selection", menuItem(android.R.string.copy))
		}
	}

	@Test
	fun aButtonInAParagraphIsDrawnOnTheLineOfItsPlaceAfterTheWordsBeforeItAndATapClicksIt() {
		show { scenario, texts ->
			val like = texts.of(LIKE)
			val button = texts.of(LIKE_BUTTON)
			val where = "the button at ${button.bounds} in the paragraph at ${like.bounds}"
			assertTrue(where, button.bounds.exactCenterY() > like.bounds.exactCenterY() && button.bounds.bottom <= like.bounds.bottom)
			assertTrue(where, button.bounds.left > like.bounds.left + 20 * DP)
			tap(button)
			clicked(scenario, "Liked")
		}
	}

	@Test
	fun aButtonInAParagraphMovesWithTheWordsBesideItToTheOtherSide() {
		show { scenario, texts ->
			val before = texts.of(LIKE_BUTTON).bounds
			val paragraph = texts.of(LIKE).bounds
			tapAt(paragraph.left + 5 * DP, paragraph.top + 5 * DP)
			val after = texts(scenario) { it.of(LIKE_BUTTON).bounds.left > before.left }.of(LIKE_BUTTON).bounds
			assertTrue("the button moved from $before to $after", after.left > paragraph.centerX())
		}
	}

	@Test
	fun aLongPressOnAMentionRunsItsLongPressAndNoClickAndATapOnItClicksIt() {
		show { scenario, texts ->
			val shared = texts.of(SHARED)
			longPress(shared.bounds.left + 4 * DP, shared.bounds.exactCenterY())
			clicked(scenario, "Bo held")
			tapAt(shared.bounds.left + 4 * DP, shared.bounds.exactCenterY())
			clickedAndNoMore(scenario, "Bo held, Bo")
		}
	}

	@Test
	fun aTapOnABadgeInALinkClicksTheLinkAndATapOnTheWordsAfterTheBadgeClicksTheirs() {
		show { scenario, texts ->
			val shared = texts.of(SHARED)
			val badge = texts.of(SHARED_BADGE)
			tap(badge)
			clicked(scenario, "New")
			// Past the badge's 40 dp and the space after it, on the first letters of the posts.
			val posts = badge.bounds.left + 48 * DP
			assertTrue("the posts are at $posts in ${shared.bounds}", posts < shared.bounds.right - 8 * DP)
			tapAt(posts, shared.bounds.exactCenterY())
			clickedAndNoMore(scenario, "New, Posts")
		}
	}

	@Test
	fun aBadgeOnALineThatAClampCutsIsNotShown() {
		show { scenario, _ ->
			assertFalse("the badge shows", onActivity(scenario) { textNode(it, CUT_BADGE).isShown })
		}
	}

	private fun find(node: AccessibilityNodeInfo?, text: String): AccessibilityNodeInfo? {
		if (node == null) return null
		if (node.text?.toString() == text) return node
		return (0 until node.childCount).firstNotNullOfOrNull { find(node.getChild(it), text) }
	}

	private fun menusOn(scenario: ActivityScenario<GpuiActivity>) {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		val info = automation.serviceInfo
		info.flags = info.flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
		automation.serviceInfo = info
		servicesOn(scenario)
		onActivity(scenario) { clipboard(it).clearPrimaryClip() }
	}

	private fun menuItem(label: Int): AccessibilityNodeInfo? = menuItem(InstrumentationRegistry.getInstrumentation().targetContext.getString(label))

	private fun menuItem(text: String): AccessibilityNodeInfo? =
		InstrumentationRegistry.getInstrumentation().uiAutomation.windows.firstNotNullOfOrNull { find(it.root, text) }

	private fun awaitMenu(label: Int): AccessibilityNodeInfo = awaitMenu(InstrumentationRegistry.getInstrumentation().targetContext.getString(label))

	private fun awaitMenu(text: String): AccessibilityNodeInfo {
		var item: AccessibilityNodeInfo? = null
		await("a floating menu to show $text") {
			item = menuItem(text)
			item != null
		}
		return checkNotNull(item)
	}

	private fun clickMenu(label: Int) = clickMenu(InstrumentationRegistry.getInstrumentation().targetContext.getString(label))

	private fun clickMenu(text: String) {
		generateSequence(awaitMenu(text)) { it.parent }.first { it.isClickable }.performAction(AccessibilityNodeInfo.ACTION_CLICK)
	}

	private fun clipboard(activity: Activity) = activity.getSystemService(ClipboardManager::class.java)

	private fun copied(scenario: ActivityScenario<GpuiActivity>, text: String) = await("$text on the clipboard") {
		onActivity(scenario) { clipboard(it).primaryClip?.getItemAt(0)?.text?.toString() } == text
	}

	private fun longPress(x: Float, y: Float) {
		val down = SystemClock.uptimeMillis()
		send(MotionEvent.ACTION_DOWN, down, x, y)
		SystemClock.sleep(ViewConfiguration.getLongPressTimeout() + 200L)
		send(MotionEvent.ACTION_UP, down, x, y)
	}

	private fun scrollFrom(scenario: ActivityScenario<GpuiActivity>, x: Float, y: Float) {
		val down = SystemClock.uptimeMillis()
		send(MotionEvent.ACTION_DOWN, down, x, y)
		for (step in 1..10) send(MotionEvent.ACTION_MOVE, down, x, y - step * 20 * DP)
		// The finger rests before it lifts, so that the page does not fling on past where the test scrolls it back to.
		SystemClock.sleep(150)
		send(MotionEvent.ACTION_MOVE, down, x, y - 200 * DP)
		send(MotionEvent.ACTION_UP, down, x, y - 200 * DP)
		// A tap on a page that still moves stops it and clicks nothing.
		await("the page to scroll and stop") {
			val scrolled = onActivity(scenario) { page(it).scrollY }
			SystemClock.sleep(100)
			scrolled > 0 && onActivity(scenario) { page(it).scrollY } == scrolled
		}
	}

	private fun show(test: (ActivityScenario<GpuiActivity>, List<Text>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val line = texts(scenario) { it.isNotEmpty() }[0].text
			onActivity(scenario) {
				click(it, line)
				page(it).scrollTo(0, 0)
			}
			val texts = texts(scenario) { it.size == 11 && it[0].text == NOTHING }
			test(scenario, texts)
		}
	}

	private fun clicked(scenario: ActivityScenario<GpuiActivity>, parts: String) {
		texts(scenario) { it.isNotEmpty() && it[0].text == parts }
	}

	private fun clickedAndNoMore(scenario: ActivityScenario<GpuiActivity>, parts: String) {
		clicked(scenario, parts)
		SystemClock.sleep(300)
		assertEquals(parts, texts(scenario) { it.isNotEmpty() }[0].text)
	}

	private fun List<Text>.of(text: String): Text = single { it.text == text }

	private fun page(activity: GpuiActivity): NestedScrollView =
		generateSequence(textView(activity, MENTION).parent) { it.parent }.firstNotNullOf { it as? NestedScrollView }

	private fun tapAt(x: Float, y: Float) = tap(x.roundToInt(), y.roundToInt())

	private fun send(action: Int, down: Long, x: Float, y: Float) {
		val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
		event.source = InputDevice.SOURCE_TOUCHSCREEN
		inject(event)
		event.recycle()
	}

	private companion object {
		const val NOTHING = "Nothing clicked yet"
		const val MENTION = "@ann wrote this"
		const val TERMS = "Read the terms\nof service that apply here"
		const val WAVE = ":wave: wave back"
		const val HEBREW = "קישור ועוד מילים"
		const val QUOTE = "Hold a word\nto copy it"
		const val LIKE = "Tap the button\nto :like: this"
		const val LIKE_BUTTON = "Like"
		const val CUT_BADGE = "New"
		const val SHARED = "@bo shared :new: posts"
		const val SHARED_BADGE = "new"
		val DP = InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics.density
	}
}
