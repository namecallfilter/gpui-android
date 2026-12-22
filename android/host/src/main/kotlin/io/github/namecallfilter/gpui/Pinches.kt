package io.github.namecallfilter.gpui

import android.graphics.Matrix
import android.util.SparseArray
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import kotlin.math.IEEErem
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

internal class Pinches(
	private val hostView: View,
	private val host: Drags.Host,
	private val values: DrivenValues,
	private val drags: Drags,
) {
	private val declared = SparseArray<Wire.Pinch>()
	private val slop = ViewConfiguration.get(hostView.context).scaledTouchSlop.toFloat()
	private val maxFling = ViewConfiguration.get(hostView.context).scaledMaximumFlingVelocity.toFloat()
	private val velocity = VelocityTracker.obtain()
	private val density = hostView.resources.displayMetrics.density
	private val fingers = ArrayList<Finger>(2)
	private var refused = false

	var taken = false
		private set

	private var running: Running? = null

	fun declare(node: Int, pinch: Wire.Pinch?) {
		if (pinch == null) declared.remove(node) else declared.put(node, pinch)
		val running = running?.takeIf { it.node == node } ?: return
		if (pinch != null && pinch.movesValuesOf(running.pinch)) running.redeclare(pinch) else release(cancelled = true)
	}

	fun follow(event: MotionEvent) {
		velocity.addMovement(event)
		when (event.actionMasked) {
			MotionEvent.ACTION_DOWN -> {
				finish()
				down(event)
			}
			MotionEvent.ACTION_POINTER_DOWN -> down(event)
			MotionEvent.ACTION_MOVE -> move(event)
			MotionEvent.ACTION_POINTER_UP -> lift(event.getPointerId(event.actionIndex))
			MotionEvent.ACTION_UP -> {
				lift(event.getPointerId(0))
				finish()
			}
			MotionEvent.ACTION_CANCEL -> finish()
		}
	}

	fun letGo() {
		if (taken) return
		refused = true
		fingers.clear()
	}

	fun finish() {
		release(cancelled = true)
		fingers.clear()
		refused = false
		taken = false
	}

	fun clear() = declared.clear()

	private fun down(event: MotionEvent) {
		if (refused) return
		val index = event.actionIndex
		val x = event.getX(index)
		val y = event.getY(index)
		val under = ArrayList<Target>()
		if (!taken) {
			host.forEachNodeAt(x, y, { node, view -> pinchOf(node, view) != null }) { node, view, _, _ ->
				if (view is NativeSlotView && view.keepsTouches) under.clear() else if (pinchOf(node, view) != null) under.add(Target(node, view))
			}
			if (under.isEmpty()) return
		}
		fingers.add(Finger(event.getPointerId(index), x, y, under))
		running?.hold()
	}

	private fun move(event: MotionEvent) {
		for (index in fingers.indices) {
			val finger = fingers[index]
			val at = event.findPointerIndex(finger.pointer)
			finger.x = event.getX(at)
			finger.y = event.getY(at)
		}
		val running = running
		if (running != null) running.follow() else if (!taken && fingers.size > 1) start(fingers[0], fingers[1])
	}

	private fun lift(pointer: Int) {
		if (!fingers.removeAll { it.pointer == pointer }) return
		if (fingers.isNotEmpty()) return running?.hold() ?: Unit
		running?.coast(pointer)
		release(cancelled = false)
	}

	private fun start(first: Finger, second: Finger) {
		val (node, view) = first.under.lastOrNull { it in second.under } ?: return
		val pinch = pinchOf(node, view) ?: return
		if (!drags.leaveTouchTo(node)) return
		val pans = pinch.panX != null || pinch.panY != null
		val apart = hypot(second.movedX - first.movedX, second.movedY - first.movedY)
		val moved = if (pans) maxOf(apart, hypot(first.movedX, first.movedY), hypot(second.movedX, second.movedY)) else apart
		if (moved <= slop) return
		val toMiddle = toMiddle(view) ?: return
		taken = true
		host.take()
		// Claim driven values before drags.stop() so an active drag on the same node doesn't trigger snap/settle.
		running = Running(node, pinch, toMiddle)
		drags.stop()
	}

	private fun release(cancelled: Boolean) {
		val ended = running ?: return
		running = null
		ended.release(cancelled)
	}

	private fun pinchOf(node: Int, view: View): Wire.Pinch? = declared[node]?.takeIf { host.isViewOf(node, view) }

	// Maps hostView coordinates into parent coordinates relative to view's layout pivot (unaffected by view's own transform).
	private fun toMiddle(view: View): Matrix? {
		val parent = view.parent as? View ?: return null
		val toMiddle = Matrix()
		if (!Matrix().also(parent::transformMatrixToGlobal).invert(toMiddle)) return null
		toMiddle.preConcat(Matrix().also(hostView::transformMatrixToGlobal))
		toMiddle.postTranslate(parent.scrollX - view.left - view.pivotX, parent.scrollY - view.top - view.pivotY)
		return toMiddle
	}

	private data class Target(val node: Int, val view: View)

	private class Finger(val pointer: Int, private val downX: Float, private val downY: Float, val under: List<Target>) {
		var x = downX
		var y = downY

		val movedX get() = x - downX
		val movedY get() = y - downY
	}

	private inner class Running(val node: Int, pinch: Wire.Pinch, private val toMiddle: Matrix) {
		var pinch = pinch
			private set

		private val scale = pinch.scale?.let { Held(it, 1f) }
		private val rotation = pinch.rotation?.let { Held(it, 1f) }
		private val panX = pinch.panX?.let { Held(it, if (host.rtl) -density else density) }
		private val panY = pinch.panY?.let { Held(it, density) }

		private val motion = PinchMotion()
		private val points = FloatArray(4)
		private val vector = FloatArray(2)

		init {
			hold()
		}

		fun hold() {
			val scales = if (scale?.holding == true) pinch.minScale..pinch.maxScale else 1f..1f
			motion.hold(
				fingersAt(),
				scale = (scale?.number ?: 1f).coerceIn(scales),
				scales = scales,
				rotation = rotation?.number ?: 0f,
				rotates = rotation?.holding == true,
				x = panX?.number ?: 0f,
				y = panY?.number ?: 0f,
			)
		}

		fun follow() {
			motion.follow(fingersAt())
			scale?.moveTo(motion.scale)
			rotation?.moveTo(motion.rotation)
			panX?.moveTo(motion.x, pinch.minPanX, pinch.maxPanX)
			panY?.moveTo(motion.y, pinch.minPanY, pinch.maxPanY)
		}

		// The pan goes on at the speed of the last finger to lift.
		fun coast(pointer: Int) {
			val friction = pinch.coast ?: return
			velocity.computeCurrentVelocity(1000, maxFling)
			vector[0] = velocity.getXVelocity(pointer)
			vector[1] = velocity.getYVelocity(pointer)
			toMiddle.mapVectors(vector)
			panX?.coast(vector[0], friction, pinch.minPanX, pinch.maxPanX)
			panY?.coast(vector[1], friction, pinch.minPanY, pinch.maxPanY)
		}

		fun redeclare(pinch: Wire.Pinch) {
			this.pinch = pinch
			hold()
		}

		fun release(cancelled: Boolean) {
			scale?.release(cancelled)
			rotation?.release(cancelled)
			panX?.release(cancelled)
			panY?.release(cancelled)
		}

		private fun fingersAt(): FloatArray {
			val first = fingers[0]
			val second = fingers.getOrElse(1) { first }
			points[0] = first.x
			points[1] = first.y
			points[2] = second.x
			points[3] = second.y
			toMiddle.mapPoints(points)
			return points
		}

		private inner class Held(private val value: Int, private val unit: Float) : DrivenValues.Holder {
			var number = values.hold(value, this) * unit
				private set

			var holding = true
				private set

			fun moveTo(number: Float, min: Float = Float.NEGATIVE_INFINITY, max: Float = Float.POSITIVE_INFINITY) {
				if (!holding) return
				val moved = (number / unit).coerceIn(min, max)
				this.number = moved * unit
				values.drag(value, moved)
			}

			fun coast(speed: Float, friction: Float, min: Float, max: Float) {
				if (!holding) return
				holding = false
				values.coast(value, speed / unit, friction, min, max, cancelled = false)
			}

			fun release(cancelled: Boolean) {
				if (holding) values.leave(value, 0f, cancelled)
				holding = false
			}

			override fun lost() {
				holding = false
				hold()
			}
		}
	}
}

