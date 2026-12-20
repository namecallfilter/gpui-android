package io.github.namecallfilter.gpui

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.drawable.Animatable
import android.graphics.drawable.Drawable
import android.text.Layout
import android.text.TextPaint
import android.text.style.CharacterStyle
import android.view.View
import coil3.size.Size
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// TextLine draws a run's background and the shadow layer of its letters with the paint of the letters, shader too, so a
// painted run draws its background and its shadows under the text itself.
internal class PaintedRun(
	view: View,
	animatedImages: AnimatedImages,
	val paint: Wire.TextPaint?,
	val shadows: List<Wire.TextShadow>,
) : CharacterStyle() {
	var start = 0
	var end = 0
	var background = 0

	// What the run's letters are drawn with but for its paint, which its shadows are drawn in.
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
	private var frame: Bitmap? = null
	private val framing = Canvas()
	private var framed = false

	val loaded = paint?.takeIf { it.kind == Wire.TextPaintKind.IMAGE && it.source.isNotEmpty() }?.let {
		LoadedImage(view, animatedImages, it.source, Size.ORIGINAL, software = true) { _, drawable ->
			drawable.callback = view
			framed = false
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
		frame = null
		shader = if (paint == null || paint.kind == Wire.TextPaintKind.IMAGE) null else shader(paint, bounds)
	}

	fun drawUnder(canvas: Canvas, text: CharSequence, letters: TextPaint) {
		if (background != 0) {
			fill.color = background
			canvas.drawPath(area, fill)
		}
		drawShadows(canvas, text, letters)
		frameImage()
	}

	override fun updateDrawState(letters: TextPaint) {
		letters.bgColor = 0
		shader?.let { letters.shader = it }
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

	private fun frameImage() {
		val drawable = loaded?.drawable ?: return
		val width = ceil(bounds.width()).toInt()
		val height = ceil(bounds.height()).toInt()
		if (width <= 0 || height <= 0) return
		val frame = frame ?: Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also { frame ->
			this.frame = frame
			framing.setBitmap(frame)
			framed = false
			shader = BitmapShader(frame, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply {
				setLocalMatrix(Matrix().apply { setTranslate(bounds.left, bounds.top) })
			}
		}
		if (framed && drawable !is Animatable) return
		frame.eraseColor(0)
		cover(drawable, width, height)
		drawable.draw(framing)
		framed = true
	}

	private fun cover(drawable: Drawable, width: Int, height: Int) {
		val scale = max(width.toFloat() / drawable.intrinsicWidth, height.toFloat() / drawable.intrinsicHeight)
		val coverWidth = (drawable.intrinsicWidth * scale).roundToInt()
		val coverHeight = (drawable.intrinsicHeight * scale).roundToInt()
		val left = (width - coverWidth) / 2
		val top = (height - coverHeight) / 2
		drawable.setBounds(left, top, left + coverWidth, top + coverHeight)
	}
}

// Takes the paint of `before` that paints as `run` does, so that an animated image goes on playing without loading again.
internal fun paintedRun(view: View, animatedImages: AnimatedImages, run: Wire.TextRun, before: MutableList<PaintedRun>?): PaintedRun =
	before?.find { it.paint == run.paint && it.shadows == run.shadows }?.also(before::remove)
		?: PaintedRun(view, animatedImages, run.paint, run.shadows).also { if (view.isAttachedToWindow) it.loaded?.attach() }
