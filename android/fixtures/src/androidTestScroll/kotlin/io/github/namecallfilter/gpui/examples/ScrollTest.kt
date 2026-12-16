package io.github.namecallfilter.gpui.examples

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.HorizontalScrollView
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ScrollTest {
	@Test
	fun aDragScrollsTheRowsAndTheAppSaysHowFar() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val inSight = start.filter { it.text.startsWith("Row ") }
			val from = inSight.last()
			val to = inSight.first()

			val down = drag(from, to)
			val scrolled = rows(scenario).scrolled
			assertTrue("the rows moved with the finger", scrolled > 0)
			val shown = saying(scenario, scrolled)
			assertEquals(from.bounds.top - scrolled, shown.named(from.text).bounds.top)
			touch(to, MotionEvent.ACTION_UP, down)
		}
	}

	@Test
	fun aDragScrollsTheChipsSideways() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val before = chipsScrolled(scenario)
			val from = start.named("Chip 3")
			val to = start.named("Chip 1")

			val down = drag(from, to)
			val moved = chipsScrolled(scenario) - before
			assertTrue("the chips moved with the finger", moved > 0)
			val shown = texts(scenario) { true }
			assertEquals(from.bounds.left - moved, shown.named("Chip 3").bounds.left)
			assertEquals("the rows stay where they are", start.named("Row 1"), shown.named("Row 1"))
			touch(to, MotionEvent.ACTION_UP, down)
		}
	}

	@Test
	fun theButtonsScrollTheRowsToTheirEndAndBackToTheirTop() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)

			tap(start.named("To the end"))
			val end = rows(scenario).end
			val atTheEnd = saying(scenario, end)
			assertEquals(end, rows(scenario).scrolled)
			assertTrue("the last row is in sight", atTheEnd.any { it.text == "Row 30" })

			tap(start.named("To the top"))
			val atTheTop = saying(scenario, 0)
			assertEquals(start.named("Row 1"), atTheTop.named("Row 1"))
		}
	}

	@Test
	fun aKeyboardCanFocusTheRowsAndScrollThem() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			leaveTouchMode(scenario)
			scenario.onActivity { activity ->
				val rows = find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)!!
				assertTrue("the rows take focus", rows.requestFocus())
				// Alt and down scroll a `NestedScrollView` to its end.
				press(activity, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.META_ALT_ON)
			}
			saying(scenario, rows(scenario).end)
		}
	}

	@Test
	fun theRowsLightenWhileAKeyboardFocusesThem() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			leaveTouchMode(scenario)
			scenario.onActivity { activity ->
				val rows = find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)!!
				assertTrue("the rows take focus", rows.requestFocus())
			}
			await("the first row to lighten") { onActivity(scenario) { color(it, "Row 1") == FOCUSED } }
		}
	}

	@Test
	fun chipsThatTakeTheirFocusedLookOnceTheyAreShownLightenWhileAKeyboardFocusesThem() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(started(scenario).named("Light the chips"))
			texts(scenario) { texts -> texts.any { it.text == "The chips light" } }
			leaveTouchMode(scenario)
			scenario.onActivity { activity ->
				val chips = find(activity.findViewById(android.R.id.content), HorizontalScrollView::class.java)!!
				assertTrue("the chips take focus", chips.requestFocus())
			}
			await("the first chip to lighten") { onActivity(scenario) { color(it, "Chip 1") == FOCUSED } }
		}
	}

	@Test
	fun anOffsetPastTheEndOfTheRowsIsTheirEnd() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start.named("To the end"))
			val end = rows(scenario).end
			val last = saying(scenario, end).named("Row 30")

			tap(start.named("Past the end"))
			// The rows do not move. The app has made the click once it shows the touch after it.
			tap(last)
			texts(scenario) { it[1].text == "Down on row 30" }
			saying(scenario, end)
		}
	}

	@Test
	fun rowsThatChangeSizeScrollToTheirNewEnd() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val short = rows(scenario).end

			tap(start.named("Resize the rows"))
			texts(scenario) { rows(scenario).end > short }
			tap(start.named("To the end"))
			val tall = rows(scenario).end
			assertTrue("the last row is in sight", saying(scenario, tall).any { it.text == "Row 30" })

			tap(start.named("Resize the rows"))
			texts(scenario) { rows(scenario).end == short }
			assertTrue("the last row is in sight", saying(scenario, short).any { it.text == "Row 30" })
		}
	}

	@Test
	fun aFingerThatStartsToScrollTheRowsIsShownLiftingOutsideOfThem() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val row = start.named("Row 4")
			val down = SystemClock.uptimeMillis()

			touch(row, MotionEvent.ACTION_DOWN, down)
			texts(scenario) { it[1].text == "Down on row 4" }

			touch(start.named("Row 1"), MotionEvent.ACTION_MOVE, down)
			texts(scenario) { it[1].text == "Up outside the rows" }
			assertTrue("the rows took the touch to scroll", rows(scenario).scrolled > 0)
			touch(start.named("Row 1"), MotionEvent.ACTION_UP, down)
		}
	}

	@Test
	fun aFingerOnRowsThatAreScrolledIsOnTheRowUnderIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start.named("To the end"))
			val last = saying(scenario, rows(scenario).end).named("Row 30")
			val down = SystemClock.uptimeMillis()

			touch(last, MotionEvent.ACTION_DOWN, down)
			texts(scenario) { it[1].text == "Down on row 30" }
			touch(last, MotionEvent.ACTION_UP, down)
		}
	}

	@Test
	fun aDragOnABoxThatScrollsWhatFitsInItScrollsTheBoxAroundIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start.named("To the end"))
			val inner = saying(scenario, rows(scenario).end).named("Inner row")
			val above = Text("", Rect(inner.bounds).apply { offset(0, -height()) })
			val scrolled = boxScrolled(scenario)

			val down = drag(inner, above)
			assertTrue("the box around the inner box moved with the finger", boxScrolled(scenario) > scrolled)
			touch(above, MotionEvent.ACTION_UP, down)
		}
	}

	@Test
	fun aFingerOnChipsThatAreScrolledIsOnTheChipUnderIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			// An earlier test can have left the line saying that a finger went down on the chip this one touches.
			tap(start.named("Row 1"))
			texts(scenario) { it[1].text == "Down on row 1" }
			val scrolled = start.named("Chip 3").bounds.left - start.named("Chip 1").bounds.left
			scenario.onActivity { activity ->
				val chips = find(activity.findViewById(android.R.id.content), HorizontalScrollView::class.java)!!
				chips.scrollTo(scrolled, 0)
			}
			assertEquals(scrolled, chipsScrolled(scenario))
			val chip = texts(scenario) { true }.named("Chip 3")
			val down = SystemClock.uptimeMillis()

			touch(chip, MotionEvent.ACTION_DOWN, down)
			texts(scenario) { it[1].text == "Down on chip 3" }
			touch(chip, MotionEvent.ACTION_UP, down)
		}
	}

	@Test
	fun aFlingTakesTheChipsToTheNextChipHoweverFast() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val chip = started(scenario).named("Chip 2").bounds
			flingChips(scenario, chip, -1)
			awaitChipsAt(scenario, 1)
		}
	}

	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun aFlingTakesChipsShownFromRightToLeftToTheNextChipOnTheirLeft() = inArabic {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			scenario.onActivity { activity ->
				val chips = chips(activity)
				chips.scrollTo(chips.getChildAt(0).width - chips.width, 0)
			}
			val chip = texts(scenario) { shown -> shown.any { it.text == "Chip 2" } }.named("Chip 2").bounds
			flingChips(scenario, chip, 1)
			awaitChipsAt(scenario, 1)
		}
	}

	@Test
	fun aFingerThatLiftsWithNoFlingLeavesTheChipsAtTheNearestChip() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val chip = started(scenario).named("Chip 2").bounds
			val density = onActivity(scenario) { it.resources.displayMetrics.density }

			val short = slide(scenario, chip, -CHIP / 3 * density)
			assertTrue("the chips moved with the finger, $short px", short > 0)
			awaitChipsAt(scenario, 0)

			val long = slide(scenario, chip, -CHIP * 2 / 3 * density)
			assertTrue("the chips moved more than half a chip with the finger, $long px", long > CHIP / 2 * density)
			awaitChipsAt(scenario, 1)
		}
	}

	@Test
	fun aScreenReaderScrollsTheChipsAChipAtATime() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			val scroll = { action: Int -> onActivity(scenario) { chips(it).performAccessibilityAction(action, null) } }

			assertTrue("the chips scroll forward", scroll(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD))
			awaitChipsAt(scenario, 1)
			assertTrue("the chips scroll forward again", scroll(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD))
			awaitChipsAt(scenario, 2)
			assertTrue("the chips scroll back", scroll(AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD))
			awaitChipsAt(scenario, 1)
		}
	}

	@Test
	fun aChipThatAScreenReaderBringsIntoSightLeavesTheChipsAtAChipThatShowsIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			val showOnScreen = AccessibilityNodeInfo.AccessibilityAction.ACTION_SHOW_ON_SCREEN.id
			assertTrue("chip 6 comes into sight", onActivity(scenario) { textView(it, "Chip 6").performAccessibilityAction(showOnScreen, null) })

			onActivity(scenario) { activity ->
				val chips = chips(activity)
				val chip = Rect().also { textView(activity, "Chip 6").getGlobalVisibleRect(it) }
				val shown = Rect().also { chips.getGlobalVisibleRect(it) }
				assertTrue("chip 6, at $chip, is in sight in $shown", shown.contains(chip))
				val at = chips.scrollX / (CHIP * activity.resources.displayMetrics.density)
				assertEquals("the chips are scrolled a whole number of chips, $at", at.roundToInt().toFloat(), at, 0.01f)
			}
		}
	}

	@Test
	fun chipsThatReachPastTheElementThatScrollsThemAreDrawnOnlyWhereItIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			val scrolled = start.named("Chip 3").bounds.left - start.named("Chip 1").bounds.left
			scenario.onActivity { activity ->
				val chips = find(activity.findViewById(android.R.id.content), HorizontalScrollView::class.java)!!
				chips.scrollTo(scrolled, 0)
				val bitmap = Bitmap.createBitmap(3 * chips.width, chips.height, Bitmap.Config.ARGB_8888)
				val canvas = Canvas(bitmap)
				// A view's parent moves the canvas back by how far the view scrolls before the view draws itself.
				canvas.translate((chips.width - chips.scrollX).toFloat(), 0f)
				chips.draw(canvas)
				val pixels = IntArray(bitmap.width * bitmap.height)
				bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
				val inside = chips.width until 2 * chips.width
				val drawn = pixels.indices.filter { pixels[it] != 0 }.map { it % bitmap.width }
				assertTrue("the chips are drawn", drawn.any { it in inside })
				assertTrue("the chips are drawn only inside the element that scrolls them", drawn.all { it in inside })
			}
		}
	}

	@Test
	fun aNewActivityIsScrolledToWhereTheOldOneWas() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			// The app is told of an offset in dp, and at most densities this one is not a whole
			// number of them.
			val chips = 57
			scenario.onActivity { activity ->
				find(activity.findViewById(android.R.id.content), HorizontalScrollView::class.java)!!.scrollTo(chips, 0)
			}
			tap(start.named("To the end"))
			val end = rows(scenario).end
			val before = saying(scenario, end)

			scenario.recreate()
			assertEquals(before, saying(scenario, end))
			assertEquals(end, rows(scenario).scrolled)
			assertEquals(chips, chipsScrolled(scenario))
		}
	}

	@Test
	fun theRowsHaveAScrollbar() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			assertTrue(onActivity(scenario) { find(it.findViewById(android.R.id.content), NestedScrollView::class.java)!!.isVerticalScrollBarEnabled })
		}
	}

	@Test
	fun theRowsAndTheChipsDrawTheirScrollbarsInTheAppsColors() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			scenario.onActivity { activity ->
				val content = activity.findViewById<View>(android.R.id.content)
				val rows = find(content, NestedScrollView::class.java)!!
				rows.scrollTo(0, rows.scrollY + 1)
				val rowsEdge = drawnScrolled(rows).let { drawn -> (0 until rows.height).map { drawn.getPixel(rows.width - 1, it) } }
				assertTrue("the rows' scrollbar is blue", ROWS_SCROLLBAR in rowsEdge)

				val chips = find(content, HorizontalScrollView::class.java)!!
				chips.scrollTo(chips.scrollX + 1, 0)
				val chipsEdge = drawnScrolled(chips).let { drawn -> (0 until chips.width).map { drawn.getPixel(it, chips.height - 1) } }
				assertTrue("the chips' scrollbar is pink", CHIPS_SCROLLBAR in chipsEdge)
			}
		}
	}

	@Test
	fun rowsAttachedAgainStayWhereTheyWereScrolled() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			val scrolled = rows(scenario).end / 2
			scenario.onActivity { activity ->
				find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)!!.scrollTo(0, scrolled)
			}
			val before = saying(scenario, scrolled)

			scenario.onActivity(::reattach)
			// The views are laid out again by the time the main thread is idle.
			InstrumentationRegistry.getInstrumentation().waitForIdleSync()
			assertEquals(before, saying(scenario, scrolled))
		}
	}

	@Test
	fun anOffsetThatTheAppAsksForStopsAFling() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			val clicked = CountDownLatch(1)
			var flungTo = 0

			scenario.onActivity { activity ->
				val rows = find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)!!
				rows.fling(4000)
				// A test that reads the activity waits for what moves in it to come to rest, so the
				// click is made from here.
				rows.postDelayed({
					flungTo = rows.scrollY
					click(activity, "To the top")
					clicked.countDown()
				}, 100)
			}
			assertTrue("the click was made", clicked.await(10, TimeUnit.SECONDS))
			assertTrue("the rows were being flung", flungTo > 0)
			saying(scenario, 0)
			SystemClock.sleep(500)
			assertEquals("the fling does not carry the rows on", 0, rows(scenario).scrolled)
			assertEquals("Scrolled 0", texts(scenario) { true }[0].text)
		}
	}

	@Test
	fun aGlideTakesTheChipsAndTheRowsToTheirEndsAFrameAtATime() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			withAnimators(scenario, DURATION_SCALE) {
				val frames = everyFrame({ it.findViewById(android.R.id.content) }, ::scrolls) { click(it, "Glide to the ends") }

				val ends = onActivity(scenario) { ends(it.findViewById(android.R.id.content)) }
				for ((name, axis) in listOf("chips" to Scrolls::x, "rows" to Scrolls::y)) {
					val moves = frames.map(axis)
					val end = axis(ends)
					assertEquals("the $name glide to their end, through $moves", end, moves.last())
					assertTrue("the $name never turn back, through $moves", moves.zipWithNext().all { (from, to) -> from <= to })
					assertTrue("the $name pass through more than a jump would, through $moves", moves.count { it in 1 until end } >= 3)
				}
				saying(scenario, ends.y)
			}
		}
	}

	@Test
	fun aTouchStopsTheGlideOfTheRowsWhereItIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			withAnimators(scenario, DURATION_SCALE) {
				var touchedAt = 0
				val frames = everyFrame({ it.findViewById(android.R.id.content) }, ::scrolls) { activity ->
					glide(activity) { rows ->
						touchedAt = rows.scrollY
						val at = IntArray(2).also(rows::getLocationInWindow)
						val now = SystemClock.uptimeMillis()
						for (action in intArrayOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
							val event = MotionEvent.obtain(now, now, action, at[0] + rows.width / 2f, at[1] + rows.height / 2f, 0)
							event.source = InputDevice.SOURCE_TOUCHSCREEN
							activity.dispatchTouchEvent(event)
							event.recycle()
						}
					}
				}

				val ends = onActivity(scenario) { ends(it.findViewById(android.R.id.content)) }
				assertTrue("the touch went down as the rows glided, at $touchedAt of ${ends.y}", touchedAt in 1 until ends.y)
				assertEquals("the rows stay where the touch found them", touchedAt, frames.last().y)
				saying(scenario, touchedAt)
				assertEquals("the chips glide on to their end", ends.x, frames.last().x)
			}
		}
	}

	@Test
	fun aScrollThatAnAccessibilityServiceMakesTakesOverFromAGlide() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			withAnimators(scenario, DURATION_SCALE) {
				val frames = everyFrame({ it.findViewById(android.R.id.content) }, ::scrolls) { activity ->
					glide(activity) { rows ->
						check(rows.performAccessibilityAction(AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD, null)) { "the rows cannot scroll back" }
					}
				}

				val ends = onActivity(scenario) { ends(it.findViewById(android.R.id.content)) }
				assertEquals("the rows stay where the service scrolled them back to, through ${frames.map(Scrolls::y)}", 0, frames.last().y)
				saying(scenario, 0)
				assertEquals("the chips glide on to their end", ends.x, frames.last().x)
			}
		}
	}

	@Test
	fun aTouchRightAfterTheAppScrollsTheRowsIsOnTheRowUnderIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = started(scenario)
			tap(start.named("Row 2"))
			texts(scenario) { it[1].text == "Down on row 2" }
			val touched = CountDownLatch(1)
			// A scroll view that was scrolled less than a quarter of a second ago is scrolled another
			// way, and the rows may just have been taken to their top.
			SystemClock.sleep(300)

			scenario.onActivity { activity ->
				val rows = find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)!!
				rows.viewTreeObserver.addOnScrollChangedListener(object : ViewTreeObserver.OnScrollChangedListener {
					override fun onScrollChanged() {
						if (rows.scrollY == 0) return
						rows.viewTreeObserver.removeOnScrollChangedListener(this)
						// A test that reads the activity gives the rows time to come to rest, so the
						// touch is made from here.
						rows.post {
							val content = rows.getChildAt(0) as ViewGroup
							val views = (0 until content.childCount).map(content::getChildAt)
							val last = views.last { it !is NestedScrollView }
							val at = IntArray(2).also(last::getLocationInWindow)
							val now = SystemClock.uptimeMillis()
							for (action in intArrayOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
								val x = at[0] + last.width / 2f
								val event = MotionEvent.obtain(now, now, action, x, at[1] + last.height / 2f, 0)
								event.source = InputDevice.SOURCE_TOUCHSCREEN
								activity.dispatchTouchEvent(event)
								event.recycle()
							}
							touched.countDown()
						}
					}
				})
				click(activity, "To the end")
			}
			assertTrue("the touch was made", touched.await(10, TimeUnit.SECONDS))
			texts(scenario) { it[1].text != "Down on row 2" }
			SystemClock.sleep(500)
			assertEquals("the rows did not take the touch", "Down on row 30", texts(scenario) { true }[1].text)
		}
	}

	private data class Rows(val scrolled: Int, val end: Int)

	private data class Scrolls(val x: Int, val y: Int)

	private fun scrolls(content: View): Scrolls =
		Scrolls(find(content, HorizontalScrollView::class.java)!!.scrollX, find(content, NestedScrollView::class.java)!!.scrollY)

	private fun glide(activity: GpuiActivity, then: (NestedScrollView) -> Unit) {
		val rows = find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)!!
		rows.viewTreeObserver.addOnScrollChangedListener(object : ViewTreeObserver.OnScrollChangedListener {
			override fun onScrollChanged() {
				if (rows.scrollY == 0) return
				rows.viewTreeObserver.removeOnScrollChangedListener(this)
				rows.post { then(rows) }
			}
		})
		click(activity, "Glide to the ends")
	}

	private fun ends(content: View): Scrolls {
		val chips = find(content, HorizontalScrollView::class.java)!!
		val rows = find(content, NestedScrollView::class.java)!!
		return Scrolls(chips.getChildAt(0).width - chips.width, rows.getChildAt(0).height - rows.height)
	}

	private fun rows(scenario: ActivityScenario<GpuiActivity>): Rows = onActivity(scenario) { activity ->
		val rows = find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)!!
		Rows(rows.scrollY, rows.getChildAt(0).height - rows.height)
	}

	private fun started(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		val shown = texts(scenario) { it.size > 4 }
		scenario.onActivity { activity ->
			find(activity.findViewById(android.R.id.content), HorizontalScrollView::class.java)!!.scrollTo(0, 0)
		}
		// Rows that are at their top do not show when the app's answer to the tap has come, and it
		// would come while the test scrolls them.
		if (rows(scenario).scrolled > 0) tap(shown.named("To the top"))
		return saying(scenario, 0)
	}

	private fun saying(scenario: ActivityScenario<GpuiActivity>, scrolled: Int): List<Text> {
		val density = onActivity(scenario) { it.resources.displayMetrics.density }
		var seen: Int? = null
		val atScrolled = { activity: GpuiActivity ->
			// The rows are out of the window while it attaches them again.
			val rows = find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)
			rows?.scrollY?.also { seen = it } == scrolled
		}
		try {
			return texts(scenario, atScrolled) { texts ->
				val said = texts.firstOrNull()?.text?.removePrefix("Scrolled ")?.toIntOrNull() ?: return@texts false
				abs(said - scrolled / density) <= 1
			}
		} catch (late: IllegalStateException) {
			throw IllegalStateException("the rows were last seen scrolled by $seen px, waiting for $scrolled: ${late.message}", late)
		}
	}

	private fun List<Text>.named(text: String): Text = first { it.text == text }

	private fun boxScrolled(scenario: ActivityScenario<GpuiActivity>): Int = onActivity(scenario) { activity ->
		val around = generateSequence(element(activity, "Inner row").parent) { it.parent }
		around.filterIsInstance<NestedScrollView>().elementAt(1).scrollY
	}

	private fun drawnScrolled(view: View): Bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also {
		// A view's parent moves the canvas back by how far the view scrolls before the view draws itself.
		view.draw(Canvas(it).apply { translate(-view.scrollX.toFloat(), -view.scrollY.toFloat()) })
	}

	private fun <V : View> find(view: View, type: Class<V>): V? {
		if (type.isInstance(view)) return type.cast(view)
		if (view !is ViewGroup) return null
		return (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), type) }
	}

	private fun chipsScrolled(scenario: ActivityScenario<GpuiActivity>): Int = onActivity(scenario) { activity ->
		find(activity.findViewById(android.R.id.content), HorizontalScrollView::class.java)!!.scrollX
	}

	private fun chips(activity: GpuiActivity): HorizontalScrollView =
		find(activity.findViewById(android.R.id.content), HorizontalScrollView::class.java)!!

	private fun chipsFromStart(scenario: ActivityScenario<GpuiActivity>): Int = onActivity(scenario) { activity ->
		val chips = chips(activity)
		val rtl = activity.findViewById<View>(android.R.id.content).layoutDirection == View.LAYOUT_DIRECTION_RTL
		if (rtl) chips.getChildAt(0).width - chips.width - chips.scrollX else chips.scrollX
	}

	private fun awaitChipsAt(scenario: ActivityScenario<GpuiActivity>, chips: Int) {
		val at = onActivity(scenario) { (chips * CHIP * it.resources.displayMetrics.density).roundToInt() }
		await("the chips to settle $chips chips from their start, at $at px") { chipsFromStart(scenario) == at }
		SystemClock.sleep(500)
		assertEquals("the chips rest $chips chips from their start", at, chipsFromStart(scenario))
	}

	private fun flingChips(scenario: ActivityScenario<GpuiActivity>, from: Rect, direction: Int) {
		val density = onActivity(scenario) { it.resources.displayMetrics.density }
		val to = Rect(from).apply { offset((direction * CHIP / 4 * density).roundToInt(), 0) }
		fling(Text("", from), Text("", to))
	}

	private fun slide(scenario: ActivityScenario<GpuiActivity>, from: Rect, dx: Float): Int {
		val down = SystemClock.uptimeMillis()
		val at = { x: Float -> Text("", Rect(x.roundToInt(), from.centerY(), x.roundToInt(), from.centerY())) }
		var x = from.exactCenterX()
		touch(at(x), MotionEvent.ACTION_DOWN, down)
		repeat(SLIDE_MOVES) {
			// Android makes up where a finger is between moves that are closer together.
			SystemClock.sleep(25)
			x += dx / SLIDE_MOVES
			touch(at(x), MotionEvent.ACTION_MOVE, down)
		}
		SystemClock.sleep(150)
		touch(at(x), MotionEvent.ACTION_MOVE, down)
		val moved = chipsFromStart(scenario)
		touch(at(x), MotionEvent.ACTION_UP, down)
		return moved
	}

	private fun drag(from: Text, to: Text): Long {
		val steps = 8
		val down = SystemClock.uptimeMillis()
		touch(from, MotionEvent.ACTION_DOWN, down)
		for (step in 1..steps) {
			// Android extrapolates a move that comes 20 ms or less after the one before by up to half
			// the step between them, and holds it there while the finger rests. That can carry the
			// dragged text under its scroll view's edge, where its bounds are clipped.
			SystemClock.sleep(25)
			val x = from.bounds.exactCenterX() + (to.bounds.exactCenterX() - from.bounds.exactCenterX()) * step / steps
			val y = from.bounds.exactCenterY() + (to.bounds.exactCenterY() - from.bounds.exactCenterY()) * step / steps
			val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), MotionEvent.ACTION_MOVE, x, y, 0)
			event.source = InputDevice.SOURCE_TOUCHSCREEN
			inject(event)
			event.recycle()
		}
		return down
	}

	private companion object {
		const val FOCUSED = 0xff2b2d31.toInt()

		const val ROWS_SCROLLBAR = 0xff8ab4f8.toInt()
		const val CHIPS_SCROLLBAR = 0xfff2b8b5.toInt()

		const val CHIP = 120f

		const val SLIDE_MOVES = 4

		const val DURATION_SCALE = 10
	}
}
