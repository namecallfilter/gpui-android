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
	brush: Brush?,
	val shadows: List<Wire.TextShadow>,
) : CharacterStyle() {
	val fill = brush?.let { LetterFill(view, animatedImages, it) }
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
	private class Part(val from: Int, val to: Int, val start: Int, val end: Int, val left: Float, val baseline: Float, val rtl: Boolean)

	fun laidOut(layout: Layout, shownEnd: Int) {
		area.rewind()
		bounds.setEmpty()
		parts.clear()
		for (index in layout.getLineForOffset(start)..layout.getLineForOffset(min(end, shownEnd))) {
			val from = max(start, layout.getLineStart(index))
			val lineEnd = min(end, layout.getLineVisibleEnd(index))
			val to = min(lineEnd, shownEnd)
			// The letters that an ellipsis stands for have no width beside it, and it has their background.
			if (measured(layout, index, from, if (layout.getEllipsisCount(index) > 0) lineEnd else to)) area.addPath(part)
			if (!measured(layout, index, from, to)) continue
			bounds.union(partBounds)
			val baseline = layout.getLineBaseline(index).toFloat()
			parts.add(Part(from, to, layout.getLineStart(index), layout.getLineEnd(index), partBounds.left, baseline, layout.isRtlCharAt(from)))
		}
	}

	// Whether `part` and `partBounds` are where the line has anything from `from` to `to`.
	private fun measured(layout: Layout, index: Int, from: Int, to: Int): Boolean {
		if (from >= to) return false
		layout.getSelectionPath(from, to, part)
		// A selection that ends where the next line starts reaches past its line to the layout's edges.
		line.rewind()
		line.addRect(layout.getLineLeft(index), layout.getLineTop(index).toFloat(), layout.getLineRight(index), layout.getLineBottom(index).toFloat(), Path.Direction.CW)
		part.op(line, Path.Op.INTERSECT)
		part.computeBounds(partBounds, true)
		return !partBounds.isEmpty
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
	before?.find { it.fill?.brush == run.brush && it.shadows == run.shadows }?.also(before::remove)
		?: PaintedRun(view, animatedImages, run.brush, run.shadows).also { if (view.isAttachedToWindow) it.fill?.loaded?.attach() }

// What the letters of a text, or of a part of one, are filled with.
internal class LetterFill(view: View, animatedImages: AnimatedImages, val brush: Brush) {
	private val density = view.resources.displayMetrics.density
	private val shading = (brush as? Brush.Image)?.let { ImageShading(it.image) }
	private val own = brush.area?.let { RectF(it.x * density, it.y * density, (it.x + it.width) * density, (it.y + it.height) * density) }
	private val filled = RectF()
	private var gradient: Shader? = null

	val loaded = (brush as? Brush.Image)?.takeIf { it.source.isNotEmpty() }?.let {
		LoadedImage(view, animatedImages, it.source, Size.ORIGINAL, software = true) { _, drawable ->
			drawable.callback = view
			// A paint's alpha is the opacity of the text's color, which its parts have others of.
			drawable.alpha = (255 * it.image.opacity.coerceIn(0f, 1f)).roundToInt()
			view.invalidate()
		}
	}

	// What fills the brush's own box, in px from the text's top left, or `box` if it has none, or null where the letters
	// are drawn in their color. It is the same shader until what it fills changes, which an EditText keeps in the text it
	// drew.
	fun shader(box: RectF): Shader? {
		val fills = own ?: box
		if (shading != null) {
			val drawable = loaded?.drawable ?: return null
			return shading.shader(drawable, fills.left, fills.top, fills.width(), fills.height(), 1f, density)
		}
		if (fills != filled) {
			filled.set(fills)
			gradient = shader(brush, fills.left, fills.top, fills.width(), fills.height())
		}
		return gradient
	}
}
