package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.LinearLayout
import androidx.compose.ui.platform.ComposeView
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import java.lang.ref.WeakReference
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class HybridTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()
	private val device = UiDevice.getInstance(instrumentation)

	@Test
	fun theComposeViewIsAsHighAsItsContentAndTakesTouches() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tap = device.wait(Until.findObject(By.text(HybridApp.TAP)), 10_000)
			assertNotNull("Compose shows its button", tap)
			val before = laidOut(scenario)
			assertTrue("the Compose view has its content's height, and the text is $GAP dp under it: $before", before.compose.height() > 0 && before.spaced)

			tap.click()
			assertNotNull("Compose counts the tap", device.wait(Until.findObject(By.text(HybridApp.tapped(1))), 10_000))
			assertNotNull("Compose adds a line", device.wait(Until.findObject(By.text("Line 1")), 10_000))
			await("the Compose view to grow by its new line, and the text under it to follow") {
				val after = laidOut(scenario)
				after.compose.height() > before.compose.height() && after.spaced
			}
		}
	}

	@Test
	fun theComposeViewKeepsItsViewAsTheAppMovesItIntoAnotherParentAndBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.map(Text::text) == listOf(ABOVE, BELOW, MOVE) }
			val compose = onActivity(scenario) { find(content(it), ComposeView::class.java)!! }
			var slot = onActivity(scenario) { compose.parent }
			fun move(where: String) {
				onActivity(scenario) { click(it, MOVE) }
				await("the Compose view to move $where") {
					onActivity(scenario) { compose.parent !== slot && compose.isAttachedToWindow }
				}
				slot = onActivity(scenario) { compose.parent }
				assertSame("the Compose view is not made anew", compose, onActivity(scenario) { find(content(it), ComposeView::class.java) })
			}
			move("into the box under the texts")
			move("back between the texts")
			await("the Compose view to be laid out between the texts again") { laidOut(scenario).spaced }
		}
	}

	@Test
	fun aSecondViewInTheActivityTakesTheAppAndGivesItBackAsItLeavesWithoutBeingKept() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.map(Text::text) == listOf(ABOVE, BELOW, MOVE) }
			var second = WeakReference<GpuiView>(null)
			scenario.onActivity { activity ->
				val view = GpuiView(activity)
				second = WeakReference(view)
				activity.addContentView(view, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
			}
			await("the second view to take the app from the first") {
				onActivity(scenario) { val (first, other) = views(it); shows(other) && !shows(first) }
			}

			scenario.onActivity { content(it).removeViewAt(1) }
			await("the first view to take the app back") { onActivity(scenario) { views(it).single().let(::shows) } }
			texts(scenario) { texts -> texts.map(Text::text) == listOf(ABOVE, BELOW, MOVE) }
			await("the second view to be let go of") {
				Runtime.getRuntime().gc()
				System.runFinalization()
				second.get() == null
			}
		}
	}

	@Test
	fun viewsOfTwoMoreWindowsInALayoutWorkBesideTheFirstAndEachLeavesWithoutTheOthers() {
		ActivityScenario.launch(PanesActivity::class.java).use { scenario ->
			val (row, panes) = onActivity(scenario) { activity ->
				val row = activity.findViewById<LinearLayout>(R.id.panes)
				row to (0 until row.childCount).map { row.getChildAt(it) as GpuiView }.associateBy { it.windowName!! }
			}
			// The app outlives the activities of earlier tests, and has counted their taps.
			val taps = HashMap(taps(texts(scenario) { texts -> texts.any { it.text == MOVE } && taps(texts).keys == panes.keys }))
			scenario.onActivity {
				for ((name, pane) in panes) assertEquals("the width of $name", pane.width, pane.getChildAt(0).width)
				assertTrue("the panes have widths of their own", panes.getValue("left").width < panes.getValue("right").width)
			}

			fun tapOn(name: String, shown: Set<String>) {
				tap(texts(scenario) { taps(it) == taps.filterKeys(shown::contains) }.single { it.text.startsWith(name) })
				taps[name] = taps.getValue(name) + 1
				texts(scenario) { taps(it) == taps.filterKeys(shown::contains) }
			}
			for ((stays, leaves) in listOf("left" to "right", "right" to "left")) {
				val root = onActivity(scenario) { panes.getValue(stays).getChildAt(0) }
				tapOn(leaves, panes.keys)
				scenario.onActivity { row.removeView(panes.getValue(leaves)) }
				tapOn(stays, setOf(stays))
				scenario.onActivity { row.addView(panes.getValue(leaves)) }
				tapOn(leaves, panes.keys)
				assertSame("what $stays shows is not made anew", root, onActivity(scenario) { panes.getValue(stays).getChildAt(0) })
			}

			device.findObject(By.text(HybridApp.TAP)).click()
			assertNotNull("Compose counts the tap", device.wait(Until.findObject(By.text(HybridApp.tapped(1))), 10_000))
			await("the first window to be laid out again beside the others") { laidOut(scenario).spaced }
		}
	}

	@Test
	fun theNativeViewsOfASlidingPanelKeepTheTouchesTheyScrollOrTakeAndAreDisposedOfAsTheyLeave() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == MOVE } }
			val disposed = onActivity(scenario) { SheetViews.disposed }
			val sheet = onActivity(scenario) { activity ->
				GpuiView(activity, SHEET).also { activity.addContentView(it, ViewGroup.LayoutParams(MATCH_PARENT, MATCH_PARENT)) }
			}
			fun handle() = texts(scenario) { texts -> texts.any { it.text == HANDLE } }.single { it.text == HANDLE }.bounds
			val top = handle().top
			val (lines, strokes) = onActivity(scenario) {
				sheet.findNativeView("lines") as LinesView to find(sheet, StrokesView::class.java)!!
			}
			assertEquals("the lines that the arguments make it with", LINES, lines.lines)

			swipe(onScreen(scenario, lines), -SWIPE)
			await("the lines to scroll under the finger") { onActivity(scenario) { lines.scrollY > 0 } }

			swipe(onScreen(scenario, strokes), SWIPE)
			assertEquals("the strokes keep the touch to its end", MotionEvent.ACTION_UP, onActivity(scenario) { strokes.lastAction })
			assertEquals("the panel stays as the strokes keep the touch", top, handle().top)

			pinch(onScreen(scenario, strokes))
			assertEquals("the strokes keep both fingers to their end", MotionEvent.ACTION_UP, onActivity(scenario) { strokes.lastAction })

			swipe(handle(), SWIPE)
			await("the panel to slide down under the finger") { handle().top > top }

			fun toggle() = tap(texts(scenario) { texts -> texts.any { it.text == TOGGLE } }.single { it.text == TOGGLE })
			toggle()
			await("both native views to be disposed of as their elements leave") {
				onActivity(scenario) { SheetViews.disposed } == disposed + 2
			}
			toggle()
			await("the lines to be made again") { onActivity(scenario) { sheet.findNativeView("lines").let { it != null && it !== lines } } }
			scenario.onActivity { content(it).removeView(sheet) }
			await("both native views to be disposed of as their view leaves") {
				onActivity(scenario) { SheetViews.disposed } == disposed + 4
			}
		}
	}

	@Test
	fun aListThatIsAsTallAsItsRowsMeasuresTheComposeViewInOneAndGrowsWithIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == MOVE } }
			val window = onActivity(scenario) { activity ->
				GpuiView(activity, ROWS).also { activity.addContentView(it, ViewGroup.LayoutParams(MATCH_PARENT, MATCH_PARENT)) }
			}
			fun fitted() = onActivity(scenario) { fitted(window) }
			await("the list to be as tall as its rows") { fitted() > 0 }
			val before = fitted()

			val inside = (TAP_INSIDE * instrumentation.targetContext.resources.displayMetrics.density).toInt()
			val compose = onScreen(scenario, onActivity(scenario) { find(window, ComposeView::class.java)!! })
			tap(compose.left + inside, compose.bottom - inside)
			await("the list to grow with the line that the tap adds in Compose") { fitted() > before }
		}
	}

	@Test
	fun aListThatIsAsTallAsItsRowsOnlyGrowsAsItShowsItsComposeViews() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == MOVE } }
			val drawn = ArrayList<Int>()
			val window = onActivity(scenario) { activity ->
				GpuiView(activity, ROWS).also { window ->
					activity.addContentView(window, ViewGroup.LayoutParams(MATCH_PARENT, MATCH_PARENT))
					window.viewTreeObserver.addOnDrawListener {
						val shown = find(window, ComposeView::class.java)?.height ?: 0
						if (shown > 0) drawn.add(find(window, RecyclerView::class.java)!!.height)
					}
				}
			}
			await("the list to be as tall as its rows") { onActivity(scenario) { fitted(window) } > 0 }
			onActivity(scenario) { assertEquals("the heights that the list is drawn at", drawn.sorted(), drawn) }
		}
	}

	@Test
	fun aListThatIsAsTallAsItsRowsShowsItsLastComposeViewOnceItIsNoLongerEmpty() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == MOVE } }
			val window = onActivity(scenario) { activity ->
				GpuiView(activity, ROWS).also { activity.addContentView(it, ViewGroup.LayoutParams(MATCH_PARENT, MATCH_PARENT)) }
			}
			fun height() = onActivity(scenario) { if (fitted(window) > 0) find(window, RecyclerView::class.java)!!.height else 0 }
			await("the list to be as tall as its rows") { height() > 0 }
			val empty = height()
			try {
				for (round in 1..2) {
					onActivity(scenario) { HybridApp.late = true }
					assertNotNull("the last row shows its text", device.wait(Until.findObject(By.text(HybridApp.LATE)), 10_000))
					await("the list to grow with its last row") { height() > empty }
					onActivity(scenario) { HybridApp.late = false }
					await("the list to be as short as it was") { height() == empty }
				}
			} finally {
				onActivity(scenario) { HybridApp.late = false }
			}
		}
	}

	// The height of the first Compose view once the list ends where its last row does, or 0.
	private fun fitted(window: View): Int {
		val list = find(window, RecyclerView::class.java)
		val end = list?.findViewHolderForAdapterPosition(LATE)?.itemView?.bottom
		return if (list?.height == end) find(window, ComposeView::class.java)?.height ?: 0 else 0
	}

	private fun <A : GpuiActivity> onScreen(scenario: ActivityScenario<A>, view: View) =
		onActivity(scenario) { Rect().also { view.getGlobalVisibleRect(it) } }

	private fun swipe(from: Rect, dp: Int) {
		val by = dp * instrumentation.targetContext.resources.displayMetrics.density
		fun at(moved: Float): Text {
			val y = (from.exactCenterY() + moved).toInt()
			return Text("", Rect(from.centerX(), y, from.centerX(), y))
		}
		val down = SystemClock.uptimeMillis()
		touch(at(0f), MotionEvent.ACTION_DOWN, down)
		for (step in 1..SWIPE_MOVES) {
			// Android makes up where a finger is between moves that are closer together.
			SystemClock.sleep(25)
			touch(at(by * step / SWIPE_MOVES), MotionEvent.ACTION_MOVE, down)
		}
		touch(at(by), MotionEvent.ACTION_UP, down)
	}

	// Two fingers across the middle of `over` that move apart to twice as far.
	private fun pinch(over: Rect) {
		val apart = PINCH * instrumentation.targetContext.resources.displayMetrics.density
		fun at(x: Float) = Text("", Rect(x.toInt(), over.centerY(), x.toInt(), over.centerY()))
		fun spread(by: Float) = arrayOf(0 to at(over.exactCenterX() - by), 1 to at(over.exactCenterX() + by))
		val down = SystemClock.uptimeMillis()
		touch(at(over.exactCenterX() - apart), MotionEvent.ACTION_DOWN, down)
		fingers(second(MotionEvent.ACTION_POINTER_DOWN), down, *spread(apart))
		for (step in 1..SWIPE_MOVES) {
			SystemClock.sleep(25)
			fingers(MotionEvent.ACTION_MOVE, down, *spread(apart * (1 + step.toFloat() / SWIPE_MOVES)))
		}
		fingers(second(MotionEvent.ACTION_POINTER_UP), down, *spread(apart * 2))
		touch(at(over.exactCenterX() - apart * 2), MotionEvent.ACTION_UP, down)
	}

	private fun taps(texts: List<Text>): Map<String, Int> =
		texts.mapNotNull { PANE.matchEntire(it.text)?.destructured }.associate { (name, taps) -> name to taps.toInt() }

	private data class LaidOut(val compose: Rect, val below: Rect, val spaced: Boolean)

	private fun <A : GpuiActivity> laidOut(scenario: ActivityScenario<A>): LaidOut {
		val below = texts(scenario) { texts -> texts.any { it.text == BELOW } }.single { it.text == BELOW }.bounds
		val compose = onActivity(scenario) { activity ->
			Rect().also { find(content(activity), ComposeView::class.java)!!.getGlobalVisibleRect(it) }
		}
		val density = instrumentation.targetContext.resources.displayMetrics.density
		return LaidOut(compose, below, abs(below.top - compose.bottom - GAP * density) <= 1)
	}

	private fun content(activity: GpuiActivity): ViewGroup = activity.findViewById(android.R.id.content)

	private fun views(activity: GpuiActivity): List<GpuiView> =
		(0 until content(activity).childCount).map { content(activity).getChildAt(it) as GpuiView }

	private fun shows(view: GpuiView) = view.childCount > 1

	private fun <T : View> find(view: View, kind: Class<T>): T? {
		if (kind.isInstance(view)) return kind.cast(view)
		if (view !is ViewGroup) return null
		return (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), kind) }
	}

	private companion object {
		const val ABOVE = "Above the Compose view"
		const val BELOW = "Below the Compose view"
		const val GAP = 16
		const val MOVE = "Move the Compose view"
		const val SHEET = "sheet"
		const val ROWS = "rows"

		// The last row of that window's list.
		const val LATE = 7

		// How far inside the bottom left corner of the Compose view its text that takes a tap is, in dp.
		const val TAP_INSIDE = 34
		const val HANDLE = "Drag the panel"
		const val TOGGLE = "Toggle the native views"
		const val LINES = 60
		const val SWIPE = 120
		const val SWIPE_MOVES = 8
		const val PINCH = 40
		val PANE = Regex("(left|right): (\\d+) taps")
	}
}
