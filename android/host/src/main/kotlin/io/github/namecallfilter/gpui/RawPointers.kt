package io.github.namecallfilter.gpui

import android.os.Build
import android.util.SparseIntArray
import android.view.MotionEvent

// Reports every pointer to the nodes that ask for them raw: a touch to the node under its first finger until it ends,
// and a hover or a scroll to the node under the pointer.
internal class RawPointers(private val host: Host) {
	interface Host {
		// The innermost node under (x, y) in the host's view that `wants`, out to one that occludes, or NO_NODE.
		fun nodeAt(x: Float, y: Float, wants: (node: Int) -> Boolean): Int

		// Keeps the views around `node` from taking the touch.
		fun claim(node: Int)

		// Turns the point at `at` in `values` from the host's view's pixels into dp from its start edge.
		fun toDp(values: FloatArray, at: Int)

		// Of what Bridge.nativeRawPointer takes.
		fun report(
			node: Int,
			action: Int,
			time: Long,
			pointer: Int,
			buttons: Int,
			meta: Int,
			scrollX: Float,
			scrollY: Float,
			ids: IntArray,
			values: FloatArray,
			history: LongArray,
		)
	}

	private val declared = SparseIntArray()
	private var touched = NO_NODE

	// Whether the touch is `touched`'s since a finger held still on it.
	private var held = false

	// Where the touch's pointers were last reported, for a cancel and a long press.
	private var lastIds = IntArray(0)
	private var lastValues = FloatArray(0)
	private var lastButtons = 0
	private var lastMeta = 0

	// When that was. Android can hand over an older sample after it: one that waited for its frame as the touch was held, or
	// that came after Android foretold where the touch would be in the last frame.
	private var lastTime = 0L

	fun declare(node: Int, mode: Int) {
		if (mode == Wire.RawPointer.OFF) declared.delete(node) else declared.put(node, mode)
		if (mode == Wire.RawPointer.OFF && touched == node) touched = NO_NODE
	}

	fun claims(node: Int) = declared[node] == Wire.RawPointer.CLAIM

	fun clear() {
		declared.clear()
		touched = NO_NODE
	}

	fun touch(event: MotionEvent) {
		val masked = event.actionMasked
		if (masked == MotionEvent.ACTION_DOWN) {
			touched = host.nodeAt(event.x, event.y, ::wants)
			held = false
			lastTime = 0L
		}
		val node = touched
		if (node == NO_NODE) return
		val action = when (masked) {
			MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> Wire.PointerAction.DOWN
			MotionEvent.ACTION_MOVE -> Wire.PointerAction.MOVE
			MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> Wire.PointerAction.UP
			// Android does not transform a cancel into the view's coordinates.
			MotionEvent.ACTION_CANCEL -> return cancelled(node)
			else -> return
		}
		if (masked == MotionEvent.ACTION_UP) touched = NO_NODE
		report(node, action, event, touches = true)
	}

	// Run once the views have had the touch's first finger, so the claim outlasts their reset for a new touch.
	fun wentDown(event: MotionEvent) {
		if (event.actionMasked == MotionEvent.ACTION_DOWN && touched != NO_NODE && claims(touched)) host.claim(touched)
	}

	fun waitsForHold(node: Int) = touched == node && declared[node] == Wire.RawPointer.CLAIM_AFTER_LONG_PRESS

	fun held(node: Int) {
		if (!waitsForHold(node)) return
		held = true
		reportLast(node, Wire.PointerAction.LONG_PRESS, lastButtons)
	}

	// A view around the touch's node took the touch from it.
	fun cancel() {
		val node = touched
		if (node != NO_NODE && !held && !claims(node)) cancelled(node)
	}

	private fun cancelled(node: Int) {
		touched = NO_NODE
		reportLast(node, Wire.PointerAction.CANCEL, buttons = 0)
	}

	private fun reportLast(node: Int, action: Int, buttons: Int) {
		lastTime = maxOf(lastTime, System.nanoTime())
		host.report(node, action, lastTime, lastIds[0], buttons, lastMeta, 0f, 0f, lastIds, lastValues, NO_HISTORY)
	}

	fun hoverOrScroll(event: MotionEvent) {
		val action = when (event.actionMasked) {
			MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE -> Wire.PointerAction.HOVER
			MotionEvent.ACTION_SCROLL -> Wire.PointerAction.SCROLL
			else -> return
		}
		val node = host.nodeAt(event.x, event.y, ::wants)
		if (node != NO_NODE) report(node, action, event, touches = false)
	}

	private fun wants(node: Int) = declared[node] != Wire.RawPointer.OFF

	private fun report(node: Int, action: Int, event: MotionEvent, touches: Boolean) {
		val count = event.pointerCount
		val samples = event.historySize
		val ids = IntArray(2 * count)
		val values = FloatArray(VALUES * count * (1 + samples))
		for (index in 0 until count) {
			ids[2 * index] = event.getPointerId(index)
			ids[2 * index + 1] = event.getToolType(index).takeIf { it <= MotionEvent.TOOL_TYPE_ERASER } ?: MotionEvent.TOOL_TYPE_UNKNOWN
			put(values, VALUES * index) { event.getAxisValue(it, index) }
			for (sample in 0 until samples) {
				put(values, VALUES * (count * (1 + sample) + index)) { event.getHistoricalAxisValue(it, index, sample) }
			}
		}
		val since = if (touches) lastTime else 0L
		val history = if (samples == 0) NO_HISTORY else LongArray(samples) { maxOf(since, timeOf(event, it)) }
		val time = maxOf(since, timeOf(event))
		val pointer = event.getPointerId(event.actionIndex)
		val scrolls = action == Wire.PointerAction.SCROLL
		val scrollX = if (scrolls) event.getAxisValue(MotionEvent.AXIS_HSCROLL) else 0f
		val scrollY = if (scrolls) event.getAxisValue(MotionEvent.AXIS_VSCROLL) else 0f
		if (touches) {
			lastIds = ids
			lastValues = if (samples == 0) values else values.copyOf(VALUES * count)
			lastButtons = event.buttonState
			lastMeta = event.metaState
			lastTime = time
		}
		host.report(node, action, time, pointer, event.buttonState, event.metaState, scrollX, scrollY, ids, values, history)
	}

	// Axis by axis, as on Android 11 `getPointerCoords` leaves out the scale of a window that the system scales.
	private inline fun put(values: FloatArray, at: Int, axis: (Int) -> Float) {
		values[at] = axis(MotionEvent.AXIS_X)
		values[at + 1] = axis(MotionEvent.AXIS_Y)
		host.toDp(values, at)
		values[at + 2] = axis(MotionEvent.AXIS_PRESSURE)
		values[at + 3] = axis(MotionEvent.AXIS_TILT)
		values[at + 4] = axis(MotionEvent.AXIS_ORIENTATION)
	}

	private fun timeOf(event: MotionEvent) =
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) event.eventTimeNanos else event.eventTime * NANOS_PER_MILLI

	private fun timeOf(event: MotionEvent, sample: Int) =
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
			event.getHistoricalEventTimeNanos(sample)
		} else {
			event.getHistoricalEventTime(sample) * NANOS_PER_MILLI
		}

	private companion object {
		const val NO_NODE = -1

		// How many numbers `values` has for a pointer at one time.
		const val VALUES = 5

		const val NANOS_PER_MILLI = 1_000_000L

		val NO_HISTORY = LongArray(0)
	}
}
