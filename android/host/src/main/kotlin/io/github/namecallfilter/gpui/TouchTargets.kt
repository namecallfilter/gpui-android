package io.github.namecallfilter.gpui

import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Region
import android.util.ArrayMap
import android.view.MotionEvent
import android.view.TouchDelegate
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo.TouchDelegateInfo
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max

internal class TouchTargets(private val parent: ViewGroup, private val gpui: GpuiView) : TouchDelegate(Rect(), parent) {
	private var target: View? = null
	private val point = FloatArray(2)
	private val slop = ViewConfiguration.get(parent.context).scaledTouchSlop.toFloat()

	override fun onTouchEvent(event: MotionEvent): Boolean {
		point[0] = event.x
		point[1] = event.y
		val action = event.actionMasked
		val child = if (action == MotionEvent.ACTION_DOWN) {
			takerAt().also { target = it }
		} else {
			passedOn()
		} ?: return false
		if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) target = null
		val passed = MotionEvent.obtain(event)
		// Matches TouchDelegate: moving past touch slop dispatches outside the child so it unpresses.
		if (action == MotionEvent.ACTION_DOWN || inBox(child, point, slop)) {
			passed.setLocation(clamp(point[0], child.width), clamp(point[1], child.height))
		} else {
			passed.setLocation(-2 * slop, -2 * slop)
		}
		val taken = child.dispatchTouchEvent(passed)
		passed.recycle()
		if (action == MotionEvent.ACTION_DOWN && !taken) target = null
		return taken
	}

	private fun takerAt(): View? {
		var view = gpui.boxAt(parent, point)
		while (view is ViewGroup && !inBox(view, point, 0f)) view = gpui.childAt(view, point)
		return view
	}

	private fun passedOn(): View? {
		val child = target ?: return null
		if (gpui.toDescendant(parent, child, point)) return child
		target = null
		val cancel = MotionEvent.obtain(0, 0, MotionEvent.ACTION_CANCEL, 0f, 0f, 0)
		child.dispatchTouchEvent(cancel)
		cancel.recycle()
		return null
	}

	override fun getTouchDelegateInfo(): TouchDelegateInfo {
		val targets = ArrayMap<Region, View>()
		val bounds = Rect(parent.scrollX, parent.scrollY, parent.scrollX + parent.width, parent.scrollY + parent.height)
		addBoxes(parent, 0, 0, bounds, targets)
		// TouchDelegateInfo rejects an empty target map.
		if (targets.isEmpty()) targets[Region()] = parent
		return TouchDelegateInfo(targets)
	}

	private fun addBoxes(group: ViewGroup, left: Int, top: Int, bounds: Rect, targets: ArrayMap<Region, View>) {
		for (index in 0 until group.childCount) {
			val child = group.getChildAt(index)
			if (child.visibility != View.VISIBLE) continue
			val childLeft = left + child.left
			val childTop = top + child.top
			val box = touchBox(child)
			if (box != null) {
				box.offset(childLeft, childTop)
				if (box.intersect(bounds)) {
					box.offset(-parent.scrollX, -parent.scrollY)
					targets[Region(box)] = child
				}
			}
			if (child.letsBoxesOut) addBoxes(child as ViewGroup, childLeft - child.scrollX, childTop - child.scrollY, bounds, targets)
		}
	}
}

private fun growth(target: Float, size: Int): Float = max(0f, (target - size) / 2)

internal fun clamp(at: Float, size: Int): Float = at.coerceIn(0f, size - 1f)

// A view that does not cut what is in it lets the boxes in it reach past it.
internal val View.letsBoxesOut: Boolean get() = this is ContainerView && !overflow.cuts

// Hit tests run on the UI thread alone, so they share this.
private val reached = RectF()

// How far past each of its edges the view takes touches: as far as its touch target grows it, or its hit slop reaches.
private fun reach(view: View): RectF {
	val target = (view as? InteractiveView)?.touchTarget ?: 0f
	val x = growth(target, view.width)
	val y = growth(target, view.height)
	reached.set(x, y, x, y)
	val slop = (view as? InteractiveView)?.hitSlop ?: return reached
	reached.set(max(x, slop.left), max(y, slop.top), max(x, slop.right), max(y, slop.bottom))
	return reached
}

internal fun touchBox(view: View): Rect? {
	if (view !is InteractiveView || view.width == 0 || view.height == 0) return null
	val reach = reach(view)
	if (reach.left == 0f && reach.top == 0f && reach.right == 0f && reach.bottom == 0f) return null
	return Rect(floor(-reach.left).toInt(), floor(-reach.top).toInt(), ceil(view.width + reach.right).toInt(), ceil(view.height + reach.bottom).toInt())
}

private fun inBox(view: View, point: FloatArray, slop: Float): Boolean {
	val reach = reach(view)
	return point[0] >= -reach.left - slop &&
		point[0] < view.width + reach.right + slop &&
		point[1] >= -reach.top - slop &&
		point[1] < view.height + reach.bottom + slop
}

internal fun touchDistance(view: View, point: FloatArray): Float {
	if (view !is InteractiveView || view.width == 0 || view.height == 0 || !inBox(view, point, 0f)) {
		return Float.POSITIVE_INFINITY
	}
	return hypot(max(max(-point[0], point[0] - view.width), 0f), max(max(-point[1], point[1] - view.height), 0f))
}

// How far past the view's bounds `point` is on the axis it is farther past them on.
internal fun beyond(view: View, point: FloatArray): Float =
	max(max(-point[0], point[0] - view.width), max(-point[1], point[1] - view.height))
