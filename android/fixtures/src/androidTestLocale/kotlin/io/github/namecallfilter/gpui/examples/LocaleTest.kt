package io.github.namecallfilter.gpui.examples

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import android.os.Build
import android.os.LocaleList
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import kotlin.math.abs
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@EmulatorOnly(Needs.APP_LOCALE)
@RunWith(AndroidJUnit4::class)
class LocaleTest {
	@After
	fun inTheUsersLocales() = give("")

	@Test
	fun anRtlLocaleShowsTheMirrorImageOfTheScreen() {
		show { scenario ->
			onActivity(scenario) { click(it, "Menus") }
			await("the menus to open") { onActivity(scenario) { placed(it, "Below") && placed(it, "Beside") } }
			val labels = listOf("First", "Second", "Moved", "Badge", "Item 0", "Item 1", "Narrow", "Jump", "Menus", "Below", "Beside", "Wide cell", "Cell")
			val english = onActivity(scenario) { activity -> labels.associateWith { bounds(activity, it) } }
			val changes = awaitLocale(scenario, "en-US", "left to right")

			give("ar-EG")
			assertEquals("the app is told of the new locales once", changes + 1, awaitLocale(scenario, "ar-EG", "right to left"))
			await("the menus to open again") { onActivity(scenario) { placed(it, "Below") && placed(it, "Beside") } }
			onActivity(scenario) { activity ->
				textNode(activity, "مرحبًا")
				val width = app(activity).width
				for ((label, before) in english) {
					for ((was, now) in before zip bounds(activity, label)) {
						val mirrored = Rect(width - was.right, was.top, width - was.left, was.bottom)
						// A view that is moved is drawn to a part of a pixel.
						assertTrue("$label is at $now, where $mirrored mirrors $was", abs(now.left - mirrored.left) <= 1 && abs(now.right - mirrored.right) <= 1)
						assertEquals(label, mirrored.top to mirrored.bottom, now.top to now.bottom)
					}
				}
				click(activity, "Menus")
			}
		}
	}

	@Test
	fun aBoxHasItsBorderAndItsRoundCornerWhereTheWindowStarts() {
		show { scenario ->
			val english = onActivity(scenario) { corners(it) }
			assertEquals(listOf(Color.TRANSPARENT, RED, GRAY, GRAY), english)
			give("ar-EG")
			awaitLocale(scenario, "ar-EG", "right to left")
			assertEquals(listOf(GRAY, GRAY, Color.TRANSPARENT, RED), onActivity(scenario) { corners(it) })
		}
	}

	@Test
	fun aDrawingIsMirroredOnlyWhereTheAppSaysSo() {
		show { scenario ->
			val half = listOf(RED, RED, WHITE, WHITE)
			val halves = listOf(RED, BLUE, WHITE, WHITE)
			awaitDrawings(scenario, half, half, half, half, halves, halves)
			assertTrue("the L is at the left end and reads as one", onActivity(scenario) { letter(it) }.let { it.first < 10 && it.second })
			give("ar-EG")
			awaitLocale(scenario, "ar-EG", "right to left")
			awaitDrawings(scenario, half.reversed(), half, half.reversed(), half, halves.reversed(), listOf(WHITE, WHITE, RED, BLUE))
			// The canvas is mirrored, and moves the L to its other end, but the L is not turned around.
			await("the L at the right end") { onActivity(scenario) { letter(it) }.first > 20 }
			assertTrue("the L reads as one", onActivity(scenario) { letter(it) }.second)
		}
	}

