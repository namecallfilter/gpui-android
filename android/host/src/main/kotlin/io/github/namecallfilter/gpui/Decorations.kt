package io.github.namecallfilter.gpui

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.Region
import android.graphics.RegionIterator
import android.text.Layout
import android.text.Spanned
import android.text.TextPaint
import android.text.style.MetricAffectingSpan
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// The lines of a text's decorations, which a text draws itself, as Android's own underline and strikethrough are only as
// thick as the font makes them and in the letters' color. The underlines go under the letters and the strikethroughs
// over them, as CSS draws them.
internal class Decorations(private val density: Float) {
	// A line from `left` to `right`, `thickness` px thick, whose middle is at `y`, in `color`, or the text's if it is null.
	private class Line(
		val left: Float,
		val right: Float,
		val y: Float,
		val thickness: Float,
		val color: Int?,
		val wavy: Boolean,
	)

	private val underlines = ArrayList<Line>()
	private val strikethroughs = ArrayList<Line>()
	private val metrics = TextPaint()
	private val selection = Path()
	private val lineBounds = Region()
	private val covered = Region()
	private val part = Rect()
	private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
	private val wave = Path()

	// The lines of `text` as `layout` places its letters up to `drawnEnd`: `underline` and `strikethrough` under and
	// through all of it, and those of each run that `text`'s spans style.
	fun laidOut(
		layout: Layout,
		text: Spanned,
		paint: TextPaint,
		drawnEnd: Int,
		underline: Wire.TextDecoration?,
		strikethrough: Wire.TextDecoration?,
	) {
		underlines.clear()
		strikethroughs.clear()
		if (underline != null || strikethrough != null) add(layout, text, paint, 0, drawnEnd, underline, strikethrough, null)
		for (style in text.getSpans(0, text.length, RunStyle::class.java)) {
			val run = style.run
			if (run.underline == null && run.strikethrough == null) continue
			val end = min(text.getSpanEnd(style), drawnEnd)
			add(layout, text, paint, text.getSpanStart(style), end, run.underline, run.strikethrough, run.textColor?.let(::argb))
		}
	}

	private fun add(
		layout: Layout,
		text: Spanned,
		paint: TextPaint,
		start: Int,
		end: Int,
		underline: Wire.TextDecoration?,
		strikethrough: Wire.TextDecoration?,
		color: Int?,
	) {
		if (start >= end) return
		for (index in layout.getLineForOffset(start)..layout.getLineForOffset(end)) {
			val from = max(start, layout.getLineStart(index))
			val to = min(end, layout.getLineVisibleEnd(index))
			if (from >= to) continue
			layout.getSelectionPath(from, to, selection)
			// A selection that ends where the next line starts reaches past its line to the layout's edges.
			lineBounds.set(floor(layout.getLineLeft(index)).toInt(), layout.getLineTop(index), ceil(layout.getLineRight(index)).toInt(), layout.getLineBottom(index))
			if (!covered.setPath(selection, lineBounds)) continue
			metrics.set(paint)
			for (span in text.getSpans(from, from + 1, MetricAffectingSpan::class.java)) span.updateMeasureState(metrics)
			val baseline = layout.getLineBaseline(index) + metrics.baselineShift.toFloat()
			// A run of letters that are read in both directions can be in parts that are apart.
			val parts = RegionIterator(covered)
			while (parts.next(part)) {
				if (underline != null) {
					val thickness = pixels(underline.thickness)
					// A thicker line grows down from where the font puts its underline, and a wave fills three times its thickness.
					val middle = baseline + metrics.underlinePosition + if (underline.wavy) 1.5f * thickness else thickness / 2
					underlines.add(line(part, middle, thickness, underline, color))
				}
				if (strikethrough != null) {
					val middle = baseline + metrics.strikeThruPosition + metrics.strikeThruThickness / 2
					strikethroughs.add(line(part, middle, pixels(strikethrough.thickness), strikethrough, color))
				}
			}
		}
	}

	private fun line(part: Rect, middle: Float, thickness: Float, style: Wire.TextDecoration, color: Int?) =
		Line(part.left.toFloat(), part.right.toFloat(), middle, thickness, style.color?.let(::argb) ?: color, style.wavy)

	// As GPUI snaps a stroke: to whole pixels, and a line thinner than a pixel to one.
	private fun pixels(dp: Float): Float = max(1f, (dp * density).roundToInt().toFloat())

	fun drawUnder(canvas: Canvas, color: Int, alpha: Float) = draw(canvas, underlines, color, alpha)

	fun drawOver(canvas: Canvas, color: Int, alpha: Float) = draw(canvas, strikethroughs, color, alpha)

	private fun draw(canvas: Canvas, lines: List<Line>, color: Int, alpha: Float) {
		for (line in lines) {
			fill.color = line.color ?: color
			if (alpha < 1f) fill.alpha = (fill.alpha * alpha).roundToInt()
			if (!line.wavy) {
				fill.style = Paint.Style.FILL
				canvas.drawRect(line.left, line.y - line.thickness / 2, line.right, line.y + line.thickness / 2, fill)
				continue
			}
			// A wave as high as the line is thick on either side of its middle, which repeats every six thicknesses.
			val half = 3 * line.thickness
			wave.rewind()
			wave.moveTo(line.left, line.y)
			var x = line.left
			var up = true
			while (x < line.right) {
				wave.quadTo(x + half / 2, line.y + if (up) -2 * line.thickness else 2 * line.thickness, x + half, line.y)
				x += half
				up = !up
			}
			fill.style = Paint.Style.STROKE
			fill.strokeWidth = line.thickness
			val saved = canvas.save()
			canvas.clipRect(line.left, line.y - 2 * line.thickness, line.right, line.y + 2 * line.thickness)
			canvas.drawPath(wave, fill)
			canvas.restoreToCount(saved)
		}
	}
}
