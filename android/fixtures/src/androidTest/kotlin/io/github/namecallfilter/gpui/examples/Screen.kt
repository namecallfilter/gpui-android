package io.github.namecallfilter.gpui.examples

import android.accessibilityservice.AccessibilityServiceInfo
import android.animation.ValueAnimator
import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Rect
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.util.Log
import android.view.InputDevice
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import androidx.annotation.RequiresApi
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView

internal data class Text(val text: String, val bounds: Rect)

// Waits for window focus too; before focus, injected touches land on the window behind.
internal fun <A : Activity> texts(
	scenario: ActivityScenario<A>,
	settled: (A) -> Boolean = { true },
	ready: (List<Text>) -> Boolean,
): List<Text> {
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (true) {
		val (texts, shown) = onActivity(scenario) { activity ->
			val texts = ArrayList<Text>()
			collect(activity.findViewById(android.R.id.content), texts)
			texts to (activity.hasWindowFocus() && settled(activity))
		}
		if (shown && ready(texts) && texts.none { it.bounds.isEmpty }) return texts
		check(SystemClock.uptimeMillis() < deadline) { "the app showed $texts, and the window manager has ${focus()}" }
		SystemClock.sleep(16)
	}
}

private fun focus(): String = shell("dumpsys window").lineSequence().first { "mCurrentFocus" in it }.trim()