	@Test
	fun theStripScrollsFromTheRightAndTellsTheAppHowFar() {
		show("ar-EG") { scenario ->
			val density = onActivity(scenario) { it.resources.displayMetrics.density }

			// A finger that moves to the right takes the items there, and shows those past the left.
			val from = onActivity(scenario) { onScreen(textNode(it, "Item 2")) }
			Finger(from.exactCenterX(), from.exactCenterY()).run {
				repeat(6) { moveBy(20 * density) }
				rest()
				lift()
			}
			val scrolled = onActivity(scenario) { scrolled(it) }
			assertTrue("the items moved $scrolled dp", scrolled > 80)

			val item = onActivity(scenario) { onScreen(textNode(it, "Item 2")) }
			val fromRight = onActivity(scenario) { onScreen(app(it)).right - item.exactCenterX() } / density
			tap(Text("Item 2", item))
			val (x, offset) = pressed(scenario, 2)
			assertEquals("the app has the finger's place from the right", fromRight, x, 1f)
			assertEquals("the app has how far the strip is scrolled", scrolled, offset, 1f)

			onActivity(scenario) { click(it, "Jump") }
			awaitScrolled(scenario, JUMP)
			// The strip leaves the window and joins it again, as it does when the app moves it among its siblings.
			onActivity(scenario) { activity ->
				val strip = strip(activity)
				val parent = strip.parent as ViewGroup
				val index = parent.indexOfChild(strip)
				parent.removeView(strip)
				parent.addView(strip, index)
			}
			await("the strip to be laid out again") { onActivity(scenario) { strip(it).isLaidOut } }
			assertEquals("the strip stays where it was", JUMP, onActivity(scenario) { scrolled(it) }, 1f)
		}
	}

	@Test
	fun theStripStaysWhereItIsFromTheRightAsItsEndMoves() {
		show("ar-EG") { scenario ->
			onActivity(scenario) { click(it, "Jump") }
			awaitScrolled(scenario, JUMP)

			onActivity(scenario) { click(it, "Fewer") }
			val end = onActivity(scenario) { activity ->
				val view = strip(activity).width / activity.resources.displayMetrics.density
				FEWER * ITEM - GAP - view
			}
			awaitScrolled(scenario, end)
			tap(Text("Item 3", onActivity(scenario) { onScreen(textNode(it, "Item 3")) }))
			assertEquals("the app is told that the strip moved", end, pressed(scenario, 3).second, 1f)

			onActivity(scenario) { click(it, "More") }
			await("the last items to come back") { onActivity(scenario) { placed(it, "Item 19") } }
			assertEquals("the strip stays where it was", end, onActivity(scenario) { scrolled(it) }, 1f)

			// At its end, Android's scroll view is at 0, where it stays as the end moves.
			onActivity(scenario) { strip(it).scrollTo(0, 0) }
			onActivity(scenario) { click(it, "Fewer") }
			awaitScrolled(scenario, end)
			tap(Text("Item 2", onActivity(scenario) { onScreen(textNode(it, "Item 2")) }))
			assertEquals("the app is told that the strip's start moved", end, pressed(scenario, 2).second, 1f)
		}
	}

	@Test
	fun theSliderFillsFromTheRight() {
		show("ar-EG") { scenario ->
			val track = onActivity(scenario) { onScreen(element(it, "Level").parent as View) }
			tap(track.left + track.width() * 3 / 10, track.centerY())
			awaitText(scenario, "Level 0.7")
			await("the slider to fill seven tenths of its track") {
				abs(onActivity(scenario) { element(it, "Level").translationX } - track.width() * 0.3f) <= 1
			}

			Finger(track.left + track.width() * 0.3f, track.exactCenterY()).run {
				repeat(8) { moveBy(-track.width() / 40f) }
				rest()
				lift()
			}
			awaitText(scenario, "Level 0.9")
		}
	}

	@Test
	fun digitsInAnInputStartAtTheRight() {
		show { scenario ->
			assertEquals("in English", 0f to false, onActivity(scenario) { digits(it) })
			give("ar-EG")
			awaitLocale(scenario, "ar-EG", "right to left")
			assertEquals("in Arabic", 0f to true, onActivity(scenario) { digits(it) })
		}
	}

