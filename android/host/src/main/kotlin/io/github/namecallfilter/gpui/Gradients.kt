package io.github.namecallfilter.gpui

import android.graphics.LinearGradient
import android.graphics.RadialGradient
import android.graphics.Shader
import kotlin.math.abs
import kotlin.math.cos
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
private fun radialGradient(x: Float, y: Float, radius: Float, colors: IntArray, positions: FloatArray): Shader {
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

// Mixes the colors multiplied by their alphas, as Android's gradients mix theirs.
internal fun mix(from: Int, to: Int, fraction: Float): Int {
	val fromAlpha = (from ushr 24) * (1 - fraction)
	val toAlpha = (to ushr 24) * fraction
	val alpha = fromAlpha + toAlpha
	if (alpha == 0f) return 0
	return (0 until 24 step 8).fold(alpha.roundToInt() shl 24) { mixed, shift ->
		val start = from ushr shift and 0xff
		val end = to ushr shift and 0xff
		mixed or (((start * fromAlpha + end * toAlpha) / alpha).roundToInt() shl shift)
	}
}
