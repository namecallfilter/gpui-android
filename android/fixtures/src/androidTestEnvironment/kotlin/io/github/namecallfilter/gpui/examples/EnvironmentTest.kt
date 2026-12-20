package io.github.namecallfilter.gpui.examples

import android.app.Activity
import android.app.UiAutomation
import android.content.Context
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.view.RoundedCorner
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.view.accessibility.AccessibilityManager
import android.widget.FrameLayout
import androidx.core.graphics.Insets
import androidx.core.view.WindowInsetsCompat
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleCallback
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import kotlin.math.abs
import org.junit.After
import org.junit.Assert.assertSame
import org.junit.Before
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class EnvironmentTest {
	private val automation: UiAutomation = InstrumentationRegistry.getInstrumentation().uiAutomation

	private lateinit var nightMode: NightMode
	private lateinit var fontScale: String
	private var density: String? = null
	private var navigation: String? = null
	private var navigationMode = 0
	private var cutout: String? = null
	private lateinit var cutoutShape: String

	private lateinit var timeouts: Map<String, String>

	private lateinit var settings: Map<String, String>

	@Before
	fun noteTheDevice() {
		nightMode = NightMode()
		fontScale = shell("settings get system font_scale").trim()
		timeouts = TIMEOUTS.associateWith { shell("settings get secure $it").trim() }
		settings = SETTINGS.associateWith { shell("settings get $it").trim() }
		density = shell("wm density").lineSequence().firstOrNull { it.startsWith("Override density: ") }?.substringAfter(": ")?.trim()
		navigation = navigation()
		navigationMode = navigationMode()
		cutout = cutout()
		cutoutShape = cutoutShape()
	}

	@After
	fun restoreTheDevice() {
		nightMode.restore()
		shell(if (fontScale == "null") "settings delete system font_scale" else "settings put system font_scale $fontScale")
		putTimeoutsBack()
		for ((setting, value) in settings) {
			shell(if (value == "null") "settings delete $setting" else "settings put $setting $value")
		}
		shell(density?.let { "wm density $it" } ?: "wm density reset")
		if (navigation() != navigation) {
			shell(navigation?.let { "cmd overlay enable-exclusive --category $it" } ?: "cmd overlay disable $THREE_BUTTONS")
			awaitNavigationMode(navigationMode)
		}
		if (cutout() != cutout) {
			shell(cutout?.let { "cmd overlay enable-exclusive --category $it" } ?: "cmd overlay disable $CORNER")
			awaitCutoutShape { it == cutoutShape }
		}
	}

	@Test
	fun gpuiActivityDrawsItsViewUnderTheSystemBarsAndTellsTheAppItsSize() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { activity, status ->
				val view = gpuiView(activity)
				val bars = bars(view)
				val density = view.density
				val configuration = activity.resources.configuration
				val dark = configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
				view.width == view.rootView.width && view.height == view.rootView.height &&
					status.shows("Viewport", view.width / density, view.height / density) &&
					status.shows("Scale", density) &&
					status.shows("Font scale", configuration.fontScale) &&
					status.shows("Safe area", bars.top / density, bars.right / density, bars.bottom / density, bars.left / density) &&
					status.shows("Stable safe area", bars.top / density, bars.right / density, bars.bottom / density, bars.left / density) &&
					status.shows("Display corners", *corners(view).map { it / density }.toFloatArray()) &&
					status.shows("Keyboard", 0f) &&
					status.line("Appearance")?.startsWith(if (dark) "Dark," else "Light,") == true
			}
		}
	}

	@Test
	fun gpuiActivityDrawsTheAppLaidOutForItsSizeFromItsFirstFrame() {
		val frames = ArrayList<Frame>()
		// The registry holds its callbacks weakly, so this one is kept here until the test ends.
		val callback = ActivityLifecycleCallback { activity, stage ->
			if (stage == Stage.CREATED && activity is GpuiActivity) noteFrames(gpuiView(activity), frames)
		}
		ActivityLifecycleMonitorRegistry.getInstance().addLifecycleCallback(callback)
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				await("a frame drawn") { onActivity(scenario) { frames.isNotEmpty() } }
				scenario.onActivity {
					val first = frames.first()
					assertTrue("the first frame drawn shows the app's status, with the view's size and safe area: $first", first.right)
				}
			}
		} finally {
			ActivityLifecycleMonitorRegistry.getInstance().removeLifecycleCallback(callback)
		}
	}

	@Test
	fun aViewInAHiddenParentTakesTheAppOnceItIsShownLaidOutForItsSizeAndKeepsIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { _, status -> status.line("Viewport") != null }
			val frames = ArrayList<Frame>()
			val (old, parent) = onActivity(scenario) { activity ->
				val view = GpuiView(activity)
				noteFrames(view, frames)
				gpuiView(activity) to FrameLayout(activity).apply {
					visibility = View.GONE
					addView(view, ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
					activity.findViewById<ViewGroup>(android.R.id.content)
						.addView(this, ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
				}
			}
			await("a frame drawn with the view in its window, hidden") { onActivity(scenario) { frames.isNotEmpty() } }
			scenario.onActivity { parent.visibility = View.VISIBLE }
			await("a frame drawn with the app's status") { onActivity(scenario) { frames.any(Frame::shown) } }
			val drawn = onActivity(scenario) {
				val first = frames.first(Frame::shown)
				assertTrue("the first frame drawn with the app's status shows the view's size and safe area: $first", first.right)
				old.requestLayout()
				frames.size
			}
			await("a frame drawn after the view the app was taken from is laid out again") { onActivity(scenario) { frames.size > drawn } }
			scenario.onActivity {
				val since = frames.dropWhile { !it.shown }
				assertTrue("the view the app was taken from does not take it back: $since", since.all(Frame::shown))
			}
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun gpuiActivityKeepsItsViewItsSizeUnderTheKeyboardAndTellsTheAppHowFarItCoversIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { activity, _ -> gpuiView(activity).height > 0 }
			val height = onActivity(scenario) { gpuiView(it).height }
			showKeyboard(scenario)
			awaitStatus(scenario) { activity, status ->
				val view = gpuiView(activity)
				val keyboard = insets(view, WindowInsetsCompat.Type.ime()).bottom
				keyboardShown(view) && keyboard > 0 && view.height == height && status.shows("Keyboard", keyboard / view.density)
			}

			unfocus(scenario)
			awaitStatus(scenario) { _, status -> status.shows("Keyboard", 0f) }
		}
	}

	@Test
	fun darkModeTurnsTheScreenDarkInTheSameActivity() {
		nightMode.set(false)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			// The app outlives the activities of earlier tests, and has counted their changes.
			var changes = 0
			awaitStatus(scenario) { _, status ->
				val appearance = status.line("Appearance")
				changes = appearance?.let { APPEARANCE.matchEntire(it) }?.groupValues?.get(1)?.toInt() ?: return@awaitStatus false
				appearance.startsWith("Light,")
			}
			val (activity, view) = onActivity(scenario) { it to gpuiView(it) }

			nightMode.set(true)
			awaitNight(scenario, Configuration.UI_MODE_NIGHT_YES)
			awaitStatus(scenario) { _, status -> status.line("Appearance") == "Dark, changed ${changes + 1} times" }
			nightMode.set(false)
			awaitNight(scenario, Configuration.UI_MODE_NIGHT_NO)
			awaitStatus(scenario) { _, status -> status.line("Appearance") == "Light, changed ${changes + 2} times" }

			scenario.onActivity {
				assertSame("the activity is not made again", activity, it)
				assertSame("the view stays", view, gpuiView(it))
			}
		}
	}


	@Test
	fun rotatingTellsTheAppItsNewSizeInTheSameActivity() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { activity, _ -> gpuiView(activity).let { it.height > it.width } }
			val activity = onActivity(scenario) { it }

			turnToLandscape(scenario)
			try {
				awaitStatus(scenario) { current, status ->
					val view = gpuiView(current)
					view.width > view.height && status.shows("Viewport", view.width / view.density, view.height / view.density)
				}
			} catch (late: IllegalStateException) {
				val seen = onActivity(scenario) { current ->
					val view = gpuiView(current)
					"the view at ${view.width} by ${view.height} px at density ${view.density}, its display turned " +
						"${view.display?.rotation?.times(90)} degrees, and the activity in ${current.resources.configuration}"
				}
				throw IllegalStateException("$seen; ${late.message}", late)
			}

			scenario.onActivity { assertSame("the activity is not made again", activity, it) }
		}
	}

	// API 33+ notifies timeout changes live; earlier versions re-read them on window focus.
	@Test
	fun aChangeOfTheUsersAccessibilityTimeoutsReachesTheApp() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = onActivity(scenario) { recommended(it) }
			awaitStatus(scenario) { _, status -> status.shows("Timeouts", *before.toFloatArray()) }

			unfocusedBelowAndroid13(scenario) {
				shell("settings put secure $NON_INTERACTIVE_TIMEOUT 10000")
				shell("settings put secure $INTERACTIVE_TIMEOUT 30000")
				awaitTimeouts(scenario, listOf(10f, 30f))
			}
			awaitStatus(scenario) { _, status -> status.shows("Timeouts", 10f, 30f) }

			unfocusedBelowAndroid13(scenario) {
				putTimeoutsBack()
				awaitTimeouts(scenario, before)
			}
			awaitStatus(scenario) { _, status -> status.shows("Timeouts", *before.toFloatArray()) }
		}
	}

	@Test
	fun theUsersAccessibilityTimeoutsAsTheAppStartsReachIt() {
		shell("settings put secure $NON_INTERACTIVE_TIMEOUT 10000")
		shell("settings put secure $INTERACTIVE_TIMEOUT 30000")
		val process = InstrumentationRegistry.getInstrumentation().targetContext
		await("the process to hear of the timeouts that make [10.0, 30.0]") { recommended(process) == listOf(10f, 30f) }
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { _, status -> status.shows("Timeouts", 10f, 30f) }
		}
	}

	@Test
	fun theUsersClockAsTheAppStartsReachesIt() {
		for (hours in listOf(24f, 12f)) {
			shell("settings put $CLOCK ${hours.toInt()}")
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				awaitStatus(scenario) { _, status -> status.shows("Clock", hours) }
			}
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun aNewContrastReachesTheAppInTheSameActivity() {
		assumeTrue("Android has a contrast setting from Android 14 on", Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
		shell("settings put $CONTRAST 0")
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { _, status -> status.shows("Contrast", 0f) }
			val activity = onActivity(scenario) { it }

			shell("settings put $CONTRAST 0.5")
			awaitStatus(scenario) { _, status -> status.shows("Contrast", 0.5f) }
			scenario.onActivity { assertSame("the activity is not made again", activity, it) }
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun boldTextReachesTheApp() {
		assumeTrue("Android has bold text from Android 12 on", Build.VERSION.SDK_INT >= Build.VERSION_CODES.S)
		shell("settings put $FONT_WEIGHT 0")
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { _, status -> status.shows("Font weight adjustment", 0f) }

			shell("settings put $FONT_WEIGHT 300")
			awaitStatus(scenario) { _, status -> status.shows("Font weight adjustment", 300f) }
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun touchExplorationTurningOnAndOffReachesTheApp() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { _, status -> status.line("Touch exploration") == "off" }
			withTouchExploration {
				awaitStatus(scenario) { _, status -> status.line("Touch exploration") == "on" }
			}
			awaitStatus(scenario) { _, status -> status.line("Touch exploration") == "off" }
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun aNewFontScaleShowsTextAtTheNewSizeInTheSameActivity() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = textHeight(texts(scenario) { texts -> texts.any { it.text == "Font scale: 1.00" } })
			val activity = onActivity(scenario) { it }

			shell("settings put system font_scale 1.3")
			val after = textHeight(texts(scenario) { texts -> texts.any { it.text == "Font scale: 1.30" } })

			assertTrue("the text is taller at the larger scale: $before, then $after", after > before * 1.2f)
			scenario.onActivity { assertSame("the activity is not made again", activity, it) }
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun aNewDensityIsTheScaleInTheSameActivity() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (activity, dpi) = onActivity(scenario) { it to it.resources.displayMetrics.densityDpi }
			val larger = dpi * 5 / 4
			val unpadded = unpaddedFrames(scenario)
			val frames = ArrayList<Frame>()
			scenario.onActivity { noteFrames(gpuiView(it), frames) }

			shell("wm density $larger")
			awaitStatus(scenario) { current, status ->
				val view = gpuiView(current)
				current.resources.displayMetrics.densityDpi == larger &&
					status.shows("Scale", view.density) &&
					status.shows("Viewport", view.width / view.density, view.height / view.density)
			}

			scenario.onActivity {
				assertSame("the activity is not made again", activity, it)
				assertTrue("no frame is drawn with its root out of the safe area: $unpadded", unpadded.isEmpty())
				val scaled = frames.firstOrNull { frame -> frame.status.shows("Scale", it.resources.displayMetrics.density) }
				assertTrue("the first frame drawn at the new scale shows the view's size and safe area: $scaled", scaled?.right == true)
			}
		}
	}

	@EmulatorOnly(Needs.SYSTEM_BARS)
	@Test
	fun edgeToEdgeTheSafeAreaIsWhatTheSystemBarsCoverAndPadsTheRoot() {
		ActivityScenario.launch(EdgeToEdgeActivity::class.java).use { scenario ->
			awaitStatus(scenario) { activity, status ->
				val view = gpuiView(activity)
				val bars = bars(view)
				val density = view.density
				view.width == view.rootView.width && view.height == view.rootView.height &&
					status.shows("Viewport", view.width / density, view.height / density) &&
					status.shows("Safe area", bars.top / density, bars.right / density, bars.bottom / density, bars.left / density) &&
					status.shows("Keyboard", 0f)
			}
			val (bars, density) = onActivity(scenario) {
				val view = gpuiView(it)
				insets(view, WindowInsetsCompat.Type.systemBars()) to view.density
			}
			assertTrue("the device has a status bar and a navigation bar: $bars", bars.top > 0 && bars.bottom > 0)

			// The root's own padding is 16 dp, and the safe area is added to it.
			val viewport = texts(scenario) { texts -> texts.any { it.text.startsWith("Viewport: ") } }
				.first { it.text.startsWith("Viewport: ") }
			assertTrue(
				"the first line is 16 dp below the status bar and 16 dp in from the left: ${viewport.bounds}",
				abs(viewport.bounds.top - (bars.top + 16 * density)) <= 1 && abs(viewport.bounds.left - (bars.left + 16 * density)) <= 1,
			)
		}
	}

	@EmulatorOnly(Needs.SYSTEM_BARS)
	@Test
	fun edgeToEdgeTheAppIsToldWhatEachKindOfSystemUiCovers() {
		ActivityScenario.launch(EdgeToEdgeActivity::class.java).use { scenario ->
			awaitStatus(scenario) { activity, status ->
				val view = gpuiView(activity)
				fun shows(label: String, type: Int): Boolean {
					val covered = insets(view, type)
					val density = view.density
					return status.shows(label, covered.top / density, covered.right / density, covered.bottom / density, covered.left / density)
				}
				shows("Status bars", WindowInsetsCompat.Type.statusBars()) &&
					shows("Navigation bars", WindowInsetsCompat.Type.navigationBars()) &&
					shows("System gestures", WindowInsetsCompat.Type.systemGestures())
			}
			val (status, gestures) = onActivity(scenario) {
				val view = gpuiView(it)
				insets(view, WindowInsetsCompat.Type.statusBars()) to insets(view, WindowInsetsCompat.Type.systemGestures())
			}
			assertTrue("the device has a status bar and gestures at its edges: $status, $gestures", status.top > 0 && gestures.bottom > 0)
		}
	}

	@EmulatorOnly(Needs.SYSTEM_BARS)
	@Test
	fun edgeToEdgeTheRightOfTheSafeAreaIsWhatTheBarsCoverOfTheView() {
		if (navigationMode != THREE_BUTTON_MODE) {
			shell("cmd overlay enable-exclusive --category $THREE_BUTTONS")
			awaitNavigationMode(THREE_BUTTON_MODE)
		}
		ActivityScenario.launch(EdgeToEdgeActivity::class.java).use { scenario ->
			turnToLandscape(scenario)
			awaitStatus(scenario) { activity, _ -> bars(gpuiView(activity)).right > 0 }
			val margin = onActivity(scenario) { bars(gpuiView(it)).right / 2 }
			assertTrue("the navigation bar is wider than a pixel or two: ${2 * margin}", margin > 1)
			scenario.onActivity { activity ->
				val view = gpuiView(activity)
				view.layoutParams = (view.layoutParams as ViewGroup.MarginLayoutParams).apply { rightMargin = margin }
			}
			awaitStatus(scenario) { activity, status ->
				val view = gpuiView(activity)
				val bars = bars(view)
				val density = view.density
				view.right == view.rootView.width - margin &&
					status.shows("Safe area", bars.top / density, (bars.right - margin) / density, bars.bottom / density, bars.left / density)
			}
		}
	}

	@EmulatorOnly(Needs.SYSTEM_BARS)
	@Test
	fun theSafeAreaHasWhatTheDisplaysCutoutCoversWhereNoBarIs() {
		if (cutoutShape.isEmpty()) {
			shell("cmd overlay enable-exclusive --category $CORNER")
			awaitCutoutShape { it.isNotEmpty() }
		}
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			scenario.onActivity {
				// Android 10 puts the cutout in the system window insets of every window but one without limits,
				// which has none (android10-release, services/core/java/com/android/server/wm/DisplayPolicy.java,
				// lines 2269 to 2281), so only there does the view learn of the cutout from the cutout alone.
				it.window.addFlags(WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS)
			}
			turnToLandscape(scenario)
			awaitStatus(scenario) { activity, status ->
				val view = gpuiView(activity)
				val bars = bars(view)
				val density = view.density
				insets(view, WindowInsetsCompat.Type.displayCutout()).left > 0 &&
					insets(view, WindowInsetsCompat.Type.systemBars()).left == 0 &&
					status.shows("Safe area", bars.top / density, bars.right / density, bars.bottom / density, bars.left / density)
			}
		}
	}

	@EmulatorOnly(Needs.SYSTEM_BARS)
	@Test
	fun edgeToEdgeEachFrameIsPaddedByTheSafeAreaItIsDrawnIn() {
		ActivityScenario.launch(EdgeToEdgeActivity::class.java).use { scenario ->
			awaitStatus(scenario) { _, status -> status.line("Viewport") != null }
			// Where the view is in each frame drawn, where its first line is, and where the root's own padding
			// of 16 dp puts that line inside the safe area: what the system bars cover of the view.
			val frames = ArrayList<Triple<Int, List<Int>, List<Int>>>()
			val (top, density) = onActivity(scenario) { activity ->
				val view = gpuiView(activity)
				val padding = (16 * view.density).toInt()
				view.viewTreeObserver.addOnPreDrawListener {
					val line = viewportLine(view) ?: return@addOnPreDrawListener true
					val bars = bars(view)
					val (x, y) = IntArray(2).also(view::getLocationInWindow)
					val padded = listOf(maxOf(bars.left, x) + padding, maxOf(bars.top, y) + padding)
					frames.add(Triple(y, line.toList(), padded))
					true
				}
				bars(view).top to view.density
			}

			// The view moves down halfway under the bars at the top, which then cover less of it, by more
			// than a frame can be off by.
			val margin = top / 2
			assertTrue("the system bars cover the top of the view: $top", margin > 1)
			scenario.onActivity { activity ->
				val view = gpuiView(activity)
				view.layoutParams = (view.layoutParams as ViewGroup.MarginLayoutParams).apply { topMargin = margin }
			}
			awaitStatus(scenario) { activity, status ->
				val view = gpuiView(activity)
				val bars = bars(view)
				view.top == margin &&
					status.shows("Safe area", (bars.top - margin) / density, bars.right / density, bars.bottom / density, bars.left / density)
			}

			scenario.onActivity {
				assertTrue("a frame is drawn with the view moved: $frames", frames.any { (y) -> y == margin })
				val wrong = frames.filter { (_, at, padded) -> at.zip(padded).any { (at, padded) -> abs(at - padded) > 1 } }
				assertTrue("no frame is drawn before its root is padded by its safe area: $wrong", wrong.isEmpty())
			}
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun edgeToEdgeTheKeyboardInsetIsHowFarTheKeyboardCoversTheView() {
		ActivityScenario.launch(EdgeToEdgeActivity::class.java).use { scenario ->
			awaitStatus(scenario) { _, status -> status.shows("Keyboard", 0f) }

			showKeyboard(scenario)
			awaitStatus(scenario) { activity, status ->
				val view = gpuiView(activity)
				val keyboard = insets(view, WindowInsetsCompat.Type.ime()).bottom
				keyboardShown(view) && keyboard > 0 && status.shows("Keyboard", keyboard / view.density)
			}

			unfocus(scenario)
			awaitStatus(scenario) { _, status -> status.shows("Keyboard", 0f) }
		}
	}

	@EmulatorOnly(Needs.SYSTEM_BARS)
	@Test
	fun hiddenSystemBarsLeaveTheSafeAreaWithTheDisplaysCutoutAndTheStableOneAsItWasInEachActivityUntilTheyShow() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val shown = awaitSafeArea(scenario, barsShown = true)
			whileToggled(scenario, "Hide bars", "Show bars") {
				awaitSafeArea(scenario, barsShown = false, stable = shown)
				scenario.recreate()
				awaitSafeArea(scenario, barsShown = false, stable = shown)
			}
			awaitSafeArea(scenario, barsShown = true)
		}
	}

	@Test
	fun theScreenIsKeptOnInEachActivityUntilTheAppLetsItSleep() {
		fun keptOn(activity: Activity) = activity.window.attributes.flags and WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON != 0
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			whileToggled(scenario, "Keep on", "Let sleep") {
				await("the window to keep the screen on") { onActivity(scenario, ::keptOn) }
				scenario.recreate()
				await("the new window to keep the screen on") { onActivity(scenario, ::keptOn) }
			}
			await("the window to let the screen sleep") { !onActivity(scenario, ::keptOn) }
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun theScreenIsLockedToLandscapeInEachActivityUntilTheAppUnlocksIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitStatus(scenario) { activity, _ -> gpuiView(activity).let { it.height > it.width } }
			whileToggled(scenario, "Landscape", "Unlock") {
				await("the screen to be landscape") { onActivity(scenario) { gpuiView(it).run { width > height } } }
				scenario.recreate()
				await("the new activity to be landscape") { onActivity(scenario) { gpuiView(it).run { width > height } } }
			}
			awaitStatus(scenario) { activity, _ -> gpuiView(activity).let { it.height > it.width } }
		}
	}

	// Skips window-focus wait because Android's first-time immersive-mode dialog steals focus.
	// Returns what covers the view. The stable safe area is to be `stable`, or what covers the view while the bars are shown.
	private fun awaitSafeArea(scenario: ActivityScenario<GpuiActivity>, barsShown: Boolean, stable: Insets? = null): Insets {
		var covered = Insets.NONE
		await("the safe area with the system bars ${if (barsShown) "shown" else "hidden"}") {
			onActivity(scenario) { activity ->
				val view = gpuiView(activity)
				val density = view.density
				val shown = insets(view, WindowInsetsCompat.Type.systemBars())
				covered = if (barsShown) bars(view) else insets(view, WindowInsetsCompat.Type.displayCutout())
				val kept = stable ?: covered
				val (x, y) = viewportLine(view) ?: IntArray(2)
				(if (barsShown) shown.top > 0 && shown.bottom > 0 else shown == Insets.NONE) &&
					Status(lines(view)).shows("Safe area", covered.top / density, covered.right / density, covered.bottom / density, covered.left / density) &&
					Status(lines(view)).shows("Stable safe area", kept.top / density, kept.right / density, kept.bottom / density, kept.left / density) &&
					abs(x - (covered.left + 16 * density)) <= 1 && abs(y - (covered.top + 16 * density)) <= 1
			}
		}
		return covered
	}

	private fun whileToggled(scenario: ActivityScenario<GpuiActivity>, on: String, off: String, block: () -> Unit) {
		fun click(label: String) {
			await("the button $label") { onActivity(scenario) { textNodeOrNull(it, label) != null } }
			onActivity(scenario) { click(it, label) }
		}
		click(on)
		try {
			block()
		} finally {
			click(off)
		}
	}

	private class Status(texts: List<String>) {
		private val lines = texts.mapNotNull { text ->
			val label = text.substringBefore(": ", "")
			if (label.isEmpty()) null else label to text.substringAfter(": ")
		}.toMap()

		fun line(label: String): String? = lines[label]

		fun shows(label: String, vararg values: Float): Boolean {
			val shown = NUMBER.findAll(line(label) ?: return false).map { it.value.toFloat() }.toList()
			return shown.size == values.size && shown.zip(values.asList()).all { (shown, value) -> abs(shown - value) <= 0.006f }
		}

		override fun toString() = lines.toString()
	}

	private fun <A : Activity> awaitStatus(scenario: ActivityScenario<A>, shows: (A, Status) -> Boolean) {
		texts(scenario) { texts -> onActivity(scenario) { shows(it, Status(texts.map(Text::text))) } }
	}

	private class Frame(val status: Status, private val size: FloatArray, private val safeArea: FloatArray) {
		val shown: Boolean get() = status.line("Viewport") != null
		val right: Boolean get() = status.shows("Viewport", *size) && status.shows("Safe area", *safeArea)

		override fun toString() = "$status, drawn at ${size.contentToString()} with a safe area of ${safeArea.contentToString()}"
	}

	private fun noteFrames(view: GpuiView, frames: MutableList<Frame>) {
		view.viewTreeObserver.addOnDrawListener {
			val density = view.density
			val bars = bars(view)
			frames += Frame(
				Status(lines(view)),
				floatArrayOf(view.width / density, view.height / density),
				floatArrayOf(bars.top / density, bars.right / density, bars.bottom / density, bars.left / density),
			)
		}
	}

	private fun lines(view: View): List<String> = if (view is GpuiView) {
		view.inspectNodes(GpuiView.FlatInspection.KIND_TEXT).mapNotNull { it.text }
	} else {
		when (view) {
			is ViewGroup -> (0 until view.childCount).flatMap { lines(view.getChildAt(it)) }
			else -> listOfNotNull(view.createAccessibilityNodeInfo().text?.toString())
		}
	}

	private fun <A : Activity> unpaddedFrames(scenario: ActivityScenario<A>): List<List<Int>> {
		val frames = ArrayList<List<Int>>()
		scenario.onActivity { activity ->
			val view = gpuiView(activity)
			view.viewTreeObserver.addOnPreDrawListener {
				val line = viewportLine(view)
				if (line != null) {
					val bars = bars(view)
					val padding = 16 * view.density
					val (x, y) = line
					if (abs(x - (bars.left + padding)) > 1 || abs(y - (bars.top + padding)) > 1) frames.add(listOf(x, y, bars.left, bars.top))
				}
				true
			}
		}
		return frames
	}

	private fun bars(view: View): Insets =
		insets(view, WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())

	// From the top left, clockwise; Android has no rounded corners before Android 12.
	private fun corners(view: View): FloatArray {
		if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return FloatArray(4)
		val clockwise = intArrayOf(
			RoundedCorner.POSITION_TOP_LEFT,
			RoundedCorner.POSITION_TOP_RIGHT,
			RoundedCorner.POSITION_BOTTOM_RIGHT,
			RoundedCorner.POSITION_BOTTOM_LEFT,
		)
		return FloatArray(4) { view.rootWindowInsets.getRoundedCorner(clockwise[it])?.radius?.toFloat() ?: 0f }
	}

	// Uses requestedOrientation rather than UiAutomation.setRotation, which API 29 SystemUI resets after density/nav overlay changes.
	private fun <A : Activity> turnToLandscape(scenario: ActivityScenario<A>) {
		onActivity(scenario) { it.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE }
	}

	private fun navigation(): String? =
		shell("cmd overlay list").lineSequence().firstOrNull { "[x] $NAVIGATION" in it }?.substringAfter("[x] ")?.trim()

	private fun cutout(): String? =
		shell("cmd overlay list").lineSequence().firstOrNull { "[x] $CUTOUT" in it }?.substringAfter("[x] ")?.trim()

	private fun cutoutShape(): String {
		val resources = InstrumentationRegistry.getInstrumentation().targetContext.resources
		return resources.getString(resources.getIdentifier("config_mainBuiltInDisplayCutout", "string", "android"))
	}

	// Overlay changes arrive asynchronously after `cmd overlay` returns and recreate activities.
	private fun awaitCutoutShape(wanted: (String) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!wanted(cutoutShape())) {
			check(SystemClock.uptimeMillis() < deadline) { "the app's resources have the cutout ${cutoutShape()}" }
			SystemClock.sleep(16)
		}
	}

	private fun navigationMode(): Int {
		val resources = InstrumentationRegistry.getInstrumentation().targetContext.resources
		return resources.getInteger(resources.getIdentifier("config_navBarInteractionMode", "integer", "android"))
	}

	private fun <A : Activity> awaitNight(scenario: ActivityScenario<A>, night: Int) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (onActivity(scenario) { it.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK } != night) {
			check(SystemClock.uptimeMillis() < deadline) {
				"the activity's configuration never took the night mode $night, where the device has ${shell("cmd uimode night").trim()}"
			}
			SystemClock.sleep(16)
		}
	}

	// Overlay changes arrive asynchronously after `cmd overlay` returns and recreate activities.
	private fun awaitNavigationMode(mode: Int) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (navigationMode() != mode) {
			check(SystemClock.uptimeMillis() < deadline) { "the app's resources are for navigation ${navigationMode()}, not $mode" }
			SystemClock.sleep(16)
		}
	}

	private fun gpuiView(activity: Activity): GpuiView = find(activity.findViewById(android.R.id.content)) { it is GpuiView } as GpuiView

	// Where the line that shows the viewport is in the window, if the view shows it.
	private fun viewportLine(view: GpuiView): IntArray? {
		val line = view.inspectNodes(GpuiView.FlatInspection.KIND_TEXT).firstOrNull { it.text?.startsWith("Viewport: ") == true }
		return line?.let {
			IntArray(2).also { out ->
				it.host.getLocationInWindow(out)
				out[0] += it.left - it.host.scrollX
				out[1] += it.top - it.host.scrollY
			}
		}
	}

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private fun <A : Activity> showKeyboard(scenario: ActivityScenario<A>) {
		tap(texts(scenario) { texts -> texts.any { it.text == HINT } }.first { it.text == HINT })
	}

	private fun textHeight(texts: List<Text>): Int = texts.first { it.text.startsWith("Scale: ") }.bounds.height()

	private val View.density: Float get() = resources.displayMetrics.density

	private fun recommended(context: Context): List<Float> {
		val accessibility = context.getSystemService(AccessibilityManager::class.java)
		val text = AccessibilityManager.FLAG_CONTENT_TEXT
		return listOf(text, text or AccessibilityManager.FLAG_CONTENT_CONTROLS).map { flags ->
			accessibility.getRecommendedTimeoutMillis(4_000, flags) / 1_000f
		}
	}

	private fun awaitTimeouts(scenario: ActivityScenario<GpuiActivity>, seconds: List<Float>) {
		await("the process to hear of the timeouts that make $seconds") { onActivity(scenario) { recommended(it) } == seconds }
	}

	private fun unfocusedBelowAndroid13(scenario: ActivityScenario<GpuiActivity>, change: () -> Unit) {
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) return change()
		scenario.moveToState(Lifecycle.State.STARTED)
		// The activity is paused before the one in front of it takes window focus.
		await("the window to lose focus") { onActivity(scenario) { !it.hasWindowFocus() } }
		change()
		scenario.moveToState(Lifecycle.State.RESUMED)
	}

	private fun putTimeoutsBack() {
		for ((name, value) in timeouts) {
			shell(if (value == "null") "settings delete secure $name" else "settings put secure $name $value")
		}
	}

	private fun shell(command: String): String =
		ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(command)).use { it.readBytes().decodeToString() }

	private companion object {
		val NUMBER = Regex("-?\\d+(\\.\\d+)?")
		const val HINT = "Type here"
		val APPEARANCE = Regex("\\w+, changed (\\d+) times")

		const val NAVIGATION = "com.android.internal.systemui.navbar."
		const val THREE_BUTTONS = "${NAVIGATION}threebutton"
		const val THREE_BUTTON_MODE = 0

		const val CUTOUT = "com.android.internal.display.cutout.emulation."
		const val CORNER = "${CUTOUT}corner"

		const val NON_INTERACTIVE_TIMEOUT = "accessibility_non_interactive_ui_timeout_ms"
		const val CLOCK = "system time_12_24"
		const val CONTRAST = "secure contrast_level"
		const val FONT_WEIGHT = "secure font_weight_adjustment"
		val SETTINGS = listOf(CLOCK, CONTRAST, FONT_WEIGHT)
		const val INTERACTIVE_TIMEOUT = "accessibility_interactive_ui_timeout_ms"
		val TIMEOUTS = listOf(NON_INTERACTIVE_TIMEOUT, INTERACTIVE_TIMEOUT)
	}
}
