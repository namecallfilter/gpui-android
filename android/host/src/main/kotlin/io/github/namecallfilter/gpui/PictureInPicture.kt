package io.github.namecallfilter.gpui

import android.app.Activity
import android.app.PictureInPictureParams
import android.graphics.Rect
import android.os.Build
import android.util.Log
import android.util.Rational
import android.view.View
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONObject

// Main thread only.
internal object PictureInPicture {
	val shown = MutableStateFlow(false)
	private var onLeave: PictureInPictureParams? = null

	fun registerMethods() {
		GpuiHost.registerBuiltInMethod("gpui.enter_picture_in_picture") { arguments ->
			val picture = arguments.getJSONObject("picture")
			GpuiHost.withActivity { it.enterPictureInPictureMode(params(it, picture).build()) }
		}
		WindowControls.register("gpui.set_picture_in_picture_on_leave") { activity, arguments ->
			val picture = arguments.optJSONObject("picture")
			val params = if (picture != null) params(activity, picture) else PictureInPictureParams.Builder()
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
				ifAllowed { activity.setPictureInPictureParams(params.setAutoEnterEnabled(picture != null).build()) }
			} else {
				onLeave = picture?.let { params.build() }
			}
		}
		GpuiHost.registerBuiltInStream("gpui.picture_in_picture_changes") { shown }
	}

	fun onUserLeaveHint(activity: Activity) {
		onLeave?.let { ifAllowed { activity.enterPictureInPictureMode(it) } }
	}

	private inline fun ifAllowed(ask: () -> Unit) {
		try {
			ask()
		} catch (e: IllegalStateException) {
			Log.w("gpui", "the Activity does not go into picture-in-picture as the user leaves it", e)
		}
	}

	// Android throws on PiP aspect ratios outside [1:2.39, 2.39:1] (common cinema ratios like 2.4:1 exceed this).
	private fun params(activity: Activity, picture: JSONObject): PictureInPictureParams.Builder {
		val ratio = picture.getDouble("aspect_ratio").coerceIn(0.4185, 2.39)
		val params = PictureInPictureParams.Builder().setAspectRatio(Rational((ratio * 10_000).roundToInt(), 10_000))
		hintRect(activity, picture)?.let(params::setSourceRectHint)
		GpuiHost.customizePictureInPicture(params, activity)
		return params
	}

	private fun hintRect(activity: Activity, picture: JSONObject): Rect? {
		// In picture-in-picture the view is the small window, which the app's hint is not measured in.
		if (activity.isInPictureInPictureMode) return null
		val hint = picture.optJSONObject("source_rect_hint") ?: return null
		val view = GpuiView.lastAttachedIn(activity) ?: return null
		val at = IntArray(2)
		view.getLocationInWindow(at)
		val (x, y) = at
		val frame = WindowRect(x, y, x + view.width, y + view.height)
		val rtl = view.layoutDirection == View.LAYOUT_DIRECTION_RTL
		val rect = sourceRectHint(hint, view.resources.displayMetrics.density, rtl, frame) ?: return null
		return Rect(rect.left, rect.top, rect.right, rect.bottom)
	}
}

/** A rectangle in the pixels of an Activity's window. */
internal data class WindowRect(val left: Int, val top: Int, val right: Int, val bottom: Int)

/**
 * Where the app's [hint] is in the Activity's window, cut to the [view] that shows the app's window there, or `null`
 * if none of it is in the view. The app measures the hint in dp from the start edge of its window, as it lays it out.
 */
internal fun sourceRectHint(hint: JSONObject, density: Float, rtl: Boolean, view: WindowRect): WindowRect? {
	val origin = hint.getJSONObject("origin")
	val size = hint.getJSONObject("size")
	// serde_json writes a NaN or infinite f32 as null, which optDouble reads as NaN.
	val width = size.optDouble("width") * density
	val fromStart = origin.optDouble("x") * density
	val left = if (rtl) view.right - fromStart - width else view.left + fromStart
	val top = view.top + origin.optDouble("y") * density
	val edges = doubleArrayOf(left, top, left + width, top + size.optDouble("height") * density)
	if (edges.any(Double::isNaN)) return null
	val (fromLeft, fromTop, toRight, toBottom) = edges.map(Double::roundToInt)
	val rect = WindowRect(
		fromLeft.coerceIn(view.left, view.right),
		fromTop.coerceIn(view.top, view.bottom),
		toRight.coerceIn(view.left, view.right),
		toBottom.coerceIn(view.top, view.bottom),
	)
	return rect.takeIf { it.right > it.left && it.bottom > it.top }
}
