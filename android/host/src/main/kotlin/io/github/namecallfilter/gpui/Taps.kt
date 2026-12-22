package io.github.namecallfilter.gpui

import android.util.SparseBooleanArray
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import kotlin.math.hypot

// Delays single clicks on double-tap targets for the double-tap timeout (matching Compose combinedClickable)
// and flushes pending clicks in order.
internal class Taps(private val view: View, private val host: Host) {
	interface Host {
		fun isAt(node: Int, x: Float, y: Float): Boolean

		// `finger` is null for a click that no finger or mouse made.
		fun click(node: Int, source: Int, finger: Finger?)

		fun clickOutside(node: Int, finger: Finger)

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

	private var lastClick: Click? = null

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
		if (lastClick?.node == node) lastClick = null
		drop(node)
	}

	fun clear() {
		declared.clear()
		longPressed.clear()
		down.clear()
		lifted.clear()
		lastClick = null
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
				finger?.lift(event)
				lifted.addLast(finger)
			}
			MotionEvent.ACTION_CANCEL -> {
				down.clear()
				settle()
			}
		}
	}

	private fun comeDown(event: MotionEvent, id: Int) {
		val finger = Finger(id, event)
		down.add(finger)
		val first = first ?: return
		if (makesSecondTap(first, finger)) {
			first.second = finger
			view.removeCallbacks(timeout)
		} else {
			settle()
		}
	}

	private fun makesSecondTap(click: Click, finger: Finger) =
		click.second == null && follows(click.finger, finger) && host.isAt(click.node, finger.x, finger.y)

	// Matches Android GestureDetector's double-tap window, including the min-time bounce filter.
	private fun follows(tap: Finger, finger: Finger) =
		finger.downTime - tap.upTime in DOUBLE_TAP_MIN_TIME..ViewConfiguration.getDoubleTapTimeout() &&
			hypot(finger.x - tap.x, finger.y - tap.y) < slop

	fun clicked(pointerId: Int) {
		val index = lifted.indexOfFirst { it?.id == pointerId }.takeIf { it >= 0 } ?: lifted.indexOfFirst { it == null }
		val finger = if (index >= 0) lifted.removeAt(index) else return
		if (finger != null && first?.second === finger) settle()
	}

	fun settle() {
		val click = first ?: return
		forgetFirst()
		host.click(click.node, click.finger.source, click.finger)
	}

	fun click(node: Int, source: Int) {
		// A click that the host app's own code makes counts as a touch, with no finger that has lifted.
		val finger = if (source == Wire.ClickSource.TOUCH) lifted.firstOrNull() else null
		if (finger?.primary == false) return
		if (finger != null) {
			lastClick?.let { if (it.node == node && follows(it.finger, finger)) finger.count = it.finger.count + 1 }
			lastClick = Click(node, finger)
		}
		if (finger != null && declared[node] && first?.node == node && first?.second === finger) {
			forgetFirst()
			host.doubleTap(node, finger.x, finger.y)
			return
		}
		settle()
		if (finger == null || !declared[node]) return host.click(node, finger?.source ?: source, finger)
		first = Click(node, finger)
		view.postDelayed(timeout, ViewConfiguration.getDoubleTapTimeout().toLong())
	}

	// For the touch that goes down or lifts now.
	fun clickOutside(node: Int) {
		host.clickOutside(node, down.lastOrNull() ?: lifted.lastOrNull() ?: return)
	}

	fun longPress(node: Int, source: Int) {
		settle()
		// The node can have moved from under the finger since it came down.
		val finger = down.findLast { host.isAt(node, it.x, it.y) } ?: down.lastOrNull()
		// Android fires key long-presses asynchronously after the key event, so no pointer is down.
		val pressedBy = if (source == Wire.ClickSource.TOUCH) finger?.source ?: Wire.ClickSource.KEYBOARD else source
		host.longPress(node, pressedBy, finger?.x ?: 0f, finger?.y ?: 0f)
	}

	private fun forgetFirst() {
		first = null
		view.removeCallbacks(timeout)
	}

	// A finger, a stylus or a mouse whose button is down.
	class Finger(val id: Int, event: MotionEvent) {
		// Where it came down, and where it was last.
		val x = event.getX(event.actionIndex)
		val y = event.getY(event.actionIndex)
		var lastX = x
			private set
		var lastY = y
			private set

		val downTime = event.eventTime
		var upTime = 0L
			private set

		// How many clicks in a row its node has with the one it makes.
		var count = 1

		private val mouse = event.isFromSource(InputDevice.SOURCE_MOUSE)
		val source = if (mouse) Wire.ClickSource.MOUSE else Wire.ClickSource.TOUCH

		// Android clicks a view with any button of a mouse but the secondary one.
		val primary = !mouse || event.buttonState == 0 || event.buttonState and MotionEvent.BUTTON_PRIMARY != 0

		// The modifier keys held with a mouse, as a touch has none.
		var meta = metaOf(event)
			private set

		fun lift(event: MotionEvent) {
			lastX = event.getX(event.actionIndex)
			lastY = event.getY(event.actionIndex)
			upTime = event.eventTime
			meta = metaOf(event)
		}

		private fun metaOf(event: MotionEvent) = if (mouse) event.metaState else 0
	}

	private class Click(val node: Int, val finger: Finger) {
		var second: Finger? = null
	}
}

// Mirrors hidden ViewConfiguration.getDoubleTapMinTime().
private const val DOUBLE_TAP_MIN_TIME = 40L
