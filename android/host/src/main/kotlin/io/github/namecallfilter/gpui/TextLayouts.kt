package io.github.namecallfilter.gpui

import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.graphics.Path
import android.graphics.RectF
import android.text.Layout
import android.util.DisplayMetrics
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.text.BreakIterator
import kotlin.math.min
import kotlin.math.roundToInt

// Tells the app how a text is laid out, by laying it out as the renderer that draws it does. On the app's thread only.
internal object TextLayouts {
	private var lastConfiguration: Configuration? = null
	private lateinit var lastResources: Resources

	fun layOut(context: Context, bytes: ByteArray): ByteArray {
		val buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
		val request = Wire.readTextLayoutRequest(buffer)
		val setting = TextSetting(resources(context, request))
		val renderer = TextRenderer(setting, request.rightToLeft) {}
		renderer.contentBuilder = {
			val widths = request.imageWidths.iterator()
			renderer.build(
				box = { image ->
					InlineBox(image, setting.metrics).also { if (image.width == null && widths.hasNext()) it.width = widths.nextInt() }
				},
			)
		}
		Props(renderer).readAll(buffer)
		val laid = LaidText(renderer, request).laid()
		val answer = ByteBuffer.allocate(laid.size).order(ByteOrder.LITTLE_ENDIAN)
		laid.write(answer)
		return answer.array()
	}

	// Lengths in sp depend on the font scale in a way that only resources know.
	private fun resources(context: Context, request: Wire.TextLayoutRequest): Resources {
		val configuration = Configuration().apply {
			densityDpi = (request.scaleFactor * DisplayMetrics.DENSITY_DEFAULT).roundToInt()
			fontScale = request.fontScale
		}
		if (configuration != lastConfiguration) {
			lastResources = context.createConfigurationContext(configuration).resources
			lastConfiguration = configuration
		}
		return lastResources
	}

	private class Props(private val renderer: TextRenderer) : Wire.TextLayoutPropReader() {
		override fun text(value: String) {
			renderer.text(value)
		}

		override fun textSize(value: Float) = renderer.size(value)

		override fun fontWeight(value: Float) = renderer.weight(value)

		override fun fontItalic(value: Boolean) = renderer.italic(value)

		override fun fontFamily(value: String) = renderer.family(value)

		override fun lineHeight(value: Float) = renderer.lineHeight(value)

		override fun textAlign(value: Int) = renderer.align(value)

		override fun textWrap(value: Boolean) = renderer.wrap(value)

		override fun textEllipsis(value: Boolean) = renderer.ellipsis(value)

		override fun lineClamp(value: Int?) = renderer.lineClamp(value)

		override fun textRuns(value: List<Wire.TextRun>) {
			renderer.runs(value)
		}

		override fun letterSpacing(value: Float) = renderer.letterSpacing(value)

		override fun ellipsisPlace(value: Int) = renderer.ellipsisPlace(value)

		override fun fontFeatureSettings(value: String) = renderer.fontFeatures(value)

		override fun fontVariationSettings(value: String) = renderer.fontVariations(value)

		override fun ellipsisText(value: String) = renderer.ellipsisText(value)
	}
}

private class LaidText(private val renderer: TextRenderer, private val request: Wire.TextLayoutRequest) {
	private val width = request.width ?: renderer.widthIn(request.maxWidth?.let { it * request.scaleFactor + ROUNDING } ?: Float.POSITIVE_INFINITY)
	private val layout = renderer.layoutFor(width)
	private val shownEnd = renderer.shownEnd(layout)

	fun laid(): Wire.TextLayout {
		val metrics = renderer.metrics(layout)
		var top = 0
		val lines = List(metrics.lines) { line -> line(line, top).also { top += renderer.heightOfLine(layout, line) } }
		return Wire.TextLayout(
			width,
			dp(metrics.width),
			dp(metrics.height),
			dp(renderer.linePixels),
			metrics.visibleEnd,
			metrics.truncated,
			lines,
			request.line?.takeIf { it < metrics.lines }?.let(::characters).orEmpty(),
		)
	}

	private fun line(line: Int, top: Int): Wire.LaidLine {
		val left = layout.getLineLeft(line)
		val right = layout.getLineRight(line)
		val height = renderer.heightOfLine(layout, line)
		// An empty line that ends the text is only as high as its letters in the layout.
		val above = (height - (layout.getLineBottom(line) - layout.getLineTop(line))) / 2
		return Wire.LaidLine(
			textOffset(renderer.runs, layout.getLineStart(line)),
			textOffset(renderer.runs, shownEndOf(line)),
			min(fromStart(left), fromStart(right)),
			dp(top),
			dp(right - left),
			dp(height),
			dp(top + above + layout.getLineBaseline(line) - layout.getLineTop(line)),
		)
	}

	private fun shownEndOf(line: Int): Int = min(layout.getLineEnd(line), shownEnd)

	private fun characters(line: Int): List<Wire.LaidCharacter> {
		val start = layout.getLineStart(line)
		val text = renderer.content().substring(start, shownEndOf(line))
		val cutOut = renderer.cutOut(layout)
		val bounds = Path().apply {
			addRect(
				layout.getLineLeft(line),
				layout.getLineTop(line).toFloat(),
				layout.getLineRight(line),
				layout.getLineBottom(line).toFloat(),
				Path.Direction.CW,
			)
		}
		val area = Path()
		val box = RectF()
		var edge = if (layout.getParagraphDirection(line) == Layout.DIR_RIGHT_TO_LEFT) layout.getLineRight(line) else layout.getLineLeft(line)
		val characters = ArrayList<Wire.LaidCharacter>()
		val boundaries = BreakIterator.getCharacterInstance()
		boundaries.setText(text)
		var from = start
		while (boundaries.next() != BreakIterator.DONE) {
			val to = start + boundaries.current()
			if (cutOut == null || from !in cutOut) {
				area.rewind()
				layout.getSelectionPath(from, to, area)
				// A selection that ends where the next line starts reaches past its line to the layout's edges.
				area.op(bounds, Path.Op.INTERSECT)
				area.computeBounds(box, true)
				val backwards = layout.isRtlCharAt(from)
				// A line break and the spaces that a line ends in take no room, and are where the letter before them ends.
				val first = if (box.isEmpty) edge else if (backwards) box.right else box.left
				if (!box.isEmpty) edge = if (backwards) box.left else box.right
				characters.add(
					Wire.LaidCharacter(textOffset(renderer.runs, from), textOffset(renderer.runs, to), fromStart(first), fromStart(edge)),
				)
			}
			from = to
		}
		return characters
	}

	// How far `x` in the layout is from the edge of the text that its lines start at.
	private fun fromStart(x: Float): Float = dp(if (renderer.rtl) layout.width - x else x)

	private fun dp(px: Int): Float = dp(px.toFloat())

	private fun dp(px: Float): Float = px / request.scaleFactor

	private companion object {
		// What a whole number of px can lose, in px, as the app has it in dp.
		const val ROUNDING = 0.01f
	}
}
