package io.github.namecallfilter.gpui

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.drawable.Animatable
import android.graphics.drawable.Drawable
import java.nio.ByteBuffer
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sign
import kotlin.math.sqrt

// What a run's letters or a canvas's path are filled with, as the wire has it, with colors as 0xRRGGBBAA.
internal sealed interface Brush {
	data class Solid(val color: Int) : Brush

	data class Linear(val angle: Float, val gradient: Wire.BrushGradient) : Brush

	data class Radial(val circle: Wire.BrushCircle, val gradient: Wire.BrushGradient) : Brush

	data class Image(val image: Wire.BrushImage, val source: String, val area: Wire.BrushArea?) : Brush
}

// The brush's own box, which it fills in the place of the box of what it is drawn in.
internal val Brush.area: Wire.BrushArea?
	get() = when (this) {
		is Brush.Solid -> null
		is Brush.Linear -> gradient.area
		is Brush.Radial -> gradient.area
		is Brush.Image -> area
	}

// Reads a brush, and has `places` keep where each of its numbers and colors is, in the order it reads them.
internal fun readBrush(buffer: ByteBuffer, places: Places? = null): Brush {
	fun number(): Float {
		places?.number(buffer.position())
		return buffer.getFloat()
	}

	fun color(): Int {
		places?.color(buffer.position())
		return buffer.getInt()
	}

	fun area(): Wire.BrushArea? {
		if (buffer.get().toInt() == 0) return null
		places?.struct(buffer.position(), Wire.Fields.BRUSH_AREA)
		return Wire.readBrushArea(buffer)
	}

	fun gradient(): Wire.BrushGradient {
		val tile = buffer.get().toInt()
		val stops = List(buffer.getInt()) { Wire.ColorStop(number(), color()) }
		return Wire.BrushGradient(tile, stops, area())
	}

	return when (val kind = buffer.get().toInt()) {
		Wire.BrushKind.SOLID -> Brush.Solid(color())
		Wire.BrushKind.LINEAR -> Brush.Linear(number(), gradient())
		Wire.BrushKind.RADIAL -> {
			places?.struct(buffer.position(), Wire.Fields.BRUSH_CIRCLE)
			Brush.Radial(Wire.readBrushCircle(buffer), gradient())
		}
		Wire.BrushKind.IMAGE -> {
			places?.struct(buffer.position(), Wire.Fields.BRUSH_IMAGE)
			val image = Wire.readBrushImage(buffer)
			Brush.Image(image, Wire.readString(buffer), area())
		}
		else -> throw IllegalArgumentException("unknown brush $kind")
	}
}

// What fills the box at (`left`, `top`), `width` by `height`, with a gradient brush, in the coordinates the box is in, or
// null for another brush.
internal fun shader(brush: Brush, left: Float, top: Float, width: Float, height: Float): Shader? = when (brush) {
	is Brush.Linear -> boxed(left, top, width, height) { w, h ->
		val stops = brush.gradient.stops
		linearShader(brush.angle, brush.gradient.tile, positions(stops), colors(stops), w, h)
	}
	is Brush.Radial -> boxed(left, top, width, height) { w, h ->
		val circle = brush.circle
		val stops = brush.gradient.stops
		radialShader(circle.centerX, circle.centerY, circle.radius, circle.shape, circle.size, brush.gradient.tile, positions(stops), colors(stops), w, h)
	}
	is Brush.Solid, is Brush.Image -> null
}

// The shader that `build` makes for a box at the origin, as wide and as high as the box at (`left`, `top`), `width` by
// `height`, placed in that box. A negative width or height mirrors it in the box, and no width or height has it fill
// nothing.
internal inline fun boxed(left: Float, top: Float, width: Float, height: Float, build: (Float, Float) -> Shader?): Shader? {
	if (width == 0f || height == 0f) return null
	val shader = build(abs(width), abs(height)) ?: return null
	val placement = Matrix()
	shader.getLocalMatrix(placement)
	placement.postScale(sign(width), sign(height))
	placement.postTranslate(left, top)
	shader.setLocalMatrix(placement)
	return shader
}

internal fun positions(stops: List<Wire.ColorStop>) = FloatArray(stops.size) { stops[it].at }

internal fun colors(stops: List<Wire.ColorStop>) = IntArray(stops.size) { argb(stops[it].color) }

