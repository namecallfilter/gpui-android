package io.github.namecallfilter.gpui

import android.app.Activity
import android.content.pm.ActivityInfo
import android.os.Build
import android.view.View
import android.view.Window
import android.view.WindowManager
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import org.json.JSONObject

// Main-thread only; replays the last requested window controls onto each attached Activity.
internal object WindowControls {
	private val asked = HashMap<String, (Activity) -> Unit>()

	fun registerMethods() {
		register("gpui.set_fullscreen") { activity, arguments ->
			setFullscreen(activity.window, arguments.getBoolean("fullscreen"))
		}
		register("gpui.set_keep_screen_on") { activity, arguments ->
			val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
			if (arguments.getBoolean("keep_on")) activity.window.addFlags(flag) else activity.window.clearFlags(flag)
		}
		register("gpui.set_screen_orientation") { activity, arguments ->
			activity.requestedOrientation = when (arguments.get("orientation")) {
				"portrait" -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
				"landscape" -> ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE
				else -> activity.packageManager.getActivityInfo(activity.componentName, 0).screenOrientation
			}
		}
	}

	fun giveTo(activity: Activity) = asked.values.forEach { it(activity) }

	fun register(name: String, control: (activity: Activity, arguments: JSONObject) -> Unit) =
		GpuiHost.registerBuiltInMethod(name, method(name, control))

	fun method(name: String, control: (activity: Activity, arguments: JSONObject) -> Unit): suspend (JSONObject) -> Unit = { arguments ->
		asked[name] = { control(it, arguments) }
		try {
			GpuiHost.withActivity { control(it, arguments) }
		} catch (_: NoActivityException) {
			// Replayed when the next Activity attaches.
		}
	}

	private fun setFullscreen(window: Window, fullscreen: Boolean) {
		val bars = WindowCompat.getInsetsController(window, window.decorView)
		if (fullscreen) {
			bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
			bars.hide(WindowInsetsCompat.Type.systemBars())
		} else {
			bars.show(WindowInsetsCompat.Type.systemBars())
		}
		if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) keepInsetsStable(window.decorView, !fullscreen)
	}

	// Pre-API 30: SYSTEM_UI_FLAG_LAYOUT_STABLE keeps bar insets reported even while bars are hidden.
	@Suppress("DEPRECATION")
	private fun keepInsetsStable(decor: View, stable: Boolean) {
		val flag = View.SYSTEM_UI_FLAG_LAYOUT_STABLE
		decor.systemUiVisibility = if (stable) decor.systemUiVisibility or flag else decor.systemUiVisibility and flag.inv()
	}
}