	@Test
	fun theKeyboardAndScreenReadersGoThroughARowFromTheRight() {
		show("ar-EG") { scenario ->
			val row = listOf("Jump", "Back", "Fewer", "Menus")
			await("a screen reader to find the row") { accessibleTexts().containsAll(row) }
			assertEquals("what a screen reader reads", row, accessibleTexts().filter { it in row })
			leaveTouchMode(scenario)
			onActivity(scenario) { activity ->
				for ((label, next) in row.zipWithNext()) {
					assertSame("Tab goes from $label to $next", element(activity, next), element(activity, label).focusSearch(View.FOCUS_FORWARD))
				}
			}
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun aViewTurnsAroundInTheActivityItIsIn() {
		give("en-US")
		launch(LocaleActivity::class.java).use { scenario ->
			val changes = awaitLocale(scenario, "en-US", "left to right")
			val activity = onActivity(scenario) { it }
			give("ar-EG")
			assertEquals("the app is told of the new locales once", changes + 1, awaitLocale(scenario, "ar-EG", "right to left"))
			onActivity(scenario) {
				assertSame("the activity was not made again", activity, it)
				assertEquals("the strip starts at the right", 0f, scrolled(it), 1f)
			}
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun aHanCharacterIsDrawnAsTheNewLocaleWritesItInTheActivityItIsIn() {
		give("ja-JP")
		launch(LocaleActivity::class.java).use { scenario ->
			val (japanese, chinese) = listOf("ja-JP", "zh-CN").map { locale ->
				give(locale)
				awaitLocale(scenario, locale, "left to right")
				await("$HAN to be laid out") { onActivity(scenario) { placed(it, HAN) } }
				onActivity(scenario) { Drawn(textNode(it, HAN)) }
			}
			assertFalse("$HAN is drawn the same in Japanese and in Chinese", japanese.sameAs(chinese))
		}
	}

	private fun give(locale: String) {
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
			setAppLocale(locale)
		} else {
			LocaleActivity.locales = if (locale.isEmpty()) null else LocaleList.forLanguageTags(locale)
		}
	}

	private fun awaitLocale(scenario: ActivityScenario<GpuiActivity>, locale: String, direction: String): Int {
		if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) scenario.recreate()
		val told = Regex("$locale\\b.*, $direction, changed (\\d+)")
		val shown = texts(scenario) { shown -> shown.any { told.matches(it.text) } }
		return shown.firstNotNullOf { told.matchEntire(it.text) }.groupValues[1].toInt()
	}

	private fun awaitText(scenario: ActivityScenario<GpuiActivity>, text: String) {
		texts(scenario) { shown -> shown.any { it.text == text } }
	}

	private fun launch(activity: Class<out GpuiActivity>): ActivityScenario<GpuiActivity> =
		ActivityScenario.launch(Intent(InstrumentationRegistry.getInstrumentation().targetContext, activity))

	private fun show(locale: String = "en-US", test: (ActivityScenario<GpuiActivity>) -> Unit) {
		give(locale)
		launch(if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) GpuiActivity::class.java else LocaleActivity::class.java).use { scenario ->
			awaitLocale(scenario, locale, if (locale == "ar-EG") "right to left" else "left to right")
			onActivity(scenario) { activity ->
				if (textNodeOrNull(activity, "More") != null) click(activity, "More")
				click(activity, "Back")
			}
			await("the strip to have its items") { onActivity(scenario) { placed(it, "Item 19") } }
			awaitScrolled(scenario, 0f)
			test(scenario)
		}
	}

	private fun awaitScrolled(scenario: ActivityScenario<GpuiActivity>, dp: Float) =
		await("the strip to be scrolled $dp dp") { abs(onActivity(scenario) { scrolled(it) } - dp) <= 1 }

	private fun app(activity: GpuiActivity): View = activity.findViewById<ViewGroup>(android.R.id.content).getChildAt(0)

	private fun placed(activity: GpuiActivity, text: String): Boolean = textNodeOrNull(activity, text)?.isLaidOut == true

	private fun onScreen(view: View): Rect {
		val at = IntArray(2).also { view.getLocationOnScreen(it) }
		return Rect(at[0], at[1], at[0] + view.width, at[1] + view.height)
	}

	private fun onScreen(node: GpuiView.FlatInspection): Rect {
		val at = IntArray(2).also { node.locationOnScreen(it) }
		return Rect(at[0], at[1], at[0] + node.width, at[1] + node.height)
	}

	private fun bounds(activity: GpuiActivity, label: String): List<Rect> {
		val app = onScreen(app(activity))
		return listOf(box(activity, label), textNode(activity, label)).map { node -> onScreen(node).apply { offset(-app.left, -app.top) } }
	}

	private fun corners(activity: GpuiActivity): List<Int> {
		val box = parentBox(activity, box(activity, "First"))
		val right = (box.width / box.density).toInt() - 2
		return Drawn(box).at(1 to 1, 1 to 32, right to 1, right to 32)
	}

	private fun awaitDrawings(scenario: ActivityScenario<GpuiActivity>, vararg drawings: List<Int>) {
		for ((index, colors) in drawings.withIndex()) {
			for ((quarter, color) in colors.withIndex()) {
				awaitShownNode(scenario, color, quarter * 10 + 5, 5) { neighborNode(it, "Drawn", index + 1) }
			}
		}
	}

	private fun letter(activity: GpuiActivity): Pair<Float, Boolean> {
		val view = neighborNode(activity, "Drawn", 7)
		val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
		view.draw(Canvas(bitmap))
		val columns = List(bitmap.width) { x -> (0 until bitmap.height).count { y -> Color.alpha(bitmap.getPixel(x, y)) > 0x80 } }
		val left = columns.indexOfFirst { it > 0 }
		val right = columns.indexOfLast { it > 0 }
		check(left >= 0) { "the L is not drawn" }
		val stem = columns.indices.maxBy { columns[it] }
		return left / view.density to (stem - left < right - stem)
	}

	private fun digits(activity: GpuiActivity): Pair<Float, Boolean> {
		val input = textView(activity, DIGITS) as EditText
		val left = input.layout.getLineLeft(0) - input.scrollX
		val right = input.width - input.totalPaddingLeft - input.totalPaddingRight - input.layout.getLineRight(0) + input.scrollX
		return minOf(left, right) to (right < left)
	}

	private fun strip(activity: GpuiActivity): View = element(activity, "Item 0").parent.parent as View

	private fun scrolled(activity: GpuiActivity): Float {
		val strip = onScreen(strip(activity))
		val item = onScreen(element(activity, "Item 0"))
		val rtl = app(activity).layoutDirection == View.LAYOUT_DIRECTION_RTL
		return (if (rtl) item.right - strip.right else strip.left - item.left) / activity.resources.displayMetrics.density
	}

	private fun pressed(scenario: ActivityScenario<GpuiActivity>, item: Int): Pair<Float, Float> {
		val pressed = Regex("Pressed item $item at (-?\\d+), scrolled (-?\\d+)")
		val shown = texts(scenario) { shown -> shown.any { pressed.matches(it.text) } }
		val (x, offset) = shown.firstNotNullOf { pressed.matchEntire(it.text) }.destructured
		return x.toFloat() to offset.toFloat()
	}

	private class Finger(private var x: Float, private val y: Float) {
		private val down = SystemClock.uptimeMillis()

		init {
			send(MotionEvent.ACTION_DOWN)
		}

		fun moveBy(dx: Float) {
			// Android makes up where a finger is between moves that are closer together.
			SystemClock.sleep(25)
			x += dx
			send(MotionEvent.ACTION_MOVE)
		}

		fun rest() {
			SystemClock.sleep(150)
			send(MotionEvent.ACTION_MOVE)
		}

		fun lift() = send(MotionEvent.ACTION_UP)

		private fun send(action: Int) {
			val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
			event.source = InputDevice.SOURCE_TOUCHSCREEN
			inject(event)
			event.recycle()
		}
	}

	private companion object {
		const val GRAY = 0xffdddddd.toInt()
		const val RED = 0xffc03030.toInt()
		const val BLUE = 0xff3b6ea5.toInt()
		const val WHITE = 0xffffffff.toInt()

		const val HAN = "骨"

		const val DIGITS = "2026"

		const val JUMP = 250f

		const val FEWER = 6

		const val ITEM = 104f
		const val GAP = 4f
	}
}