// Skia pins stops to 0..1 and starts a repeat at the line's start or the circle's center, so a line is cut to the
// first and last stops, and the stops of a radial gradient are turned to start a repeat at its center.
internal fun linearShader(angle: Float, tile: Int, stops: FloatArray, colors: IntArray, width: Float, height: Float): Shader {
	val positions = inOrder(stops)
	val first = positions.first()
	val last = positions.last()
	val span = last - first
	val (startX, startY, endX, endY) = gradientLine(angle, width, height)
	val (from, to) = if (span > 0f) first to last else 0f to 1f
	val dx = endX - startX
	val dy = endY - startY
	val (along, shown) = clearPast(tile, along(positions, first, span), colors)
	return LinearGradient(startX + dx * from, startY + dy * from, startX + dx * to, startY + dy * to, shown, along, tileMode(tile, span))
}

// A circle or an ellipse of no radius has its last stop's color, as CSS's radial gradients do.
internal fun radialShader(
	centerX: Float,
	centerY: Float,
	radius: Float,
	shape: Int,
	size: Int,
	tile: Int,
	stops: FloatArray,
	colors: IntArray,
	width: Float,
	height: Float,
): Shader? {
	val (rx, ry) = radialRadii(width, height, centerX, centerY, radius, shape, size)
	val cx = width * centerX
	val cy = height * centerY
	if (!rx.isFinite() || !ry.isFinite() || !cx.isFinite() || !cy.isFinite()) return null
	if (rx <= 0f || ry <= 0f) return LinearGradient(0f, 0f, 1f, 0f, colors.last(), colors.last(), Shader.TileMode.CLAMP)
	val positions = inOrder(stops)
	val first = positions.first()
	val last = positions.last()
	val span = last - first
	val shader = when (tileMode(tile, span)) {
		Shader.TileMode.REPEAT -> repeated(along(positions, first, span), colors, first, span)
		Shader.TileMode.MIRROR -> {
			val along = along(positions, first, span)
			val there = FloatArray(along.size) { along[it] / 2 }
			val back = FloatArray(along.size) { 1 - along[along.size - 1 - it] / 2 }
			repeated(there + back, colors + colors.reversedArray(), first, 2 * span)
		}
		else -> {
			val outer = if (last > 0f) last else 1f
			val (at, shown) = clearPast(tile, FloatArray(positions.size) { positions[it] / outer }, colors)
			RadialGradient(0f, 0f, outer, shown, at, Shader.TileMode.CLAMP)
		}
	}
	shader.setLocalMatrix(
		Matrix().apply {
			setScale(rx, ry)
			postTranslate(cx, cy)
		},
	)
	return shader
}

// A radial gradient that repeats `positions`, from 0 to 1 along a repeat `span` long that starts `first` out from its
// center.
private fun repeated(positions: FloatArray, colors: IntArray, first: Float, span: Float): Shader {
	val phase = -first / span
	val (phasedPositions, phasedColors) = phased(positions, colors, phase - floor(phase))
	return RadialGradient(0f, 0f, span, phasedColors, phasedPositions, Shader.TileMode.REPEAT)
}

// A stop before the one before it is where that one is.
private fun inOrder(stops: FloatArray) = stops.copyOf().also { for (i in 1 until it.size) it[i] = maxOf(it[i], it[i - 1]) }

private fun along(positions: FloatArray, first: Float, span: Float) =
	FloatArray(positions.size) { if (span > 0f) (positions[it] - first) / span else positions[it] }

// A decal is clear before the first stop and past the last, which Android 10's gradients have no tile mode for.
private fun clearPast(tile: Int, positions: FloatArray, colors: IntArray): Pair<FloatArray, IntArray> {
	if (tile != Wire.TileMode.DECAL) return positions to colors
	return floatArrayOf(positions.first()) + positions + positions.last() to intArrayOf(0) + colors + 0
}

private fun tileMode(tile: Int, span: Float) = when {
	span <= 0f -> Shader.TileMode.CLAMP
	tile == Wire.TileMode.REPEAT -> Shader.TileMode.REPEAT
	tile == Wire.TileMode.MIRROR -> Shader.TileMode.MIRROR
	else -> Shader.TileMode.CLAMP
}

// What fills a box with an image brush's image, fitted to the box and tiled as the brush says. It draws the image into a
// frame of its own, again whenever the image, the box's size or what can be seen of it changes, or the image is animated.
internal class ImageShading(private val image: Wire.BrushImage) {
	// A decal is clamped to a clear edge around the frame, which Android 10's bitmaps have no tile mode for.
	private val margin = if (image.tile == Wire.TileMode.DECAL) 1 else 0
	private val tiles = image.tile == Wire.TileMode.REPEAT || image.tile == Wire.TileMode.MIRROR
	private val mode = when (image.tile) {
		Wire.TileMode.REPEAT -> Shader.TileMode.REPEAT
		Wire.TileMode.MIRROR -> Shader.TileMode.MIRROR
		else -> Shader.TileMode.CLAMP
	}
	private var frame: Bitmap? = null
	private var framed = false
	private val framing = Canvas()
	private val placement = Matrix()
	private val placed = RectF()

