package io.github.namecallfilter.gpui

import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

internal fun shader(gradient: Wire.Gradient, width: Float, height: Float): Shader {
	val startColor = argb(gradient.startColor)
	val endColor = argb(gradient.endColor)
	if (gradient.kind == Wire.GradientKind.RADIAL) {
		val radius = min(width, height) * gradient.radius
		return radialGradient(width * gradient.centerX, height * gradient.centerY, radius, startColor, endColor, gradient.start, gradient.end)
	}
	val (startX, startY, endX, endY) = gradientLine(gradient.angle, width, height)
	val colors = intArrayOf(startColor, endColor)
	return LinearGradient(startX, startY, endX, endY, colors, floatArrayOf(gradient.start, gradient.end), Shader.TileMode.CLAMP)
}

// RadialGradient throws on radius <= 0; substitute a constant endColor shader.
internal fun radialGradient(x: Float, y: Float, radius: Float, startColor: Int, endColor: Int, start: Float, end: Float): Shader {
	val colors = intArrayOf(if (radius > 0f) startColor else endColor, endColor)
	return RadialGradient(x, y, if (radius > 0f) radius else 1f, colors, floatArrayOf(start, end), Shader.TileMode.CLAMP)
}

internal fun gradientLine(angle: Float, width: Float, height: Float): FloatArray {
	// CSS/GPUI angles: 0 deg points up, increasing clockwise.
	val radians = Math.toRadians(angle % 360.0 - 90.0).toFloat()
	var x = cos(radians)
	var y = sin(radians)
	if (width > height) y *= height / width else x *= width / height
	val span = (if (abs(x) > abs(y)) width else height) / hypot(x, y)
	x *= span
	y *= span
	return floatArrayOf((width - x) / 2, (height - y) / 2, (width + x) / 2, (height + y) / 2)
}

// Skia pins stops to 0..1 and starts a repeat at the line's start or the circle's center, so a line is cut to the
// first and last stops, and the stops of a circle are turned to start a repeat at its center.
internal fun shader(paint: Wire.TextPaint, bounds: RectF): Shader? {
	if (bounds.isEmpty) return null
	val stops = paint.stops
	val first = stops.first().at
	val last = stops.last().at
	val span = last - first
	val repeat = paint.repeat && span > 0f
	val tile = if (repeat) Shader.TileMode.REPEAT else Shader.TileMode.CLAMP
	val colors = IntArray(stops.size) { argb(stops[it].color) }
	val along = FloatArray(stops.size) { if (span > 0f) (stops[it].at - first) / span else stops[it].at }
	val shader = if (paint.kind == Wire.TextPaintKind.RADIAL) {
		val radius = min(bounds.width(), bounds.height()) * paint.radius
		if (radius <= 0f) return null
		val x = bounds.width() * paint.centerX
		val y = bounds.height() * paint.centerY
		if (repeat) {
			val phase = -first / span
			val (positions, phasedColors) = phased(along, colors, phase - floor(phase))
			RadialGradient(x, y, radius * span, phasedColors, positions, tile)
		} else {
			val outer = if (last > 0f) last else 1f
			RadialGradient(x, y, radius * outer, colors, FloatArray(stops.size) { stops[it].at / outer }, tile)
		}
	} else {
		val (startX, startY, endX, endY) = gradientLine(paint.angle, bounds.width(), bounds.height())
		val (from, to) = if (span > 0f) first to last else 0f to 1f
		val dx = endX - startX
		val dy = endY - startY
		LinearGradient(startX + dx * from, startY + dy * from, startX + dx * to, startY + dy * to, colors, along, tile)
	}
	shader.setLocalMatrix(Matrix().apply { setTranslate(bounds.left, bounds.top) })
	return shader
}

// The stops, from 0 to 1, of a repeat that starts `phase` of the way into the repeat of `positions`.
internal fun phased(positions: FloatArray, colors: IntArray, phase: Float): Pair<FloatArray, IntArray> {
	val next = positions.indexOfFirst { it >= phase }
	val edge = if (positions[next] == phase) {
		colors[next]
	} else {
		mix(colors[next - 1], colors[next], (phase - positions[next - 1]) / (positions[next] - positions[next - 1]))
	}
	val order = (next until positions.size) + (0 until next)
	val at = floatArrayOf(0f) + order.map { positions[it] - phase + if (it < next) 1f else 0f } + 1f
	return at to (intArrayOf(edge) + order.map { colors[it] } + edge)
}

private fun mix(from: Int, to: Int, fraction: Float): Int = (0 until 32 step 8).fold(0) { mixed, shift ->
	val start = from ushr shift and 0xff
	val end = to ushr shift and 0xff
	mixed or ((start + (end - start) * fraction).roundToInt() shl shift)
}