internal fun shell(command: String): String {
	val output = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
	return ParcelFileDescriptor.AutoCloseInputStream(output).use { it.readBytes().decodeToString() }
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
internal fun setAppLocale(locale: String) {
	val app = InstrumentationRegistry.getInstrumentation().targetContext.packageName
	shell("cmd locale set-app-locales $app --locales $locale".trim())
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
internal fun inArabic(test: () -> Unit) {
	setAppLocale("ar-EG")
	try {
		test()
	} finally {
		setAppLocale("")
	}
}

private fun collect(view: View, texts: MutableList<Text>) {
	if (view is GpuiView) {
		for (node in view.inspectNodes(GpuiView.FlatInspection.KIND_TEXT_AND_INPUT)) {
			val text = node.text ?: continue
			val bounds = Rect()
			val inSight = node.globalVisibleRect(bounds)
			if (inSight || !node.isLaidOut) texts.add(Text(text, bounds))
		}
		collectNativeTexts(view, texts)
		return
	}
	if (view is ViewGroup) {
		for (index in 0 until view.childCount) collect(view.getChildAt(index), texts)
		return
	}
	val text = view.createAccessibilityNodeInfo().text ?: return
	val bounds = Rect()
	val inSight = view.getGlobalVisibleRect(bounds)
	if (inSight || !view.isLaidOut) texts.add(Text(text.toString(), bounds))
}

private fun collectNativeTexts(view: View, texts: MutableList<Text>) {
	if (view.javaClass.simpleName == "NativeSlotView" && view is ViewGroup) {
		for (index in 0 until view.childCount) collect(view.getChildAt(index), texts)
		return
	}
	if (view is ViewGroup) {
		for (index in 0 until view.childCount) collectNativeTexts(view.getChildAt(index), texts)
	}
}

internal fun <A : Activity, T> onActivity(scenario: ActivityScenario<A>, read: (A) -> T): T {
	var result: T? = null
	scenario.onActivity { result = read(it) }
	@Suppress("UNCHECKED_CAST")
	return result as T
}

// Avoids ActivityScenario.onActivity()'s idle wait when continuous frames keep slow devices busy.
internal fun <T> now(read: (GpuiActivity) -> T): T {
	var result: Result<T>? = null
	InstrumentationRegistry.getInstrumentation().runOnMainSync {
		// Rethrow on the test thread so a failure fails the test instead of crashing the process.
		result = runCatching {
			read(ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).single() as GpuiActivity)
		}
	}
	return result!!.getOrThrow()
}

// Launches Cover in another process so the system stops the activity without waiting for this process's main thread to be idle.
internal fun <T> whileStopped(stopped: () -> T): T {
	val activity = now { it }
	val context = InstrumentationRegistry.getInstrumentation().context
	val cover = Intent(context, Cover::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
	context.startActivity(cover)
	awaitStage(activity, Stage.STOPPED)
	try {
		return stopped()
	} finally {
		context.startActivity(cover.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP))
		awaitStage(activity, Stage.RESUMED)
	}
}

// Stopping can take up to ~6 s on a loaded emulator while the cover process starts.
internal fun awaitStage(activity: Activity, stage: Stage) {
	val start = SystemClock.uptimeMillis()
	while (true) {
		var seen: Stage? = null
		InstrumentationRegistry.getInstrumentation().runOnMainSync {
			seen = ActivityLifecycleMonitorRegistry.getInstance().getLifecycleStageOf(activity)
		}
		if (seen == stage) return
		val waited = SystemClock.uptimeMillis() - start
		check(waited < 30_000) { "the activity is still $seen after $waited ms, not $stage" }
		SystemClock.sleep(16)
	}
}

internal fun tap(text: Text) {
	val down = SystemClock.uptimeMillis()
	touch(text, MotionEvent.ACTION_DOWN, down)
	touch(text, MotionEvent.ACTION_UP, down)
}

internal fun tap(x: Int, y: Int) = tap(Text("", Rect(x, y, x, y)))

internal fun hover(
	scenario: ActivityScenario<GpuiActivity>,
	action: Int,
	x: Int,
	y: Int,
	tool: Int = MotionEvent.TOOL_TYPE_MOUSE,
) = onActivity(scenario) {
	val window = IntArray(2).also { at -> it.window.decorView.getLocationOnScreen(at) }
	val pointer = MotionEvent.PointerProperties().apply { toolType = tool }
	val coords = MotionEvent.PointerCoords().apply {
		this.x = (x - window[0]).toFloat()
		this.y = (y - window[1]).toFloat()
	}
	val source = if (tool == MotionEvent.TOOL_TYPE_STYLUS) InputDevice.SOURCE_STYLUS else InputDevice.SOURCE_MOUSE
	val time = SystemClock.uptimeMillis()
	val event = MotionEvent.obtain(time, time, action, 1, arrayOf(pointer), arrayOf(coords), 0, 0, 1f, 1f, 0, 0, source, 0)
	it.window.decorView.dispatchGenericMotionEvent(event)
	event.recycle()
}

internal fun touch(text: Text, action: Int, downTime: Long) {
	val event = motion(text, action, downTime)
	inject(event)
	event.recycle()
}

// Retries ACTION_DOWN for up to 5 s while a closing transition or IME window still intercepts input
// (Android drops events >10 s old); fails immediately on move/up.
internal fun inject(event: MotionEvent) {
	val deadline = SystemClock.uptimeMillis() + 5_000
	while (true) {
		try {
			InstrumentationRegistry.getInstrumentation().sendPointerSync(event)
			return
		} catch (error: IllegalArgumentException) {
			// Android reports the cross-window rejection reason only in the exception message.
			val elsewhere = "was not directed at a window owned by uid" in error.message.orEmpty()
			if (!elsewhere || event.actionMasked != MotionEvent.ACTION_DOWN) throw error
			val point = "(${event.x}, ${event.y})"
			if (SystemClock.uptimeMillis() >= deadline) {
				throw IllegalStateException(
					"for five seconds Android refused a touch at $point as not over the app's window, and the window " +
						"manager has ${focus()}",
					error,
				)
			}
			Log.w(TAG, "Android refused a touch at $point as not over the app's window; sending it again")
			SystemClock.sleep(100)
		}
	}
}

private const val TAG = "Screen"

internal fun motion(text: Text, action: Int, downTime: Long): MotionEvent {
	val x = text.bounds.exactCenterX()
	val y = text.bounds.exactCenterY()
	val event = MotionEvent.obtain(downTime, SystemClock.uptimeMillis(), action, x, y, 0)
	event.source = InputDevice.SOURCE_TOUCHSCREEN
	return event
}

internal fun second(action: Int): Int = action or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT)

