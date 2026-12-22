package io.github.namecallfilter.gpui.examples

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Picture
import android.graphics.Point
import android.text.Layout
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

	@Test
	fun aTextStartsAtTheSideOfItsDirection() = assertDirections(Side.LEFT)

	@Test
	fun aTextStartsAtTheSideOfItsDirectionInAnAppShownFromRightToLeft() = assertDirections(Side.RIGHT, rtl = true)

	@Test
	fun eachLineOfAJustifiedTextButTheLastIsAsWideAsTheText() = show(rtl = false) { scenario ->
		val (width, lines) = onActivity(scenario) { Red(described(it, "Text $JUSTIFIED")).run { width to lines() } }
		assertTrue("the text has several lines, and not $lines", lines.size > 2)
		for (line in lines.dropLast(1)) assertTrue("$line is from side to side", line.first <= 1 && line.last >= width - 2)
		assertTrue("${lines.last()} is not widened", lines.last().last < width * 2 / 3)
	}

	@Test
	fun theLinesOfABalancedTextAreAboutAsLongAsEachOther() = show(rtl = false) { scenario ->
		val (simple, balanced) = onActivity(scenario) { activity ->
			listOf(SIMPLE, BALANCED).map { Red(described(activity, "Text $it")).lines().map(IntRange::count) }
		}
		assertTrue("the last line of $simple is short", simple.last() < simple.first() / 2)
		assertTrue("the last line of $balanced is not", balanced.last() > balanced.first() / 2)
	}

	@Test
	fun onlyATextWithHyphensHasALineThatEndsWithinAWord() = show(rtl = false) { scenario ->
		val lines = onActivity(scenario) { activity ->
			listOf(UNHYPHENATED, HYPHENATED).map { Red(described(activity, "Text $it")).lines().size }
		}
		assertEquals("the lines that the long word is on", listOf(1, 2), lines)
	}

	@Test
	fun theHyphenAfterALineHasTheShadowAndTheUnderlineOfTheLettersBeforeIt() = show(rtl = false) { scenario ->
		// A hyphen is 4 dp wide, with some room around it.
		val room = onActivity(scenario) { 2 * it.resources.displayMetrics.density }
		for (index in listOf(SHADOWED, UNDERLINED)) {
			val (drawn, boxes) = onActivity(scenario) { activity ->
				listOf("Text", "Boxes").map { Red(described(activity, "$it $index")).lines().first().last }
			}
			assertTrue("what is red of text $index ends at $drawn, and the line's box at $boxes", boxes - drawn in 0..room.toInt())
		}
	}

	@Test
	fun aLayerIsAsFarFromTheEndOfItsImageInEitherDirection() {
		for (rtl in listOf(false, true)) show(rtl) { scenario ->
			await("the layer to load") { onActivity(scenario) { Red(described(it, "Text $LAYERED")).pixels().isNotEmpty() } }
			val (fromStart, below, dp) = onActivity(scenario) { activity ->
				val text = described(activity, "Text $LAYERED")
				val red = Red(text)
				val columns = red.pixels().map { it.x }
				val start = if (rtl) red.width - 1 - columns.max() else columns.min()
				Triple(start, red.pixels().minOf { it.y } - text.height / 2, text.resources.displayMetrics.density)
			}
			assertEquals("how far the layer is from the start of the text", 26 * dp, fromStart.toFloat(), 1f)
			assertEquals("how far the layer is below the middle of the text", -5 * dp, below.toFloat(), 1f)
		}
	}

	private fun assertDirections(layout: Side, rtl: Boolean = false) = show(rtl) { scenario ->
		// The sides of a text that starts with a Latin letter and of one that starts with a Hebrew one, in each direction.
		val expected = listOf(Side.LEFT, Side.RIGHT, Side.LEFT, Side.LEFT, Side.RIGHT, Side.RIGHT, layout, layout)
		val drawn = onActivity(scenario) { activity ->
			expected.indices.map { index ->
				val red = Red(described(activity, "Text ${DIRECTED + index}"))
				if (red.lines().single().run { first + last } < red.width) Side.LEFT else Side.RIGHT
			}
		}
		assertEquals(expected, drawn)
		val inputs = onActivity(scenario) { activity ->
			inputs(activity).drop(3).map { input ->
				assertEquals(Layout.BREAK_STRATEGY_BALANCED, input.breakStrategy)
				assertEquals(Layout.HYPHENATION_FREQUENCY_FULL, input.hyphenationFrequency)
				if (input.layout.getParagraphDirection(0) == Layout.DIR_LEFT_TO_RIGHT) Side.LEFT else Side.RIGHT
			}
		}
		assertEquals(expected.filterIndexed { index, _ -> index % 2 == 0 }, inputs)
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

	private enum class Side { LEFT, RIGHT }

	private class Red(view: View) {
		val width = view.width
		val height = view.height
		val dp = ceil(view.resources.displayMetrics.density).toInt()
		private val lineHeight = (LINE * view.resources.displayMetrics.density).roundToInt()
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

		// The columns from the first red pixel to the last of each line that has any, in a text whose lines are LINE dp high.
		fun lines(): List<IntRange> = pixels().groupBy({ it.y / lineHeight }, Point::x).values.map { it.min()..it.max() }

		// The red pixels that have no red one in `other` as near as a pixel, as boxes are on whole pixels, or `across` pixels to
		// a side.
		fun missingFrom(other: Red, across: Int = 1): List<Point> =
			pixels().filter { red -> (-across..across).none { x -> (-1..1).any { y -> other.at(red.x + x, red.y + y) } } }
	}

	private companion object {
		const val FIRST = "One two three four five six seven eight nine"
		// The image of text 7 has its width only on screen.
		val MEASURED = (0..6) + (8..21)
		const val SPACED = 5
		const val LINE = 24
		const val JUSTIFIED = 9
		const val DIRECTED = 10
		const val SIMPLE = 18
		const val BALANCED = 19
		const val UNHYPHENATED = 20
		const val HYPHENATED = 21
		const val SHADOWED = 22
		const val UNDERLINED = 23
		const val LAYERED = 24

		// The texts that have one letter on red, and the byte that it starts at.
		val ONE_LETTER = listOf(6 to 3, 7 to 6)
	}
}
