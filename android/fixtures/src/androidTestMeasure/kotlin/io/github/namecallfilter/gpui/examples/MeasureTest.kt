package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import java.util.Locale
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class MeasureTest {
	@Test
	fun theBoxSaysTheFrameItIsLaidOutIn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val said = narrow(scenario)
			assertEquals(108f, said.x, TOLERANCE)
			assertEquals(0f, said.y, TOLERANCE)
			assertEquals(80f, said.height, TOLERANCE)
			assertIsFrameOfView(scenario, said)
		}
	}

	@Test
	fun theBoxSaysItsNewFrameOnceTheSidebarIsWidened() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val narrow = narrow(scenario)
			tap(scenario, WIDE)
			val wide = said(scenario) { it.x > 150 }
			assertEquals(narrow.x + 100f, wide.x, TOLERANCE)
			assertEquals(narrow.width - 100f, wide.width, TOLERANCE)
			assertIsFrameOfView(scenario, wide)
		}
	}

	@Test
	fun theBoxIsToldOfAFrameOnlyWhenItChanges() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			narrow(scenario)
			val told = told(scenario)
			// The count the box says is laid out again, and the box is placed in the frame it was in.
			SystemClock.sleep(500)
			assertEquals(told, told(scenario))

			tap(scenario, WIDE)
			said(scenario) { it.x > 150 }
			assertEquals(told + 1, told(scenario))
		}
	}

	@Test
	fun aBoxThatStopsMeasuringItselfSaysTheFrameItWasLastToldOf() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val narrow = narrow(scenario)
			tap(scenario, STOP)
			texts(scenario) { texts -> texts.any { it.text == MEASURE } }
			tap(scenario, WIDE)
			texts(scenario, ::laidOut) { onActivity(scenario) { Frame(element(it, narrow.text)) }.let { it.x / it.density > 150 } }
			assertEquals(narrow, said(scenario) { true })

			tap(scenario, MEASURE)
			assertIsFrameOfView(scenario, said(scenario) { it.x > 150 })
		}
	}

	@Test
	fun eachRowSaysTheFrameItIsLaidOutInWithinItsRow() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			var rows = emptyList<Said>()
			texts(scenario, ::laidOut) { texts ->
				rows = texts.filter { it.text.startsWith("Row") }.mapNotNull { parse(it.text) }
				rows.size == ROWS
			}
			for (row in rows) {
				assertEquals("x of ${row.text}", 16f, row.x, TOLERANCE)
				assertEquals("y of ${row.text}", 0f, row.y, TOLERANCE)
				assertIsFrameOfView(scenario, row)
			}
		}
	}

	@Test
	fun aTextSaysHowItIsLaidOutAtEachWidth() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			narrow(scenario)
			awaitQuoteLaidOut(scenario)
			tap(scenario, WIDE)
			said(scenario) { it.x > 150 }
			awaitQuoteLaidOut(scenario)
		}
	}

	@Test
	fun aTextSaysWhereItIsCutAnewAndNothingWhileItIsHidden() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			narrow(scenario)
			texts(scenario) { texts -> texts.any { it.text.startsWith(ONE_LINE) && it.text.removePrefix(ONE_LINE).toInt() in 1 until CUT_NOTE.length } }
			tap(scenario, WIDE)
			texts(scenario) { texts -> texts.any { it.text == ONE_LINE + CUT_NOTE.length } }
		}
	}

	@Test
	fun barsShownFollowingTheBoxAreDrawnUnderItFromTheirFirstFrame() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val box = box(scenario, narrow(scenario))
			bar(scenario, shown = false)
			val under = now { Span(box) }
			withAnimators(scenario) {
				val frames = frames({ activity -> BARS.map { describedOrNull(activity, it)?.let(::Span) } }) { click(it, SHOW) }
				for ((index, label) in BARS.withIndex()) {
					val drawn = frames.mapNotNull { it[index] }
					assertTrue("$label is drawn", drawn.isNotEmpty())
					for (bar in drawn) assertTrue("$label is drawn at $bar, the box at $under", bar.isAt(under))
				}
			}
		}
	}

	@Test
	fun aBarThatFollowsTheBoxMovesToItsNewFrameUnderItsTransition() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val box = box(scenario, narrow(scenario))
			val bar = bar(scenario, shown = true)!!
			await("the bar under the box") { now { Span(bar).isAt(Span(box)) } }
			val narrow = now { Span(box) }
			withAnimators(scenario) {
				val spans = frames({ Span(bar) to Span(box) }) { click(it, WIDE) }
				val (last, wide) = spans.last()
				assertTrue("the bar ends at $last, the box at $wide", last.isAt(wide))
				val between = spans.map { it.first.left }.distinct().filter { it > narrow.left + 1 && it < wide.left - 1 }
				assertTrue("the bar moves from ${narrow.left} to ${wide.left} through $between", between.size >= 2)
				val widths = spans.map { it.first.width }.distinct().filter { it < narrow.width - 1 && it > wide.width + 1 }
				assertTrue("the bar narrows from ${narrow.width} to ${wide.width} through $widths", widths.size >= 2)
			}
		}
	}

	@Test
	fun aBarThatStopsFollowingTheBoxGoesBackToItsOwnWidthAtTheStartOfItsRow() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val box = box(scenario, narrow(scenario))
			val bar = bar(scenario, shown = true)!!
			tap(scenario, STOP_FOLLOWING)
			await("the bar at its own width at the start of its row") {
				now { abs(bar.width - BAR_WIDTH * bar.resources.displayMetrics.density) <= 1 && bar.translationX == 0f }
			}
			tap(scenario, FOLLOW)
			await("the bar under the box again") { now { Span(bar).isAt(Span(box)) } }
		}
	}

	@Test
	fun barsBesideTheHeaderFollowItsHeightInEachFrameAsItsTitleGrows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val short = shortTitle(scenario)
			val header = onActivity(scenario) { Header(it, TITLE) }
			val drawn = frames({ header.heights() }) { click(it, TITLE) }
			for (frame in drawn) assertTrue("the bars follow the header in $frame", frame.followed)
			assertTrue("the header grows from ${short.header} to ${drawn.last().header}", drawn.last().header > short.header)
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun barsBesideTheHeaderFollowItsHeightAsTheFontScaleGrows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = shortTitle(scenario)
			val fontScale = shell("settings get system font_scale").trim()
			try {
				fontScale(scenario, "1.5")
				val after = followed(scenario, TITLE)
				assertTrue("the header grows from ${before.header} to ${after.header}", after.header > before.header)
				scrollStrip(scenario, STRIP / 2)
				slidHalfway(scenario, TITLE)
			} finally {
				fontScale(scenario, fontScale)
			}
		}
	}

	@Test
	fun aBarThatTheStripSlidesUnderTheHeaderGoesAFractionOfItsHeightAsItsTitleGrows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shortTitle(scenario)
			scrollStrip(scenario, STRIP / 2)
			val short = slidHalfway(scenario, TITLE)
			tap(scenario, TITLE)
			val long = slidHalfway(scenario, LONG_TITLE)
			assertTrue("the header grows from ${short.header} to ${long.header}", long.header > short.header)
		}
	}

	@Test
	fun aBarThatTheStripMovesGoesNoFurtherThanTheHeaderIsTallAsItsTitleGrows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shortTitle(scenario)
			// The box that finds the strip is out of sight once the strip goes past it.
			val strip = strip(scenario)
			try {
				scrollStrip(scenario, strip, 0f)
				scrollStrip(scenario, strip, 2 * STRIP)
				val short = movedAsFar(scenario, TITLE)
				tap(scenario, TITLE)
				// A scroll before the header grows moves the value no further than the header was tall.
				followed(scenario, LONG_TITLE)
				scrollStrip(scenario, strip, 0f)
				scrollStrip(scenario, strip, 2 * STRIP)
				val long = movedAsFar(scenario, LONG_TITLE)
				assertTrue("the header grows from ${short.header} to ${long.header}", long.header > short.header)
			} finally {
				scrollStrip(scenario, strip, 0f)
			}
		}
	}

	@Test
	fun theBoxInTheStripSaysWhereItIsDrawnInTheWindowAsAPictureInPictureHintIsMeasured() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val placed = placed(scenario) { true }
			assertTrue("the box is inside the padded root and the strip, not at $placed", placed.x >= 32f && placed.y > 100f)
			assertIsPlaceOfView(scenario, placed)
		}
	}

	@Test
	fun theBoxInTheStripSaysItsNewPlaceOnceTheStripScrollsIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = placed(scenario) { true }
			onActivity(scenario) { activity ->
				val strip = ancestors(element(activity, before.text)).first { it.canScrollVertically(1) }
				strip.scrollBy(0, (SCROLLED * strip.resources.displayMetrics.density).roundToInt())
			}
			val after = placed(scenario) { abs(it.y - (before.y - SCROLLED)) <= TOLERANCE }
			assertEquals(before.x, after.x, TOLERANCE)
			assertIsPlaceOfView(scenario, after)
		}
	}

	private class Header(activity: GpuiActivity, title: String) {
		private val header = element(activity, title)
		private val tall = described(activity, AS_TALL)
		private val under = described(activity, UNDER)
		private val listed = described(activity, IN_A_LIST)
		private val slid = described(activity, SLID)
		private val padded = described(activity, PADDED)
		private val moved = described(activity, MOVED)

		fun heights() =
			Heights(header.height, tall.height, under.translationY, listed.height, slid.translationY, padded.top, moved.translationY)
	}

	private data class Heights(
		val header: Int,
		val tall: Int,
		val under: Float,
		val listed: Int,
		val slid: Float,
		val padded: Int,
		val moved: Float,
	) {
		val followed get() =
			header > 0 && abs(tall - header) <= 1 && abs(under - header) <= 1 && abs(listed - header) <= 1 && abs(padded - header) <= 1
		val movedAsFar get() = header > 0 && abs(moved - header) <= 1
		val slidHalfway get() = header > 0 && abs(slid - header / 2f) <= 1
	}

	private fun shortTitle(scenario: ActivityScenario<GpuiActivity>): Heights {
		val texts = texts(scenario) { texts -> texts.any { it.text == TITLE || it.text == LONG_TITLE } }
		if (texts.any { it.text == LONG_TITLE }) tap(scenario, LONG_TITLE)
		return followed(scenario, TITLE)
	}

	private fun followed(scenario: ActivityScenario<GpuiActivity>, title: String): Heights =
		heights(scenario, title, "the bars beside the header to follow its height", Heights::followed)

	private fun slidHalfway(scenario: ActivityScenario<GpuiActivity>, title: String): Heights =
		heights(scenario, title, "the bar that the strip slides to go half as far as the header is tall", Heights::slidHalfway)

	private fun movedAsFar(scenario: ActivityScenario<GpuiActivity>, title: String): Heights =
		heights(scenario, title, "the bar that the strip moves to go as far as the header is tall", Heights::movedAsFar)

	private fun heights(scenario: ActivityScenario<GpuiActivity>, title: String, what: String, ready: (Heights) -> Boolean): Heights {
		texts(scenario, ::laidOut) { texts -> texts.any { it.text == title } }
		var heights: Heights? = null
		await(what) {
			heights = onActivity(scenario) { Header(it, title).heights() }
			ready(heights!!)
		}
		return heights!!
	}

	private fun scrollStrip(scenario: ActivityScenario<GpuiActivity>, dp: Float) = scrollStrip(scenario, strip(scenario), dp)

	// Waits until the sidebar says of its quote what a layout of Android's own of the quote is.
	private fun awaitQuoteLaidOut(scenario: ActivityScenario<GpuiActivity>) {
		val (quote, laidOut) = onActivity(scenario) { activity ->
			val quote = gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT).first { it.text == QUOTE }
			assertNull("the quote is drawn without a view of its own", quote.view)
			val paint = TextPaint().apply {
				textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, QUOTE_SIZE, activity.resources.displayMetrics)
			}
			val layout = StaticLayout.Builder.obtain(QUOTE, 0, QUOTE.length, paint, quote.width)
				.setMaxLines(2)
				.setEllipsize(TextUtils.TruncateAt.END)
				.build()
			quote to layout
		}
		val last = laidOut.lineCount - 1
		val shown = laidOut.getLineStart(last) + laidOut.getEllipsisStart(last)
		assertEquals("lines of the quote", 2, laidOut.lineCount)
		assertTrue("the quote is cut", laidOut.getEllipsisCount(last) > 0)
		val width = ceil(max(laidOut.getLineMax(0), laidOut.getLineMax(1))) / quote.density
		val said = String.format(
			Locale.ROOT,
			"%.1f x %.1f, 2 lines, %d bytes, cut",
			width,
			quote.height / quote.density,
			QUOTE.substring(0, shown).toByteArray().size,
		)
		texts(scenario, ::laidOut) { texts -> texts.any { it.text == said } }
	}

	private fun strip(scenario: ActivityScenario<GpuiActivity>): View {
		val box = placed(scenario) { true }
		return onActivity(scenario) { activity ->
			ancestors(element(activity, box.text)).first { it.canScrollVertically(1) || it.canScrollVertically(-1) }
		}
	}

	private fun scrollStrip(scenario: ActivityScenario<GpuiActivity>, strip: View, dp: Float) {
		onActivity(scenario) { strip.scrollTo(0, (dp * strip.resources.displayMetrics.density).roundToInt()) }
	}

	// "null" is a font scale that the system has not been given.
	private fun fontScale(scenario: ActivityScenario<GpuiActivity>, scale: String) {
		shell(if (scale == "null") "settings delete system font_scale" else "settings put system font_scale $scale")
		val target = scale.toFloatOrNull() ?: 1f
		texts(scenario, { it.resources.configuration.fontScale == target && laidOut(it) }) { true }
	}

	private data class Said(val text: String, val x: Float, val y: Float, val width: Float, val height: Float)

	private fun narrow(scenario: ActivityScenario<GpuiActivity>): Said {
		val measuring = texts(scenario) { texts -> texts.any { it.text == STOP || it.text == MEASURE } }
		if (measuring.any { it.text == MEASURE }) {
			tap(scenario, MEASURE)
			texts(scenario) { texts -> texts.any { it.text == STOP } }
		}
		tap(scenario, WIDE)
		said(scenario) { it.x > 150 }
		tap(scenario, NARROW)
		return said(scenario) { it.x < 150 }
	}

	private fun box(scenario: ActivityScenario<GpuiActivity>, said: Said): View = onActivity(scenario) { element(it, said.text) }

	private fun bar(scenario: ActivityScenario<GpuiActivity>, shown: Boolean): View? {
		val texts = texts(scenario) { texts -> texts.any { it.text == FOLLOW || it.text == STOP_FOLLOWING } }
		if (texts.any { it.text == FOLLOW }) {
			tap(scenario, FOLLOW)
			texts(scenario) { texts -> texts.any { it.text == STOP_FOLLOWING } }
		}
		if (!shown) tap(scenario, HIDE)
		texts(scenario) { texts -> texts.any { it.text == (if (shown) HIDE else SHOW) } }
		return onActivity(scenario) { describedOrNull(it, BAR) }
	}

	private data class Span(val left: Int, val width: Int) {
		constructor(view: View) : this(IntArray(2).also(view::getLocationInWindow)[0], view.width)

		fun isAt(other: Span): Boolean = abs(left - other.left) <= 1 && abs(width - other.width) <= 1
	}

	private fun tap(scenario: ActivityScenario<GpuiActivity>, label: String) {
		tap(texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label })
	}

	private fun told(scenario: ActivityScenario<GpuiActivity>): Int {
		val texts = texts(scenario, ::laidOut) { texts -> texts.any { TOLD.matches(it.text) } }
		return texts.firstNotNullOf { TOLD.matchEntire(it.text) }.groupValues[1].toInt()
	}

	private fun said(scenario: ActivityScenario<GpuiActivity>, ready: (Said) -> Boolean): Said {
		var said: Said? = null
		texts(scenario, ::laidOut) { texts ->
			said = texts.filterNot { it.text.startsWith("Row") || it.text.startsWith(IN_WINDOW) }
				.firstNotNullOfOrNull { parse(it.text) }
				?.takeIf(ready)
			said != null
		}
		return said!!
	}

	private fun placed(scenario: ActivityScenario<GpuiActivity>, ready: (Said) -> Boolean): Said {
		var said: Said? = null
		texts(scenario, ::laidOut) { texts ->
			said = texts.filter { it.text.startsWith(IN_WINDOW) }.firstNotNullOfOrNull { parse(it.text) }?.takeIf(ready)
			said != null
		}
		return said!!
	}

	private fun parse(text: String): Said? {
		val (width, height, x, y) = FRAME.find(text)?.destructured ?: return null
		return Said(text, x.toFloat(), y.toFloat(), width.toFloat(), height.toFloat())
	}

	private fun assertIsFrameOfView(scenario: ActivityScenario<GpuiActivity>, said: Said) {
		val (sidebar, frame) = onActivity(scenario) {
			val view = element(it, said.text)
			val parent = view.parent as ViewGroup
			val preceding = gpuiView(it).inspectNodes(GpuiView.FlatInspection.KIND_CONTAINER)
				.firstOrNull { node -> node.host === parent && node.top == view.top && node.right <= view.left }
				?.let(::Frame)
			preceding to Frame(view)
		}
		val density = frame.density
		assertEquals("x of $frame", (frame.x - (sidebar?.x ?: 0)) / density, said.x, TOLERANCE)
		assertEquals("y of $frame", (frame.y - (sidebar?.y ?: 0)) / density, said.y, TOLERANCE)
		assertEquals("width of $frame", frame.width / density, said.width, TOLERANCE)
		assertEquals("height of $frame", frame.height / density, said.height, TOLERANCE)
	}

	// The host puts a picture-in-picture source rect hint at the app's view's place in the Activity's window plus the hint.
	private fun assertIsPlaceOfView(scenario: ActivityScenario<GpuiActivity>, said: Said) {
		val (host, view) = onActivity(scenario) {
			val view = element(it, said.text)
			val at = inWindow(view)
			inWindow(ancestors(view).first { ancestor -> ancestor is GpuiView }) to
				Frame(at[0], at[1], view.width, view.height, view.resources.displayMetrics.density)
		}
		val density = view.density
		assertEquals("x of $view", (view.x - host[0]) / density, said.x, TOLERANCE)
		assertEquals("y of $view", (view.y - host[1]) / density, said.y, TOLERANCE)
		assertEquals("width of $view", view.width / density, said.width, TOLERANCE)
		assertEquals("height of $view", view.height / density, said.height, TOLERANCE)
	}

	private fun ancestors(view: View): Sequence<View> = generateSequence(view.parent as? View) { it.parent as? View }

	private fun inWindow(view: View): IntArray = IntArray(2).also(view::getLocationInWindow)

	private fun laidOut(activity: GpuiActivity): Boolean = !activity.findViewById<View>(android.R.id.content).isLayoutRequested

	private companion object {
		const val NARROW = "Narrow sidebar"
		const val WIDE = "Wide sidebar"
		const val STOP = "Stop measuring"
		const val MEASURE = "Measure the box"
		const val SHOW = "Show the bar"
		const val HIDE = "Hide the bar"
		const val STOP_FOLLOWING = "Stop following"
		const val FOLLOW = "Follow the box"
		const val BAR = "Bar"
		val BARS = listOf(BAR, "Bar at the end")
		const val BAR_WIDTH = 24
		const val TITLE = "Header"
		const val LONG_TITLE = "Header\nover two lines"
		const val AS_TALL = "As tall as the header"
		const val UNDER = "Under the header"
		const val IN_A_LIST = "As tall as the header, in a list"
		const val SLID = "Slid under the header"
		const val PADDED = "Padded under the header"
		const val MOVED = "Moved as far as the header is tall"

		// The measure fixture's STRIP in dp.
		const val STRIP = 64f
		val TOLD = Regex("""Frames the box was told of: (\d+)""")
		const val ROWS = 3
		const val IN_WINDOW = "In the window: "
		const val SCROLLED = 10
		val FRAME = Regex("""([\d.]+) by ([\d.]+) dp at ([\d.]+), ([\d.]+)""")

		const val TOLERANCE = 0.5f

		const val QUOTE = "Über allen Gipfeln ist Ruh, in allen Wipfeln spürest du kaum einen Hauch; die Vögelein schweigen im Walde"
		const val QUOTE_SIZE = 10f
		const val CUT_NOTE = "Cut in the middle while wide"
		const val ONE_LINE = "At most 1 lines, shown to "
	}
}
