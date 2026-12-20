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
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

private const val SQRT_2 = 1.4142135f

internal fun shader(gradient: Wire.Gradient, width: Float, height: Float): Shader {
	val startColor = argb(gradient.startColor)
	val endColor = argb(gradient.endColor)
	if (gradient.kind == Wire.GradientKind.RADIAL) {
		val radius = min(width, height) * gradient.radius
		val colors = intArrayOf(startColor, endColor)
		return radialGradient(width * gradient.centerX, height * gradient.centerY, radius, colors, floatArrayOf(gradient.start, gradient.end))
	}
	val (startX, startY, endX, endY) = gradientLine(gradient.angle, width, height)
	val colors = intArrayOf(startColor, endColor)
	return LinearGradient(startX, startY, endX, endY, colors, floatArrayOf(gradient.start, gradient.end), Shader.TileMode.CLAMP)
}

// RadialGradient throws on radius <= 0; substitute a constant shader of the last color.
internal fun radialGradient(x: Float, y: Float, radius: Float, colors: IntArray, positions: FloatArray): Shader {
	val shown = if (radius > 0f) colors else IntArray(colors.size) { colors.last() }
	return RadialGradient(x, y, if (radius > 0f) radius else 1f, shown, positions, Shader.TileMode.CLAMP)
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

internal fun radialRadii(
	width: Float,
	height: Float,
	centerX: Float,
	centerY: Float,
	radius: Float,
	shape: Int,
	size: Int,
): FloatArray {
	val rx: Float
	val ry: Float
	if (size == Wire.RadialSize.FARTHEST_CORNER) {
		val cx = width * centerX
		val cy = height * centerY
		val dx = max(abs(cx), abs(width - cx))
		val dy = max(abs(cy), abs(height - cy))
		if (shape == Wire.RadialShape.ELLIPSE) {
			rx = dx * SQRT_2 * radius
			ry = dy * SQRT_2 * radius
		} else {
			val r = hypot(dx, dy) * radius
			rx = r
			ry = r
		}
	} else if (shape == Wire.RadialShape.ELLIPSE) {
		rx = width * radius
		ry = height * radius
	} else {
		val r = min(width, height) * radius
		rx = r
		ry = r
	}
	return floatArrayOf(rx, ry)
}

// Skia pins stops to 0..1 and starts a repeat at the line's start or the circle's center, so a line is cut to the
// first and last stops, and the stops of a radial gradient are turned to start a repeat at its center.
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
	if (paint.kind == Wire.TextPaintKind.RADIAL) {
		val width = bounds.width()
		val height = bounds.height()
		val (rx, ry) = radialRadii(width, height, paint.centerX, paint.centerY, paint.radius, paint.radialShape, paint.radialSize)
		val cx = width * paint.centerX
		val cy = height * paint.centerY
		if (!rx.isFinite() || !ry.isFinite() || rx <= 0f || ry <= 0f || !cx.isFinite() || !cy.isFinite()) return null
		val shader = if (repeat) {
			val phase = -first / span
			val (positions, phasedColors) = phased(along, colors, phase - floor(phase))
			RadialGradient(0f, 0f, span, phasedColors, positions, tile)
		} else {
			val outer = if (last > 0f) last else 1f
			RadialGradient(0f, 0f, outer, colors, FloatArray(stops.size) { stops[it].at / outer }, tile)
		}
		shader.setLocalMatrix(
			Matrix().apply {
				setScale(rx, ry)
				postTranslate(bounds.left + cx, bounds.top + cy)
			},
		)
		return shader
	}
	val (startX, startY, endX, endY) = gradientLine(paint.angle, bounds.width(), bounds.height())
	val (from, to) = if (span > 0f) first to last else 0f to 1f
	val dx = endX - startX
	val dy = endY - startY
	return LinearGradient(startX + dx * from, startY + dy * from, startX + dx * to, startY + dy * to, colors, along, tile).apply {
		setLocalMatrix(Matrix().apply { setTranslate(bounds.left, bounds.top) })
	}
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
