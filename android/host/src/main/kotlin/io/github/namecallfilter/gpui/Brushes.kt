package io.github.namecallfilter.gpui

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.ComposeShader
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.PorterDuff
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.SweepGradient
import android.graphics.drawable.Animatable
import android.graphics.drawable.AnimatedImageDrawable
import android.graphics.drawable.Drawable
import android.os.SystemClock
import android.view.View
import coil3.size.ScaleDrawable
import coil3.size.Size
import java.nio.ByteBuffer
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sign
import kotlin.math.sqrt

// What a run's letters or a canvas's path are filled with, as the wire has it, with colors as 0xRRGGBBAA.
internal sealed interface Brush {
	data class Solid(val color: Int) : Brush

	data class Linear(val angle: Float, val gradient: BrushGradient) : Brush

	data class Radial(val circle: Wire.BrushCircle, val gradient: BrushGradient) : Brush

	data class LinearBetween(val line: Wire.BrushLine, val gradient: BrushGradient) : Brush

	data class Sweep(val sweep: Wire.BrushSweep, val gradient: BrushGradient) : Brush

	data class Image(val image: Wire.BrushImage, val source: String, val area: Wire.BrushArea?) : Brush

	data class Pattern(val pattern: Wire.BrushPattern, val area: Wire.BrushArea?) : Brush
}

// What a gradient goes through, tiled as the `Wire.TileMode` `tile` says, over its own area or, if that is null, the box
// of what it is drawn in. `offsets` is how far past its place each stop is, in dp, or empty if each is at its place.
internal data class BrushGradient(
	val tile: Int,
	val stops: List<Wire.ColorStop>,
	val offsets: List<Float>,
	val area: Wire.BrushArea?,
)

// The stops of a gradient, with [offsets] in the units of the box that it fills, or none.
internal class GradientStops(val positions: FloatArray, val offsets: FloatArray, val colors: IntArray) {
	constructor(gradient: BrushGradient, scale: Float) : this(
		FloatArray(gradient.stops.size) { gradient.stops[it].at },
		FloatArray(gradient.offsets.size) { gradient.offsets[it] * scale },
		IntArray(gradient.stops.size) { argb(gradient.stops[it].color) },
	)

	// Where each stop is along a gradient that is `length` long.
	fun along(length: Float): FloatArray =
		if (offsets.isEmpty()) positions else FloatArray(positions.size) { positions[it] + offsets[it] / length }
}

// The brush's own box, which it fills in the place of the box of what it is drawn in.
internal val Brush.area: Wire.BrushArea?
	get() = when (this) {
		is Brush.Solid -> null
		is Brush.Linear -> gradient.area
		is Brush.Radial -> gradient.area
		is Brush.LinearBetween -> gradient.area
		is Brush.Sweep -> gradient.area
		is Brush.Image -> area
		is Brush.Pattern -> area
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

	var kind = buffer.get().toInt()
	val offsets = if (kind == Wire.BrushKind.OFFSETS) {
		List(buffer.getInt()) { number() }.also { kind = buffer.get().toInt() }
	} else {
		emptyList()
	}

	fun gradient(): BrushGradient {
		val tile = buffer.get().toInt()
		val stops = List(buffer.getInt()) { Wire.ColorStop(number(), color()) }
		return BrushGradient(tile, stops, offsets, area())
	}

	return when (kind) {
		Wire.BrushKind.SOLID -> Brush.Solid(color())
		Wire.BrushKind.LINEAR -> Brush.Linear(number(), gradient())
		Wire.BrushKind.RADIAL -> {
			places?.struct(buffer.position(), Wire.Fields.BRUSH_CIRCLE)
			Brush.Radial(Wire.readBrushCircle(buffer), gradient())
		}
		Wire.BrushKind.LINEAR_BETWEEN -> {
			places?.struct(buffer.position(), Wire.Fields.BRUSH_LINE)
			Brush.LinearBetween(Wire.readBrushLine(buffer), gradient())
		}
		Wire.BrushKind.SWEEP -> {
			places?.struct(buffer.position(), Wire.Fields.BRUSH_SWEEP)
			Brush.Sweep(Wire.readBrushSweep(buffer), gradient())
		}
		Wire.BrushKind.IMAGE -> {
			places?.struct(buffer.position(), Wire.Fields.BRUSH_IMAGE)
			val image = Wire.readBrushImage(buffer)
			Brush.Image(image, Wire.readString(buffer), area())
		}
		Wire.BrushKind.PATTERN -> {
			places?.struct(buffer.position(), Wire.Fields.BRUSH_PATTERN)
			Brush.Pattern(Wire.readBrushPattern(buffer), area())
		}
		else -> throw IllegalArgumentException("unknown brush $kind")
	}
}

