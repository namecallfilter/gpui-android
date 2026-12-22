package io.github.namecallfilter.gpui.examples

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Picture
import android.graphics.Point
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.roundToInt

@RunWith(AndroidJUnit4::class)
class LettersTest {
	@Test
	fun aMeasuredTextHasItsLettersWhereTheHostDrawsThem() = assertMeasuredAsDrawn()

	@Test
	fun aMeasuredTextHasItsLettersWhereTheHostDrawsThemInAnAppShownFromRightToLeft() = assertMeasuredAsDrawn(rtl = true)

	@Test
	fun aTapFindsTheLetterUnderIt() = assertTapsFindLetters()

	@Test
	fun aTapFindsTheLetterUnderItInAnAppShownFromRightToLeft() = assertTapsFindLetters(rtl = true)

	@Test
	fun anInputTellsWhereItsSelectionIsDrawn() = assertSelectionAsDrawn()

	@Test
	fun anInputTellsWhereItsSelectionIsDrawnInAnAppShownFromRightToLeft() = assertSelectionAsDrawn(rtl = true)

	@Test
	fun theCursorOfAnInputIsInSightAfterSpacesThatHangPastALine() = assertCursorsInSight()

	@Test
	fun theCursorOfAnInputIsInSightAfterSpacesThatHangPastALineInAnAppShownFromRightToLeft() = assertCursorsInSight(rtl = true)

	private fun assertCursorsInSight(rtl: Boolean = false) = show(rtl) { scenario ->
		for (index in 0..1) await("cursor $index where Android draws it") {
			onActivity(scenario) { activity ->
				val input = inputs(activity)[index + 1]
				val at = input.layout.getPrimaryHorizontal(input.selectionEnd)
				assertTrue("$at is past the line", at < 0 || at > input.layout.width)
				// Android scrolls to the left of a line that is read from right to left, but not to the right of another.
				val end = if (at < 0) input.totalPaddingLeft - input.scrollX else input.width - input.totalPaddingRight
				val drawn = Red(described(activity, "Cursor $index")).pixels().map { it.x }
				drawn.isNotEmpty() && (abs(drawn.min() - end) <= 1 || abs(drawn.max() - end) <= 1)
			}
		}
	}

	private fun assertSelectionAsDrawn(rtl: Boolean = false) = show(rtl) { scenario ->
		for (scrolled in listOf(0, 10)) {
			scenario.onActivity { activity ->
				inputs(activity).first().run { scrollTo(0, (scrolled * resources.displayMetrics.density).roundToInt()) }
			}
			await("the boxes of the selection where it is drawn, with the input scrolled by $scrolled") {
				val (drawn, boxes) = onActivity(scenario) { Red(inputs(it).first()) to Red(described(it, "Selected")) }
				drawn.pixels().isNotEmpty() && drawn.missingFrom(boxes).isEmpty() && boxes.missingFrom(drawn).isEmpty()
			}
		}
	}

	private fun assertMeasuredAsDrawn(rtl: Boolean = false) = show(rtl) { scenario ->
		for (index in MEASURED) {
			val (drawn, boxes) = onActivity(scenario) { Red(described(it, "Text $index")) to Red(described(it, "Boxes $index")) }
			assertEquals("the size of text $index", drawn.width to drawn.height, boxes.width to boxes.height)
			assertTrue("text $index has letters on red", drawn.pixels().isNotEmpty())
			// Android 15 and later measure up to a letter as if its line ended there, without half of the spacing around it.
			val reach = if (index == SPACED) 1 + drawn.dp else 1
			assertEquals("what is red behind text $index and in no box", emptyList<Point>(), drawn.missingFrom(boxes, reach))
			assertEquals("what is red in the boxes and not behind text $index", emptyList<Point>(), boxes.missingFrom(drawn, reach))
		}
	}

	private fun assertTapsFindLetters(rtl: Boolean = false) = show(rtl) { scenario ->
		for ((index, byte) in ONE_LETTER) {
			// An image that sizes itself moves the letter once it is loaded.
			await("text $index on red") { onActivity(scenario) { Red(described(it, "Text $index")).pixels().isNotEmpty() } }
			val (x, y) = onActivity(scenario) { activity ->
				val text = described(activity, "Text $index")
				val origin = IntArray(2).also(text::getLocationOnScreen)
				val red = Red(text).pixels()
				origin[0] + red.map { it.x }.average().toInt() to origin[1] + red.map { it.y }.average().toInt()
			}
			tap(x, y)
			texts(scenario) { texts -> texts.any { it.text == "Text $index: Ok($byte)" } }
		}
	}

	private fun show(rtl: Boolean, test: (ActivityScenario<GpuiActivity>) -> Unit) =
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val direction = if (rtl) View.LAYOUT_DIRECTION_RTL else View.LAYOUT_DIRECTION_LTR
			scenario.onActivity { it.findViewById<View>(android.R.id.content).layoutDirection = direction }
			texts(scenario, { describedOrNull(it, "Text 0")?.layoutDirection == direction }) { texts -> texts.any { it.text == FIRST } }
			test(scenario)
		}

	private class Red(view: View) {
		val width = view.width
		val height = view.height
		val dp = ceil(view.resources.displayMetrics.density).toInt()
		private val red = IntArray(width * height).also { pixels ->
			// Only a hardware bitmap can have the images that a text loads drawn into it.
			val picture = Picture()
			view.draw(picture.beginRecording(width, height).apply { translate(-view.scrollX.toFloat(), -view.scrollY.toFloat()) })
			picture.endRecording()
			val drawn = Bitmap.createBitmap(picture, width, height, Bitmap.Config.HARDWARE).copy(Bitmap.Config.ARGB_8888, false)
			drawn.getPixels(pixels, 0, width, 0, 0, width, height)
		}

		private fun at(x: Int, y: Int): Boolean = x in 0 until width && y in 0 until height && red[y * width + x] == Color.RED

		fun pixels(): List<Point> = (0 until height).flatMap { y -> (0 until width).filter { at(it, y) }.map { Point(it, y) } }

		// The red pixels that have no red one in `other` as near as a pixel, as boxes are on whole pixels, or `across` pixels to
		// a side.
		fun missingFrom(other: Red, across: Int = 1): List<Point> =
			pixels().filter { red -> (-across..across).none { x -> (-1..1).any { y -> other.at(red.x + x, red.y + y) } } }
	}

	private companion object {
		const val FIRST = "One two three four five six seven eight nine"
		val MEASURED = 0..6
		const val SPACED = 5

		// The texts that have one letter on red, and the byte that it starts at.
		val ONE_LETTER = listOf(6 to 3, 7 to 6)
	}
}
