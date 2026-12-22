package io.github.namecallfilter.gpui

import android.graphics.Path
import android.graphics.RectF
import kotlin.math.PI
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// A dash is twice as long as its border is wide, and is with the gap after it a period of three times that width.
private const val DASH = 2f / 3f
private const val PERIOD = 3f

// A thinner border has the dashes of one this wide, so that one that grows from nothing hasn't thousands of them.
private const val MIN_WIDTH = 0.25f

// Adds the dashes of the border of a `width` by `height` box, whose edges are as wide as `widths` and whose corners have
// the radii `corners`, two for each, as GPUI's shader places them: along each edge from corner to corner, or clockwise
// around the whole box from the end of its top left corner if any corner is round.
internal fun Path.addDashes(width: Float, height: Float, corners: FloatArray, widths: FloatArray) {
	// How many periods there are in a pixel along each edge.
	val speeds = FloatArray(4) { if (widths[it] > 0f) 1 / (PERIOD * max(widths[it], MIN_WIDTH)) else 0f }
	if (corners.all { it == 0f }) {
		for (edge in Box.TOP..Box.LEFT) {
			val speed = speeds[edge]
			if (speed == 0f) continue
			val length = if (edge == Box.TOP || edge == Box.BOTTOM) width else height
			forEachDash(length * speed, fromEndToEnd = true) { from, to -> addStrip(width, height, widths, edge, from / speed, to / speed) }
		}
		return
	}
	// Each edge with the corner after it, clockwise, and how many periods each is long.
	val lengths = FloatArray(8)
	for (edge in Box.TOP..Box.LEFT) {
		val next = (edge + 1) % 4
		val straight = (if (edge == Box.TOP || edge == Box.BOTTOM) width else height) - corners[2 * edge] - corners[2 * next]
		lengths[2 * edge] = straight * speeds[edge]
		lengths[2 * edge + 1] = corners[2 * next] * (PI / 2).toFloat() * cornerSpeed(speeds[edge], speeds[next])
	}
	forEachDash(lengths.sum(), fromEndToEnd = false) { from, to ->
		var start = 0f
		for (part in lengths.indices) {
			val length = lengths[part]
			val partFrom = max(from - start, 0f)
			val partTo = min(to - start, length)
			start += length
			if (partTo <= partFrom) continue
			val edge = part / 2
			if (part % 2 == 0) {
				val corner = corners[2 * edge]
				addStrip(width, height, widths, edge, corner + partFrom / speeds[edge], corner + partTo / speeds[edge])
			} else {
				addArc(width, height, corners, widths, (edge + 1) % 4, partFrom / length, partTo / length)
			}
		}
	}
}

// The dashes of a corner are as long as those of the wider of its edges.
private fun cornerSpeed(before: Float, after: Float): Float = when {
	before == 0f -> after
	after == 0f -> before
	else -> min(before, after)
}

// Calls `dash` with where each dash of a line that is `length` periods long starts and ends, with the gaps made longer to
// fit a whole number of periods, or shorter to have a dash at both ends of a short edge. A line too short for that is one
// dash.
internal inline fun forEachDash(length: Float, fromEndToEnd: Boolean, dash: (from: Float, to: Float) -> Unit) {
	val starts = if (fromEndToEnd) length - DASH else length
	val period = when {
		starts >= 1f -> starts / floor(starts)
		fromEndToEnd && starts > DASH -> starts
		else -> {
			if (length > 0f) dash(0f, length)
			return
		}
	}
	val count = (starts / period).roundToInt() + if (fromEndToEnd) 1 else 0
	for (index in 0 until count) dash(index * period, index * period + DASH)
}

// The border from `from` to `to` px along an edge, clockwise, no further than to the other side of the box.
private fun Path.addStrip(width: Float, height: Float, widths: FloatArray, edge: Int, from: Float, to: Float) = when (edge) {
	Box.TOP -> addRect(from, 0f, to, min(widths[edge], height), Path.Direction.CW)
	Box.RIGHT -> addRect(max(width - widths[edge], 0f), from, width, to, Path.Direction.CW)
	Box.BOTTOM -> addRect(width - to, max(height - widths[edge], 0f), width - from, height, Path.Direction.CW)
	else -> addRect(0f, height - to, min(widths[edge], width), height - from, Path.Direction.CW)
}

// The border from the fraction `from` to the fraction `to` of the way round a corner, clockwise.
private fun Path.addArc(width: Float, height: Float, corners: FloatArray, widths: FloatArray, corner: Int, from: Float, to: Float) {
	val radius = corners[2 * corner]
	val left = corner == Box.TOP_LEFT || corner == Box.BOTTOM_LEFT
	val top = corner == Box.TOP_LEFT || corner == Box.TOP_RIGHT
	val x = if (left) radius else width - radius
	val y = if (top) radius else height - radius
	val innerX = max(radius - widths[if (left) Box.LEFT else Box.RIGHT], 0f)
	val innerY = max(radius - widths[if (top) Box.TOP else Box.BOTTOM], 0f)
	val start = 90f * (corner - Box.BOTTOM_RIGHT)
	arcTo(RectF(x - radius, y - radius, x + radius, y + radius), start + 90f * from, 90f * (to - from), true)
	arcTo(RectF(x - innerX, y - innerY, x + innerX, y + innerY), start + 90f * to, 90f * (from - to), false)
	close()
}