// What fills the box at (`left`, `top`), `width` by `height`, with a gradient or a pattern brush, in the coordinates the
// box is in, `density` of them to a dp, or null for another brush.
internal fun shader(brush: Brush, left: Float, top: Float, width: Float, height: Float, density: Float): Shader? = when (brush) {
	is Brush.Linear -> boxed(left, top, width, height) { w, h ->
		linearShader(brush.angle, brush.gradient.tile, GradientStops(brush.gradient, density), w, h)
	}
	is Brush.Radial -> boxed(left, top, width, height) { w, h ->
		val circle = brush.circle
		val stops = GradientStops(brush.gradient, density)
		radialShader(circle.centerX, circle.centerY, circle.radius, circle.shape, circle.size, brush.gradient.tile, stops, w, h)
	}
	is Brush.LinearBetween -> boxed(left, top, width, height) { w, h ->
		val line = brush.line
		val stops = GradientStops(brush.gradient, density)
		lineShader(line.startX * w, line.startY * h, line.endX * w, line.endY * h, brush.gradient.tile, stops)
	}
	is Brush.Sweep -> boxed(left, top, width, height) { w, h ->
		val sweep = brush.sweep
		sweepShader(sweep.centerX * w, sweep.centerY * h, sweep.startAngle, brush.gradient.tile, GradientStops(brush.gradient, density))
	}
	is Brush.Pattern -> boxed(left, top, width, height) { _, _ ->
		val pattern = brush.pattern
		patternShader(pattern.shape, argb(pattern.color), pattern.size * density, pattern.gap * density, pixel = 1f)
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

internal fun linearShader(angle: Float, tile: Int, stops: GradientStops, width: Float, height: Float): Shader {
	val (startX, startY, endX, endY) = gradientLine(angle, width, height)
	return lineShader(startX, startY, endX, endY, tile, stops)
}

// A pattern of the `Wire.PatternShape` `shape` from the origin, where a pixel is `pixel` wide, or null if it repeats
// nothing.
internal fun patternShader(shape: Int, color: Int, size: Float, gap: Float, pixel: Float): Shader? {
	if (shape == Wire.PatternShape.SLASH) {
		// A stripe is in the middle of each line where x + y is a multiple of the period, which is one repeat of a
		// gradient to (half the period, half the period). It fades out over a pixel across its edge.
		val period = size + gap
		if (period <= 0f) return null
		val edge = size / period / 2
		val fade = pixel / sqrt(2f) / period
		val from = (edge - fade).coerceIn(0f, 0.5f)
		val to = (edge + fade).coerceIn(0f, 0.5f)
		val colors = floatArrayOf(0f, from, to, to, from, 0f).map { at ->
			val shown = ((edge + fade - at) / (2 * fade)).coerceIn(0f, 1f)
			color and 0xffffff or ((color ushr 24) * shown).roundToInt().shl(24)
		}
		return LinearGradient(
			0f, 0f, period / 2, period / 2, colors.toIntArray(), floatArrayOf(0f, from, to, 1 - to, 1 - from, 1f), Shader.TileMode.REPEAT,
		)
	}
	if (size <= 0f) return null
	val opaque = color or 0xff.shl(24)
	val columns = stripes(2 * size, 0f, opaque)
	val rows = stripes(0f, 2 * size, opaque)
	val solid = LinearGradient(0f, 0f, 1f, 0f, color, color, Shader.TileMode.CLAMP)
	return ComposeShader(ComposeShader(columns, rows, PorterDuff.Mode.XOR), solid, PorterDuff.Mode.SRC_IN)
}

// Clear for the first half of each repeat of the line from the origin to (`x`, `y`), and `color` for the second.
private fun stripes(x: Float, y: Float, color: Int) =
	LinearGradient(0f, 0f, x, y, intArrayOf(0, 0, color, color), floatArrayOf(0f, 0.5f, 0.5f, 1f), Shader.TileMode.REPEAT)

// The gradient along the line from (`startX`, `startY`) at 0 to (`endX`, `endY`) at 1, or its last stop's color if the
// line has no length. Skia pins stops to 0..1 and starts a repeat at the line's start, so the line is cut to the first
// and last stops.
internal fun lineShader(startX: Float, startY: Float, endX: Float, endY: Float, tile: Int, stops: GradientStops): Shader {
	val dx = endX - startX
	val dy = endY - startY
	val colors = stops.colors
	if (dx == 0f && dy == 0f) return LinearGradient(0f, 0f, 1f, 0f, colors.last(), colors.last(), Shader.TileMode.CLAMP)
	val positions = inOrder(stops.along(hypot(dx, dy)))
	val first = positions.first()
	val last = positions.last()
	val span = last - first
	val (from, to) = if (span > 0f) first to last else 0f to 1f
	val (along, shown) = clearPast(tile, along(positions, first, span), colors)
	return LinearGradient(startX + dx * from, startY + dy * from, startX + dx * to, startY + dy * to, shown, along, tileMode(tile, span))
}

// A circle or an ellipse of no radius has its last stop's color, as CSS's radial gradients do. Skia starts a repeat at
// the circle's center, so the stops are turned to start a repeat there.
internal fun radialShader(
	centerX: Float,
	centerY: Float,
	radius: Float,
	shape: Int,
	size: Int,
	tile: Int,
	stops: GradientStops,
	width: Float,
	height: Float,
): Shader? {
	val colors = stops.colors
	val (rx, ry) = radialRadii(width, height, centerX, centerY, radius, shape, size)
	val cx = width * centerX
	val cy = height * centerY
	if (!rx.isFinite() || !ry.isFinite() || !cx.isFinite() || !cy.isFinite()) return null
	if (rx <= 0f || ry <= 0f) return LinearGradient(0f, 0f, 1f, 0f, colors.last(), colors.last(), Shader.TileMode.CLAMP)
	val positions = inOrder(stops.along(rx))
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

// The gradient round (`centerX`, `centerY`), clockwise from `startAngle` degrees clockwise from up.
internal fun sweepShader(centerX: Float, centerY: Float, startAngle: Float, tile: Int, stops: GradientStops): Shader {
	val (at, shown) = sweepStops(tile, stops.positions, stops.colors)
	return SweepGradient(centerX, centerY, shown, at).apply {
		// A SweepGradient starts at 3 o'clock.
		setLocalMatrix(Matrix().apply { setRotate(startAngle - 90f, centerX, centerY) })
	}
}

// The stops of a sweep from 0 to 1 round its turn, which a SweepGradient has no tile mode for: the stops from the first
// to the last repeated or mirrored as many times as the turn takes, or once with the end colors held or clear past them.
internal fun sweepStops(tile: Int, stops: FloatArray, colors: IntArray): Pair<FloatArray, IntArray> {
	val positions = inOrder(stops)
	val first = positions.first()
	val span = positions.last() - first
	if (span <= 0f || (tile != Wire.TileMode.REPEAT && tile != Wire.TileMode.MIRROR)) {
		val (at, shown) = clearPast(tile, positions, colors)
		return cutToTurn(at.asList(), shown.asList())
	}
	val at = ArrayList<Float>()
	val shown = ArrayList<Int>()
	val period = maxOf(span, 1f / MAX_SWEEP_REPEATS)
	for (repeat in floor(-first / period).toInt()..floor((1 - first) / period).toInt()) {
		val start = first + repeat * period
		val back = tile == Wire.TileMode.MIRROR && repeat % 2 != 0
		for (index in positions.indices) {
			val stop = if (back) positions.size - 1 - index else index
			val along = (positions[stop] - first) / span * period
			at.add(start + if (back) period - along else along)
			shown.add(colors[stop])
		}
	}
	// A repeat's first stop can be rounded to before the last stop of the repeat before it.
	return cutToTurn(inOrder(at.toFloatArray()).asList(), shown)
}

// Past this many repeats in a turn, a repeat is drawn longer.
private const val MAX_SWEEP_REPEATS = 256

// The stops `at` and `colors` between 0 and 1, with the colors that they have at 0 and at 1.
private fun cutToTurn(at: List<Float>, colors: List<Int>): Pair<FloatArray, IntArray> {
	fun between(from: Int, to: Int, place: Float) = mix(colors[from], colors[to], (place - at[from]) / (at[to] - at[from]))
	val after = at.indexOfFirst { it > 0f }
	val start = when (after) {
		-1 -> colors.last()
		0 -> colors.first()
		else -> between(after - 1, after, 0f)
	}
	val before = at.indexOfLast { it < 1f }
	val end = when (before) {
		-1 -> colors.first()
		at.size - 1 -> colors.last()
		else -> between(before, before + 1, 1f)
	}
	val inside = at.indices.filter { at[it] > 0f && at[it] < 1f }
	val positions = floatArrayOf(0f) + FloatArray(inside.size) { at[inside[it]] } + 1f
	return positions to (intArrayOf(start) + IntArray(inside.size) { colors[inside[it]] } + end)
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

// What a brush fills the letters of a text or of a part of one with, or a node's box or its border. `redraw` is told when
// its image has another frame.
internal class BrushFill(
	val brush: Brush,
	private val view: View,
	animatedImages: AnimatedImages,
	redraw: Drawable.Callback = view,
) : View.OnAttachStateChangeListener {
	private val density = view.resources.displayMetrics.density
	private val shading = (brush as? Brush.Image)?.let { ImageShading(it.image) }
	private val own = brush.area?.let { RectF(it.x * density, it.y * density, (it.x + it.width) * density, (it.y + it.height) * density) }
	private val filled = RectF()
	private var gradient: Shader? = null

	val loaded = (brush as? Brush.Image)?.takeIf { it.source.isNotEmpty() }?.let {
		LoadedImage(view, animatedImages, it.source, Size.ORIGINAL, software = true) { _, drawable ->
			drawable.callback = redraw
			// A paint's alpha is the opacity of the text's color, which its parts have others of.
			drawable.alpha = (255 * it.image.opacity.coerceIn(0f, 1f)).roundToInt()
			// The drawable has no bounds to invalidate until it is drawn.
			view.invalidate()
		}
	}

	// Loads the image whenever the view is attached until `unload`, for a box: a list that drops a row's view hides no
	// drawable of it.
	fun load() {
		val loaded = loaded ?: return
		view.addOnAttachStateChangeListener(this)
		if (view.isAttachedToWindow) loaded.attach()
	}

	fun unload() {
		view.removeOnAttachStateChangeListener(this)
		loaded?.detach()
	}

	override fun onViewAttachedToWindow(view: View) {
		loaded?.attach()
	}

	override fun onViewDetachedFromWindow(view: View) {
		loaded?.detach()
	}

	// What fills the brush's own box, in px from the top left of what it is in, or `box` if it has none, or null while its
	// image is not loaded and for a solid brush. It is the same shader until what it fills changes, which an EditText keeps
	// in the text it drew.
	fun shader(box: RectF): Shader? {
		val fills = own ?: box
		if (shading != null) {
			val drawable = loaded?.drawable ?: return null
			return shading.shader(drawable, fills.left, fills.top, fills.width(), fills.height(), 1f, density)
		}
		if (fills != filled) {
			filled.set(fills)
			gradient = shader(brush, fills.left, fills.top, fills.width(), fills.height(), density)
		}
		return gradient
	}
}

// What fills a box with an image brush's image, fitted to the box and tiled as the brush says. It draws the image into a
// frame of its own, again whenever the image or the box's size changes, or the image is animated.
internal class ImageShading(private val image: Wire.BrushImage) {
	// A decal is clamped to a clear edge around the frame, which Android 10's bitmaps have no tile mode for.
	private val margin = if (image.tile == Wire.TileMode.DECAL) 1 else 0
	private val mode = when (image.tile) {
		Wire.TileMode.REPEAT -> Shader.TileMode.REPEAT
		Wire.TileMode.MIRROR -> Shader.TileMode.MIRROR
		else -> Shader.TileMode.CLAMP
	}
	private var frame: Bitmap? = null
	private var framed = false
	private val framing = Canvas()
	private val placement = Matrix()

	// The fitted image, in px of the box from its top left.
	private val placed = RectF()
	private val local = Matrix()
	private var drawn: Drawable? = null
	private var drawnWidth = 0f
	private var drawnHeight = 0f
	private val drawnLocal = Matrix()
	private var shader: Shader? = null

	// Fills the box at (`left`, `top`), `width` by `height`, in coordinates `scale` px each, with `drawable`, whose natural
	// size is `density` px to its px. A negative width or height mirrors it in the box, and no width or height has it fill
	// nothing. The shader is a new one whenever it fills another place.
	fun shader(drawable: Drawable, left: Float, top: Float, width: Float, height: Float, scale: Float, density: Float): Shader? {
		if (width == 0f || height == 0f) return null
		val pixelWidth = abs(width) * scale
		val pixelHeight = abs(height) * scale
		if (drawable !== drawn || pixelWidth != drawnWidth || pixelHeight != drawnHeight) {
			drawn = drawable
			drawnWidth = pixelWidth
			drawnHeight = pixelHeight
			shader = null
			framed = frame(drawable, pixelWidth, pixelHeight, density)
		} else if (framed && drawable is Animatable) {
			place(drawable, image.fit, pixelWidth, pixelHeight, density, fromRight = false, placement)
			paint(drawable)
		}
		val frame = frame?.takeIf { framed } ?: return null
		local.setTranslate(-margin.toFloat(), -margin.toFloat())
		local.postScale(placed.width() / (frame.width - 2 * margin), placed.height() / (frame.height - 2 * margin))
		local.postTranslate(placed.left, placed.top)
		local.postScale(sign(width) / scale, sign(height) / scale)
		local.postTranslate(left, top)
		if (shader == null || local != drawnLocal) {
			shader = BitmapShader(frame, mode, mode).apply { setLocalMatrix(local) }
			drawnLocal.set(local)
		}
		return shader
	}

	// Draws the fitted image into a frame of whole pixels, at most MAX_FRAME_PIXELS of them, which the shader stretches back
	// over it, or returns false if it has no size.
	private fun frame(drawable: Drawable, width: Float, height: Float, density: Float): Boolean {
		place(drawable, image.fit, width, height, density, fromRight = false, placement)
		placed.set(drawable.bounds)
		placement.mapRect(placed)
		if (placed.isEmpty) return false
		val shrink = min(1f, sqrt(MAX_FRAME_PIXELS / (placed.width() * placed.height())))
		// An area past Float.MAX_VALUE has a shrink of 0.
		val frameWidth = ceil(placed.width() * shrink).toInt().coerceAtLeast(1) + 2 * margin
		val frameHeight = ceil(placed.height() * shrink).toInt().coerceAtLeast(1) + 2 * margin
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
		framing.scale((frame.width - 2 * margin) / placed.width(), (frame.height - 2 * margin) / placed.height())
		framing.translate(-placed.left, -placed.top)
		framing.concat(placement)
		play(drawable)
		framing.restoreToCount(saved)
	}

	// A software canvas has no render thread to play an AnimatedImageDrawable, which schedules its own redraw each time it is
	// drawn, by the whole milliseconds left until its next frame. With less than one left it schedules none, and would stand
	// still from then on.
	private fun play(drawable: Drawable) {
		val image = if (drawable is ScaleDrawable) drawable.child else drawable
		val redraw = drawable.callback
		if (image !is AnimatedImageDrawable || redraw == null) return drawable.draw(framing)
		val scheduling = Scheduling(redraw)
		drawable.callback = scheduling
		drawable.draw(framing)
		drawable.callback = redraw
		if (image.isRunning && !scheduling.scheduled) drawable.scheduleSelf(drawable::invalidateSelf, SystemClock.uptimeMillis() + 1)
	}

	private class Scheduling(private val redraw: Drawable.Callback) : Drawable.Callback by redraw {
		var scheduled = false
			private set

		override fun scheduleDrawable(who: Drawable, what: Runnable, whenMillis: Long) {
			scheduled = true
			redraw.scheduleDrawable(who, what, whenMillis)
		}
	}

	private companion object {
		// 16 MB of ARGB_8888, past which a frame holds the image at a lower resolution.
		const val MAX_FRAME_PIXELS = 4_000_000f
	}
}