internal fun fingers(action: Int, downTime: Long, vararg fingers: Pair<Int, Text>) {
	val properties = Array(fingers.size) { index ->
		MotionEvent.PointerProperties().also {
			it.id = fingers[index].first
			it.toolType = MotionEvent.TOOL_TYPE_FINGER
		}
	}
	val coords = Array(fingers.size) { index ->
		MotionEvent.PointerCoords().also {
			it.x = fingers[index].second.bounds.exactCenterX()
			it.y = fingers[index].second.bounds.exactCenterY()
			it.pressure = 1f
			it.size = 1f
		}
	}
	val event = MotionEvent.obtain(
		downTime,
		SystemClock.uptimeMillis(),
		action,
		fingers.size,
		properties,
		coords,
		0,
		0,
		1f,
		1f,
		0,
		0,
		InputDevice.SOURCE_TOUCHSCREEN,
		0,
	)
	inject(event)
	event.recycle()
}

// Dispatches directly to the activity so an IME cannot intercept hardware keys.
internal fun type(activity: Activity, text: String) {
	val keys = checkNotNull(KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD).getEvents(text.toCharArray())) {
		"no keys type \"$text\""
	}
	for (key in keys) activity.dispatchKeyEvent(key)
}

// Finishes composing text first; Gboard on API 29 wraps the word at the cursor in a composing span.
internal fun commit(input: View, text: String) {
	input.onCreateInputConnection(EditorInfo())!!.run {
		finishComposingText()
		commitText(text, 1)
	}
}

// Dispatches directly to the activity, bypassing WindowManager focus routing and touch-mode exit.
internal fun press(activity: Activity, code: Int, meta: Int = 0) {
	val now = SystemClock.uptimeMillis()
	for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
		activity.dispatchKeyEvent(KeyEvent(now, now, action, code, 0, meta))
	}
}

// Instrumentation.setInTouchMode only updates WindowManager before API 33; requestFocusFromTouch updates the live window.
internal fun <A : Activity> leaveTouchMode(scenario: ActivityScenario<A>) {
	scenario.onActivity { activity ->
		val window = activity.window.decorView
		(window.findFocus() ?: window).requestFocusFromTouch()
	}
}

internal fun insets(view: View, types: Int): Insets = rootInsets(view).getInsets(types)

internal fun <A : Activity> unfocus(scenario: ActivityScenario<A>) {
	await("nothing to have focus and the keyboard to be down") {
		onActivity(scenario) { activity ->
			val window = activity.window.decorView
			WindowCompat.getInsetsController(activity.window, window).hide(WindowInsetsCompat.Type.ime())
			window.findFocus()?.clearFocus()
			window.findFocus() == null && !keyboardShown(window)
		}
	}
	awaitKeyboardGone(scenario)
}

// InputDispatcher keeps routing touches to the IME window while it slides out, even after insets report it hidden.
internal fun <A : Activity> awaitKeyboardGone(scenario: ActivityScenario<A>) {
	await("the keyboard to go") { !onActivity(scenario) { keyboardShown(it.window.decorView) } }
	// DroidSim has no input method, whose window could take touches.
	if (shell("settings get secure default_input_method").trim() == "null") return
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (true) {
		val windows = shell("dumpsys input").lines().filter { DISPATCHED_WINDOW.containsMatchIn(it) }
		// API 29 reports visibility as `visible=true`; API 37 uses `inputConfig=` without `NOT_VISIBLE`.
		check(windows.any { "visible=" in it || "inputConfig=" in it }) { "dumpsys input tells no window's visibility: $windows" }
		val keyboard = windows.filter { "InputMethod" in it && ("visible=true" in it || "inputConfig=" in it && "NOT_VISIBLE" !in it) }
		if (keyboard.isEmpty()) return
		check(SystemClock.uptimeMillis() < deadline) { "the keyboard's window still took touches after ten seconds: $keyboard" }
		SystemClock.sleep(16)
	}
}

private val DISPATCHED_WINDOW = Regex("""^\s*\d+: name=""")

private fun rootInsets(view: View): WindowInsetsCompat =
	checkNotNull(ViewCompat.getRootWindowInsets(view)) { "$view is in no window" }

internal fun stateDescription(info: AccessibilityNodeInfo): String? =
	AccessibilityNodeInfoCompat.wrap(info).stateDescription?.toString()

internal fun click(activity: GpuiActivity, label: String) = click(element(activity, label), label)

