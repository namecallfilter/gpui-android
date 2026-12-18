package io.github.namecallfilter.gpui.examples

import android.app.Activity
import android.content.Intent
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.core.widget.NestedScrollView
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.runner.lifecycle.ActivityLifecycleCallback
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BarsTest {
	@Test
	fun theHeaderFollowsThePageWhileTheAppThreadIsBlocked() {
		show { scenario ->
			val line = line(scenario)
			val texts = texts(scenario) { true }
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			// The app takes the click, and then sleeps.
			SystemClock.sleep(300)
			drag(texts.named("Line 4"), texts.named("Line 3"))
			val (scrolled, alpha) = rested(scenario)
			assertTrue("the page is scrolled $scrolled dp, part of the way the header fades over", scrolled > 0f && scrolled < FADE)
			assertEquals("the header is as faded as the page is scrolled", 1f - scrolled / FADE, alpha, 0.01f)
			assertEquals("the app thread is blocked, so the app is told of no scroll", line, line(scenario))
			assertTrue("the drag ended while the app thread was blocked", SystemClock.uptimeMillis() - clicked < BLOCK)
			texts(scenario) { texts -> texts.any { it.text.startsWith("Scrolled: ${Math.round(scrolled)},") } }
		}
	}

	@Test
	fun theListsBarHidesAndComesBackWhileTheAppThreadIsBlocked() {
		show { scenario ->
			val line = line(scenario)
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			SystemClock.sleep(300)
			val messages = scrollListDown(scenario)
			assertEquals("the app thread is blocked, so the app is told of no scroll", line, line(scenario))
			scrollListBackUp(scenario, messages)
			assertTrue("the drags ended while the app thread was blocked", SystemClock.uptimeMillis() - clicked < BLOCK)
		}
	}

	@Test
	fun aNewWindowIsDrawnWithoutTheAppWhileTheAppThreadIsBlockedAndWithItOnceItIsNot() {
		show { scenario ->
			// Whether each frame that the window draws shows the app.
			val frames = ArrayList<Boolean>()
			var opened: Activity? = null
			val watch = ActivityLifecycleCallback { activity, stage ->
				if (stage == Stage.CREATED) {
					opened = activity
					activity.window.decorView.viewTreeObserver.addOnDrawListener {
						frames += elementOrNull(activity as GpuiActivity, "Block") != null
					}
				}
			}
			ActivityLifecycleMonitorRegistry.getInstance().addLifecycleCallback(watch)
			try {
				onActivity(scenario) {
					click(it, "Block")
					// Unlike an activity that is made again, one that another starts has a window of its own.
					it.startActivity(Intent(it, GpuiActivity::class.java))
				}
				await(scenario, "the app in the new window") { true in frames }
				assertFalse("the window's first frame waits for the app", onActivity(scenario) { frames.first() })
			} finally {
				ActivityLifecycleMonitorRegistry.getInstance().removeLifecycleCallback(watch)
				onActivity(scenario) { opened?.finish() }
			}
		}
	}

	@Test
	fun aMessageThatComesInAboveTheMessagesInSightDoesNotMoveTheListsBar() {
		show { scenario ->
			val messages = scrollListDown(scenario)
			addMessage(scenario)
			assertTrue("the bar is still out", onActivity(scenario) { out(it, "Bar") })
			scrollListBackUp(scenario, messages)
			addMessage(scenario)
			assertEquals("the bar is still in", 0f, onActivity(scenario) { element(it, "Bar").translationY })
		}
	}

	@Test
	fun theListsBarComesBackAsTheAppTakesTheListToItsTop() {
		show { scenario ->
			val count = line(scenario).substringAfter("messages: ")
			scrollListDown(scenario)
			onActivity(scenario) { click(it, "Top") }
			await(scenario, "the bar is in") { element(it, "Bar").translationY == 0f }
			// The list shows a blank at its top until the app gives it the views of a message that was far out of sight.
			texts(scenario) { texts ->
				val first = texts.filter { it.text.startsWith("Message ") }.minByOrNull { it.bounds.top }
				first?.text == "Message $count" && texts.any { "bar out: 0," in it.text }
			}
		}
	}

	@Test
	fun theListsBarComesBackOnlyAsAGlideToTheTopBringsTheListNearerItsTopThanTheBarIsTall() {
		show { scenario ->
			scrollListDown(scenario)
			withAnimators(scenario) {
				val frames = frames({ Glided(messageList(it).computeVerticalScrollOffset() / density(it), element(it, "Bar").translationY / density(it)) }) {
					click(it, "Glide")
				}

				assertEquals("the list glides to its top, through $frames", Glided(0f, 0f), frames.last())
				assertTrue("the list passes through more than a jump would, through $frames", frames.count { it.offset > 0f && it.offset < frames.first().offset } >= 3)
				assertTrue("the bar stays out until the list is that near its top, through $frames", frames.all { it.out >= minOf(it.offset, BAR) - 1f })
			}
		}
	}

	@Test
	fun theListsBarComesBackAsTheAppClearsTheListWhoseMessagesFadeOut() {
		show { scenario ->
			scrollListDown(scenario)
			onActivity(scenario) { click(it, "Clear") }
			await(scenario, "the bar is in") { element(it, "Bar").translationY == 0f }
			texts(scenario) { texts -> texts.any { it.text.endsWith("bar out: 0, messages: 0") } }
		}
	}

	@Test
	fun theToolBarComesBackAsTheAppTakesThePageToItsTop() {
		show { scenario ->
			val texts = texts(scenario) { true }
			drag(texts.named("Line 6"), texts.named("Line 2"))
			await(scenario, "the tool bar is out and the header faded") { activity ->
				out(activity, "Tools") && element(activity, "Header").alpha == 0f
			}

			onActivity(scenario) { click(it, "Top") }
			await(scenario, "the header is back as the page is at its top") { activity ->
				page(activity).scrollY == 0 && element(activity, "Header").alpha == 1f
			}
			assertEquals("the tool bar is in", 0f, onActivity(scenario) { element(it, "Tools").translationY })
		}
	}

	@Test
	fun theGaugeIsAsWideAsThePageIsScrolledOnEachFrameThatAJumpOfThePageDraws() {
		show { scenario ->
			val texts = texts(scenario) { true }
			drag(texts.named("Line 6"), texts.named("Line 2"))
			await(scenario, "the gauge is as wide as it goes") { activity ->
				page(activity).scrollY >= FADE * density(activity) && gaugeFollows(activity, page(activity).scrollY)
			}
			// How far the page is scrolled and how wide the gauge is, in pixels, on each frame drawn from here on.
			val drawn = ArrayList<Pair<Int, Int>>()
			onActivity(scenario) { activity ->
				activity.window.decorView.viewTreeObserver.addOnDrawListener {
					drawn += page(activity).scrollY to element(activity, "Gauge").width
				}
			}
			onActivity(scenario) { click(it, "Top") }
			await(scenario, "the page is drawn at its top") { drawn.any { (scrolled, _) -> scrolled == 0 } }
			val frames = onActivity(scenario) { activity ->
				drawn.toList().also { frames ->
					assertTrue(
						"the gauge is as wide as the page is scrolled on each frame: $frames",
						frames.all { (scrolled, width) -> gaugeFollows(activity, scrolled, width) },
					)
				}
			}
			assertTrue("frames were drawn", frames.isNotEmpty())
		}
	}

	@Test
	fun theFooterFollowsAJumpOfTheNotesByTheFrameAfterItAndNothingIsLaidOutOnceItDoes() {
		show { scenario ->
			val drawn = ArrayList<Drawn>()
			var layouts = 0
			onActivity(scenario) { activity ->
				val observer = activity.window.decorView.viewTreeObserver
				observer.addOnGlobalLayoutListener { layouts++ }
				observer.addOnDrawListener { drawn += Drawn(notes(activity).scrollY, element(activity, "Footer").height, layouts) }
			}

			// The notes go as far as they can with the footer out, which takes it in. Laid out again, they are taller and
			// come back up, which brings some of it back out on the next frame.
			val end = jump(scenario, "End", drawn) { it.scrolled > 0 }
			onActivity(scenario) { activity ->
				val after = end.drop(1)
				assertTrue("a frame is drawn after the jump: $end", after.isNotEmpty())
				assertTrue("the footer follows the notes from the frame after the jump: $end", after.all { footerFollows(activity, it) })
				assertEquals("nothing is laid out after that frame: $end", after.first().layouts, layouts)
				drawn.clear()
			}

			// The notes go to their top, which takes the footer all the way out, and laid out again they stay there.
			val top = jump(scenario, "Top", drawn) { it.scrolled == 0 }
			onActivity(scenario) { activity ->
				assertTrue("the footer follows the notes on the frame of the jump: $top", footerFollows(activity, top.first()))
				assertEquals("nothing is laid out after that frame: $top", top.first().layouts, layouts)
			}
		}
	}

	@Test
	fun aPageThatTracksNoHandleMovesNoValueAsItScrolls() {
		show { scenario ->
			untrack(scenario)
			val texts = texts(scenario) { true }
			drag(texts.named("Line 4"), texts.named("Line 3"))
			val (scrolled, alpha) = rested(scenario)
			assertTrue("the page is scrolled $scrolled dp", scrolled > 0f)
			assertEquals("the header stays in", 1f, alpha, 0f)
		}
	}

	@Test
	fun aPageThatTracksItsHandleAgainHasTheHeaderAsFadedAsItIsScrolled() {
		show { scenario ->
			untrack(scenario)
			val texts = texts(scenario) { true }
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			SystemClock.sleep(300)
			// The app takes this click once the block ends, before it hears that the page scrolled, so it asks for no
			// jump of the page to where its handle was.
			onActivity(scenario) { click(it, "Track") }
			drag(texts.named("Line 4"), texts.named("Line 3"))
			val scrolled = rested(scenario).scrolled
			assertTrue("the drag ended while the app thread was blocked", SystemClock.uptimeMillis() - clicked < BLOCK)
			texts(scenario) { texts -> texts.any { it.text == "Untrack" } }
			val (at, alpha) = onActivity(scenario) { page(it).scrollY / density(it) to element(it, "Header").alpha }
			assertEquals("the page stays where the drag left it", scrolled, at, 0f)
			assertEquals("the header is as faded as the page is scrolled", 1f - minOf(scrolled, FADE) / FADE, alpha, 0.01f)
		}
	}

	@Test
	fun theToolBarSlidesOutAsFarAsThePageIsScrolled() {
		show { scenario ->
			val (step, slid) = onActivity(scenario) {
				val bar = toolBarIn(it)
				page(it).scrollBy(0, bar / 4)
				bar / 4 to element(it, "Tools").translationY
			}
			assertEquals("the tool bar is out by as many pixels as the page scrolled", step.toFloat(), slid, 0.5f)
		}
	}

	@Test
	fun aDragThatStartsOnTheToolBarScrollsNotThePageUnderIt() {
		show { scenario ->
			onActivity(scenario, ::toolBarIn)
			val texts = texts(scenario) { true }
			drag(texts.named("Tools"), texts.named("Line 2"))
			assertEquals("the page is still at its top", Rested(0f, 1f), rested(scenario))
		}
	}

	@Test
	fun aTurnOfTheWheelOverTheToolBarScrollsNotThePageUnderIt() {
		show { scenario ->
			onActivity(scenario, ::toolBarIn)
			val texts = texts(scenario) { true }
			wheel(scenario, texts.named("Tools"))
			assertEquals("the page is still at its top", 0f, rested(scenario).scrolled, 0f)
			wheel(scenario, texts.named("Line 2"))
			assertTrue("the same turn over the page scrolls it", rested(scenario).scrolled > 0f)
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val texts = texts(scenario) { texts ->
				texts.any { it.text == "Top" } && texts.any { it.text.startsWith("Message ") || it.text == "Fill" }
			}
			// A test that untracked the page can have left it so.
			if (texts.any { it.text == "Track" }) {
				onActivity(scenario) { click(it, "Track") }
				texts(scenario) { texts -> texts.any { it.text == "Untrack" } }
				// The page goes to its handle on the layout that the batch with "Untrack" asks for.
				await(scenario, "the page is laid out tracking its handle") { !it.window.decorView.isLayoutRequested }
			}
			if (texts.any { it.text == "Fill" }) {
				onActivity(scenario) { click(it, "Fill") }
				texts(scenario) { texts -> texts.any { it.text.startsWith("Message ") } }
			}
			// "Top" asks for a jump that only a move of the page or the notes shows taken. One left untaken stays on the
			// page's handle, and goes to the page when a test that untracks it tracks it again.
			if (onActivity(scenario) { page(it).scrollY != 0 || notes(it).scrollY != 0 }) {
				onActivity(scenario) { click(it, "Top") }
			}
			await(scenario, "the page and the notes are at their tops") {
				page(it).scrollY == 0 && notes(it).scrollY == 0 && element(it, "Header").alpha == 1f
			}
			texts(scenario) { texts -> texts.any { it.text.startsWith("Scrolled: 0,") } }
			check(scenario)
		}
	}

	private fun untrack(scenario: ActivityScenario<GpuiActivity>) {
		onActivity(scenario) { click(it, "Untrack") }
		texts(scenario) { texts -> texts.any { it.text == "Track" } }
	}

	private fun addMessage(scenario: ActivityScenario<GpuiActivity>) {
		val count = line(scenario).substringAfter("messages: ").toInt()
		onActivity(scenario) { click(it, "Message") }
		texts(scenario) { texts -> texts.any { it.text.endsWith("messages: ${count + 1}") } }
		SystemClock.sleep(300)
	}

	private fun scrollListDown(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		val messages = messages(scenario)
		drag(messages[7], messages[2])
		await(scenario, "the bar is out") { out(it, "Bar") }
		return messages
	}

	private fun scrollListBackUp(scenario: ActivityScenario<GpuiActivity>, messages: List<Text>) {
		drag(messages[2], messages[4])
		await(scenario, "the bar is in") { element(it, "Bar").translationY == 0f }
	}

	private fun messages(scenario: ActivityScenario<GpuiActivity>): List<Text> =
		texts(scenario) { true }.filter { it.text.startsWith("Message ") }.sortedBy { it.bounds.top }

	private fun line(scenario: ActivityScenario<GpuiActivity>): String =
		texts(scenario) { true }.first { it.text.startsWith("Scrolled: ") }.text

	private fun out(activity: GpuiActivity, label: String): Boolean =
		abs(element(activity, label).translationY - BAR * density(activity)) < 0.5f

	private fun density(activity: GpuiActivity): Float = activity.resources.displayMetrics.density

	private fun gaugeFollows(activity: GpuiActivity, scrolled: Int, width: Int = element(activity, "Gauge").width): Boolean =
		abs(width - minOf(scrolled.toFloat(), FADE * density(activity))) <= 1f

	private fun page(activity: GpuiActivity): NestedScrollView = checkNotNull(find(activity.findViewById(android.R.id.content)))

	private fun notes(activity: GpuiActivity): NestedScrollView =
		generateSequence(element(activity, "Note 1")) { it.parent as? View }.filterIsInstance<NestedScrollView>().first()

	private data class Drawn(val scrolled: Int, val footer: Int, val layouts: Int)

	private fun footerFollows(activity: GpuiActivity, frame: Drawn): Boolean {
		val notes = notes(activity)
		val bar = BAR * density(activity)
		val end = notes.getChildAt(0).height - (notes.height + element(activity, "Footer").height - bar)
		return abs(frame.footer - bar * ((end - frame.scrolled) / (2 * bar)).coerceIn(0f, 1f)) <= 1f
	}

	private fun jump(
		scenario: ActivityScenario<GpuiActivity>,
		button: String,
		drawn: List<Drawn>,
		jumped: (Drawn) -> Boolean,
	): List<Drawn> {
		onActivity(scenario) { click(it, button) }
		await(scenario, "the notes jump") { drawn.any(jumped) }
		SystemClock.sleep(QUIET)
		return onActivity(scenario) { drawn.dropWhile { !jumped(it) } }
	}

	private data class Glided(val offset: Float, val out: Float)

	private fun messageList(activity: GpuiActivity): RecyclerView {
		val parent = element(activity, "Bar").parent as ViewGroup
		return (0 until parent.childCount).map(parent::getChildAt).filterIsInstance<RecyclerView>().single()
	}

	private fun find(view: View): NestedScrollView? = when (view) {
		is NestedScrollView -> view
		is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it)) }
		else -> null
	}

	private fun List<Text>.named(text: String): Text = first { it.text == text }

	private fun drag(from: Text, to: Text) {
		val moves = 10
		val down = SystemClock.uptimeMillis()
		for (step in 0..moves + 1) {
			val action = when (step) {
				0 -> MotionEvent.ACTION_DOWN
				moves + 1 -> MotionEvent.ACTION_UP
				else -> MotionEvent.ACTION_MOVE
			}
			val moved = minOf(step, moves).toFloat() / moves
			val x = from.bounds.exactCenterX() + (to.bounds.exactCenterX() - from.bounds.exactCenterX()) * moved
			val y = from.bounds.exactCenterY() + (to.bounds.exactCenterY() - from.bounds.exactCenterY()) * moved
			val time = if (step <= moves) down + 10L * step else down + 10L * moves + 500
			val event = MotionEvent.obtain(down, time, action, x, y, 0)
			event.source = InputDevice.SOURCE_TOUCHSCREEN
			inject(event)
			event.recycle()
		}
	}

	private fun toolBarIn(activity: GpuiActivity): Int {
		val bar = Math.round(BAR * density(activity))
		page(activity).scrollBy(0, 2 * bar)
		page(activity).scrollBy(0, -2 * bar)
		check(element(activity, "Tools").translationY == 0f) { "the tool bar is in" }
		return bar
	}

	private fun wheel(scenario: ActivityScenario<GpuiActivity>, over: Text) = onActivity(scenario) {
		val window = IntArray(2).also { at -> it.window.decorView.getLocationOnScreen(at) }
		val pointer = MotionEvent.PointerProperties().apply { toolType = MotionEvent.TOOL_TYPE_MOUSE }
		val coords = MotionEvent.PointerCoords().apply {
			x = over.bounds.exactCenterX() - window[0]
			y = over.bounds.exactCenterY() - window[1]
			setAxisValue(MotionEvent.AXIS_VSCROLL, -1f)
		}
		val time = SystemClock.uptimeMillis()
		val event = MotionEvent.obtain(time, time, MotionEvent.ACTION_SCROLL, 1, arrayOf(pointer), arrayOf(coords), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_MOUSE, 0)
		it.window.decorView.dispatchGenericMotionEvent(event)
		event.recycle()
	}

	private data class Rested(val scrolled: Float, val headerAlpha: Float)

	private fun rested(scenario: ActivityScenario<GpuiActivity>): Rested {
		val deadline = SystemClock.uptimeMillis() + 10_000
		var last: Rested? = null
		var since = 0L
		while (true) {
			val now = SystemClock.uptimeMillis()
			val read = onActivity(scenario) { Rested(page(it).scrollY / density(it), element(it, "Header").alpha) }
			if (read != last) {
				last = read
				since = now
			} else if (now - since >= 100) {
				return read
			}
			check(now < deadline) { "the page never came to rest: $last" }
			SystemClock.sleep(16)
		}
	}

	private fun await(scenario: ActivityScenario<GpuiActivity>, what: String, shows: (GpuiActivity) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!onActivity(scenario, shows)) {
			check(SystemClock.uptimeMillis() < deadline) { "never shown: $what" }
			SystemClock.sleep(16)
		}
	}

	private companion object {
		const val FADE = 80f

		const val BAR = 40f

		const val QUIET = 1_000L

		const val BLOCK = 3_000L
	}
}
