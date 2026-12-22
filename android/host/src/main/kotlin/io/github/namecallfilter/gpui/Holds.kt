package io.github.namecallfilter.gpui

import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import kotlin.math.hypot

// A node that waits for a finger to hold still on it for a long press, and where in its view the finger came down.
internal class Hold(val node: Int, val view: View, val x: Float, val y: Float)

// Recognizes the hold that a node's drag or raw pointers wait for, in one place, so that they start together and in the
// same touch as the node's long-press listener.
internal class Holds(private val view: View, private val host: Host) {
	interface Host {
		// The hold that a touch at (x, y) in the host's view would make, if the innermost node there that uses a long press
		// waits for one.
		fun holdAt(x: Float, y: Float): Hold?

		// Whether the node still waits for it.
		fun waits(hold: Hold): Boolean

		// The finger `pointer` came down at (downX, downY) in the host's view, and is at (x, y).
		fun held(hold: Hold, pointer: Int, downX: Float, downY: Float, x: Float, y: Float)
	}

	private val slop = ViewConfiguration.get(view.context).scaledTouchSlop
	private val recognize = Runnable(::recognized)
	private var hold: Hold? = null
	private var pointer = MotionEvent.INVALID_POINTER_ID
	private var downX = 0f
	private var downY = 0f
	private var x = 0f
	private var y = 0f

	fun follow(event: MotionEvent) {
		when (event.actionMasked) {
			MotionEvent.ACTION_DOWN -> down(event)
			MotionEvent.ACTION_MOVE -> move(event)
			MotionEvent.ACTION_POINTER_DOWN, MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> letGo()
		}
	}

	fun letGo() {
		if (hold == null) return
		hold = null
		view.handler?.removeCallbacks(recognize)
	}

	private fun down(event: MotionEvent) {
		letGo()
		hold = host.holdAt(event.x, event.y) ?: return
		pointer = event.getPointerId(0)
		downX = event.x
		downY = event.y
		x = downX
		y = downY
		// ItemTouchHelper's long press, which lifts a list's row, is due at the same time. This one is first in the queue, as
		// the views have yet to see the touch, and takes the touch from them.
		view.handler.postAtTime(recognize, event.downTime + ViewConfiguration.getLongPressTimeout())
	}

	private fun move(event: MotionEvent) {
		if (hold == null) return
		val index = event.findPointerIndex(pointer)
		if (index < 0) return
		x = event.getX(index)
		y = event.getY(index)
		if (hypot(x - downX, y - downY) > slop) letGo()
	}

	private fun recognized() {
		val held = hold ?: return
		hold = null
		if (host.waits(held)) host.held(held, pointer, downX, downY, x, y)
	}
}
