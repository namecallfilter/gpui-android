package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.widget.ImageView
import coil3.size.Dimension
import coil3.size.Scale
import coil3.size.Size
import kotlin.math.abs
import kotlin.math.ceil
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
	private var imageSpec: ImageLoadSpec? = null
	private var pending: LoadedImage? = null
	private var pendingSpec: ImageLoadSpec? = null
	private var fit = Wire.ObjectFit.CONTAIN
	private var grayscale = false
	var cachePolicy = Wire.ImageCachePolicy.MEMORY_AND_DISK
	private var sourceRect: Wire.SourceRect? = null
	private var part: Rect? = null
	private val placement = Matrix()
	private var styledWidthTag = Wire.LengthTag.AUTO
	private var styledWidth = 0f
	private var styledHeightTag = Wire.LengthTag.AUTO
	private var styledHeight = 0f
	private var stopped = false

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
		image = null
		imageSpec = null
		invalidate()
		syncLoad()
	}

	fun styledWidth(tag: Int, value: Float) {
		if (styledWidthTag == tag && styledWidth == value) return
		styledWidthTag = tag
		styledWidth = value
		syncLoad()
	}

	fun styledHeight(tag: Int, value: Float) {
		if (styledHeightTag == tag && styledHeight == value) return
		styledHeightTag = tag
		styledHeight = value
		syncLoad()
	}

	override fun setScaleX(scaleX: Float) {
		val changed = this.scaleX != scaleX
		super.setScaleX(scaleX)
		if (changed) syncLoad()
	}

	override fun setScaleY(scaleY: Float) {
		val changed = this.scaleY != scaleY
		super.setScaleY(scaleY)
		if (changed) syncLoad()
	}

	fun stopLoading() {
		stopped = true
		removeCallbacks(stillLoading)
		image?.stopLoading()
		cancelPending()
	}

	private fun attachImage() {
		val image = image ?: return
		if (image.drawable == null) {
			removeCallbacks(stillLoading)
			postDelayed(stillLoading, LOADING_DELAY)
		}
		image.attach(cachePolicy)
	}

	private fun detachImage() {
		removeCallbacks(stillLoading)
		cancelPending()
		image?.detach()
	}

	private fun cancelPending() {
		pending?.detach()
		pending = null
		pendingSpec = null
	}

	private fun syncLoad(reattach: Boolean = false) {
		if (stopped || !isAttachedToWindow || source.isEmpty()) return
		val desired = targetLoadSpec(
			styledWidthTag = styledWidthTag,
			styledWidth = styledWidth,
			styledHeightTag = styledHeightTag,
			styledHeight = styledHeight,
			viewWidth = width,
			viewHeight = height,
			density = resources.displayMetrics.density,
			fit = fit,
			hasSourceRect = sourceRect != null,
			scaleX = scaleX,
			scaleY = scaleY,
		) ?: return
		val currentImage = image
		val activeSpec = pendingSpec ?: imageSpec
		val fullRes = currentImage?.drawable != null && pending == null && !currentImage.isSampled
		if (activeSpec != null && !needsReload(activeSpec, desired, fullRes)) {
			if (reattach) {
				if (pending != null) {
					attachImage()
					pending?.attach(cachePolicy)
				} else {
					attachImage()
				}
			}
			return
		}
		if (currentImage?.drawable == null) {
			if (currentImage != null && desired.size != Size.ORIGINAL) {
				if (reattach) attachImage()
				return
			}
			detachImage()
			imageSpec = desired
			lateinit var next: LoadedImage
			next = LoadedImage(
				view = this,
				animatedImages = host.animatedImages,
				uri = source,
				size = desired.size,
				scale = desired.scale,
				failed = { if (image === next) ended(Wire.ImageLoad.FAILED) },
			) { _, drawable ->
				if (image !== next) return@LoadedImage
				drawable.callback = this
				show(drawable)
				reportSize(drawable)
				ended(Wire.ImageLoad.LOADED)
				syncLoad()
			}
			image = next
			attachImage()
		} else {
			if (reattach) attachImage()
			if (pending != null && desired.size != Size.ORIGINAL) {
				if (reattach) pending?.attach(cachePolicy)
				return
			}
			cancelPending()
			pendingSpec = desired
			lateinit var replacement: LoadedImage
			replacement = LoadedImage(
				view = this,
				animatedImages = host.animatedImages,
				uri = source,
				size = desired.size,
				scale = desired.scale,
				failed = {
					if (pending === replacement) {
						pending = null
						pendingSpec = null
					}
				},
			) { _, drawable ->
				if (pending !== replacement) return@LoadedImage
				pending = null
				pendingSpec = null
				image?.detach()
				image = replacement
				imageSpec = desired
				drawable.callback = this
				show(drawable)
				reportSize(drawable)
				syncLoad()
			}
			pending = replacement
			replacement.attach(cachePolicy)
		}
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
		syncLoad(reattach = true)
	}

	override fun onDetachedFromWindow() {
		detachImage()
		super.onDetachedFromWindow()
	}

	fun fit(value: Int) {
		if (fit == value) return
		fit = value
		image?.drawable?.let(::show)
		syncLoad()
	}

	fun grayscale(value: Boolean) {
		grayscale = value
		image?.drawable?.let(::show)
	}

	fun sourceRect(value: Wire.SourceRect?) {
		if (value == sourceRect) return
		sourceRect = value
		syncLoad()
		if (pending == null) {
			image?.drawable?.let {
				show(it)
				reportSize(it)
			}
		}
	}

	private fun reportSize(drawable: Drawable) {
		val part = part
		host.imageLoaded(node, part?.width() ?: drawable.intrinsicWidth, part?.height() ?: drawable.intrinsicHeight)
	}

	override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
		super.onSizeChanged(width, height, oldWidth, oldHeight)
		image?.drawable?.let(::show)
		syncLoad()
	}

	private fun show(drawable: Drawable) {
		// Mutate before setting colorFilter so shared resource drawables are not tinted globally.
		drawable.mutate().colorFilter = if (grayscale) GRAY else null
		invalidate()
		val activeSourceRect = sourceRect?.takeIf { imageSpec?.size == Size.ORIGINAL || image?.isSampled == false }
		part = activeSourceRect?.let { cut(it, drawable) }
		place(drawable, fit, width, height, resources.displayMetrics.density, layoutDirection == LAYOUT_DIRECTION_RTL, placement, part)
	}

	private companion object {
		const val LOADING_DELAY = 200L
	}
}

