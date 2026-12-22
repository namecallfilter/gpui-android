package io.github.namecallfilter.gpui

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.Region
import android.graphics.RegionIterator
import android.graphics.Shader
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
// over them, as CSS draws them. A background goes under both, so that of letters that have an underline is drawn here
// too: TextLine draws it just before the letters.
internal class Decorations(private val density: Float) {
	// Letters in `color`, or the text's if it is null, that `painted` draws the background of if it is not null.
	private class Letters(val color: Int?, val background: Int, val painted: PaintedRun?)

	// A line from `left` to `right`, `thickness` px thick, whose middle is at `y`, in `color`, or what `letters` are
	// drawn in if it is null.
	private class Line(
		val left: Float,
		val right: Float,
		val y: Float,
		val thickness: Float,
		val color: Int?,
		val wavy: Boolean,
		val letters: Letters,
	)

	private class Background(val area: Rect, val color: Int)

	private val backgrounds = ArrayList<Background>()
	private val underlines = ArrayList<Line>()
	private val strikethroughs = ArrayList<Line>()
	private val metrics = TextPaint()
	private val parts = LineParts()
	private val fill = TextPaint(Paint.ANTI_ALIAS_FLAG)
	private val wave = Path()

	// The lines of `text`, which is on `background`, as `layout` places its letters up to `drawnEnd`: `underline` and
	// `strikethrough` under and through all of it, and those of each run that `text`'s spans style.
	fun laidOut(
		layout: Layout,
		text: Spanned,
		paint: TextPaint,
		drawnEnd: Int,
		underline: Wire.TextDecoration?,
		strikethrough: Wire.TextDecoration?,
		background: Int,
	) {
		backgrounds.clear()
		underlines.clear()
		strikethroughs.clear()
		if (underline != null || strikethrough != null) {
			add(layout, text, paint, 0, drawnEnd, underline, strikethrough, Letters(null, background, null))
		}
		for (style in text.getSpans(0, text.length, RunStyle::class.java)) {
			val run = style.run
			if (run.underline == null && run.strikethrough == null) continue
			val start = text.getSpanStart(style)
			val end = text.getSpanEnd(style)
			val painted = text.getSpans(start, end, PaintedRun::class.java).find { it.style === style }
			val letters = Letters(run.textColor?.let(::argb), run.textBackground?.let(::argb) ?: background, painted)
			add(layout, text, paint, start, min(end, drawnEnd), run.underline, run.strikethrough, letters)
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
		letters: Letters,
	) {
		if (start >= end) return
		for (index in layout.getLineForOffset(start)..layout.getLineForOffset(end)) {
			val from = max(start, layout.getLineStart(index))
			val to = min(end, layout.getLineVisibleEnd(index))
			if (from >= to) continue
			metrics.set(paint)
			for (span in text.getSpans(from, from + 1, MetricAffectingSpan::class.java)) span.updateMeasureState(metrics)
			val baseline = layout.getLineBaseline(index) + metrics.baselineShift.toFloat()
			parts.forEach(layout, index, from, to) { part ->
				if (underline != null) {
					if (letters.background != 0 && letters.painted == null) backgrounds.add(Background(Rect(part), letters.background))
					val thickness = pixels(underline.thickness)
					// A thicker line grows down from where the font puts its underline, and a wave fills three times its thickness.
					val middle = baseline + metrics.underlinePosition + if (underline.wavy) 1.5f * thickness else thickness / 2
					underlines.add(line(part, middle, thickness, underline, letters))
				}
				if (strikethrough != null) {
					val middle = baseline + metrics.strikeThruPosition + metrics.strikeThruThickness / 2
					strikethroughs.add(line(part, middle, pixels(strikethrough.thickness), strikethrough, letters))
				}
			}
		}
	}

	private fun line(part: Rect, middle: Float, thickness: Float, style: Wire.TextDecoration, letters: Letters) =
		Line(part.left.toFloat(), part.right.toFloat(), middle, thickness, style.color?.let(::argb), style.wavy, letters)

	// As GPUI snaps a stroke: to whole pixels, and a line thinner than a pixel to one.
	private fun pixels(dp: Float): Float = max(1f, (dp * density).roundToInt().toFloat())

	// Draws in `color`, or in `shader` if the letters of the text are, what has no color of its own.
	fun drawUnder(canvas: Canvas, color: Int, alpha: Float, shader: Shader? = null) {
		for (background in backgrounds) {
			fill.shader = null
			fill.style = Paint.Style.FILL
			fill.color = background.color
			fade(alpha)
			canvas.drawRect(background.area, fill)
		}
		draw(canvas, underlines, color, alpha, shader)
	}

	fun drawOver(canvas: Canvas, color: Int, alpha: Float, shader: Shader? = null) = draw(canvas, strikethroughs, color, alpha, shader)

	private fun draw(canvas: Canvas, lines: List<Line>, color: Int, alpha: Float, shader: Shader?) {
		for (line in lines) {
			fill.shader = if (line.color == null) shader else null
			fill.color = line.color ?: line.letters.color ?: color
			if (line.color == null) line.letters.painted?.updateDrawState(fill)
			fade(alpha)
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

	private fun fade(alpha: Float) {
		if (alpha < 1f) fill.alpha = (fill.alpha * alpha).roundToInt()
	}
}

// The parts of a line that letters on it are in, which are apart where letters that are read in both directions meet.
internal class LineParts {
	private val selection = Path()
	private val lineBounds = Region()
	private val covered = Region()
	private val part = Rect()

	// Gives `take` the box of each part that the letters from `start` to `end` of `line` are in, which is good for that call.
	inline fun forEach(layout: Layout, line: Int, start: Int, end: Int, take: (Rect) -> Unit) {
		layout.getSelectionPath(start, end, selection)
		// A selection that ends where the next line starts reaches past its line to the layout's edges.
		lineBounds.set(floor(layout.getLineLeft(line)).toInt(), layout.getLineTop(line), ceil(layout.getLineRight(line)).toInt(), layout.getLineBottom(line))
		if (!covered.setPath(selection, lineBounds)) return
		val parts = RegionIterator(covered)
		while (parts.next(part)) take(part)
	}
}
