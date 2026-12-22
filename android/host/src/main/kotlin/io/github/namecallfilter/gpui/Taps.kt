package io.github.namecallfilter.gpui

import android.util.SparseBooleanArray
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import kotlin.math.hypot

// Delays single clicks on double-tap targets for the double-tap timeout (matching Compose combinedClickable)
// and flushes pending clicks in order.
internal class Taps(private val view: View, private val host: Host) {
	interface Host {
		fun isAt(node: Int, x: Float, y: Float): Boolean

		fun click(node: Int, source: Int)

		fun longPress(node: Int, source: Int, x: Float, y: Float)

		fun doubleTap(node: Int, x: Float, y: Float)
	}

	private val slop = ViewConfiguration.get(view.context).scaledDoubleTapSlop

	private val declared = SparseBooleanArray()

	// The nodes whose long presses are their own, and not those of an element around them.
	private val longPressed = SparseBooleanArray()

	private val down = ArrayList<Finger>()

	val touched get() = down.isNotEmpty()

	// Null entries mark pointers whose ACTION_DOWN was never seen (e.g., still queued when the app detached).
	private val lifted = ArrayDeque<Finger?>()

	private var first: Click? = null

	private val timeout = Runnable(::settle)

	fun declare(node: Int, takes: Boolean) = if (takes) declared.put(node, true) else declared.delete(node)

	fun declareLongPress(node: Int, own: Boolean) = if (own) longPressed.put(node, true) else longPressed.delete(node)

	fun takesLongPress(node: Int) = longPressed[node]

	fun drop(node: Int) {
		if (first?.node == node) forgetFirst()
	}

	fun forget(node: Int) {
		declared.delete(node)
		longPressed.delete(node)
		drop(node)
	}

	fun clear() {
		declared.clear()
		longPressed.clear()
		down.clear()
		lifted.clear()
		forgetFirst()
	}

	fun follow(event: MotionEvent) {
		val id = event.getPointerId(event.actionIndex)
		when (event.actionMasked) {
			MotionEvent.ACTION_DOWN -> {
				down.clear()
				comeDown(event, id)
			}
			MotionEvent.ACTION_POINTER_DOWN -> comeDown(event, id)
			MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
				val finger = down.find { it.id == id }
				down.remove(finger)
				finger?.upTime = event.eventTime
				lifted.addLast(finger)
			}
			MotionEvent.ACTION_CANCEL -> {
				down.clear()
				settle()
			}
		}
	}

	private fun comeDown(event: MotionEvent, id: Int) {
		val finger = Finger(id, event.getX(event.actionIndex), event.getY(event.actionIndex))
		down.add(finger)
		val first = first ?: return
		if (makesSecondTap(first, finger, event.eventTime)) {
			first.second = finger
			view.removeCallbacks(timeout)
		} else {
			settle()
		}
	}

	// Matches Android GestureDetector's double-tap window, including the min-time bounce filter.
	private fun makesSecondTap(click: Click, finger: Finger, time: Long): Boolean {
		val tap = click.finger
		return click.second == null && time - tap.upTime in DOUBLE_TAP_MIN_TIME..ViewConfiguration.getDoubleTapTimeout() &&
			hypot(finger.x - tap.x, finger.y - tap.y) < slop && host.isAt(click.node, finger.x, finger.y)
	}

	fun clicked(pointerId: Int) {
		val index = lifted.indexOfFirst { it?.id == pointerId }.takeIf { it >= 0 } ?: lifted.indexOfFirst { it == null }
		val finger = if (index >= 0) lifted.removeAt(index) else return
		if (finger != null && first?.second === finger) settle()
	}

	fun settle() {
		val click = first ?: return
		forgetFirst()
		host.click(click.node, Wire.ClickSource.TOUCH)
	}

	fun click(node: Int, source: Int) {
		// A click that the host app's own code makes counts as a touch, with no finger that has lifted.
		val finger = if (source == Wire.ClickSource.TOUCH && declared[node]) lifted.firstOrNull() else null
		if (finger != null && first?.node == node && first?.second === finger) {
			forgetFirst()
			host.doubleTap(node, finger.x, finger.y)
			return
		}
		settle()
		if (finger == null) return host.click(node, source)
		first = Click(node, finger)
		view.postDelayed(timeout, ViewConfiguration.getDoubleTapTimeout().toLong())
	}

	fun longPress(node: Int, source: Int) {
		settle()
		// The node can have moved from under the finger since it came down.
		val finger = down.findLast { host.isAt(node, it.x, it.y) } ?: down.lastOrNull()
		// Android fires key long-presses asynchronously after the key event, so no pointer is down.
		val key = source == Wire.ClickSource.TOUCH && finger == null
		host.longPress(node, if (key) Wire.ClickSource.KEYBOARD else source, finger?.x ?: 0f, finger?.y ?: 0f)
	}

	private fun forgetFirst() {
		first = null
		view.removeCallbacks(timeout)
	}

	private class Finger(val id: Int, val x: Float, val y: Float) {
		var upTime = 0L
	}

	private class Click(val node: Int, val finger: Finger) {
		var second: Finger? = null
	}
}

// Mirrors hidden ViewConfiguration.getDoubleTapMinTime().
private const val DOUBLE_TAP_MIN_TIME = 40L
