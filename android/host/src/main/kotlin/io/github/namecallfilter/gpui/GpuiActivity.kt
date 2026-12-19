package io.github.namecallfilter.gpui

import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.res.Configuration
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.WindowManager
import androidx.activity.ComponentActivity

/**
 * Hosts the Rust application library declared in the manifest (see [GpuiView.load]).
 *
 * Extends [ComponentActivity] so native views embedded via `native_view` (such as a Jetpack Compose
 * `ComposeView`) can resolve the activity's lifecycle, saved state, and view models through the window.
 *
 * In debuggable or shell-profileable builds, pass the [PERFORMANCE_OVERLAY] boolean extra to toggle
 * [GpuiView.performanceOverlay] at launch or via a new intent:
 *
 * ```sh
 * adb shell am start --activity-single-top -n <package>/io.github.namecallfilter.gpui.GpuiActivity \
 *     --ez io.github.namecallfilter.gpui.PERFORMANCE_OVERLAY true
 * ```
 *
 * A subclass can change how [onCreate] sets the Activity up: [configureWindow], [createGpuiView], and
 * [setGpuiContentView] run in that order, after which [gpuiView] is the view that shows the app.
 */
open class GpuiActivity : ComponentActivity() {
	/** The view that shows the app, made by [createGpuiView] in [onCreate]. */
	protected lateinit var gpuiView: GpuiView
		private set

	override fun onCreate(savedInstanceState: Bundle?) {
		super.onCreate(savedInstanceState)
		GpuiView.load(this)

		configureWindow()
		gpuiView = createGpuiView()
		gpuiView.performanceOverlay = performanceOverlay(intent)
		setGpuiContentView(gpuiView)
		if (savedInstanceState == null) GpuiHost.deliverIntent(intent)
	}

	/** Makes the view that shows the app; override to show another of its windows, as `GpuiView(this, "name")`. */
	protected open fun createGpuiView(): GpuiView = GpuiView(this)

	/** Shows [view] as the Activity's content; override to place it in a layout with other views. */
	protected open fun setGpuiContentView(view: GpuiView) = setContentView(view)

	/**
	 * Sets up the window before [createGpuiView]. By default it draws under the system bars and display
	 * cutouts (matching Android 15 edge-to-edge) so the view reports their insets; with the manifest's
	 * `adjustResize`, it reports the keyboard's insets rather than the window resizing.
	 */
	@Suppress("DEPRECATION")
	protected open fun configureWindow() {
		window.statusBarColor = Color.TRANSPARENT
		window.navigationBarColor = Color.TRANSPARENT
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
			window.setDecorFitsSystemWindows(false)
			window.attributes = window.attributes.apply {
				layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
			}
		} else {
			window.decorView.systemUiVisibility = window.decorView.systemUiVisibility or
				View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
				View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
				View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
			window.attributes = window.attributes.apply {
				layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
			}
		}
	}

	override fun onNewIntent(intent: Intent) {
		super.onNewIntent(intent)
		GpuiHost.deliverIntent(intent)
		if (!intent.hasExtra(PERFORMANCE_OVERLAY)) return
		// Persist the extra across activity recreation.
		setIntent(intent)
		gpuiView.performanceOverlay = performanceOverlay(intent)
	}

	// Gate on debuggable/profileable so external apps cannot force the overlay on in release builds.
	private fun performanceOverlay(intent: Intent): Boolean {
		val inspectable = applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0 || applicationInfo.isProfileableByShell
		return inspectable && intent.getBooleanExtra(PERFORMANCE_OVERLAY, false)
	}

	override fun onPictureInPictureModeChanged(isInPictureInPictureMode: Boolean, newConfig: Configuration) {
		super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
		gpuiView.onPictureInPictureModeChanged(isInPictureInPictureMode)
	}

	override fun onUserLeaveHint() {
		super.onUserLeaveHint()
		gpuiView.onUserLeaveHint()
	}

	companion object {
		/** Boolean intent extra that shows or hides [GpuiView.performanceOverlay] in debuggable or profileable builds. */
		const val PERFORMANCE_OVERLAY = "io.github.namecallfilter.gpui.PERFORMANCE_OVERLAY"
	}
}
