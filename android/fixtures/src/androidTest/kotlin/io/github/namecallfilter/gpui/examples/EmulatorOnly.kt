package io.github.namecallfilter.gpui.examples

// Marks a test, or every test of a class, that needs what DroidSim lacks. On API 37 the emulator runs these tests and
// DroidSim runs the others; .github/scripts/droidsim.py reads the marks to tell which suites each of them runs.
@Retention(AnnotationRetention.RUNTIME)
@Target(AnnotationTarget.CLASS, AnnotationTarget.FUNCTION)
internal annotation class EmulatorOnly(val needs: Needs)

internal enum class Needs {
	// Accessibility events with a source, a node tree without the unimportant views, and touch exploration.
	ACCESSIBILITY_SERVICES,

	// The app's files under `/data/data`, `logcat`, and the names of native libraries in a stack.
	ANDROID_FILES,

	// The locale that Android shows one app in, which DroidSim keeps and does not apply.
	APP_LOCALE,

	// Gesture navigation, whose edge swipes are SystemUI's.
	BACK_GESTURE,

	// A clipboard whose clip description keeps its extras, such as the mark of a sensitive clip.
	CLIPBOARD_EXTRAS,

	// A font scale, a density or a system palette that changes while the app runs, a screen that keeps to the
	// orientation an app asks for, and an animator duration scale that is not a number.
	DEVICE_SETTINGS,

	// A battery whose level changes, battery saver, and a vibrator.
	HARDWARE,

	// An on-screen keyboard.
	KEYBOARD,

	// Other apps' screens and SystemUI's, such as a picker, a permission dialog or a notification.
	OTHER_APPS,

	// Status and navigation bars and a display cutout.
	SYSTEM_BARS,

	// Frames of a video, picture-in-picture or a WebView.
	VIDEO_AND_WEB,
}