internal fun click(view: View, label: String) {
	check(view.performAccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, null)) { "$label cannot be clicked" }
}

internal fun color(activity: GpuiActivity, label: String): Int {
	val target = boxOrNull(activity, label)
	if (target != null) {
		val bitmap = Bitmap.createBitmap(target.width, target.height, Bitmap.Config.ARGB_8888)
		target.draw(Canvas(bitmap))
		return bitmap.getPixel(0, 0)
	}
	val element = element(activity, label)
	val bitmap = Bitmap.createBitmap(element.width, element.height, Bitmap.Config.ARGB_8888)
	element.draw(Canvas(bitmap))
	return bitmap.getPixel(0, 0)
}

internal fun textView(activity: GpuiActivity, text: String): View =
	checkNotNull(textViewOrNull(activity, text)) { "nothing shows $text" }

internal fun textViewOrNull(activity: GpuiActivity, text: String): View? = find(activity.findViewById(android.R.id.content), text)

internal fun gpuiView(activity: GpuiActivity): GpuiView =
	checkNotNull(findGpui(activity.findViewById(android.R.id.content))) { "no GpuiView in activity" }

internal fun gpuiViewOrNull(activity: GpuiActivity): GpuiView? = findGpui(activity.findViewById(android.R.id.content))

private fun findGpui(view: View): GpuiView? {
	if (view is GpuiView) return view
	if (view !is ViewGroup) return null
	return (0 until view.childCount).firstNotNullOfOrNull { findGpui(view.getChildAt(it)) }
}

internal fun textNode(activity: GpuiActivity, text: String): GpuiView.FlatInspection =
	checkNotNull(textNodeOrNull(activity, text)) { "nothing shows $text" }

internal fun textNodeOrNull(activity: GpuiActivity, text: String): GpuiView.FlatInspection? =
	gpuiViewOrNull(activity)?.inspectText(text)

internal fun box(activity: GpuiActivity, label: String): GpuiView.FlatInspection =
	checkNotNull(boxOrNull(activity, label)) { "nothing shows $label" }

internal fun boxOrNull(activity: GpuiActivity, label: String): GpuiView.FlatInspection? =
	gpuiViewOrNull(activity)?.inspectBoxForText(label)

internal fun parentBox(activity: GpuiActivity, node: GpuiView.FlatInspection): GpuiView.FlatInspection =
	checkNotNull(gpuiView(activity).inspectParent(node.nodeId)) { "no parent box for node ${node.nodeId}" }

internal fun neighborNode(activity: GpuiActivity, text: String, places: Int): GpuiView.FlatInspection =
	checkNotNull(gpuiViewOrNull(activity)?.inspectNeighborOfText(text, places)) { "no neighbor $places from $text" }

internal fun neighbor(activity: GpuiActivity, text: String, places: Int): View {
	val view = textView(activity, text)
	val parent = view.parent as ViewGroup
	return parent.getChildAt(parent.indexOfChild(view) + places)
}

internal fun element(activity: GpuiActivity, label: String): View =
	checkNotNull(elementOrNull(activity, label)) { "nothing shows $label" }

internal fun described(activity: GpuiActivity, label: String): View =
	checkNotNull(describedOrNull(activity, label)) { "nothing is labelled $label" }

internal fun inputs(activity: GpuiActivity): List<EditText> {
	val inputs = ArrayList<EditText>()
	collectInputs(activity.findViewById(android.R.id.content), inputs)
	return inputs
}

private fun collectInputs(view: View, inputs: MutableList<EditText>) {
	when (view) {
		is EditText -> inputs.add(view)
		is ViewGroup -> for (index in 0 until view.childCount) collectInputs(view.getChildAt(index), inputs)
	}
}

internal fun describedOrNull(activity: GpuiActivity, label: String): View? {
	val found = ArrayList<View>()
	activity.findViewById<View>(android.R.id.content).findViewsWithText(found, label, View.FIND_VIEWS_WITH_CONTENT_DESCRIPTION)
	return found.firstOrNull { it.contentDescription?.toString() == label }
}

internal fun elementOrNull(activity: GpuiActivity, label: String): View? =
	textViewOrNull(activity, label)?.parent as View? ?: textNodeOrNull(activity, label)?.host

