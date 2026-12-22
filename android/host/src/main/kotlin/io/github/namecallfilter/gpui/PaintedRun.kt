package io.github.namecallfilter.gpui

import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import android.text.Layout
import android.text.Spanned
import android.text.TextPaint
import android.text.style.CharacterStyle
import android.view.View
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// TextLine draws a run's background and the shadow layer of its letters with the paint of the letters, shader too, so a
// painted run draws its background and its shadows under the text itself.
internal class PaintedRun(
	view: View,
	animatedImages: AnimatedImages,
	brush: Brush?,
	val shadows: List<Wire.TextShadow>,
) : CharacterStyle() {
	val fill = brush?.let { BrushFill(it, view, animatedImages) }
	var start = 0
	var end = 0
	var background = 0

	// What the run's letters are drawn with but for its brush, which its shadows are drawn in.
	var style: CharacterStyle? = null

	private val density = view.resources.displayMetrics.density
	private val area = Path()
	private val bounds = RectF()
	private val parts = ArrayList<Part>()
	private val backgroundPaint = Paint()
	private val shadowPaint = TextPaint()
	private val blurs = shadows.map { shadow ->
		blurRadius(shadow.blur * density).takeIf { it > 0f }?.let { BlurMaskFilter(it, BlurMaskFilter.Blur.NORMAL) }
	}

	// How far past the letters their shadows reach, where a blur reaches three deviations past what it blurs.
	val reach = (shadows.maxOfOrNull { max(abs(it.offsetX), abs(it.offsetY)) + 3 * it.blur } ?: 0f) * density
	var shader: Shader? = null
		private set

	// The part of the run on a line, which starts at `left` and is shaped among the rest of the line, from `start` to `end`.
	private class Part(
		val from: Int,
		val to: Int,
		val start: Int,
		val end: Int,
		val left: Float,
		val baseline: Float,
		val rtl: Boolean,
		val wordSpacing: Float,
		val hyphen: Boolean,
	)

	fun laidOut(layout: Layout, shownEnd: Int) {
		area.rewind()
		bounds.setEmpty()
		parts.clear()
		for (index in layout.getLineForOffset(start)..layout.getLineForOffset(min(end, shownEnd))) {
			val from = max(start, layout.getLineStart(index))
			val lineEnd = min(end, layout.getLineVisibleEnd(index))
			val to = min(lineEnd, shownEnd)
			val letters = LettersOfLine(layout, index)
			// The letters that an ellipsis stands for have no width beside it, and it has their background.
			if (letters.select(from, lineEnd)) area.addPath(letters.area)
			if (!letters.select(from, to)) continue
			bounds.union(letters.bounds)
			val baseline = layout.getLineBaseline(index).toFloat()
			val wide = (layout.text as? Spanned)?.getSpans(from, to, WideSpaces::class.java)?.firstOrNull()
			parts.add(Part(from, to, layout.getLineStart(index), layout.getLineEnd(index), letters.bounds.left, baseline, layout.isRtlCharAt(from), wide?.by ?: 0f, letters.hyphen))
		}
	}

	fun drawUnder(canvas: Canvas, text: CharSequence, letters: TextPaint) {
		if (background != 0) {
			backgroundPaint.color = background
			canvas.drawPath(area, backgroundPaint)
		}
		drawShadows(canvas, text, letters)
		shader = fill?.shader(bounds)
	}

	override fun updateDrawState(letters: TextPaint) {
		letters.bgColor = 0
		val brush = fill?.brush ?: return
		letters.shader = shader
		if (brush is Brush.Solid) letters.color = argb(brush.color)
	}

	// CSS draws the first shadow over the others.
	private fun drawShadows(canvas: Canvas, text: CharSequence, letters: TextPaint) {
		for (index in shadows.indices.reversed()) {
			val shadow = shadows[index]
			shadowPaint.set(letters)
			style?.updateDrawState(shadowPaint)
			shadowPaint.bgColor = 0
			shadowPaint.color = argb(shadow.color)
			shadowPaint.maskFilter = blurs[index]
			for (part in parts) {
				shadowPaint.wordSpacing = part.wordSpacing
				shadowPaint.endHyphenEdit = if (part.hyphen) Paint.END_HYPHEN_EDIT_INSERT_HYPHEN else Paint.END_HYPHEN_EDIT_NO_EDIT
				val x = part.left + shadow.offsetX * density
				val y = part.baseline + shadow.offsetY * density
				canvas.drawTextRun(text, part.from, part.to, part.start, part.end, x, y, part.rtl, shadowPaint)
			}
		}
	}
}

// Where some of the letters of the line `index` of `layout` are.
internal class LettersOfLine(private val layout: Layout, private val index: Int) {
	val area = Path()
	val bounds = RectF()

	// Whether the line has a hyphen after the last of the letters, which is then a part of `area` and `bounds`.
	var hyphen = false
		private set
	private val left = layout.getLineLeft(index)
	private val top = layout.getLineTop(index).toFloat()
	private val right = layout.getLineRight(index)
	private val bottom = layout.getLineBottom(index).toFloat()
	private val line = Path().apply { addRect(left, top, right, bottom, Path.Direction.CW) }

	// Whether the letters from `from` to `to` take any room.
	fun select(from: Int, to: Int): Boolean {
		hyphen = false
		if (from >= to) return false
		layout.getSelectionPath(from, to, area)
		// A selection that ends where the next line starts reaches past its line to the layout's edges.
		area.op(line, Path.Op.INTERSECT)
		area.computeBounds(bounds, true)
		val text = layout.text
		if (to == layout.getLineEnd(index) && to < text.length && !text[to - 1].isWhitespace()) {
			val backwards = layout.isRtlCharAt(to - 1)
			// A soft hyphen takes no room of its own.
			val end = if (bounds.isEmpty) layout.getPrimaryHorizontal(to - 1) else if (backwards) bounds.left else bounds.right
			val room = if (backwards) end - left else right - end
			// A hyphen is wider than what sums of widths are off by, and than half of a letter's spacing.
			hyphen = backwards == (layout.getParagraphDirection(index) == Layout.DIR_RIGHT_TO_LEFT) && room > layout.paint.measureText("-") / 2
			if (hyphen) {
				if (backwards) area.addRect(left, top, end, bottom, Path.Direction.CW) else area.addRect(end, top, right, bottom, Path.Direction.CW)
				area.computeBounds(bounds, true)
			}
		}
		return !bounds.isEmpty
	}
}

// Whether a PaintedRun draws a part of the run.
internal val Wire.TextRun.painted: Boolean get() = brush != null || shadows.isNotEmpty()

// Takes the run of `before` that paints as `run` does, so that an animated image goes on playing without loading again.
internal fun paintedRun(view: View, animatedImages: AnimatedImages, run: Wire.TextRun, before: MutableList<PaintedRun>?): PaintedRun =
	before?.find { it.fill?.brush == run.brush && it.shadows == run.shadows }?.also(before::remove)
		?: PaintedRun(view, animatedImages, run.brush, run.shadows).also { if (view.isAttachedToWindow) it.fill?.loaded?.attach() }
