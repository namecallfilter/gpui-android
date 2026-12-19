package io.github.namecallfilter.gpui

import android.content.Context
import android.view.View
import org.json.JSONObject

/**
 * Creates and updates Android views for Rust `native_view` elements registered via
 * [GpuiView.registerNativeView].
 */
interface NativeViewFactory<V : View> {
	/** Creates a new view using the host Activity's [context]. */
	fun create(context: Context): V

	/**
	 * Creates a new view using the host Activity's [context] for an element whose arguments are
	 * [arguments], for a view that needs them as it is made. Defaults to [create] without them.
	 */
	fun create(context: Context, arguments: JSONObject): V = create(context)

	/**
	 * Applies [arguments] from Rust `NativeView::arguments` to [view]. Called once right after
	 * [create] (with an empty object if none were supplied) and again whenever the arguments change.
	 */
	fun update(view: V, arguments: JSONObject)

	/**
	 * Releases what [view] holds once the host has let go of it for good: its element left the window,
	 * its name changed, or its [GpuiView] stopped showing the window. A keyed view that moves to
	 * another place in the window is kept, not disposed.
	 */
	fun dispose(view: V) {}

	/**
	 * Whether a touch that starts on one of the views stays with it rather than going to the drags and
	 * pinches of the elements around it, as a map's pans or a canvas's strokes should. `false` by
	 * default.
	 */
	val keepsTouches: Boolean get() = false
}
