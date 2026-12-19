package io.github.namecallfilter.gpui

import android.os.Build
import android.window.BackEvent
import android.window.OnBackAnimationCallback
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import androidx.activity.BackEventCompat
import androidx.activity.OnBackPressedCallback
import androidx.activity.findViewTreeOnBackPressedDispatcherOwner
import androidx.annotation.RequiresApi

// Takes back while the app shows a handler. The view tree's OnBackPressedDispatcher (ComponentActivity, Fragment)
// orders it among the app's own callbacks on every Android version; without one, the window's OnBackInvokedDispatcher
// takes it from Android 13 on.
internal class BackCallback(private val gpui: GpuiView) : OnBackPressedCallback(false) {
	private var inDispatcher = false
	private val platform = platformBackFor(gpui, this)
	private var progressed = false

	fun update(wanted: Boolean) {
		if (!inDispatcher) {
			val dispatcher = gpui.findViewTreeOnBackPressedDispatcherOwner()?.onBackPressedDispatcher
			if (dispatcher == null) {
				platform?.invoke(wanted)
				return
			}
			dispatcher.addCallback(this)
			inDispatcher = true
		}
		isEnabled = wanted
	}

	// The dispatcher outlives a view that leaves its Activity.
	fun release() {
		remove()
		inDispatcher = false
		platform?.invoke(false)
	}

	// On Android 14+, a back button press starts with onBackStarted too, with no progress.
	override fun handleOnBackStarted(backEvent: BackEventCompat) {
		progressed = false
		gpui.backStarted()
	}

	override fun handleOnBackProgressed(backEvent: BackEventCompat) {
		progressed = true
		gpui.backProgressed(backEvent.swipeEdge == BackEventCompat.EDGE_RIGHT, backEvent.progress)
	}

	override fun handleOnBackPressed() {
		gpui.back(gesture = progressed)
	}

	override fun handleOnBackCancelled() = gpui.backCancelled()
}

// Inline SDK check so Android Lint recognizes the API 33 guard (it cannot trace through a stored field).
private fun platformBackFor(gpui: GpuiView, back: BackCallback): ((Boolean) -> Unit)? =
	if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) PlatformBack(gpui, back)::update else null

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class PlatformBack(private val gpui: GpuiView, back: BackCallback) {
	private var registered: OnBackInvokedDispatcher? = null

	private val callback: OnBackInvokedCallback =
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
			object : OnBackAnimationCallback {
				override fun onBackStarted(backEvent: BackEvent) = back.handleOnBackStarted(BackEventCompat(backEvent))

				override fun onBackProgressed(backEvent: BackEvent) = back.handleOnBackProgressed(BackEventCompat(backEvent))

				override fun onBackInvoked() = back.handleOnBackPressed()

				override fun onBackCancelled() = back.handleOnBackCancelled()
			}
		} else {
			OnBackInvokedCallback(back::handleOnBackPressed)
		}

	fun update(wanted: Boolean) {
		val dispatcher = if (wanted) gpui.findOnBackInvokedDispatcher() else null
		if (dispatcher === registered) return
		registered?.unregisterOnBackInvokedCallback(callback)
		dispatcher?.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback)
		registered = dispatcher
	}
}