internal data class ImageLoadSpec(val size: Size, val scale: Scale)

internal const val IMAGE_RELOAD_GROWTH = 1.25f

internal fun targetLoadSpec(
	styledWidthTag: Int,
	styledWidth: Float,
	styledHeightTag: Int,
	styledHeight: Float,
	viewWidth: Int,
	viewHeight: Int,
	density: Float,
	fit: Int,
	hasSourceRect: Boolean,
	scaleX: Float = 1f,
	scaleY: Float = 1f,
): ImageLoadSpec? {
	if (hasSourceRect || fit == Wire.ObjectFit.NONE || (fit == Wire.ObjectFit.SCALE_DOWN && density < 1f)) {
		return ImageLoadSpec(Size.ORIGINAL, Scale.FIT)
	}
	val widthAuto = styledWidthTag == Wire.LengthTag.AUTO
	val heightAuto = styledHeightTag == Wire.LengthTag.AUTO
	if (widthAuto && heightAuto) return ImageLoadSpec(Size.ORIGINAL, Scale.FIT)
	if (widthAuto) {
		if (styledHeightTag != Wire.LengthTag.DP) return ImageLoadSpec(Size.ORIGINAL, Scale.FIT)
		val targetHeight = max(ceil(styledHeight * density).toInt(), viewHeight)
		if (targetHeight <= 0) return null
		return ImageLoadSpec(Size(Dimension.Undefined, scaledDimension(targetHeight, scaleY)), Scale.FIT)
	}
	if (heightAuto) {
		if (styledWidthTag != Wire.LengthTag.DP) return ImageLoadSpec(Size.ORIGINAL, Scale.FIT)
		val targetWidth = max(ceil(styledWidth * density).toInt(), viewWidth)
		if (targetWidth <= 0) return null
		return ImageLoadSpec(Size(scaledDimension(targetWidth, scaleX), Dimension.Undefined), Scale.FIT)
	}
	if (viewWidth <= 0 || viewHeight <= 0) return null
	val targetWidth = scaledDimension(viewWidth, scaleX)
	val targetHeight = scaledDimension(viewHeight, scaleY)
	if (targetWidth == Dimension.Undefined && targetHeight == Dimension.Undefined) {
		return ImageLoadSpec(Size.ORIGINAL, Scale.FIT)
	}
	val scale = if (fit == Wire.ObjectFit.COVER || fit == Wire.ObjectFit.FILL) Scale.FILL else Scale.FIT
	return ImageLoadSpec(Size(targetWidth, targetHeight), scale)
}

private fun scaledDimension(pixels: Int, scale: Float): Dimension {
	val factor = max(abs(scale), 1f)
	if (!factor.isFinite()) return Dimension.Undefined
	val scaled = ceil(pixels.toDouble() * factor.toDouble())
	if (!scaled.isFinite() || scaled > Int.MAX_VALUE) return Dimension.Undefined
	return Dimension.Pixels(scaled.toInt())
}

internal fun needsReload(current: ImageLoadSpec, desired: ImageLoadSpec, fullResolution: Boolean): Boolean {
	if (fullResolution || current.size == Size.ORIGINAL) return false
	if (desired.size == Size.ORIGINAL) return true
	if (current.scale == Scale.FIT && desired.scale == Scale.FILL) return true
	return dimensionGrew(current.size.width, desired.size.width) || dimensionGrew(current.size.height, desired.size.height)
}

private fun dimensionGrew(current: Dimension, desired: Dimension): Boolean = when (current) {
	Dimension.Undefined -> false
	is Dimension.Pixels -> when (desired) {
		Dimension.Undefined -> true
		is Dimension.Pixels -> desired.px > current.px * IMAGE_RELOAD_GROWTH
	}
}

internal val GRAY by lazy { ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(0f) }) }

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
