package io.github.namecallfilter.gpui.examples

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import android.os.SystemClock
import android.text.StaticLayout
import android.text.TextPaint
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.EditText
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.intercept.Interceptor
import coil3.request.ImageResult
import coil3.request.allowHardware
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.coroutines.cancellation.CancellationException
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.BeforeClass
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class TextTest {
	@Test
	fun boldTextIsWiderThanTheSameTextInTheRegularWeight() {
		val (regular, bold) = read { views -> views[REGULAR].width to views[BOLD].width }
		assertTrue("the bold text is $bold wide and the regular $regular", bold > regular)
	}

	@Test
	fun italicTextIsDrawnWithOtherLettersThanTheSameTextUpright() {
		val (upright, italic) = read { views ->
			val width = views[REGULAR].width
			Ink(views[REGULAR]).drawn(width) to Ink(views[ITALIC]).drawn(width)
		}
		assertNotEquals(upright, italic)
	}

	@Test
	fun theLettersOfAMonospaceFamilyAreOneWidth() {
		val (narrow, wide) = read { views -> views[NARROW_LETTERS].width to views[WIDE_LETTERS].width }
		assertEquals(wide, narrow)
	}

	@Test
	fun aLineIsAsHighAsItsStyleSays() {
		val heights = read { views ->
			listOf(
				lineHeight(views[REGULAR], 16f, 1.618034f) to views[REGULAR].height,
				lineHeight(views[FORTY_HIGH], 16f, 2.5f) to views[FORTY_HIGH].height,
				lineHeight(views[TWICE_ITS_SIZE], 20f, 2f) to views[TWICE_ITS_SIZE].height,
			)
		}
		for ((expected, height) in heights) assertEquals(expected, height)
	}

	@Test
	fun theLettersOfALineHigherThanItsFontAreInItsMiddle() {
		val (above, below) = read { views -> Ink(views[FORTY_HIGH]).aboveAndBelow() }
		assertInTheMiddle(above, below)
	}

	@Test
	fun textIsDrawnAgainstTheSideItIsAlignedTo() {
		val (center, right) = read { views -> Ink(views[CENTER]).sides() to Ink(views[RIGHT]).sides() }
		assertCentered(center)
		assertTrue("text aligned right has $right pixels to its sides", right.second <= SIDE_BEARING && right.first > right.second)
	}

	@Test
	fun textThatIsNotWrappedIsOneLineHoweverLongItIs() {
		val (line, screen, text) = read { views ->
			Triple(views[REGULAR].height, views[ITALIC].width, views[NOWRAP].width to views[NOWRAP].height)
		}
		assertEquals(line, text.second)
		assertTrue("the text is ${text.first} wide on a screen that leaves it $screen", text.first > screen)
	}

	@Test
	fun textThatIsNotWrappedKeepsItsOwnLinesInAnElementNarrowerThanThey() {
		val (line, height, second) = read { views ->
			val line = views[REGULAR].height
			val ink = Ink(views[NOWRAP_LINES])
			Triple(line, ink.height, ink.columns(0 until ink.width, line until 2 * line).last to ink.width)
		}
		assertEquals(2 * line, height)
		assertTrue(
			"the second line is one short word, and its ink ends at ${second.first} of ${second.second} pixels",
			second.first < second.second / 2,
		)
	}

	@Test
	fun theLettersOfALineUnderAnotherAreInItsMiddle() {
		val (above, below) = read { views ->
			val line = views[REGULAR].height
			val ink = Ink(views[NOWRAP_LINES])
			val letters = ink.rows(0 until ink.width, line until 2 * line)
			letters.first - line to 2 * line - 1 - letters.last
		}
		assertInTheMiddle(above, below)
	}

	@Test
	fun truncatedTextIsOneLineThatEndsInAnEllipsis() {
		val (line, height, ellipsis) = read { views ->
			val text = views[TRUNCATED]
			Triple(views[REGULAR].height, text.height, Ink(text).endsInAnEllipsis(0 until text.height))
		}
		assertEquals(line, height)
		assertTrue("the line ends in an ellipsis", ellipsis)
	}

	@Test
	fun textCutAtItsStartBeginsWithAnEllipsisAndTextCutInItsMiddleKeepsBothItsEnds() {
		val (line, cut) = read { views ->
			views[REGULAR].height to listOf(CUT_AT_START, CUT_IN_MIDDLE).map { index ->
				val text = views[index]
				val ink = Ink(text)
				Triple(text.height, ink.startsInAnEllipsis(0 until text.height), ink.endsInAnEllipsis(0 until text.height))
			}
		}
		assertEquals("one line, the first starting with an ellipsis", listOf(Triple(line, true, false), Triple(line, false, false)), cut)
	}

	@Test
	fun aTextIsCutWithTheEllipsisItsStyleGives() {
		val (line, width, cut) = read { views ->
			val texts = listOf(OWN_ELLIPSIS_AT_END, OWN_ELLIPSIS_AT_START, OWN_ELLIPSIS_IN_MIDDLE, OWN_ELLIPSIS_ON_LAST_LINE).map { views[it] }
			val line = views[REGULAR].height
			Triple(line, texts[0].width, texts.map { it.height to Ink(it).underscores(it.height - line until it.height) })
		}
		val (atEnd, atStart, inMiddle, onLastLine) = cut
		assertEquals("a line each, but two for the last", listOf(line, line, line, 2 * line), cut.map { it.first })
		val room = dp(8)
		assertTrue("each has it in full: ${cut.map { it.second }}", cut.all { it.second.count() > 2 * room })
		assertTrue("the line ends in it: ${atEnd.second} of $width", atEnd.second.last in width - room until width)
		assertTrue("the line starts with it: ${atStart.second}", atStart.second.first in 0..room)
		assertTrue("the line has it in its middle: ${inMiddle.second} of $width", width / 2 in inMiddle.second)
		assertTrue("the second line ends in it: ${onLastLine.second} of $width", onLastLine.second.last in width - room until width)
	}

	@Test
	fun aTextCutAtItsStartWithItsOwnEllipsisDrawsNoLineAfterTheOneThatIsCut() {
		val (height, drawn) = read { views ->
			val text = views[OWN_ELLIPSIS_BEFORE_A_LINE]
			val below = Bitmap.createBitmap(text.width, 2 * text.height, Bitmap.Config.ARGB_8888).also { text.draw(Canvas(it)) }
			text.height to Ink(below).rows(0 until text.width, 0 until 2 * text.height)
		}
		assertTrue("the text is drawn on rows $drawn of $height", drawn.last < height)
	}

	@Test
	fun theBackgroundOfABrushedTextIsBehindItsOwnEllipsisToo() {
		val (background, letters) = read { views ->
			val ink = Ink(views[OWN_ELLIPSIS_BRUSHED])
			val columns = 0 until ink.width
			columns.last { ink.pixel(it, 0) == Color.YELLOW } to columns.last { x -> (0 until ink.height).any { ink.pixel(x, it) == Color.BLUE } }
		}
		assertTrue("the background goes to $background and the ellipsis to $letters", background >= letters)
	}

	@Test
	fun theStartOfACutWordStaysOnTheLineOfItsEllipsis() {
		val (width, first, ellipsis) = read { views ->
			val text = views[OWN_ELLIPSIS_IN_LONG_WORD]
			val line = text.height / 2
			val ink = Ink(text)
			Triple(text.width, ink.columns(0 until text.width, 0 until line), ink.underscores(line until text.height))
		}
		assertTrue("the first line has only its short word, on $first of $width", first.last < width / 4)
		assertTrue("the second line ends in the ellipsis, on $ellipsis of $width", ellipsis.first > width / 2 && ellipsis.last >= width - dp(16))
	}

	@Test
	fun clampedTextHasNoMoreLinesThanItIsClampedTo() {
		val (line, clamped, withEllipsis) = read { views ->
			Triple(views[REGULAR].height, views[CLAMPED].height, views[CLAMPED_WITH_ELLIPSIS].height)
		}
		assertEquals(2 * line, clamped)
		assertEquals(2 * line, withEllipsis)
	}

	@Test
	fun textWithItsLettersSpacedOutIsOneLineAsNarrowAsALayoutKeepsItOnOneLine() {
		val labels = read { views ->
			SPACED_LABELS.map { index ->
				val label = views[index]
				SpacedLabel(
					lineHeight(label, 11f, 16f / 11f) to label.height,
					leastOneLineWidth(label, label.text!!) to label.width,
					Ink(label).sides().second,
				)
			}
		}
		for ((index, label) in labels.withIndex()) {
			assertEquals("the height of spaced label $index", label.height.first, label.height.second)
			assertEquals("the width of spaced label $index", label.width.first, label.width.second)
			assertTrue("spaced label $index has ${label.right} pixels right of its ink, where its last letter is", label.right <= SIDE_BEARING)
		}
	}

	@Test
	fun theLastLineOfClampedTextEndsInAnEllipsisIfTheTextHasOne() {
		val (without, with) = read { views ->
			val line = views[REGULAR].height
			Ink(views[CLAMPED]).endsInAnEllipsis(line until 2 * line) to
				Ink(views[CLAMPED_WITH_ELLIPSIS]).endsInAnEllipsis(line until 2 * line)
		}
		assertTrue("text with no ellipsis is cut where its lines run out", !without)
		assertTrue("the second line ends in an ellipsis", with)
	}

	@Test
	fun anUnderlineIsDrawnUnderTheLettersAndAStrikethroughThroughThem() {
		val (plain, underline, strikethrough) = read { views ->
			Triple(Ink(views[CENTER]).ruled(), Ink(views[UNDERLINED]).ruled(), Ink(views[STRUCK]).ruled())
		}
		assertEquals("text with neither has no line across it", emptyList<Int>(), plain)
		val rows = "the underline is on the rows $underline and the strikethrough on $strikethrough"
		assertTrue(rows, underline.isNotEmpty() && strikethrough.isNotEmpty())
		assertTrue(rows, underline.first() > strikethrough.last())
	}

	@Test
	fun anUnderlineIsAsThickAsItsStyleSaysAndInItsColor() {
		val (rows, color) = read { views ->
			assertNull("an underlined text is drawn without a view of its own", views[THICK_UNDERLINE].view)
			val ink = Ink(views[THICK_UNDERLINE])
			val rows = ink.ruled()
			rows to ink.pixel(ink.width / 2, rows[rows.size / 2])
		}
		assertTrue("the underline is on the rows $rows, not ${dp(4)} rows", rows.size in dp(4)..dp(4) + 1 && rows.last() - rows.first() == rows.size - 1)
		assertTrue("the underline is red, not #${Integer.toHexString(color)}", Color.red(color) > 200 && Color.green(color) < 50)
	}

	@Test
	fun aWavyUnderlineRisesAndFallsUnderTheLetters() {
		val (ruled, lowest) = read { views ->
			val ink = Ink(views[WAVY_UNDERLINE])
			ink.ruled() to ink.lowest()
		}
		assertEquals("a wavy underline rules no row straight across", emptyList<Int>(), ruled)
		assertTrue("the lowest ink of each column, ${lowest.min()} to ${lowest.max()}, rises and falls by the line's thickness", lowest.max() - lowest.min() >= dp(2))
	}

	@Test
	fun aHighlightIsStruckThroughAndUnderlinedAsThickAndInTheColorsItSays() {
		val (struck, underlined) = read { views ->
			val ink = Ink(views[DECORATED_RUN])
			ink.box(Color.rgb(0, 128, 0)) to ink.box(Color.BLUE)
		}
		assertTrue("the highlight is struck through in green and underlined in blue", struck != null && underlined != null)
		struck!!
		underlined!!
		assertTrue("the strikethrough is ${struck.height()} pixels high, not ${dp(4)}", struck.height() in dp(4) - 1..dp(4) + 1)
		assertTrue("the strikethrough starts at the highlight, ${struck.left} pixels into the text", struck.left > dp(32))
		assertNear("the underline starts where the strikethrough does", struck.left.toFloat(), underlined.left)
		assertTrue("the underline at ${underlined.top} is under the strikethrough, which ends at ${struck.bottom}", underlined.top > struck.bottom)
		assertTrue("the underline waves as high as three times its thickness, not ${underlined.height()} pixels", underlined.height() >= dp(4))
	}

	@Test
	fun anUnderlineIsDrawnOverTheBackgroundOfItsLetters() {
		val (text, run) = read { views ->
			assertNull("a text underlined on a background is drawn without a view of its own", views[UNDERLINED_ON_YELLOW].view)
			listOf(UNDERLINED_ON_YELLOW, RUN_UNDERLINED_ON_YELLOW).map { Ink(views[it]).run { box(Color.RED) to box(Color.YELLOW) } }
		}
		for ((underline, background) in listOf(text, run)) assertUnderlinedOnYellow(underline, background)
	}

	private fun assertUnderlinedOnYellow(underline: Rect?, background: Rect?) {
		assertTrue("the letters are on yellow and underlined in red", underline != null && background != null)
		assertTrue("the underline is ${underline!!.height()} pixels high, not ${dp(4)}", underline.height() in dp(4) - 1..dp(4) + 1)
		assertEquals("the underline starts where the background does", background!!.left, underline.left)
		assertEquals("the underline ends where the background does", background.right, underline.right)
	}

	@Test
	fun aGradientFillsTheUnderlineOfItsLettersToo() {
		val (first, last) = read { views ->
			val ink = Ink(views[UNDERLINED_PAINT])
			val rows = ink.ruled()
			val columns = ink.columns(0 until ink.width, 0 until ink.height)
			ink.pixel(columns.first + 1, rows[rows.size / 2]) to ink.pixel(columns.last - 1, rows[rows.size / 2])
		}
		assertTrue("the underline starts red, not #${Integer.toHexString(first)}", Color.red(first) > 200 && Color.blue(first) < 80)
		assertTrue("the underline ends blue, not #${Integer.toHexString(last)}", Color.blue(last) > 200 && Color.red(last) < 80)
	}

	@Test
	fun anInputDrawsTheLinesOfAHighlightOverItsBackground() {
		val (underline, background) = readInputs { inputs -> Ink(inputs[DECORATED_INPUT]).run { box(Color.RED) to box(Color.YELLOW) } }
		assertUnderlinedOnYellow(underline, background)
	}

	@Test
	fun aRunIsMeasuredInItsOwnFont() {
		val widths = read { views -> views.map { it.width } }
		assertEquals(widths[BOLD], widths[BOLD_RUN])
		assertEquals(widths[NARROW_LETTERS], widths[MONOSPACE_RUN])
		// Half of its letters are as wide as those of the monospace family, and the others are narrower.
		assertTrue(
			"a text that is half monospace is ${widths[HALF_MONOSPACE]} wide, and all monospace ${widths[MONOSPACE_RUN]}",
			widths[HALF_MONOSPACE] > widths[MONOSPACE_RUN] / 2 && widths[HALF_MONOSPACE] < widths[MONOSPACE_RUN],
		)
		// A line of italic letters of the monospace family measures a pixel or two wider than one of its upright ones.
		assertTrue(
			"italic letters in monospace text are ${widths[ITALIC_RUN_IN_MONOSPACE]} wide, and upright ones ${widths[NARROW_LETTERS]}",
			abs(widths[ITALIC_RUN_IN_MONOSPACE] - widths[NARROW_LETTERS]) <= SIDE_BEARING,
		)
	}

	@Test
	fun anItalicRunIsDrawnWithOtherLettersThanTheSameTextUpright() {
		val (upright, italic) = read { views ->
			val width = minOf(views[NARROW_LETTERS].width, views[ITALIC_RUN_IN_MONOSPACE].width)
			Ink(views[NARROW_LETTERS]).drawn(width) to Ink(views[ITALIC_RUN_IN_MONOSPACE]).drawn(width)
		}
		assertNotEquals(upright, italic)
	}

	@Test
	fun aRunIsDrawnInItsOwnColor() {
		val (first, last) = read { views ->
			val ink = Ink(views[RED_RUN])
			val letters = ink.columns(0 until ink.width, 0 until ink.height)
			ink.color(letters.first) to ink.color(letters.last)
		}
		assertTrue("the first letter is red", Color.red(first) > 200 && Color.green(first) < 50)
		assertTrue("the last letter is black", Color.red(last) < 50)
	}

	@Test
	fun aBackgroundIsBehindTheTextOrTheRunThatHasOne() {
		val (text, run) = read { views ->
			val run = Ink(views[MARKED_RUN])
			val behind = run.columns(0 until run.width, 0..0)
			Ink(views[MARKED]).pixel(0, 0) to (behind.first to run.pixel((behind.first + behind.last) / 2, 0))
		}
		assertYellow(text)
		assertTrue("the background starts with the run, ${run.first} pixels into the text", run.first > 0)
		assertYellow(run.second)
	}

	@Test
	fun aRunHasTheLinesItIsGivenAndNotThoseOfItsText() {
		val (underline, strikethrough, neither) = read { views ->
			Triple(Ink(views[UNDERLINED_RUN]).ruled(), Ink(views[STRUCK_RUN]).ruled(), Ink(views[NOT_UNDERLINED_RUN]).ruled())
		}
		val rows = "the underline is on the rows $underline and the strikethrough on $strikethrough"
		assertTrue(rows, underline.isNotEmpty() && strikethrough.isNotEmpty())
		assertTrue(rows, underline.first() > strikethrough.last())
		assertEquals("a run that is not underlined in underlined text has no line", emptyList<Int>(), neither)
	}

	@Test
	fun textsThatAreGivenAnotherStyleAndThenTheirOwnAreLaidOutAndDrawnAgain() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val restyle = texts(scenario, ::laidOut) { true }[RESTYLE]

			tap(restyle)

			texts(scenario, { views(it)[HIGH_WHEN_RESTYLED].let { text -> text.height == lineHeight(text, 16f, 2.5f) } }) { true }
			val restyled = onActivity(scenario) { activity ->
				val views = views(activity)
				val centered = Ink(views[CENTERED_WHEN_RESTYLED])
				Restyled(
					views[BOLD].width,
					listOf(BOLD_WHEN_RESTYLED, BOLD_WITH_OTHER_WORDS_WHEN_RESTYLED, BOLD_RUN_WHEN_RESTYLED).map { views[it].width },
					Ink(views[HIGH_WHEN_RESTYLED]).aboveAndBelow(),
					centered.sides(),
					centered.ruled(),
					Ink(views[MARKED_WHEN_RESTYLED]).pixel(0, 0),
					views[SPACED_WHEN_RESTYLED].let { text -> advance(text, text.text!!, 0.125f) to text.width },
					Ink(views[BRUSHED_WHEN_RESTYLED]).letterColors(),
				)
			}
			for (width in restyled.boldWhenRestyled) assertEquals(restyled.bold, width)
			assertNear("the text is as wide as its letters an eighth of its size apart", restyled.spaced.first, restyled.spaced.second)
			assertInTheMiddle(restyled.aboveAndBelow.first, restyled.aboveAndBelow.second)
			assertCentered(restyled.sides)
			assertTrue("the text that is centered is underlined too", restyled.ruled.isNotEmpty())
			assertYellow(restyled.background)
			assertTrue("the text that is filled is green", restyled.filled.all { Color.green(it) > 200 })

			tap(restyle)

			texts(scenario, { views(it)[HIGH_WHEN_RESTYLED].let { text -> text.height == lineHeight(text, 16f, 1.618034f) } }) { true }
			val (regular, asTheyWere, colors) = onActivity(scenario) { activity ->
				val views = views(activity)
				Triple(
					views[REGULAR].width,
					listOf(BOLD_WHEN_RESTYLED, BOLD_RUN_WHEN_RESTYLED, SPACED_WHEN_RESTYLED).map { views[it].width },
					Ink(views[MARKED_WHEN_RESTYLED]).pixel(0, 0) to Ink(views[BRUSHED_WHEN_RESTYLED]).box(Color.GREEN),
				)
			}
			val (background, filled) = colors
			for (width in asTheyWere) assertEquals(regular, width)
			assertEquals("the text that was marked has no background", 0, background)
			assertNull("the text that was filled is in its color", filled)
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun textIsAsLargeAsTheFontScaleOfTheSystemMakesItWhenThatChanges() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::laidOut) { true }
			val regular = { activity: GpuiActivity ->
				val text = views(activity)[REGULAR]
				Triple(text.width, text.height, lineHeight(text, 16f, 1.618034f))
			}
			val before = onActivity(scenario, regular)
			try {
				fontScale(scenario, 1.3f)
				val scaled = onActivity(scenario, regular)
				assertTrue("the text was ${before.first} wide and is ${scaled.first} wide", scaled.first > before.first)
				assertTrue("a line was ${before.third} high and is ${scaled.third} high", scaled.third > before.third)
				assertEquals(scaled.third, scaled.second)
			} finally {
				fontScale(scenario, 1f)
			}
		}
	}

	@Test
	fun anImageIsDrawnInThePlaceOfItsPartOfTheTextAtItsSizeInTheMiddleOfItsLine() {
		val (image, size, pens) = read(::imagesDrawn) { views ->
			val view = views[IMAGE_IN_LINE]
			Triple(Ink(view).box(Color.RED)!!, view.height to lineHeight(view, 16f, 1.618034f), Triple(advance(view, "Hi "), advance(view, " there"), view.width))
		}
		val (height, line) = size
		val (before, after, width) = pens
		assertSquare(16, image)
		assertNear("the image starts where its part of the text did", before, image.left)
		assertNear("the text is as wide as its words and the image", before + image.width() + after, width)
		assertEquals("the line is as high as a line of the text", line, height)
		assertNear("the middle of the image is the middle of the line", height / 2f, image.exactCenterY())
	}

	@Test
	fun aRunIsRaisedByItsBaselineShiftAndDrawnAtItsOwnSize() {
		val (letters, density) = read { views ->
			val ink = Ink(views[RAISED_AND_LARGER_RUNS])
			listOf(Color.BLACK, Color.RED, Color.BLUE).map { checkNotNull(ink.box(it)) { "a letter in $it" } } to views[RAISED_AND_LARGER_RUNS].density
		}
		val (black, red, blue) = letters
		assertNear("the red letter is 8 dp above the black one", black.bottom - 8 * density, red.bottom)
		assertNear("the red letter is as high as the black one", black.height().toFloat(), red.height())
		assertNear("the blue letter is half as high again", black.height() * 1.5f, blue.height())
	}

	@Test
	fun anImageAlignedToTheTopOrTheBottomOfItsLineIsDrawnThere() {
		val aligned = { activity: GpuiActivity -> Ink(views(activity)[ALIGNED_IMAGES]).let { it.box(Color.RED) != null && it.box(Color.BLUE) != null } }
		val (height, images) = read({ laidOut(it) && aligned(it) }) { views ->
			val ink = Ink(views[ALIGNED_IMAGES])
			views[ALIGNED_IMAGES].height to (ink.box(Color.RED)!! to ink.box(Color.BLUE)!!)
		}
		val (top, bottom) = images
		assertSquare(16, top)
		assertSquare(16, bottom)
		assertNear("the red image is at the top of the line", 0f, top.top)
		assertNear("the blue image is at the bottom of the line", height.toFloat(), bottom.bottom)
	}

	@Test
	fun anImageWithNothingToLoadKeepsItsRoomAndDrawsNothing() {
		val (widths, image) = read(::imagesDrawn) { views ->
			(views[IMAGE_IN_LINE].width to views[NOWHERE].width) to Ink(views[NOWHERE]).box(Color.RED)
		}
		assertEquals(widths.first, widths.second)
		assertNull(image)
	}

	@Test
	fun aLineIsAsHighAsTheHighestImageOnItWithItsLettersInItsMiddle() {
		val (height, image, letters) = read(::imagesDrawn) { views ->
			val ink = Ink(views[TALL_IMAGE])
			val image = ink.box(Color.BLUE)!!
			Triple(ink.height, image, ink.rows(0 until image.left, 0 until ink.height))
		}
		assertSquare(40, image)
		assertEquals(dp(40), height)
		assertEquals(0, image.top)
		assertInTheMiddle(letters.first, height - 1 - letters.last)
	}

	@Test
	fun aTextWithAnImageIsBrokenIntoLinesThatAreEachAsHighAsWhatIsOnThem() {
		val (height, line, image) = read(::imagesDrawn) { views ->
			val view = views[WRAPPED]
			Triple(view.height, lineHeight(view, 16f, 1.618034f), Ink(view).box(Color.BLUE)!!)
		}
		val linesOfWords = (height - dp(40)) / line
		assertTrue("the text is $height pixels high, in lines of $line and a line of ${dp(40)}", linesOfWords >= 1)
		assertEquals("the text is $height pixels high", linesOfWords * line + dp(40), height)
		assertSquare(40, image)
		assertEquals("the image is on the last line", height, image.bottom)
	}

	@Test
	fun anImageThatAnEllipsisCutsOffIsNotDrawn() {
		val (height, image, ellipsis) = read(::imagesDrawn) { views ->
			val ink = Ink(views[CUT])
			Triple(ink.height to lineHeight(views[CUT], 16f, 1.618034f), ink.box(Color.RED)!!, ink.endsInAnEllipsis(0 until ink.height))
		}
		assertEquals("the text is one line", height.second, height.first)
		assertSquare(16, image)
		assertEquals("only the image at the start of the line is drawn", 0, image.left)
		assertTrue("the line ends in an ellipsis", ellipsis)
	}

	@Test
	fun aTextThatIsOnlyAnImageIsAlignedAsTextIs() {
		val (width, image) = read(::imagesDrawn) { views -> views[CENTERED_IMAGE].width to Ink(views[CENTERED_IMAGE]).box(Color.GREEN)!! }
		assertSquare(16, image)
		assertNear("the image is in the middle of the line", width / 2f, image.exactCenterX())
	}

	@Test
	fun aRunOverAPartOfAnImageStylesOnlyTheTextAroundIt() {
		val (image, size, letters) = read(::imagesDrawn) { views ->
			val view = views[RUN_OVER_IMAGE]
			val ink = Ink(view)
			val image = ink.box(Color.BLUE)!!
			val before = ink.columns(0 until image.left, 0 until ink.height)
			val after = ink.columns(image.right until ink.width, 0 until ink.height)
			Triple(
				image,
				view.width to advance(view, "ab") + advance(view, "cd"),
				listOf(ink.color(before.first), ink.color(before.last), ink.color(after.first)),
			)
		}
		assertSquare(16, image)
		assertNear("the text is as wide as its letters and one image", size.second + image.width(), size.first)
		val (a, b, c) = letters
		assertTrue("the letter that the run covers is red", Color.red(b) > 200 && Color.green(b) < 50)
		assertTrue("the letters that it does not are black", Color.red(a) < 50 && Color.red(c) < 50)
	}

	@Test
	fun theTextOfAnImageIsReadInItsPlace() {
		val spoken = read(::laidOut) { views -> listOf(IMAGE_IN_LINE, RUN_OVER_IMAGE).map { views[it].accessibilityNodeInfo()!!.text.toString() } }
		assertEquals(listOf("Hi :red: there", "ab:blue:cd"), spoken)
	}

	@Test
	fun aTextsViewIsDescribedByItsWordsAsTheyChangeAndItsNodeTellsThemOnlyAsItsText() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val changed = listOf(BOLD_WITH_OTHER_WORDS_WHEN_RESTYLED, EMPTY_WHEN_RESTYLED, SWAPPED)
			val restyle = texts(scenario, ::laidOut) { true }[RESTYLE]
			fun described() = onActivity(scenario) { activity -> changed.map { views(activity)[it].label } }
			val before = listOf("SPHINX OF BLACK QUARTZ", "Emptied", "Swap :red:")
			assertEquals(before, described())

			tap(restyle)
			await("the texts to change") { described() == listOf("Sphinx of black quartz", null, "Swapped :green:") }
			tap(restyle)
			await("the texts to be as they were") { described() == before }

			val offered = setOf(
				AccessibilityNodeInfo.ACTION_SET_SELECTION,
				AccessibilityNodeInfo.ACTION_NEXT_AT_MOVEMENT_GRANULARITY,
				AccessibilityNodeInfo.ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY,
			)
			scenario.onActivity { activity ->
				for (view in views(activity)) {
					val info = view.accessibilityNodeInfo()!!
					val text = info.text.toString()
					assertEquals(text, view.label)
					assertNull("the node of $text has a description too", info.contentDescription)
					assertEquals("the node of $text is moved through", 0, info.movementGranularities)
					assertEquals("the actions of $text", emptySet<Int>(), info.actionList.map { it.id }.toSet() intersect offered)
				}
			}
		}
	}

	@Test
	fun nothingIsDrawnInThePlaceOfAnImageUntilItIsLoaded() {
		Gate.close()
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				texts(scenario, ::laidOut) { true }
				val (before, size) = onActivity(scenario) { activity ->
					val view = views(activity)[IMAGE_IN_LINE]
					val ink = Ink(view)
					val start = advance(view, "Hi ").roundToInt()
					ink.blank(start until start + dp(16)) to (view.width to view.height)
				}
				assertTrue("nothing is drawn where the image is to be", before)

				Gate.open()

				texts(scenario, ::imagesDrawn) { true }
				val after = onActivity(scenario) { activity -> views(activity)[IMAGE_IN_LINE].let { it.width to it.height } }
				assertEquals("loading the image does not change the size of the text", size, after)
			}
		} finally {
			Gate.open()
		}
	}

	@Test
	fun anImageThatIsLoadedWhileItsTextIsOnTheScreenIsShownThere() {
		Gate.close()
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				texts(scenario, ::laidOut) { true }
				try {
					drawnInSight(scenario) { views(it)[IMAGE_IN_LINE].view!! }
					Gate.open()
					val (x, y) = onActivity(scenario) { activity ->
						val view = views(activity)[IMAGE_IN_LINE]
						val density = view.density
						(advance(view, "Hi ") / density).roundToInt() + 8 to (view.height / density / 2).roundToInt()
					}
					awaitShownNode(scenario, Color.RED, x, y) { views(it)[IMAGE_IN_LINE] }
				} finally {
					scenario.onActivity { activity -> scrollView(views(activity)[IMAGE_IN_LINE].view!!).scrollTo(0, 0) }
				}
			}
		} finally {
			Gate.open()
		}
	}

	@Test
	fun aTextThatIsGivenAnImageOutOfItsWindowLoadsItOnlyOnceItIsBack() {
		Gate.close()
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				val restyle = texts(scenario, ::laidOut) { true }[RESTYLE]
				val (text, parent) = onActivity(scenario) { activity -> views(activity)[SWAPPED].view!!.let { it to it.parent as ViewGroup } }
				val index = onActivity(scenario) { parent.indexOfChild(text).also(parent::removeViewAt) }
				Gate.started.clear()

				tap(restyle)

				texts(scenario, { text.createAccessibilityNodeInfo().text.toString() == "Swapped :green:" && !it.findViewById<View>(android.R.id.content).isLayoutRequested }) { true }
				assertEquals("nothing is loaded while the text is out of its window", listOf<Any>(), Gate.started)
				scenario.onActivity { parent.addView(text, index) }
				texts(scenario, { Gate.started.isNotEmpty() && laidOut(it) }) { true }
				assertEquals("the image is loaded once the text is back in its window", listOf<Any>(GREEN), Gate.started)
				Gate.open()

				tap(restyle)

				texts(scenario, { views(it)[SWAPPED].text == "Swap :red:" && laidOut(it) }) { true }
			}
		} finally {
			Gate.open()
		}
	}

	@Test
	fun eachImageOfATextIsDrawnAsLargeAsFitsInItsOwnSize() {
		val (red, blue, widths) = read(::imagesDrawn) { views ->
			val view = views[TWO_IMAGES]
			val ink = Ink(view)
			Triple(ink.box(Color.RED)!!, ink.box(Color.BLUE)!!, advance(view, " and ") to view.width)
		}
		val (between, width) = widths
		assertSquare(16, red)
		assertSquare(16, blue)
		assertEquals("the first image is at the start of the text", 0, red.left)
		assertNear("the second image is in the middle of its 32 dp after the words", dp(16) + between + dp(8), blue.left)
		assertNear("the text is as wide as its words and the sizes of its images", dp(16) + between + dp(32), width)
	}

	@Test
	fun anImageOfNoSizeTakesNoRoom() {
		val (width, words) = read(::imagesDrawn) { views ->
			val view = views[NO_ROOM]
			view.width to advance(view, "No  room")
		}
		assertNear("the text is as wide as its words", words, width)
	}

	@Test
	fun anSvgImageWithNoWidthOfItsOwnIsAsWideAsItsRatioMakesItOnceLoadedAndItsTextIsLaidOutAgain() {
		val settled = { activity: GpuiActivity ->
			val view = views(activity).getOrNull(NATURAL_WIDTH)
			laidOut(activity) && view != null && view.view?.isLayoutRequested != true && Ink(view).box(Color.MAGENTA) != null
		}
		val (image, pens) = read(settled) { views ->
			val view = views[NATURAL_WIDTH]
			Ink(view).box(Color.MAGENTA)!! to Triple(advance(view, "Hi "), advance(view, " there"), view.width)
		}
		val (before, after, width) = pens
		assertNear("the image is twice as wide as it is high", dp(32).toFloat(), image.width())
		assertNear("the image is as high as it is given", dp(16).toFloat(), image.height())
		assertNear("the image starts where its part of the text did", before, image.left)
		assertNear("the text is as wide as its words and the image", before + dp(32) + after, width)
	}

	@Test
	fun anImageWithABackgroundIsDrawnOnItOverAllOfItsSize() {
		val (background, image) = read(::imagesDrawn) { views ->
			val ink = Ink(views[BADGE])
			ink.box(Color.YELLOW)!! to ink.box(Color.RED)!!
		}
		assertEquals("the background is as large as the image's size", dp(32) to dp(16), background.width() to background.height())
		assertSquare(16, image)
		assertNear("the image is in the middle of its background across", background.exactCenterX(), image.exactCenterX())
		assertNear("the image is in the middle of its background down", background.exactCenterY(), image.exactCenterY())
	}

	@Test
	fun anOverlayIsDrawnInTheMiddleOfTheImageBeforeItAndTakesNoRoom() {
		val (image, overlay, widths) = read(::imagesDrawn) { views ->
			val view = views[OVERLAID]
			val ink = Ink(view)
			Triple(ink.box(Color.BLUE)!!, ink.box(Color.GREEN)!!, advance(view, " after") to view.width)
		}
		assertSquare(16, image)
		assertSquare(8, overlay)
		assertNear("the overlay is in the middle of the image across", image.exactCenterX(), overlay.exactCenterX())
		assertNear("the overlay is in the middle of the image down", image.exactCenterY(), overlay.exactCenterY())
		assertNear("the text is as wide as the image and its words", dp(16) + widths.first, widths.second)
	}

	@Test
	fun aLayerIsDrawnOverItsImageAtItsAnchorAndTakesNoRoom() {
		val (image, dot, widths) = read(::imagesDrawn) { views ->
			val view = views[DOTTED]
			val ink = Ink(view)
			Triple(ink.box(Color.BLUE)!!, ink.box(Color.RED)!!, advance(view, "Hi ") + dp(16) + advance(view, " there") to view.width)
		}
		assertSquare(16, image)
		assertSquare(6, dot)
		assertEquals("the dot is in the corner of the image", image.right to image.bottom, dot.right to dot.bottom)
		assertNear("the text is as wide as its words and the image", widths.first, widths.second)
	}

	@Test
	fun aLayerThatHangsOverTheEdgeOfItsImageIsDrawnOverWhatIsBesideIt() {
		val (icon, badge, next, width) = read(::imagesDrawn) { views ->
			val ink = Ink(views[BADGED])
			listOf(ink.box(Color.BLUE)!!, ink.box(Color.RED)!!, ink.box(Color.GREEN)!!, Rect(0, 0, ink.width, 0))
		}
		assertSquare(8, badge)
		assertNear("the badge hangs 4 dp over the end of the icon", icon.right + dp(4).toFloat(), badge.right)
		assertNear("the badge hangs 3 dp over the top of the icon", icon.top - dp(3).toFloat(), badge.top)
		assertNear("the next image is right after the icon", icon.right.toFloat(), next.left)
		assertNear("the text is as wide as its two images", dp(32).toFloat(), width.right)
	}

	@Test
	fun anImageThatFitsItsLayersTakesTheRoomAroundThem() {
		val (icon, badge, next, size) = read(::imagesDrawn) { views ->
			val ink = Ink(views[BADGE_FITTED])
			listOf(ink.box(Color.BLUE)!!, ink.box(Color.RED)!!, ink.box(Color.GREEN)!!, Rect(0, 0, ink.width, ink.height))
		}
		assertSquare(16, icon)
		assertSquare(8, badge)
		assertEquals("the badge is at the top of the line", 0, badge.top)
		assertNear("the icon is 3 dp under it", dp(3).toFloat(), icon.top)
		assertNear("the badge ends 4 dp after the icon", icon.right + dp(4).toFloat(), badge.right)
		assertNear("the next image is right after the badge", badge.right.toFloat(), next.left)
		assertNear("the text is as wide as its two images and what hangs over", dp(36).toFloat(), size.right)
	}

	@Test
	fun anImageThatFitsALayerWithNoWidthOfItsOwnIsAsWideAsItOnceItIsLoaded() {
		val settled = { activity: GpuiActivity ->
			imagesDrawn(activity) && views(activity)[FLAGGED].let { it.view?.isLayoutRequested != true && Ink(it).box(Color.MAGENTA) != null }
		}
		val (pin, flag, widths) = read(settled) { views ->
			val view = views[FLAGGED]
			val ink = Ink(view)
			Triple(ink.box(Color.BLUE)!!, ink.box(Color.MAGENTA)!!, advance(view, "Hi ") + dp(28) + advance(view, " there") to view.width)
		}
		assertNear("the flag is twice as wide as it is high", dp(24).toFloat(), flag.width())
		assertNear("the flag starts 4 dp after the pin does", pin.left + dp(4).toFloat(), flag.left)
		assertNear("the flag is in the middle of the pin down", pin.exactCenterY(), flag.exactCenterY())
		assertNear("the text is as wide as its words and the pin and the flag", widths.first, widths.second)
	}

	@Test
	fun theLayersOfAnImageAreEachDrawnOverTheOnesBeforeInTheMiddleOfIt() {
		val boxes = read(::imagesDrawn) { views -> Ink(views[STACKED]).let { ink -> STACK.map { ink.box(it)!! } } }
		val (image, background, over, last) = boxes
		assertSquare(16, image)
		assertEquals("the background is as large as the layer's size", dp(14) to dp(12), background.width() to background.height())
		assertSquare(12, over)
		assertSquare(4, last)
		for (layer in boxes) {
			assertNear("$layer is in the middle of the image across", image.exactCenterX(), layer.exactCenterX())
			assertNear("$layer is in the middle of the image down", image.exactCenterY(), layer.exactCenterY())
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun theLayersOfAnImageThatScalesWithTheFontFollowTheFontScaleWithIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::imagesDrawn) { true }
			try {
				fontScale(scenario, 1.5f)
				texts(scenario, ::imagesDrawn) { true }
				val (image, dot) = onActivity(scenario) { activity -> Ink(views(activity)[DOTTED]).let { it.box(Color.BLUE)!! to it.box(Color.RED)!! } }
				val side = sp(16f).roundToInt()
				assertEquals("the image is 16 sp square", side to side, image.width() to image.height())
				val dotSide = (sp(16f) * 6 / 16).roundToInt()
				assertEquals("the dot is as large beside it as ever", dotSide to dotSide, dot.width() to dot.height())
				assertEquals("the dot is in the corner of the image", image.right to image.bottom, dot.right to dot.bottom)
			} finally {
				fontScale(scenario, 1f)
			}
		}
	}

	@Test
	fun aGradientFillsTheLettersOfItsRunFromItsStartToItsEnd() {
		val (first, last) = read { views ->
			val ink = Ink(views[LINEAR_PAINT])
			val letters = ink.columns(0 until ink.width, 0 until ink.height)
			ink.color(letters.first) to ink.color(letters.last)
		}
		assertTrue("the first letter is red, not #${Integer.toHexString(first)}", Color.red(first) > 200 && Color.blue(first) < 80)
		assertTrue("the last letter is blue, not #${Integer.toHexString(last)}", Color.blue(last) > 200 && Color.red(last) < 80)
	}

	@Test
	fun aRadialGradientFillsTheLettersOfItsRunOutFromItsCenter() {
		val (middle, side) = read { views ->
			val ink = Ink(views[RADIAL_PAINT])
			val letters = (0 until ink.width).flatMap { x -> (0 until ink.height).map { y -> x to y } }
				.filter { (x, y) -> Color.alpha(ink.pixel(x, y)) == 255 }
			val middle = letters.minBy { (x, y) -> hypot(x - ink.width / 2f, y - ink.height / 2f) }
			ink.pixel(middle.first, middle.second) to ink.color(letters.minOf { it.first })
		}
		assertTrue("the letters in the middle are red, not #${Integer.toHexString(middle)}", Color.red(middle) > Color.blue(middle))
		assertTrue("the letters at the side are blue, not #${Integer.toHexString(side)}", Color.blue(side) > 200 && Color.red(side) < 80)
	}

	@Test
	fun aFarthestCornerCircleGradientSpansAWideRunFromAnOffCenterOrigin() {
		val (origin, mid, left, right) = read { views ->
			val ink = Ink(views[RADIAL_FARTHEST_CORNER])
			val letters = (0 until ink.width).flatMap { x -> (0 until ink.height).map { y -> x to y } }
				.filter { (x, y) -> Color.alpha(ink.pixel(x, y)) == 255 }
			val nearest = { targetX: Float, targetY: Float ->
				val (x, y) = letters.minBy { (x, y) -> hypot(x - targetX, y - targetY) }
				ink.pixel(x, y)
			}
			val midY = ink.height / 2f
			listOf(
				nearest(ink.width * 0.25f, midY),
				nearest(ink.width * 0.55f, midY),
				nearest(letters.minOf { it.first }.toFloat(), midY),
				nearest(letters.maxOf { it.first }.toFloat(), midY),
			)
		}
		assertTrue("near the off-center origin is red, not #${Integer.toHexString(origin)}", Color.red(origin) > 200 && Color.blue(origin) < 80)
		assertTrue(
			"mid-run is still blended instead of clamped to blue, got #${Integer.toHexString(mid)}",
			Color.red(mid) > 80 && Color.blue(mid) > 40,
		)
		assertTrue("the nearer left edge stays redder than the far right edge", Color.red(left) > Color.red(right) + 80)
		assertTrue("the far right edge reaches blue, not #${Integer.toHexString(right)}", Color.blue(right) > 180 && Color.red(right) < 80)
	}

	@Test
	fun aFarthestCornerEllipseGradientSpansAWideRunHorizontallyAndVertically() {
		val (horizontal, tops) = read { views ->
			val ink = Ink(views[RADIAL_ELLIPSE_FARTHEST_CORNER])
			val letters = (0 until ink.width).flatMap { x -> (0 until ink.height).map { y -> x to y } }
				.filter { (x, y) -> Color.alpha(ink.pixel(x, y)) == 255 }
			val nearest = { targetX: Float, targetY: Float ->
				val (x, y) = letters.minBy { (x, y) -> hypot(x - targetX, y - targetY) }
				ink.pixel(x, y)
			}
			val midX = ink.width / 2f
			val midY = ink.height / 2f
			val ellipseTop = letters.filter { (x, _) -> abs(x - midX) <= ink.width * 0.08f }.minBy { (_, y) -> y }

			val circleInk = Ink(views[RADIAL_FARTHEST_CORNER])
			val circleOriginX = circleInk.width * 0.25f
			val circleTop = (0 until circleInk.width).flatMap { x -> (0 until circleInk.height).map { y -> x to y } }
				.filter { (x, y) -> Color.alpha(circleInk.pixel(x, y)) == 255 && abs(x - circleOriginX) <= circleInk.width * 0.08f }
				.minBy { (_, y) -> y }
			listOf(
				nearest(midX, midY),
				nearest(ink.width * 0.25f, midY),
				nearest(letters.minOf { it.first }.toFloat(), midY),
				nearest(letters.maxOf { it.first }.toFloat(), midY),
			) to (ink.pixel(ellipseTop.first, ellipseTop.second) to circleInk.pixel(circleTop.first, circleTop.second))
		}
		val (center, quarter, left, right) = horizontal
		val (ellipseTop, circleTop) = tops
		assertTrue("the center is red, not #${Integer.toHexString(center)}", Color.red(center) > 200 && Color.blue(center) < 80)
		assertTrue(
			"a quarter across the wide run is still mostly red, not #${Integer.toHexString(quarter)}",
			Color.red(quarter) > Color.blue(quarter) && Color.blue(quarter) > 40,
		)
		assertTrue("the left edge transitions toward blue, not #${Integer.toHexString(left)}", Color.blue(left) > Color.red(left))
		assertTrue("the right edge transitions toward blue, not #${Integer.toHexString(right)}", Color.blue(right) > Color.red(right))
		// Unlike a circle spanning the wide run, the ellipse scales vertically to the run height so top ink near center is visibly bluer.
		assertTrue(
			"top ink near ellipse center (#${Integer.toHexString(ellipseTop)}) is bluer than above circle origin (#${Integer.toHexString(circleTop)})",
			Color.blue(ellipseTop) > Color.blue(circleTop) + 40,
		)
	}

	@Test
	fun anImageFillsTheLettersOfItsRunOnceItIsLoaded() {
		val black = read(::imagesDrawn) { views -> Ink(views[IMAGE_PAINT]).box(Color.BLACK) }
		assertNull("no letter is still black", black)
	}

	@Test
	fun aBrushFillsTheLettersOfAWholeTextOverTheBoxOfItsLinesAndNotItsBackground() {
		val (first, second, top) = read { views ->
			val ink = Ink(views[BRUSHED])
			// The gradient and the letters' edges on yellow are the only colors, and only the gradient's have no green.
			fun colors(rows: IntRange) = (0 until ink.width).flatMap { x -> rows.map { ink.pixel(x, it) } }.filter { Color.alpha(it) == 255 && Color.green(it) == 0 }
			val line = ink.height / 2
			Triple(colors(0 until line), colors(line until ink.height), (0 until ink.width - 1).map { ink.pixel(it, 0) }.toSet())
		}
		for (line in listOf(first, second)) assertTrue("each line starts red, not #${Integer.toHexString(line.first())}", Color.red(line.first()) > 200)
		assertTrue("the longest line ends blue, not #${Integer.toHexString(first.last())}", Color.blue(first.last()) > 200)
		assertTrue("the shorter line ends on the way there, not #${Integer.toHexString(second.last())}", Color.red(second.last()) > 60 && Color.blue(second.last()) > 60)
		assertEquals("the top of the background is yellow", setOf(Color.YELLOW), top)
	}

	@Test
	fun theUnderlineOfABrushedTextIsFilledAsItsLettersAreOverABackgroundThatIsDrawnOnce() {
		val (background, line) = read { views ->
			val ink = Ink(views[BRUSHED_AND_UNDERLINED])
			val filled = (0 until ink.height).map { y -> (0 until ink.width).map { ink.pixel(it, y) }.filter { Color.alpha(it) == 255 } }
			ink.pixel(0, 0) to filled.maxBy { it.size }.also { assertEquals("the line is as wide as the text", ink.width, it.size) }
		}
		assertTrue("the background is half transparent, not #${Integer.toHexString(background)}", Color.alpha(background) in 126..130)
		assertTrue("the line starts red, not #${Integer.toHexString(line.first())}", Color.red(line.first()) > 200 && Color.blue(line.first()) < 80)
		assertTrue("the line ends blue, not #${Integer.toHexString(line.last())}", Color.blue(line.last()) > 200 && Color.red(line.last()) < 80)
	}

	@Test
	fun theBackgroundOfABrushedTextIsBehindItsEllipsisTooAndNotBehindAPartWithItsOwn() {
		val (own, background, letters) = read { views ->
			val ink = Ink(views[BRUSHED_AND_CUT])
			val drawn = (0 until ink.width).filter { x -> (0 until ink.height).any { Color.green(ink.pixel(x, it)) < 80 && Color.alpha(ink.pixel(x, it)) == 255 } }
			Triple(ink.pixel(0, 0), (0 until ink.width).filter { ink.pixel(it, 0) == Color.YELLOW }, drawn)
		}
		assertTrue("the part's background is half transparent, not #${Integer.toHexString(own)}", Color.alpha(own) in 126..130)
		assertTrue("the background goes from ${background.first()} to ${background.last()} and the letters to ${letters.last()}", background.last() > letters.last())
	}

	@Test
	fun aPartOfABrushedTextWithAColorOrABrushOfItsOwnIsDrawnInItAndTheRestInTheTexts() {
		val (letters, black) = read { views ->
			val ink = Ink(views[BRUSHED_PARTS])
			ink.letterColors() to ink.box(Color.BLACK)
		}
		val (first, last) = letters.first() to letters.last()
		assertTrue("the first letter is red, not #${Integer.toHexString(first)}", Color.red(first) > 200 && Color.blue(first) < 80)
		assertTrue("the last letter is blue, not #${Integer.toHexString(last)}", Color.blue(last) > 200 && Color.red(last) < 80)
		assertNotNull("the part of the text's own color is drawn in it", black)
		assertTrue("the part with a brush is filled with it", letters.any { Color.green(it) > 200 && Color.red(it) < 80 && Color.blue(it) < 80 })
	}

	@Test
	fun anImageFillsTheLettersOfAWholeTextOnceItIsLoadedAndAPartsOwnAtTheOpacityOfItsBrush() {
		val (black, whole, part) = read(::imagesDrawn) { views ->
			val ink = Ink(views[IMAGE_BRUSHED])
			fun opacity(columns: IntRange) = columns.maxOf { x -> (0 until ink.height).maxOf { Color.alpha(ink.pixel(x, it)) } }
			Triple(ink.box(Color.BLACK), opacity(0 until ink.width / 3), opacity(ink.width * 2 / 3 until ink.width))
		}
		assertNull("no letter is still black", black)
		assertEquals("the letters of the text are opaque", 255, whole)
		assertTrue("the letters of the part are at half its opacity, not $part", part in 120..136)
	}

	@Test
	fun eachShadowIsDrawnWhereItsOffsetPutsItUnderTheLettersAndPastTheTextsEdges() {
		val (letters, shadows) = read { views ->
			val ink = inkAround(views[SHADOWED], 8)
			ink.box(Color.BLACK)!! to (ink.box(Color.RED)!! to ink.box(Color.BLUE)!!)
		}
		val (red, blue) = shadows
		assertNear("the red shadow reaches 2 dp right of the letters", (letters.right + dp(2)).toFloat(), red.right)
		assertNear("the red shadow reaches 2 dp below the letters", (letters.bottom + dp(2)).toFloat(), red.bottom)
		assertNear("the blue shadow reaches 2 dp left of the letters", (letters.left - dp(2)).toFloat(), blue.left)
		assertNear("the blue shadow reaches 2 dp above the letters", (letters.top - dp(2)).toFloat(), blue.top)
	}

	@Test
	fun aPaintedRunHasItsBackgroundBehindItInItsOwnColorAndCastsAShadowOfItsOwnColor() {
		val (top, shadowed) = read { views ->
			val ink = Ink(views[BACKED])
			(0 until ink.width - 1).map { ink.pixel(it, 0) }.toSet() to (ink.box(Color.RED) != null)
		}
		assertEquals("the top of the background is yellow", setOf(Color.YELLOW), top)
		assertTrue("the letters cast a red shadow", shadowed)
	}

	@Test
	fun aRunThatGoesOnToTheNextLineHasItsBackgroundAndShadowUnderItsLettersOnTheFirst() {
		val (background, shadow, width) = read { views ->
			val view = views[WRAPPED_RUN]
			val drawn = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
			val firstLine = Ink(Bitmap.createBitmap(drawn, 0, 0, drawn.width, drawn.height / 2))
			Triple(firstLine.box(Color.YELLOW)!!, firstLine.box(Color.RED)!!, view.width)
		}
		assertTrue("the background stops at the end of the line's letters: $background in $width", background.right < width - dp(8))
		assertTrue("the shadow starts under the run, not before it: $shadow, $background", shadow.left >= background.left)
	}

	@Test
	fun anInputFillsTheLettersOfAHighlightWithItsGradientFromItsStartToItsEnd() {
		val (first, last) = readInputs { inputs -> Ink(inputs[LINEAR_INPUT]).letterColors().run { first() to last() } }
		assertTrue("the first letter is red, not #${Integer.toHexString(first)}", Color.red(first) > 200 && Color.blue(first) < 80)
		assertTrue("the last letter is blue, not #${Integer.toHexString(last)}", Color.blue(last) > 200 && Color.red(last) < 80)
	}

	@Test
	fun anInputFillsTheLettersOfAHighlightWithItsRadialGradientOutFromItsCenter() {
		val (middle, side) = readInputs { inputs ->
			val ink = Ink(inputs[RADIAL_INPUT])
			val letters = (0 until ink.width).flatMap { x -> (0 until ink.height).map { y -> x to y } }
				.filter { (x, y) -> Color.alpha(ink.pixel(x, y)) == 255 }
			val centerX = (letters.minOf { it.first } + letters.maxOf { it.first }) / 2f
			val middle = letters.minBy { (x, y) -> hypot(x - centerX, y - ink.height / 2f) }
			ink.pixel(middle.first, middle.second) to ink.letterColors().first()
		}
		assertTrue("the letters in the middle are red, not #${Integer.toHexString(middle)}", Color.red(middle) > Color.blue(middle))
		assertTrue("the letters at the side are blue, not #${Integer.toHexString(side)}", Color.blue(side) > 200 && Color.red(side) < 80)
	}

	@Test
	fun anInputDrawsEachShadowOfAHighlightWhereItsOffsetPutsItPastItsEdges() {
		val (letters, shadows) = readInputs { inputs ->
			val ink = inkAround(inputs[SHADOWED_INPUT], 8)
			ink.box(Color.BLACK)!! to (ink.box(Color.RED)!! to ink.box(Color.BLUE)!!)
		}
		val (red, blue) = shadows
		assertNear("the red shadow reaches 2 dp right of the letters", (letters.right + dp(2)).toFloat(), red.right)
		assertNear("the red shadow reaches 2 dp below the letters", (letters.bottom + dp(2)).toFloat(), red.bottom)
		assertNear("the blue shadow reaches 2 dp left of the letters", (letters.left - dp(2)).toFloat(), blue.left)
		assertNear("the blue shadow reaches 2 dp above the letters", (letters.top - dp(2)).toFloat(), blue.top)
	}

	@Test
	fun anInputThatIsOnTheScreenFillsTheLettersOfAHighlightWithItsImageOnceItIsLoaded() {
		Gate.close()
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				texts(scenario, ::inputsLaidOut) { true }
				val input = { activity: GpuiActivity -> inputs(activity)[IMAGE_INPUT] }
				try {
					drawnInSight(scenario, input)
					awaitOnScreen(scenario, "the letters in their color", input) { it.box(Color.BLACK) != null }
					Gate.open()
					awaitOnScreen(scenario, "the letters filled with the image", input) { it.box(Color.GREEN) != null && it.box(Color.BLACK) == null }
				} finally {
					scenario.onActivity { activity -> scrollView(input(activity)).scrollTo(0, 0) }
				}
			}
		} finally {
			Gate.open()
		}
	}

	@Test
	fun aGradientInAnInputStaysOnTheLettersOfItsHighlightAsTheUserTypesBeforeThem() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::inputsLaidOut) { true }
			scenario.onActivity { activity -> inputs(activity)[LINEAR_INPUT].text.insert(0, "XX") }
			val painted = try {
				onActivity(scenario) { activity -> Ink(inputs(activity)[LINEAR_INPUT]).letterColors().filter { it and 0xffffff != 0 } }
			} finally {
				scenario.onActivity { activity -> inputs(activity)[LINEAR_INPUT].text.delete(0, 2) }
			}
			val (first, last) = painted.first() to painted.last()
			assertTrue("the first painted letter is red, not #${Integer.toHexString(first)}", Color.red(first) > 200 && Color.blue(first) < 80)
			assertTrue("the last letter is blue, not #${Integer.toHexString(last)}", Color.blue(last) > 200 && Color.red(last) < 80)
		}
	}

	@Test
	fun aTextThatDoesNotWrapInTheMiddleOfAColumnTooNarrowForItIsAsWideAsItsWordsAndOverhangsBothSides() {
		val (sides, widths) = read { views ->
			val view = views[OVERHANGING]
			val column = view.host
			val words = advance(view, "${view.text}")
			(view.left to column.width - view.right) to (words to view.width)
		}
		assertTrue("the text overhangs its column: $sides", sides.first < 0)
		assertNear("the text is as wide as its words", widths.first, widths.second)
		assertCentered(sides)
	}

	@Test
	fun aTextThatIsGivenAnotherImageStopsLoadingTheOneItHadAndDrawsTheOther() {
		Gate.close()
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				val restyle = texts(scenario, ::laidOut) { true }[RESTYLE]
				Gate.cancelled.clear()

				tap(restyle)

				texts(scenario, { Gate.cancelled.isNotEmpty() && views(it)[SWAPPED].text == "Swapped :green:" }) { true }
				assertEquals("the load of the image the text had is cancelled", listOf<Any>(RED), Gate.cancelled)
				Gate.open()
				texts(scenario, { imagesDrawn(it) && Ink(views(it)[SWAPPED]).box(Color.GREEN) != null }) { true }
				assertNull(onActivity(scenario) { Ink(views(it)[SWAPPED]).box(Color.RED) })

				tap(restyle)

				texts(scenario, { Ink(views(it)[SWAPPED]).box(Color.RED) != null }) { true }
				assertNull(onActivity(scenario) { Ink(views(it)[SWAPPED]).box(Color.GREEN) })
			}
		} finally {
			Gate.open()
		}
	}

	@Test
	fun anImageThatLeavesItsWindowStopsLoadingAndLoadsWhenItComesBack() {
		Gate.close()
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				texts(scenario, ::laidOut) { true }
				Gate.cancelled.clear()

				scenario.onActivity { activity ->
					val text = views(activity)[IMAGE_IN_LINE].view!!
					val parent = text.parent as ViewGroup
					val index = parent.indexOfChild(text)
					parent.removeViewAt(index)
					parent.addView(text, index)
				}

				texts(scenario, { Gate.cancelled.isNotEmpty() && laidOut(it) }) { true }
				assertEquals("the load of the image is cancelled when it leaves", listOf<Any>(RED), Gate.cancelled)
				Gate.open()
				texts(scenario, ::imagesDrawn) { true }
			}
		} finally {
			Gate.open()
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun anImageKeepsItsSizeWhenTheFontScaleOfTheSystemChangesUnlessItScalesWithTheFont() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::imagesDrawn) { true }
			try {
				fontScale(scenario, 1.3f)
				texts(scenario, ::imagesDrawn) { true }
				val (images, heights) = onActivity(scenario) { activity ->
					val views = views(activity)
					val text = views[IMAGE_IN_LINE]
					val images = Ink(text).box(Color.RED)!! to Ink(views[FONT_SCALED_IMAGE]).box(Color.RED)!!
					images to Triple(text.height, lineHeight(text, 16f, 1.618034f), views[TALL_IMAGE].height)
				}
				val (image, scaled) = images
				assertSquare(16, image)
				val side = sp(16f).roundToInt()
				assertEquals("the image that scales with the font is 16 sp square", side to side, scaled.width() to scaled.height())
				assertEquals("a line of the text is as high as the font makes it", heights.second, heights.first)
				assertEquals("a line with the tall image is as high as it", dp(40), heights.third)
			} finally {
				fontScale(scenario, 1f)
			}
		}
	}

	private fun sp(value: Float): Float =
		TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, value, InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics)

	private fun fontScale(scenario: ActivityScenario<GpuiActivity>, scale: Float) {
		InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand("settings put system font_scale $scale").close()
		texts(scenario, { it.resources.configuration.fontScale == scale && laidOut(it) }) { true }
	}

	private class Restyled(
		val bold: Int,
		val boldWhenRestyled: List<Int>,
		val aboveAndBelow: Pair<Int, Int>,
		val sides: Pair<Int, Int>,
		val ruled: List<Int>,
		val background: Int,
		val spaced: Pair<Float, Int>,
		val filled: List<Int>,
	)

	private class SpacedLabel(
		val height: Pair<Int, Int>,
		val width: Pair<Int, Int>,
		val right: Int,
	)

	private fun leastOneLineWidth(view: GpuiView.FlatInspection, text: String): Int {
		val paint = TextPaint(Paint.ANTI_ALIAS_FLAG)
		paint.textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 11f, view.host.resources.displayMetrics)
		paint.typeface = Typeface.create(Typeface.DEFAULT, 500, false)
		paint.letterSpacing = 0.5f / 11f
		return generateSequence(1) { it + 1 }.first { StaticLayout.Builder.obtain(text, 0, text.length, paint, it).build().lineCount == 1 }
	}

	private fun assertCentered(sides: Pair<Int, Int>) {
		assertTrue("centered text has $sides pixels to its sides", abs(sides.first - sides.second) <= SIDE_BEARING)
	}

	private fun assertYellow(color: Int) {
		assertTrue(
			"${Integer.toHexString(color)} is yellow",
			Color.alpha(color) == 255 && Color.red(color) > 200 && Color.green(color) > 200 && Color.blue(color) < 50,
		)
	}

	private fun assertInTheMiddle(above: Int, below: Int) {
		assertTrue("$above pixels are above the letters and $below below them", abs(above - below) < (above + below) / 4)
	}

	private fun assertSquare(side: Int, image: Rect) {
		assertEquals("the image $image is $side dp square", dp(side) to dp(side), image.width() to image.height())
	}

	private fun assertNear(message: String, expected: Float, actual: Number) {
		assertTrue("$message: $actual pixels, not $expected", abs(expected - actual.toFloat()) <= 2)
	}

	private fun <T> read(settled: (GpuiActivity) -> Boolean = ::laidOut, read: (List<GpuiView.FlatInspection>) -> T): T =
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, settled) { true }
			onActivity(scenario) { read(views(it)) }
		}

	private fun laidOut(activity: GpuiActivity): Boolean {
		val views = views(activity)
		return views.size == TEXTS && views.all { it.isLaidOut }
	}

	private fun imagesDrawn(activity: GpuiActivity): Boolean =
		laidOut(activity) && IMAGES.all { (index, color) -> Ink(views(activity)[index]).box(color) != null }

	private fun <T> readInputs(read: (List<EditText>) -> T): T =
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::inputsLaidOut) { true }
			onActivity(scenario) { read(inputs(it)) }
		}

	private fun inputsLaidOut(activity: GpuiActivity): Boolean {
		val inputs = inputs(activity)
		return laidOut(activity) && inputs.size == INPUTS && inputs.all { it.isLaidOut }
	}

	// Reads what the compositor shows rather than what View.draw() draws, so missing invalidations fail.
	private fun awaitOnScreen(scenario: ActivityScenario<GpuiActivity>, what: String, view: (GpuiActivity) -> View, shows: (Ink) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val (origin, size) = onActivity(scenario) { activity ->
				val shown = view(activity)
				IntArray(2).also(shown::getLocationOnScreen) to (shown.width to shown.height)
			}
			val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
			val ink = Ink(Bitmap.createBitmap(screen, origin[0], origin[1], size.first, size.second))
			screen.recycle()
			if (shows(ink)) return
			check(SystemClock.uptimeMillis() < deadline) { "the screen never showed $what" }
			SystemClock.sleep(50)
		}
	}

	private fun advance(view: GpuiView.FlatInspection, text: String, letterSpacing: Float = 0f): Float {
		val paint = TextPaint(Paint.ANTI_ALIAS_FLAG)
		paint.textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 16f, view.host.resources.displayMetrics)
		paint.letterSpacing = letterSpacing
		return paint.measureText(text)
	}

	private fun inkAround(view: GpuiView.FlatInspection, room: Int): Ink {
		val edge = dp(room)
		val bitmap = Bitmap.createBitmap(view.width + 2 * edge, view.height + 2 * edge, Bitmap.Config.ARGB_8888)
		view.host.draw(Canvas(bitmap).apply { translate(edge - view.left.toFloat(), edge - view.top.toFloat()) })
		return Ink(bitmap)
	}

	private fun inkAround(view: View, room: Int): Ink {
		val edge = dp(room)
		val bitmap = Bitmap.createBitmap(view.width + 2 * edge, view.height + 2 * edge, Bitmap.Config.ARGB_8888)
		view.draw(Canvas(bitmap).apply { translate(edge.toFloat(), edge.toFloat()) })
		return Ink(bitmap)
	}

	private fun dp(value: Int): Int =
		(value * InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics.density).roundToInt()

	private fun drawnInSight(scenario: ActivityScenario<GpuiActivity>, view: (GpuiActivity) -> View) {
		val drawn = CountDownLatch(1)
		val listener = ViewTreeObserver.OnDrawListener { drawn.countDown() }
		scenario.onActivity { activity ->
			activity.window.decorView.viewTreeObserver.addOnDrawListener(listener)
			val shown = view(activity)
			@Suppress("DEPRECATION") // Its replacement, getInsets, came in API 30.
			val bar = shown.rootWindowInsets.systemWindowInsetBottom
			shown.requestRectangleOnScreen(Rect(0, 0, shown.width, shown.height + bar), true)
			shown.invalidate()
		}
		assertTrue("the window draws the view", drawn.await(5, TimeUnit.SECONDS))
		// A listener cannot be removed while it is called, and once this runs the window has drawn.
		scenario.onActivity { activity -> activity.window.decorView.viewTreeObserver.removeOnDrawListener(listener) }
	}

	private fun scrollView(view: View): NestedScrollView = generateSequence(view.parent) { it.parent }.filterIsInstance<NestedScrollView>().first()

	private fun views(activity: GpuiActivity): List<GpuiView.FlatInspection> =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT)

	private fun lineHeight(text: GpuiView.FlatInspection, size: Float, multiple: Float): Int =
		(multiple * TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, size, text.host.resources.displayMetrics)).roundToInt()

	private class Ink(bitmap: Bitmap) {
		constructor(view: GpuiView.FlatInspection) : this(Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) })

		constructor(view: View) : this(Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) })

		val width = bitmap.width
		val height = bitmap.height
		private val pixels = IntArray(width * height).also { bitmap.getPixels(it, 0, width, 0, 0, width, height) }

		fun pixel(column: Int, row: Int): Int = pixels[row * width + column]

		private fun at(column: Int, row: Int): Boolean = Color.alpha(pixel(column, row)) >= 128

		fun color(column: Int): Int = pixel(column, (0 until height).first { at(column, it) })

		fun letterColors(): List<Int> = (0 until width).filter { column -> (0 until height).any { at(column, it) } }.map(::color)

		fun box(color: Int): Rect? {
			val columns = (0 until width).filter { column -> (0 until height).any { pixel(column, it) == color } }
			val rows = (0 until height).filter { row -> (0 until width).any { pixel(it, row) == color } }
			return if (columns.isEmpty()) null else Rect(columns.first(), rows.first(), columns.last() + 1, rows.last() + 1)
		}

		fun blank(columns: IntRange): Boolean = columns.none { column -> (0 until height).any { at(column, it) } }

		fun columns(columns: IntRange, rows: IntRange): IntRange {
			val inked = columns.filter { column -> rows.any { at(column, it) } }
			return inked.first()..inked.last()
		}

		fun rows(columns: IntRange, rows: IntRange): IntRange {
			val inked = rows.filter { row -> columns.any { at(it, row) } }
			return inked.first()..inked.last()
		}

		fun sides(): Pair<Int, Int> {
			val inked = columns(0 until width, 0 until height)
			return inked.first to width - 1 - inked.last
		}

		fun aboveAndBelow(): Pair<Int, Int> {
			val inked = rows(0 until width, 0 until height)
			return inked.first to height - 1 - inked.last
		}

		fun drawn(columns: Int): String =
			(0 until height).joinToString("\n") { row -> (0 until columns).joinToString("") { if (at(it, row)) "#" else "." } }

		fun endsInAnEllipsis(rows: IntRange): Boolean {
			val end = columns(0 until width, rows).last
			val dot = rows((end - 2)..end, rows)
			return dot.last - dot.first < rows.count() / 6
		}

		fun startsInAnEllipsis(rows: IntRange): Boolean {
			val start = columns(0 until width, rows).first
			val dot = rows(start..(start + 2), rows)
			return dot.last - dot.first < rows.count() / 6
		}

		// The columns of the longest line under where letters stand that has nothing above it.
		fun underscores(rows: IntRange): IntRange {
			var longest = IntRange.EMPTY
			var start = -1
			for (column in 0..width) {
				val inked = if (column < width) rows.filter { at(column, it) } else emptyList()
				val ruled = inked.isNotEmpty() && inked.first() > rows.first + rows.count() * 2 / 3
				if (ruled && start < 0) start = column
				if (!ruled && start >= 0) {
					if (column - start > longest.count()) longest = start until column
					start = -1
				}
			}
			return longest
		}

		// The lowest row that has ink in each column that has any.
		fun lowest(): List<Int> {
			val inked = columns(0 until width, 0 until height)
			return inked.map { column -> (0 until height).last { at(column, it) } }
		}

		fun ruled(): List<Int> {
			val inked = columns(0 until width, 0 until height)
			return (0 until height).filter { row -> inked.all { Color.alpha(pixel(it, row)) >= 32 } }
		}
	}

	private companion object {
		const val TEXTS = 89

		const val RESTYLE = 0
		const val REGULAR = 1
		const val BOLD = 2
		const val ITALIC = 3
		const val NARROW_LETTERS = 4
		const val WIDE_LETTERS = 5
		const val FORTY_HIGH = 6
		const val TWICE_ITS_SIZE = 7
		const val CENTER = 8
		const val RIGHT = 9
		const val NOWRAP = 10
		const val NOWRAP_LINES = 11
		const val TRUNCATED = 12
		const val CLAMPED = 13
		const val CLAMPED_WITH_ELLIPSIS = 14
		const val UNDERLINED = 15
		const val STRUCK = 16
		const val BOLD_WHEN_RESTYLED = 17
		const val HIGH_WHEN_RESTYLED = 18
		const val CENTERED_WHEN_RESTYLED = 19
		const val BOLD_RUN = 20
		const val HALF_MONOSPACE = 21
		const val MONOSPACE_RUN = 22
		const val ITALIC_RUN_IN_MONOSPACE = 23
		const val RED_RUN = 24
		const val MARKED = 25
		const val MARKED_RUN = 26
		const val UNDERLINED_RUN = 27
		const val STRUCK_RUN = 28
		const val NOT_UNDERLINED_RUN = 29
		const val BOLD_WITH_OTHER_WORDS_WHEN_RESTYLED = 30
		const val BOLD_RUN_WHEN_RESTYLED = 31
		const val MARKED_WHEN_RESTYLED = 32
		const val IMAGE_IN_LINE = 33
		const val NOWHERE = 34
		const val TALL_IMAGE = 35
		const val WRAPPED = 36
		const val CUT = 37
		const val CENTERED_IMAGE = 38
		const val RUN_OVER_IMAGE = 39
		const val TWO_IMAGES = 40
		const val NO_ROOM = 41
		const val SWAPPED = 42
		const val SPACED_WHEN_RESTYLED = 43

		val SPACED_LABELS = 44..46

		const val EMPTY_WHEN_RESTYLED = 47
		const val OVERHANGING = 48
		const val NATURAL_WIDTH = 49
		const val FONT_SCALED_IMAGE = 50
		const val BADGE = 51
		const val OVERLAID = 52
		const val LINEAR_PAINT = 53
		const val RADIAL_PAINT = 54
		const val IMAGE_PAINT = 55
		const val SHADOWED = 56
		const val BACKED = 57
		const val WRAPPED_RUN = 58
		const val RADIAL_FARTHEST_CORNER = 59
		const val RADIAL_ELLIPSE_FARTHEST_CORNER = 60
		const val CUT_AT_START = 61
		const val CUT_IN_MIDDLE = 62
		const val RAISED_AND_LARGER_RUNS = 63
		const val ALIGNED_IMAGES = 64
		const val THICK_UNDERLINE = 65
		const val WAVY_UNDERLINE = 66
		const val DECORATED_RUN = 67
		const val UNDERLINED_ON_YELLOW = 68
		const val RUN_UNDERLINED_ON_YELLOW = 69
		const val UNDERLINED_PAINT = 70
		const val BRUSHED = 71
		const val BRUSHED_PARTS = 72
		const val IMAGE_BRUSHED = 73
		const val BRUSHED_WHEN_RESTYLED = 74
		const val BRUSHED_AND_CUT = 75
		const val BRUSHED_AND_UNDERLINED = 76
		const val OWN_ELLIPSIS_AT_END = 77
		const val OWN_ELLIPSIS_AT_START = 78
		const val OWN_ELLIPSIS_IN_MIDDLE = 79
		const val OWN_ELLIPSIS_ON_LAST_LINE = 80
		const val OWN_ELLIPSIS_BEFORE_A_LINE = 81
		const val OWN_ELLIPSIS_IN_LONG_WORD = 82
		const val OWN_ELLIPSIS_BRUSHED = 83
		const val DOTTED = 84
		const val BADGED = 85
		const val BADGE_FITTED = 86
		const val FLAGGED = 87
		const val STACKED = 88

		const val INPUTS = 5
		const val LINEAR_INPUT = 0
		const val RADIAL_INPUT = 1
		const val IMAGE_INPUT = 2
		const val SHADOWED_INPUT = 3
		const val DECORATED_INPUT = 4

		// The colors of the stacked image, of its first layer's background and of its layers.
		val STACK = listOf(Color.BLUE, Color.YELLOW, Color.RED, Color.GREEN)

		val IMAGES = listOf(
			IMAGE_IN_LINE to Color.RED,
			TALL_IMAGE to Color.BLUE,
			WRAPPED to Color.BLUE,
			CUT to Color.RED,
			CENTERED_IMAGE to Color.GREEN,
			RUN_OVER_IMAGE to Color.BLUE,
			TWO_IMAGES to Color.RED,
			TWO_IMAGES to Color.BLUE,
			FONT_SCALED_IMAGE to Color.RED,
			BADGE to Color.RED,
			OVERLAID to Color.BLUE,
			OVERLAID to Color.GREEN,
			IMAGE_PAINT to Color.GREEN,
			IMAGE_BRUSHED to Color.GREEN,
			DOTTED to Color.BLUE,
			DOTTED to Color.RED,
			BADGED to Color.BLUE,
			BADGED to Color.RED,
			BADGED to Color.GREEN,
			BADGE_FITTED to Color.BLUE,
			BADGE_FITTED to Color.RED,
			BADGE_FITTED to Color.GREEN,
			FLAGGED to Color.BLUE,
		) + STACK.map { STACKED to it }

		const val RED = "file:///android_asset/red.png"
		const val GREEN = "file:///android_asset/green.png"

		const val SIDE_BEARING = 8

		// A view cannot be drawn to a bitmap, which is how these tests read what it draws, while it
		// shows a bitmap that only the graphics hardware holds.
		@BeforeClass
		@JvmStatic
		fun loadImagesThroughTheGate() {
			SingletonImageLoader.setSafe { context ->
				ImageLoader.Builder(context).allowHardware(false).components { add(Gate) }.build()
			}
		}
	}

	private object Gate : Interceptor {
		@Volatile
		private var opened = CompletableDeferred(Unit)

		val started: MutableList<Any> = CopyOnWriteArrayList()

		val cancelled: MutableList<Any> = CopyOnWriteArrayList()

		fun close() {
			opened = CompletableDeferred()
		}

		fun open() {
			opened.complete(Unit)
		}

		override suspend fun intercept(chain: Interceptor.Chain): ImageResult {
			started.add(chain.request.data)
			try {
				opened.await()
			} catch (cancellation: CancellationException) {
				cancelled.add(chain.request.data)
				throw cancellation
			}
			return chain.proceed()
		}
	}
}
