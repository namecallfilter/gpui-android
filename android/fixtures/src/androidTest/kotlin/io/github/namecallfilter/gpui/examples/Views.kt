package io.github.namecallfilter.gpui.examples

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.roundToInt

internal data class Size(val width: Int, val height: Int, val density: Float) {
	constructor(view: View) : this(view.width, view.height, view.resources.displayMetrics.density)
	constructor(node: GpuiView.FlatInspection) : this(node.width, node.height, node.density)

	fun isDp(width: Int, height: Int): Boolean = abs(this.width - width * density) <= 1 && abs(this.height - height * density) <= 1
}

internal data class Frame(val x: Int, val y: Int, val width: Int, val height: Int, val density: Float) {
	constructor(view: View) : this(view.left, view.top, view.width, view.height, view.resources.displayMetrics.density)
	constructor(node: GpuiView.FlatInspection) : this(node.left, node.top, node.width, node.height, node.density)

	fun isDp(x: Int, y: Int, width: Int, height: Int): Boolean =
		listOf(this.x to x, this.y to y, this.width to width, this.height to height).all { (pixels, dp) -> abs(pixels - dp * density) <= 1 }
}

internal class Drawn(private val bitmap: Bitmap, private val density: Float) {
	constructor(view: View) : this(
		Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also {
			dropLayers(view)
			view.draw(Canvas(it))
		},
		view.resources.displayMetrics.density,
	)

	constructor(node: GpuiView.FlatInspection) : this(
		Bitmap.createBitmap(node.width, node.height, Bitmap.Config.ARGB_8888).also { node.draw(Canvas(it)) },
		node.density,
	)

	fun at(x: Int, y: Int): Int = bitmap.getPixel(((x + 0.5f) * density).toInt(), ((y + 0.5f) * density).toInt())

	fun at(vararg points: Pair<Int, Int>): List<Int> = points.map { (x, y) -> at(x, y) }

	fun sameAs(other: Drawn): Boolean = bitmap.sameAs(other.bitmap)

	fun opaque(): Int? {
		val pixels = IntArray(bitmap.width * bitmap.height)
		bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
		return pixels.firstOrNull { it ushr 24 == 0xff }
	}
}

// Android draws a view that has a layer into a bitmap as it was when it was last drawn into one, whatever has changed in it
// since, once a hardware frame has drawn it.
@Suppress("DEPRECATION")
private fun dropLayers(view: View) {
	view.destroyDrawingCache()
	if (view is ViewGroup) for (index in 0 until view.childCount) dropLayers(view.getChildAt(index))
}

internal fun drawnAround(view: View, room: Int): Drawn {
	val density = view.resources.displayMetrics.density
	val edge = (room * density).roundToInt()
	val bitmap = Bitmap.createBitmap(view.width + 2 * edge, view.height + 2 * edge, Bitmap.Config.ARGB_8888)
	(view.parent as View).draw(Canvas(bitmap).apply { translate(edge - view.left.toFloat(), edge - view.top.toFloat()) })
	return Drawn(bitmap, density)
}

internal fun drawnAround(node: GpuiView.FlatInspection, room: Int): Drawn {
	node.view?.let { return drawnAround(it, room) }
	val density = node.density
	val edge = (room * density).roundToInt()
	val bitmap = Bitmap.createBitmap(node.width + 2 * edge, node.height + 2 * edge, Bitmap.Config.ARGB_8888)
	node.host.draw(Canvas(bitmap).apply { translate(edge - node.left.toFloat(), edge - node.top.toFloat()) })
	return Drawn(bitmap, density)
}

// Samples the compositor screenshot rather than View.draw(), so missing invalidations fail.
internal fun awaitShown(scenario: ActivityScenario<GpuiActivity>, color: Int, x: Int, y: Int, tolerance: Int = 0, view: (GpuiActivity) -> View) =
	awaitScreen(scenario, x, y, "#${Integer.toHexString(color)}, to within $tolerance,", view) { shown ->
		(0 until 32 step 8).all { abs((shown shr it and 0xff) - (color shr it and 0xff)) <= tolerance }
	}

