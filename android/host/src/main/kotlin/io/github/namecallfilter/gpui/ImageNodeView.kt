package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.widget.ImageView
import coil3.size.Size
import kotlin.math.max
import kotlin.math.min

internal class ImageNodeView(context: Context, node: Int, private val host: GpuiView, drags: Drags) :
	ContainerView(context, node, drags),
	DrawingView {
	override var mirrored = false
		set(value) {
			field = value
			invalidate()
		}

	private var source = ""
	private var image: LoadedImage? = null
	private var fit = Wire.ObjectFit.CONTAIN
	private var grayscale = false
	var cachePolicy = Wire.ImageCachePolicy.MEMORY_AND_DISK
	private var sourceRect: Wire.SourceRect? = null
	private var part: Rect? = null
	private val placement = Matrix()

	var reportsLoad = false
		set(value) {
			field = value
			load?.let(::report)
		}

	private var load: Int? = null

	private val stillLoading = Runnable { report(Wire.ImageLoad.LOADING) }

	init {
		setWillNotDraw(false)
	}

	override fun onDraw(canvas: Canvas) {
		val drawable = image?.drawable ?: return
		val part = part
		if (part?.isEmpty == true) return
		drawCut(canvas, overflow) {
			val saved = it.save()
			it.concat(placement)
			if (part != null) it.clipRect(part)
			if (mirrored) it.scale(-1f, 1f, (part ?: drawable.bounds).exactCenterX(), 0f)
			drawable.draw(it)
			it.restoreToCount(saved)
		}
	}

	// Hide placeholder children immediately once the image loads, before Rust removes them on the next batch.
	override fun dispatchDraw(canvas: Canvas) {
		if (image?.drawable == null) super.dispatchDraw(canvas)
	}

	override fun verifyDrawable(who: Drawable): Boolean = super.verifyDrawable(who) || image?.drawable === who

	override fun getAccessibilityClassName(): CharSequence = ImageView::class.java.name

	fun source(value: String) {
		detachImage()
		source = value
		load = null
		image = if (value.isEmpty()) {
			null
		} else {
			LoadedImage(this, host.animatedImages, value, Size.ORIGINAL, failed = { ended(Wire.ImageLoad.FAILED) }) { _, drawable ->
				drawable.callback = this
				show(drawable)
				reportSize(drawable)
				ended(Wire.ImageLoad.LOADED)
			}
		}
		invalidate()
		if (isAttachedToWindow) attachImage()
	}

	fun stopLoading() {
		removeCallbacks(stillLoading)
		image?.stopLoading()
	}

	private fun attachImage() {
		val image = image ?: return
		if (image.drawable == null) postDelayed(stillLoading, LOADING_DELAY)
		image.attach(cachePolicy)
	}

	private fun detachImage() {
		removeCallbacks(stillLoading)
		image?.detach()
	}

	private fun ended(load: Int) {
		removeCallbacks(stillLoading)
		report(load)
	}

	private fun report(load: Int) {
		this.load = load
		if (reportsLoad) Bridge.nativeImageLoad(host.attachmentId, node, source, load)
	}

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		attachImage()
	}

	override fun onDetachedFromWindow() {
		detachImage()
		super.onDetachedFromWindow()
	}

	fun fit(value: Int) {
		fit = value
		image?.drawable?.let(::show)
	}

	fun grayscale(value: Boolean) {
		grayscale = value
		image?.drawable?.let(::show)
	}

	fun sourceRect(value: Wire.SourceRect?) {
		if (value == sourceRect) return
		sourceRect = value
		val drawable = image?.drawable ?: return
		show(drawable)
		reportSize(drawable)
	}

	private fun reportSize(drawable: Drawable) {
		val part = part
		host.imageLoaded(node, part?.width() ?: drawable.intrinsicWidth, part?.height() ?: drawable.intrinsicHeight)
	}

	override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
		super.onSizeChanged(width, height, oldWidth, oldHeight)
		image?.drawable?.let(::show)
	}

	private fun show(drawable: Drawable) {
		// Mutate before setting colorFilter so shared resource drawables are not tinted globally.
		drawable.mutate().colorFilter = if (grayscale) GRAY else null
		invalidate()
		part = sourceRect?.let { cut(it, drawable) }
		place(drawable, fit, width, height, resources.displayMetrics.density, layoutDirection == LAYOUT_DIRECTION_RTL, placement, part)
	}

	private companion object {
		const val LOADING_DELAY = 200L
	}
}

internal val GRAY = ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(0f) })

// The part of the drawable inside the source rect, which is empty if the rect is wholly outside it.
internal fun cut(sourceRect: Wire.SourceRect, drawable: Drawable): Rect {
	val part = Rect(0, 0, drawable.intrinsicWidth, drawable.intrinsicHeight)
	val inside = part.intersect(sourceRect.x, sourceRect.y, sourceRect.x + sourceRect.width, sourceRect.y + sourceRect.height)
	if (!inside) part.setEmpty()
	return part
}

internal fun place(drawable: Drawable, fit: Int, width: Int, height: Int, natural: Float, fromRight: Boolean, placement: Matrix, part: Rect? = null) {
	placement.reset()
	if (drawable.intrinsicWidth <= 0 || drawable.intrinsicHeight <= 0) return drawable.setBounds(0, 0, width, height)
	drawable.setBounds(0, 0, drawable.intrinsicWidth, drawable.intrinsicHeight)
	val shown = part ?: drawable.bounds
	if (shown.isEmpty) return
	val imageWidth = shown.width()
	val imageHeight = shown.height()
	val across = width.toFloat() / imageWidth
	val down = height.toFloat() / imageHeight
	fun centered(scale: Float) {
		placement.setScale(scale, scale)
		placement.postTranslate((width - imageWidth * scale) / 2, (height - imageHeight * scale) / 2)
	}
	when (fit) {
		Wire.ObjectFit.FILL -> placement.setScale(across, down)
		Wire.ObjectFit.CONTAIN -> centered(min(across, down))
		Wire.ObjectFit.COVER -> centered(max(across, down))
		Wire.ObjectFit.SCALE_DOWN -> centered(min(natural, min(across, down)))
		Wire.ObjectFit.NONE -> {
			placement.setScale(natural, natural)
			if (fromRight) placement.postTranslate(width - imageWidth * natural, 0f)
		}
		else -> throw IllegalArgumentException("unknown object fit $fit")
	}
	placement.preTranslate(-shown.left.toFloat(), -shown.top.toFloat())
}
