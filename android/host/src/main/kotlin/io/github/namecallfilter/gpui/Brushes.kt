package io.github.namecallfilter.gpui

import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import java.nio.ByteBuffer
import kotlin.math.floor

// What a run's letters or a canvas's path are filled with, as the wire has it, with colors as 0xRRGGBBAA.
internal sealed interface Brush {
	data class Solid(val color: Int) : Brush

	data class Linear(val angle: Float, val gradient: Wire.BrushGradient) : Brush

	data class Radial(val circle: Wire.BrushCircle, val gradient: Wire.BrushGradient) : Brush

	data class Image(val source: String, val area: Wire.BrushArea?) : Brush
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
		Wire.BrushKind.IMAGE -> Brush.Image(Wire.readString(buffer), area())
		else -> throw IllegalArgumentException("unknown brush $kind")
	}
}

// What fills `box` with a gradient brush, in the coordinates `box` is in, or null for another brush.
internal fun shader(brush: Brush, box: RectF): Shader? = when (brush) {
	is Brush.Linear -> {
		val stops = brush.gradient.stops
		linearShader(brush.angle, brush.gradient.tile, positions(stops), colors(stops), box)
	}
	is Brush.Radial -> {
		val circle = brush.circle
		val stops = brush.gradient.stops
		val colors = colors(stops)
		radialShader(circle.centerX, circle.centerY, circle.radius, circle.shape, circle.size, brush.gradient.tile, positions(stops), colors, box)
	}
	is Brush.Solid, is Brush.Image -> null
}

internal fun positions(stops: List<Wire.ColorStop>) = FloatArray(stops.size) { stops[it].at }

internal fun colors(stops: List<Wire.ColorStop>) = IntArray(stops.size) { argb(stops[it].color) }

// Skia pins stops to 0..1 and starts a repeat at the line's start or the circle's center, so a line is cut to the
// first and last stops, and the stops of a radial gradient are turned to start a repeat at its center.
internal fun linearShader(angle: Float, tile: Int, stops: FloatArray, colors: IntArray, box: RectF): Shader? {
	if (box.isEmpty) return null
	val positions = inOrder(stops)
	val first = positions.first()
	val last = positions.last()
	val span = last - first
	val (startX, startY, endX, endY) = gradientLine(angle, box.width(), box.height())
	val (from, to) = if (span > 0f) first to last else 0f to 1f
	val dx = endX - startX
	val dy = endY - startY
	val along = along(positions, first, span)
	return LinearGradient(startX + dx * from, startY + dy * from, startX + dx * to, startY + dy * to, colors, along, tileMode(tile, span)).apply {
		setLocalMatrix(Matrix().apply { setTranslate(box.left, box.top) })
	}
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
	box: RectF,
): Shader? {
	if (box.isEmpty) return null
	val width = box.width()
	val height = box.height()
	val (rx, ry) = radialRadii(width, height, centerX, centerY, radius, shape, size)
	val cx = width * centerX
	val cy = height * centerY
	if (!rx.isFinite() || !ry.isFinite() || !cx.isFinite() || !cy.isFinite()) return null
	if (rx <= 0f || ry <= 0f) return LinearGradient(0f, 0f, 1f, 0f, colors.last(), colors.last(), Shader.TileMode.CLAMP)
	val positions = inOrder(stops)
	val first = positions.first()
	val last = positions.last()
	val span = last - first
	val mode = tileMode(tile, span)
	val shader = if (mode == Shader.TileMode.REPEAT) {
		val phase = -first / span
		val (phasedPositions, phasedColors) = phased(along(positions, first, span), colors, phase - floor(phase))
		RadialGradient(0f, 0f, span, phasedColors, phasedPositions, mode)
	} else {
		val outer = if (last > 0f) last else 1f
		RadialGradient(0f, 0f, outer, colors, FloatArray(positions.size) { positions[it] / outer }, mode)
	}
	shader.setLocalMatrix(
		Matrix().apply {
			setScale(rx, ry)
			postTranslate(box.left + cx, box.top + cy)
		},
	)
	return shader
}

// A stop before the one before it is where that one is.
private fun inOrder(stops: FloatArray) = stops.copyOf().also { for (i in 1 until it.size) it[i] = maxOf(it[i], it[i - 1]) }

private fun along(positions: FloatArray, first: Float, span: Float) =
	FloatArray(positions.size) { if (span > 0f) (positions[it] - first) / span else positions[it] }

private fun tileMode(tile: Int, span: Float) =
	if (tile == Wire.TileMode.REPEAT && span > 0f) Shader.TileMode.REPEAT else Shader.TileMode.CLAMP
