package io.github.namecallfilter.gpui

import android.graphics.Canvas
import android.graphics.Paint
import android.text.style.ReplacementSpan
import android.util.DisplayMetrics
import android.util.TypedValue
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// An inline image or one of its layers, in px. One without a width of its own has none until it is loaded.
internal open class Picture(val source: String, val ownWidth: Int?, val height: Int) {
	var width = ownWidth ?: 0

	// What it is drawn in.
	var box: InlineBox? = null

	// Draws the picture, which a text that is only measured has no need of.
	open fun draw(canvas: Canvas, left: Int, top: Int, background: Int?) = Unit
}

// The room that an inline image takes in a line of text, and what is drawn there. `picture` makes the image and then each
// of its layers.
internal class InlineBox(
	val image: Wire.InlineImage,
	private val rtl: Boolean,
	metrics: DisplayMetrics,
	picture: (source: String, width: Int?, height: Int) -> Picture,
) : ReplacementSpan() {
	// How many px a length of 1 is. Android makes a small length in sp grow by more than a large one, so all of the image
	// grows as its height does, and keeps its shape.
	private val unit =
		if (image.fontScaled && image.height > 0f) {
			TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, image.height, metrics) / image.height
		} else {
			metrics.density
		}
	private val first = picture(image.source, image.width?.let(::pixels), pixels(image.height))
	private val layers = image.stack?.layers?.map { layer ->
		Layer(layer, picture(layer.source, layer.width?.let(::pixels), pixels(layer.height)))
	}.orEmpty()
	private val fitted = image.stack?.fitted == true

	var width = 0
		private set
	var height = 0
		private set

	// Where the image is in the room.
	private var left = 0
	private var top = 0

	// The image that this overlay is drawn over, which draws it.
	var under: InlineBox? = null
	val overlays = ArrayList<InlineBox>()

	// Where the image is in a text that was drawn, which its layers are still to be drawn over.
	private var drawnLeft = 0
	private var drawnTop = 0
	private var drawn = false

	val hasLayers: Boolean get() = layers.isNotEmpty()

	init {
		fit()
		first.box = this
		for (layer in layers) layer.picture.box = this
	}

	private inner class Layer(private val layer: Wire.ImageLayer, val picture: Picture) {
		private val across = pixels(layer.offsetX)
		private val down = pixels(layer.offsetY)

		// From the left and the top of the image.
		val left: Int get() {
			val start = aligned(layer.across, first.width, picture.width) + across
			return if (rtl) first.width - picture.width - start else start
		}
		val top: Int get() = aligned(layer.down, first.height, picture.height) + down

		private fun aligned(by: Int, room: Int, size: Int): Int = when (by) {
			Wire.AnchorAlign.START -> 0
			Wire.AnchorAlign.CENTER -> (room - size) / 2
			Wire.AnchorAlign.END -> room - size
			else -> throw IllegalArgumentException("unknown alignment $by")
		}

		fun draw(canvas: Canvas, left: Int, top: Int) = picture.draw(canvas, left + this.left, top + this.top, layer.background)
	}

	private fun pixels(value: Float): Int = (value * unit).roundToInt()

	// Makes the room for the pictures as wide as they are now, and says whether that is another.
	fun fit(): Boolean {
		var from = 0
		var above = 0
		var to = first.width
		var below = first.height
		if (fitted) {
			for (layer in layers) {
				if (layer.picture.width == 0) continue
				from = min(from, layer.left)
				above = min(above, layer.top)
				to = max(to, layer.left + layer.picture.width)
				below = max(below, layer.top + layer.picture.height)
			}
		}
		if (left == -from && top == -above && width == to - from && height == below - above) return false
		left = -from
		top = -above
		width = to - from
		height = below - above
		return true
	}

	// Adds the width of each picture that has none of its own.
	fun addLoadedWidths(widths: MutableList<Int>) {
		if (first.ownWidth == null) widths.add(first.width)
		for (layer in layers) if (layer.picture.ownWidth == null) widths.add(layer.picture.width)
	}

	override fun getSize(paint: Paint, text: CharSequence?, start: Int, end: Int, metrics: Paint.FontMetricsInt?): Int =
		if (under == null) width else 0

	override fun draw(canvas: Canvas, text: CharSequence?, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint) {
		if (under != null) return
		drawnLeft = x.roundToInt() + left
		drawnTop = above(top, y, bottom) + this.top
		first.draw(canvas, drawnLeft, drawnTop, image.background)
		if (hasLayers) drawn = true else drawOverlays(canvas)
	}

	// Draws what is over the image, if the text that was just drawn shows it. It is over all of the text, as the next
	// letters and images would cover what hangs over the image's edge.
	fun drawLayers(canvas: Canvas) {
		if (!drawn) return
		drawn = false
		drawLayers(canvas, drawnLeft, drawnTop)
		drawOverlays(canvas)
	}

	private fun drawLayers(canvas: Canvas, left: Int, top: Int) {
		val waits = first.ownWidth == null && first.width == 0 && !fitted
		if (!waits) for (layer in layers) layer.draw(canvas, left, top)
	}

	private fun drawOverlays(canvas: Canvas) {
		for (overlay in overlays) {
			val left = drawnLeft + (first.width - overlay.first.width) / 2
			val top = drawnTop + (first.height - overlay.first.height) / 2
			overlay.first.draw(canvas, left, top, overlay.image.background)
			overlay.drawLayers(canvas, left, top)
		}
	}

	// The top of the room on a line from top to bottom whose baseline is at y.
	fun above(top: Int, y: Int, bottom: Int): Int = when (image.alignment) {
		Wire.InlineAlignment.TOP -> top
		Wire.InlineAlignment.BOTTOM -> bottom - height
		Wire.InlineAlignment.BASELINE -> max(top, y - height)
		else -> (top + bottom - height) / 2
	}
}