internal fun awaitShownNode(
	scenario: ActivityScenario<GpuiActivity>,
	color: Int,
	x: Int,
	y: Int,
	tolerance: Int = 0,
	node: (GpuiActivity) -> GpuiView.FlatInspection,
) = awaitScreenNode(scenario, x, y, "#${Integer.toHexString(color)}, to within $tolerance,", node) { shown ->
	(0 until 32 step 8).all { abs((shown shr it and 0xff) - (color shr it and 0xff)) <= tolerance }
}

internal fun awaitScreen(
	scenario: ActivityScenario<GpuiActivity>,
	x: Int,
	y: Int,
	wanted: String,
	view: (GpuiActivity) -> View,
	shows: (Int) -> Boolean,
) {
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (true) {
		val (left, top) = onActivity(scenario) { activity ->
			val shown = view(activity)
			val origin = IntArray(2).also { shown.getLocationOnScreen(it) }
			val density = shown.resources.displayMetrics.density
			origin[0] + floor((x + 0.5f) * density).toInt() to origin[1] + floor((y + 0.5f) * density).toInt()
		}
		val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
		val shown = screen.getPixel(left, top)
		screen.recycle()
		if (shows(shown)) return
		check(SystemClock.uptimeMillis() < deadline) { "the screen shows #${Integer.toHexString(shown)} where $wanted should be" }
		SystemClock.sleep(50)
	}
}

internal fun awaitScreenNode(
	scenario: ActivityScenario<GpuiActivity>,
	x: Int,
	y: Int,
	wanted: String,
	node: (GpuiActivity) -> GpuiView.FlatInspection,
	shows: (Int) -> Boolean,
) {
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (true) {
		val (left, top) = onActivity(scenario) { activity ->
			val shown = node(activity)
			val origin = IntArray(2).also { shown.locationOnScreen(it) }
			val density = shown.density
			origin[0] + floor((x + 0.5f) * density).toInt() to origin[1] + floor((y + 0.5f) * density).toInt()
		}
		val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
		val shown = screen.getPixel(left, top)
		screen.recycle()
		if (shows(shown)) return
		check(SystemClock.uptimeMillis() < deadline) { "the screen shows #${Integer.toHexString(shown)} where $wanted should be" }
		SystemClock.sleep(50)
	}
}

internal fun canvases(activity: Activity): List<View> {
	val found = ArrayList<View>()
	collectCanvases(activity.findViewById(android.R.id.content), found)
	return found
}

private fun collectCanvases(view: View, found: MutableList<View>) {
	if (view.javaClass.simpleName == "CanvasNodeView") found.add(view)
	if (view is ViewGroup) for (index in 0 until view.childCount) collectCanvases(view.getChildAt(index), found)
}

private const val STILL = 1_500L

internal fun widths(view: (GpuiActivity) -> View, start: (GpuiActivity) -> Unit): List<Int> = everyFrame(view, View::getWidth, start)

internal fun <T> everyFrame(view: (GpuiActivity) -> View, read: (View) -> T, start: (GpuiActivity) -> Unit): List<T> {
	val watched = now(view)
	return frames({ read(watched) }, start)
}

// Samples in OnPreDrawListener until still for STILL ms, avoiding idle waits on continuously animating screens.
internal fun <T> frames(read: (GpuiActivity) -> T, start: (GpuiActivity) -> Unit): List<T> {
	val frames = ArrayList<Pair<Long, T>>()
	val (observer, listener) = now { activity ->
		val listener = ViewTreeObserver.OnPreDrawListener {
			frames += SystemClock.uptimeMillis() to read(activity)
			true
		}
		val observer = activity.window.decorView.viewTreeObserver
		observer.addOnPreDrawListener(listener)
		start(activity)
		observer to listener
	}
	val deadline = SystemClock.uptimeMillis() + 30_000
	while (now { frames.isEmpty() || SystemClock.uptimeMillis() - frames.last().first < STILL }) {
		check(SystemClock.uptimeMillis() < deadline) { "the screen still moves after 30 s, through ${now { frames.map { it.second } }}" }
		SystemClock.sleep(50)
	}
	return now {
		observer.removeOnPreDrawListener(listener)
		frames.map { it.second }
	}
}
