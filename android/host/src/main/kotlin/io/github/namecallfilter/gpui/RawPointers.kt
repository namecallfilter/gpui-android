package io.github.namecallfilter.gpui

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

		fun report(node: Int, action: Int, pointer: Int, buttons: Int, scrollX: Float, scrollY: Float, ids: IntArray, values: FloatArray)
	}

	private val declared = SparseIntArray()
	private var touched = NO_NODE

	// Whether the touch is `touched`'s since a finger held still on it.
	private var held = false

	// Where the touch's pointers were last reported, for a cancel and a long press.
	private var lastIds = IntArray(0)
	private var lastValues = FloatArray(0)
	private var lastButtons = 0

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
		host.report(node, Wire.PointerAction.LONG_PRESS, lastIds[0], lastButtons, 0f, 0f, lastIds, lastValues)
	}

	// A view around the touch's node took the touch from it.
	fun cancel() {
		val node = touched
		if (node != NO_NODE && !held && !claims(node)) cancelled(node)
	}

	private fun cancelled(node: Int) {
		touched = NO_NODE
		host.report(node, Wire.PointerAction.CANCEL, lastIds[0], 0, 0f, 0f, lastIds, lastValues)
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
		val ids = IntArray(2 * count)
		val values = FloatArray(5 * count)
		for (index in 0 until count) {
			ids[2 * index] = event.getPointerId(index)
			ids[2 * index + 1] = event.getToolType(index).takeIf { it <= MotionEvent.TOOL_TYPE_ERASER } ?: MotionEvent.TOOL_TYPE_UNKNOWN
			values[5 * index] = event.getX(index)
			values[5 * index + 1] = event.getY(index)
			host.toDp(values, 5 * index)
			values[5 * index + 2] = event.getPressure(index)
			values[5 * index + 3] = event.getAxisValue(MotionEvent.AXIS_TILT, index)
			values[5 * index + 4] = event.getOrientation(index)
		}
		val pointer = event.getPointerId(event.actionIndex)
		val scrolls = action == Wire.PointerAction.SCROLL
		val scrollX = if (scrolls) event.getAxisValue(MotionEvent.AXIS_HSCROLL) else 0f
		val scrollY = if (scrolls) event.getAxisValue(MotionEvent.AXIS_VSCROLL) else 0f
		if (touches) {
			lastIds = ids
			lastValues = values
			lastButtons = event.buttonState
		}
		host.report(node, action, pointer, event.buttonState, scrollX, scrollY, ids, values)
	}

	private companion object {
		const val NO_NODE = -1
	}
}
