package io.github.namecallfilter.gpui

import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import android.text.Layout
import android.text.TextPaint
import android.text.style.CharacterStyle
import android.view.View
import coil3.size.Size
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// TextLine draws a run's background and the shadow layer of its letters with the paint of the letters, shader too, so a
// painted run draws its background and its shadows under the text itself.
internal class PaintedRun(
	view: View,
	animatedImages: AnimatedImages,
	val brush: Brush?,
	val shadows: List<Wire.TextShadow>,
) : CharacterStyle() {
	var start = 0
	var end = 0
	var background = 0

	// What the run's letters are drawn with but for its brush, which its shadows are drawn in.
	var style: CharacterStyle? = null

	private val density = view.resources.displayMetrics.density
	private val area = Path()
	private val part = Path()
	private val line = Path()
	private val partBounds = RectF()
	private val laidBounds = RectF()
	private val bounds = RectF()
	private val parts = ArrayList<Part>()
	private val fill = Paint()
	private val shadowPaint = TextPaint()
	private val blurs = shadows.map { shadow ->
		blurRadius(shadow.blur * density).takeIf { it > 0f }?.let { BlurMaskFilter(it, BlurMaskFilter.Blur.NORMAL) }
	}

	// How far past the letters their shadows reach, where a blur reaches three deviations past what it blurs.
	val reach = (shadows.maxOfOrNull { max(abs(it.offsetX), abs(it.offsetY)) + 3 * it.blur } ?: 0f) * density
	var shader: Shader? = null
		private set
	private val shading = (brush as? Brush.Image)?.let { ImageShading(it.image) }

	val loaded = (brush as? Brush.Image)?.takeIf { it.source.isNotEmpty() }?.let {
		LoadedImage(view, animatedImages, it.source, Size.ORIGINAL, software = true) { _, drawable ->
			drawable.callback = view
			view.invalidate()
		}
	}

	// The part of the run on a line, which starts at `left` and is shaped among the rest of the line, from `start` to `end`.
	private class Part(val from: Int, val to: Int, val start: Int, val end: Int, val left: Float, val baseline: Float, val rtl: Boolean)

	fun laidOut(layout: Layout, shownEnd: Int) {
		area.rewind()
		parts.clear()
		val end = min(end, shownEnd)
		if (start < end) {
			for (index in layout.getLineForOffset(start)..layout.getLineForOffset(end)) {
				val from = max(start, layout.getLineStart(index))
				val to = min(end, layout.getLineVisibleEnd(index))
				if (from >= to) continue
				layout.getSelectionPath(from, to, part)
				// A selection that ends where the next line starts reaches past its line to the layout's edges.
				line.rewind()
				line.addRect(layout.getLineLeft(index), layout.getLineTop(index).toFloat(), layout.getLineRight(index), layout.getLineBottom(index).toFloat(), Path.Direction.CW)
				part.op(line, Path.Op.INTERSECT)
				part.computeBounds(partBounds, true)
				if (partBounds.isEmpty) continue
				area.addPath(part)
				val baseline = layout.getLineBaseline(index).toFloat()
				parts.add(Part(from, to, layout.getLineStart(index), layout.getLineEnd(index), partBounds.left, baseline, layout.isRtlCharAt(from)))
			}
		}
		area.computeBounds(laidBounds, true)
		// A run that is where it was keeps its shader, which an EditText keeps in the text it drew of the run's lines.
		if (laidBounds == bounds) return
		bounds.set(laidBounds)
		shader = brush?.let { fill(it) { left, top, width, height -> shader(it, left, top, width, height) } }
	}

	// What `shade` makes for the box the run's brush fills, in px: the brush's own, from the text's top left, or the
	// run's.
	private inline fun fill(brush: Brush, shade: (Float, Float, Float, Float) -> Shader?): Shader? {
		val area = brush.area ?: return shade(bounds.left, bounds.top, bounds.width(), bounds.height())
		return shade(area.x * density, area.y * density, area.width * density, area.height * density)
	}

	fun drawUnder(canvas: Canvas, text: CharSequence, letters: TextPaint) {
		if (background != 0) {
			fill.color = background
			canvas.drawPath(area, fill)
		}
		drawShadows(canvas, text, letters)
		val image = brush as? Brush.Image ?: return
		val drawable = loaded?.drawable ?: return
		shader = fill(image) { left, top, width, height -> shading?.shader(drawable, left, top, width, height, 1f, density) }
	}

	override fun updateDrawState(letters: TextPaint) {
		letters.bgColor = 0
		val shader = shader ?: return
		letters.shader = shader
		if (brush is Brush.Image) letters.alpha = (letters.alpha * brush.image.opacity.coerceIn(0f, 1f)).roundToInt()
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
				val x = part.left + shadow.offsetX * density
				val y = part.baseline + shadow.offsetY * density
				canvas.drawTextRun(text, part.from, part.to, part.start, part.end, x, y, part.rtl, shadowPaint)
			}
		}
	}
}

// Whether a PaintedRun draws a part of the run.
internal val Wire.TextRun.painted: Boolean get() = brush != null || shadows.isNotEmpty()

// Takes the run of `before` that paints as `run` does, so that an animated image goes on playing without loading again.
internal fun paintedRun(view: View, animatedImages: AnimatedImages, run: Wire.TextRun, before: MutableList<PaintedRun>?): PaintedRun =
	before?.find { it.brush == run.brush && it.shadows == run.shadows }?.also(before::remove)
		?: PaintedRun(view, animatedImages, run.brush, run.shadows).also { if (view.isAttachedToWindow) it.loaded?.attach() }