	// The part of the fitted image that the frame holds, in px of the box from its top left: all of it if it tiles, or
	// else what can be seen of it, past which it is clamped or clear as it is past its own edges.
	private val shown = RectF()
	private val seen = RectF()
	private val local = Matrix()
	private var drawn: Drawable? = null
	private var drawnWidth = 0
	private var drawnHeight = 0
	private val drawnSeen = RectF()
	private val drawnLocal = Matrix()
	private var shader: Shader? = null

	// Fills the box at (`left`, `top`), `width` by `height`, in coordinates `scale` px each, of which `visible` can be seen,
	// with `drawable`, whose natural size is `density` px to its px. A negative width or height mirrors it in the box, and
	// no width or height has it fill nothing. The shader is a new one whenever it fills another place.
	fun shader(drawable: Drawable, left: Float, top: Float, width: Float, height: Float, scale: Float, density: Float, visible: RectF): Shader? {
		if (width == 0f || height == 0f) return null
		val pixelWidth = (abs(width) * scale).roundToInt().coerceAtLeast(1)
		val pixelHeight = (abs(height) * scale).roundToInt().coerceAtLeast(1)
		if (!tiles) {
			val across = sign(width) * scale
			val down = sign(height) * scale
			seen.set((visible.left - left) * across, (visible.top - top) * down, (visible.right - left) * across, (visible.bottom - top) * down)
			seen.sort()
			// A pixel at the edge of what can be seen keeps the image's color, not the clear edge of a decal's frame.
			seen.inset(-1f, -1f)
		}
		if (drawable !== drawn || pixelWidth != drawnWidth || pixelHeight != drawnHeight || (!tiles && seen != drawnSeen)) {
			drawn = drawable
			drawnWidth = pixelWidth
			drawnHeight = pixelHeight
			drawnSeen.set(seen)
			shader = null
			framed = frame(drawable, pixelWidth, pixelHeight, density)
		} else if (framed && drawable is Animatable) {
			place(drawable, image.fit, pixelWidth, pixelHeight, density, fromRight = false, placement)
			paint(drawable)
		}
		val frame = frame?.takeIf { framed } ?: return null
		local.setTranslate(-margin.toFloat(), -margin.toFloat())
		local.postScale(shown.width() / (frame.width - 2 * margin), shown.height() / (frame.height - 2 * margin))
		local.postTranslate(shown.left, shown.top)
		local.postScale(sign(width) / scale, sign(height) / scale)
		local.postTranslate(left, top)
		if (shader == null || local != drawnLocal) {
			shader = BitmapShader(frame, mode, mode).apply { setLocalMatrix(local) }
			drawnLocal.set(local)
		}
		return shader
	}

	// Draws the part of the fitted image that is shown into a frame of whole pixels, at most MAX_FRAME_PIXELS of them,
	// which the shader stretches back to it, or returns false if none of it is shown.
	private fun frame(drawable: Drawable, width: Int, height: Int, density: Float): Boolean {
		place(drawable, image.fit, width, height, density, fromRight = false, placement)
		placed.set(drawable.bounds)
		placement.mapRect(placed)
		shown.set(placed)
		if (!tiles && !shown.intersect(seen)) return false
		if (shown.isEmpty) return false
		val shrink = min(1f, sqrt(MAX_FRAME_PIXELS / (shown.width() * shown.height())))
		val frameWidth = ceil(shown.width() * shrink).toInt() + 2 * margin
		val frameHeight = ceil(shown.height() * shrink).toInt() + 2 * margin
		if (frame?.let { it.width == frameWidth && it.height == frameHeight } != true) {
			frame = Bitmap.createBitmap(frameWidth, frameHeight, Bitmap.Config.ARGB_8888).also(framing::setBitmap)
		}
		paint(drawable)
		return true
	}

	private fun paint(drawable: Drawable) {
		val frame = frame ?: return
		frame.eraseColor(0)
		val saved = framing.save()
		framing.translate(margin.toFloat(), margin.toFloat())
		framing.scale((frame.width - 2 * margin) / shown.width(), (frame.height - 2 * margin) / shown.height())
		framing.translate(-shown.left, -shown.top)
		framing.concat(placement)
		drawable.draw(framing)
		framing.restoreToCount(saved)
	}

	private companion object {
		// 16 MB of ARGB_8888, past which a frame holds the image at a lower resolution.
		const val MAX_FRAME_PIXELS = 4_000_000f
	}
}
