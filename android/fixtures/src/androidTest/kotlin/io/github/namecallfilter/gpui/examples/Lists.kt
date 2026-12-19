package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView

internal fun list(activity: GpuiActivity): ViewGroup {
	val root = host(activity.findViewById(android.R.id.content)).getChildAt(0) as ViewGroup
	return root.getChildAt(root.childCount - 1) as ViewGroup
}

private fun host(view: View): GpuiView = view as? GpuiView ?: host((view as ViewGroup).getChildAt(0))

internal fun slots(activity: GpuiActivity): List<ViewGroup> {
	val list = list(activity)
	return (0 until list.childCount).map { list.getChildAt(it) as ViewGroup }
}

// GpuiView always contains the overlay layer; childCount > 1 means the app root is attached.
internal fun given(activity: GpuiActivity): Boolean = host(activity.findViewById(android.R.id.content)).childCount > 1

internal fun rowsShown(activity: GpuiActivity): Boolean = given(activity) && slots(activity).all { it.childCount > 0 || !it.willNotDraw() }

internal fun atRest(activity: GpuiActivity): Boolean {
	val list = list(activity) as RecyclerView
	return list.scrollState == RecyclerView.SCROLL_STATE_IDLE && !list.isLayoutRequested
}

// Synthetic 50 ms timestamps preserve fling velocity even if event dispatch stalls on a slow device.
internal fun fling(from: Text, to: Text) {
	val moves = 5
	val down = SystemClock.uptimeMillis()
	for (step in 0..moves + 1) {
		val action = when (step) {
			0 -> MotionEvent.ACTION_DOWN
			moves + 1 -> MotionEvent.ACTION_UP
			else -> MotionEvent.ACTION_MOVE
		}
		val moved = minOf(step, moves).toFloat() / moves
		val x = from.bounds.exactCenterX() + (to.bounds.exactCenterX() - from.bounds.exactCenterX()) * moved
		val y = from.bounds.exactCenterY() + (to.bounds.exactCenterY() - from.bounds.exactCenterY()) * moved
		val event = MotionEvent.obtain(down, down + 10L * step, action, x, y, 0)
		event.source = InputDevice.SOURCE_TOUCHSCREEN
		inject(event)
		event.recycle()
	}
}