private fun Wire.Pinch.movesValuesOf(other: Wire.Pinch) = scale == other.scale && rotation == other.rotation && panX == other.panX && panY == other.panY

internal class PinchMotion {
	var scale = 1f
		private set
	var rotation = 0f
		private set
	var x = 0f
		private set
	var y = 0f
		private set

	private var scales = 1f..1f
	private var rotates = false
	private var heldScale = 1f
	private var heldRotation = 0f
	private var heldSpan = 1f
	private var heldX = 0f
	private var heldY = 0f
	private var angle = 0f
	private var turned = 0f

	fun hold(
		fingers: FloatArray,
		scale: Float,
		scales: ClosedFloatingPointRange<Float>,
		rotation: Float,
		rotates: Boolean,
		x: Float,
		y: Float,
	) {
		this.scale = scale
		this.scales = scales
		this.rotation = rotation
		this.rotates = rotates
		this.x = x
		this.y = y
		heldScale = scale
		heldRotation = rotation
		heldSpan = span(fingers)
		heldX = (fingers[0] + fingers[2]) / 2 - x
		heldY = (fingers[1] + fingers[3]) / 2 - y
		angle = angle(fingers)
		turned = 0f
	}

	fun follow(fingers: FloatArray) {
		scale = (heldScale * span(fingers) / heldSpan).coerceIn(scales)
		val angle = angle(fingers)
		// Wrap delta to [-180, 180] so rotation accumulates smoothly across the ±180° discontinuity.
		if (rotates) turned += (angle - this.angle).IEEErem(360f)
		this.angle = angle
		rotation = heldRotation + turned
		val turn = Math.toRadians(turned.toDouble()).toFloat()
		val cos = cos(turn) * scale / heldScale
		val sin = sin(turn) * scale / heldScale
		x = (fingers[0] + fingers[2]) / 2 - (cos * heldX - sin * heldY)
		y = (fingers[1] + fingers[3]) / 2 - (sin * heldX + cos * heldY)
	}

	private fun span(fingers: FloatArray) = hypot(fingers[2] - fingers[0], fingers[3] - fingers[1]).coerceAtLeast(1f)

	private fun angle(fingers: FloatArray) =
		Math.toDegrees(atan2(fingers[3] - fingers[1], fingers[2] - fingers[0]).toDouble()).toFloat()
}
