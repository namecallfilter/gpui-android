package io.github.namecallfilter.gpui

import android.graphics.Canvas
import android.graphics.drawable.Drawable
import android.view.View
import coil3.size.Size
import kotlin.math.abs

// A drawing that a view shows, with the images in it, and the size that the engine was last told to draw it at. `redraw` is
// told when an image has another frame.
internal class NodeDrawing(
	private val view: View,
	private val host: GpuiView,
	private val node: Int,
	private val redraw: Drawable.Callback,
) : View.OnAttachStateChangeListener {
	var drawing = Drawing(Wire.DisplayList.NONE)
		private set(value) {
			field = value
			showLayer(view)
		}

	private var reportedWidth = Float.NaN
	private var reportedHeight = Float.NaN

	private val images = HashMap<CanvasImage, LoadedImage>()

	private val density get() = view.resources.displayMetrics.density

	init {
		view.addOnAttachStateChangeListener(this)
	}

	fun unload() {
		view.removeOnAttachStateChangeListener(this)
		onViewDetachedFromWindow(view)
	}

	override fun onViewAttachedToWindow(view: View) {
		for (image in images.values) image.attach()
	}

	override fun onViewDetachedFromWindow(view: View) {
		for (image in images.values) image.detach()
	}

	// Keep already-loaded images across updates so animated drawables don't restart from frame 0.
	fun images(value: Set<CanvasImage>) {
		val gone = images.keys - value
		for (image in gone) images.remove(image)?.detach()
		for (image in value) {
			if (image in images || image.source.isEmpty()) continue
			val loaded = LoadedImage(view, host.animatedImages, image.source, Size.ORIGINAL, software = image.software) { _, drawable ->
				drawable.callback = redraw
				// Mutate before setting colorFilter so shared resource drawables are not tinted globally.
				if (image.grayscale) drawable.mutate().colorFilter = GRAY
				view.invalidate()
			}
			images[image] = loaded
			if (view.isAttachedToWindow) loaded.attach()
		}
	}

	fun holds(drawable: Drawable): Boolean = images.values.any { it.drawable === drawable }

	fun show(value: Drawing) {
		drawing = value
		reportedWidth = Float.NaN
		reportedHeight = Float.NaN
		// Only trigger place() when not yet placed or the recorded size differs from current bounds.
		val placed = (view as NodeView).placed
		if (!placed || !isFor(view.width, view.height)) {
			view.requestLayout()
			// The view's own request stops at a parent that a list has asked already, and the host then lays out its lists alone.
			if (placed) host.requestLayout()
		}
		view.invalidate()
	}

	fun show(value: FloatArray) {
		if (drawing.show(value)) view.invalidate()
	}

	fun follow(value: Drawing, channels: FloatArray?) {
		if (value !== drawing) {
			if (value.list.width == drawing.list.width && value.list.height == drawing.list.height) {
				drawing = value
				view.invalidate()
			} else {
				show(value)
			}
		}
		if (channels != null) show(channels)
	}

	fun place(width: Int, height: Int) {
		val reported = abs(width - reportedWidth) < 1f && abs(height - reportedHeight) < 1f
		if (isFor(width, height) || reported) return
		reportedWidth = width.toFloat()
		reportedHeight = height.toFloat()
		Bridge.nativeCanvasSize(host.attachmentId, node, width / density, height / density)
	}

	private fun isFor(width: Int, height: Int): Boolean =
		abs(width - drawing.list.width * density) < 1f && abs(height - drawing.list.height * density) < 1f

	fun draw(canvas: Canvas, width: Float, height: Float, mirrored: Boolean = false, content: (Canvas) -> Unit = {}) {
		drawing.draw(canvas, width, height, view.resources.displayMetrics, mirrored, { images[it]?.drawable }, content)
	}
}