internal fun reattach(activity: Activity) {
	val content = activity.findViewById<ViewGroup>(android.R.id.content)
	val view = content.getChildAt(0)
	content.removeView(view)
	content.addView(view)
}

internal fun accessibleTexts(): Set<String> {
	val texts = LinkedHashSet<String>()
	InstrumentationRegistry.getInstrumentation().uiAutomation.rootInActiveWindow?.let { collectAccessible(it, texts) }
	return texts
}

private fun collectAccessible(node: AccessibilityNodeInfo, texts: MutableSet<String>) {
	node.text?.let { texts.add(it.toString()) }
	for (index in 0 until node.childCount) node.getChild(index)?.let { collectAccessible(it, texts) }
}

internal fun keyboardShown(view: View): Boolean = rootInsets(view).isVisible(WindowInsetsCompat.Type.ime())

// UiAutomation includes unimportant views by default; clear the flag to match a screen reader.
internal fun <T> asAScreenReader(block: () -> T): T {
	val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
	val info = automation.serviceInfo
	val flags = info.flags
	info.flags = flags and AccessibilityServiceInfo.FLAG_INCLUDE_NOT_IMPORTANT_VIEWS.inv()
	automation.serviceInfo = info
	try {
		return block()
	} finally {
		info.flags = flags
		automation.serviceInfo = info
	}
}

// Requests touch exploration on the shared UiAutomation service and restores it on exit; callers must use a11y actions inside block.
internal fun <T> withTouchExploration(block: () -> T): T {
	val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
	val info = automation.serviceInfo
	val flags = info.flags
	info.flags = flags or AccessibilityServiceInfo.FLAG_REQUEST_TOUCH_EXPLORATION_MODE
	automation.serviceInfo = info
	try {
		await("touch exploration to be on") { touchExploration() }
		return block()
	} finally {
		info.flags = flags
		automation.serviceInfo = info
		await("touch exploration to be off") { !touchExploration() }
	}
}

private fun touchExploration(): Boolean =
	InstrumentationRegistry.getInstrumentation().targetContext.getSystemService(AccessibilityManager::class.java)
		.isTouchExplorationEnabled

internal fun servicesOn(scenario: ActivityScenario<GpuiActivity>) {
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (!onActivity(scenario) { it.getSystemService(AccessibilityManager::class.java).isEnabled }) {
		check(SystemClock.uptimeMillis() < deadline) { "the app never heard that a service is on" }
		SystemClock.sleep(16)
	}
}

internal fun await(what: String, done: () -> Boolean) {
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (!done()) {
		check(SystemClock.uptimeMillis() < deadline) { "waited ten seconds for $what" }
		SystemClock.sleep(16)
	}
}

// A process only receives animator_duration_scale updates once it has a shown window.
internal fun awaitAnimators(scenario: ActivityScenario<GpuiActivity>, on: Boolean) {
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (ValueAnimator.areAnimatorsEnabled() != on) {
		check(SystemClock.uptimeMillis() < deadline) { "animators are still ${if (on) "off" else "on"}" }
		SystemClock.sleep(16)
	}
}

internal fun animations(scenario: ActivityScenario<GpuiActivity>, on: Boolean) {
	shell("settings put global animator_duration_scale ${if (on) 1 else 0}")
	awaitAnimators(scenario, on)
}

// Toggles scale after launch so ActivityScenario launch/close idle waits don't hang on infinite frame loops.
internal fun withAnimators(scenario: ActivityScenario<GpuiActivity>, durationScale: Int = 1, test: () -> Unit) {
	val scale = shell("settings get global animator_duration_scale").trim()
	shell("settings put global animator_duration_scale $durationScale")
	awaitAnimators(scenario, on = durationScale != 0)
	try {
		test()
	} finally {
		shell(if (scale == "null") "settings delete global animator_duration_scale" else "settings put global animator_duration_scale $scale")
		awaitAnimators(scenario, on = scale == "null" || scale.toFloat() != 0f)
	}
}

private fun find(view: View, text: String): View? {
	if (view is ViewGroup) {
		return (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), text) }
	}
	return view.takeIf { it.createAccessibilityNodeInfo().text?.toString() == text }
}
