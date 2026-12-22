package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.Animatable
import android.graphics.drawable.Drawable
import android.view.View
import android.widget.ImageView
import coil3.size.Dimension
import coil3.size.Scale
import coil3.size.Size
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

internal class ImageRenderer(
	val node: Int,
	private val host: GpuiView,
	var onInvalidate: () -> Unit,
	var onAnimatedLoaded: (() -> Unit)? = null,
) : Drawable.Callback {
	var mirrored = false
		set(value) {
			if (field == value) return
			field = value
			onInvalidate()
		}

	private var source = ""
	private var requestProp = ""
	private var requested = RequestedImage.NONE
	private var requestChanged = false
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
	private val maskRect = RectF()
	private var styledWidthTag = Wire.LengthTag.AUTO
	private var styledWidth = 0f
	private var styledHeightTag = Wire.LengthTag.AUTO
	private var styledHeight = 0f
	private var width = 0
	private var height = 0
	private var scaleX = 1f
	private var scaleY = 1f
	private var rtl = host.rtl
	private var attached = false
	private var stopped = false
	private var drawing = false
	private var callbackView: View? = null

	var reportsLoad = false
		set(value) {
			field = value
			load?.let(::report)
		}

	private var load: ImageLoadReport? = null
	private val stillLoading = Runnable { report(ImageLoadReport(Wire.ImageLoad.LOADING)) }

	val hasDrawable: Boolean get() = image?.drawable != null

	val hasView: Boolean get() = callbackView != null

	val isAttached: Boolean get() = attached

	fun verifyDrawable(who: Drawable): Boolean = image?.drawable === who

	fun rebindView(view: ImageNodeView) {
		callbackView = view
		onInvalidate = { view.invalidate() }
		onAnimatedLoaded = null
		rtl = view.layoutDirection == View.LAYOUT_DIRECTION_RTL
		scaleX = view.scaleX
		scaleY = view.scaleY
		image?.rebindView(view)
		pending?.rebindView(view)
		image?.drawable?.callback = view
		if ((view.width > 0 || view.height > 0) && (view.width != width || view.height != height)) {
			setSize(view.width, view.height, rtl)
		}
		if (view.isAttachedToWindow) onAttached()
	}

	override fun invalidateDrawable(who: Drawable) {
		if (!drawing) onInvalidate()
	}

	override fun scheduleDrawable(who: Drawable, what: Runnable, `when`: Long) {
		(callbackView ?: host).scheduleDrawable(who, what, `when`)
	}

	override fun unscheduleDrawable(who: Drawable, what: Runnable) {
		(callbackView ?: host).unscheduleDrawable(who, what)
	}

	fun draw(canvas: Canvas, width: Int, height: Int, overflowX: Int, overflowY: Int, box: Box?, alpha: Float = 1f) {
		if (width != this.width || height != this.height) {
			setSize(width, height, host.rtl)
		}
		val drawable = image?.drawable ?: return
		val part = part
		if (part?.isEmpty == true) return
		val saved = canvas.save()
		if (overflowX != Wire.Overflow.VISIBLE || overflowY != Wire.Overflow.VISIBLE) {
			clipOverflow(canvas, width.toFloat(), height.toFloat(), overflowX, overflowY, box, maskRect)
		}
		canvas.concat(placement)
		if (part != null) canvas.clipRect(part)
		if (mirrored) canvas.scale(-1f, 1f, (part ?: drawable.bounds).exactCenterX(), 0f)
		if (alpha < 1f) {
			val prevAlpha = drawable.alpha
			drawing = true
			try {
				drawable.alpha = (prevAlpha * alpha).roundToInt()
				drawable.draw(canvas)
			} finally {
				drawable.alpha = prevAlpha
				drawing = false
			}
		} else {
			drawable.draw(canvas)
		}
		canvas.restoreToCount(saved)
	}

	fun source(value: String) {
		detachImage()
		source = value
		requestChanged = false
		load = null
		image = null
		imageSpec = null
		onInvalidate()
		syncLoad()
	}

	// A batch gives a node its request before its source, so a node loads its first image with it. A
	// request that changes without the source loads the image again once the node's props are applied,
	// so that it is never sent to a source that the same batch replaces.
	fun request(value: String) {
		if (value == requestProp) return
		requestProp = value
		requested = RequestedImage(value)
		requestChanged = true
	}

	fun propsApplied() {
		if (!requestChanged) return
		requestChanged = false
		if (source.isNotEmpty()) source(source)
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

	fun setScale(scaleX: Float, scaleY: Float) {
		if (this.scaleX == scaleX && this.scaleY == scaleY) return
		this.scaleX = scaleX
		this.scaleY = scaleY
		syncLoad()
	}

	fun setSize(width: Int, height: Int, rtl: Boolean) {
		if (this.width == width && this.height == height && this.rtl == rtl) return
		this.width = width
		this.height = height
		this.rtl = rtl
		image?.drawable?.let(::show)
		syncLoad()
	}

	fun stopLoading() {
		stopped = true
		host.removeCallbacks(stillLoading)
		image?.stopLoading()
		cancelPending()
	}

	fun onAttached() {
		attached = true
		syncLoad(reattach = true)
	}

	fun onDetached() {
		attached = false
		detachImage()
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

	private fun attachImage() {
		val image = image ?: return
		if (image.drawable == null) {
			host.removeCallbacks(stillLoading)
			host.postDelayed(stillLoading, LOADING_DELAY)
		}
		image.attach(cachePolicy)
	}

	private fun detachImage() {
		host.removeCallbacks(stillLoading)
		cancelPending()
		image?.detach()
	}

	private fun cancelPending() {
		pending?.detach()
		pending = null
		pendingSpec = null
	}

	private fun syncLoad(reattach: Boolean = false) {
		if (stopped || !attached || source.isEmpty()) return
		val desired = targetLoadSpec(
			styledWidthTag = styledWidthTag,
			styledWidth = styledWidth,
			styledHeightTag = styledHeightTag,
			styledHeight = styledHeight,
			viewWidth = width,
			viewHeight = height,
			density = host.resources.displayMetrics.density,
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
		val targetView = callbackView ?: host
		if (currentImage?.drawable == null) {
			if (currentImage != null && desired.size != Size.ORIGINAL) {
				if (reattach) attachImage()
				return
			}
			detachImage()
			imageSpec = desired
			lateinit var next: LoadedImage
			next = LoadedImage(
				view = targetView,
				animatedImages = host.animatedImages,
				uri = source,
				size = desired.size,
				scale = desired.scale,
				requested = requested,
				failed = { error -> if (image === next) ended(ImageLoadReport(Wire.ImageLoad.FAILED, error = error.toString())) },
			) { _, drawable ->
				if (image !== next) return@LoadedImage
				drawable.callback = callbackView ?: this
				show(drawable)
				val (width, height) = reportSize(drawable)
				ended(ImageLoadReport(Wire.ImageLoad.LOADED, width.coerceAtLeast(0), height.coerceAtLeast(0)))
				if (callbackView == null && drawable is Animatable) onAnimatedLoaded?.invoke()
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
				view = targetView,
				animatedImages = host.animatedImages,
				uri = source,
				size = desired.size,
				scale = desired.scale,
				requested = requested,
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
				drawable.callback = callbackView ?: this
				show(drawable)
				reportSize(drawable)
				if (callbackView == null && drawable is Animatable) onAnimatedLoaded?.invoke()
				syncLoad()
			}
			pending = replacement
			replacement.attach(cachePolicy)
		}
	}

	private fun ended(load: ImageLoadReport) {
		host.removeCallbacks(stillLoading)
		report(load)
	}

	private fun report(load: ImageLoadReport) {
		this.load = load
		if (reportsLoad) Bridge.nativeImageLoad(host.attachmentId, node, source, load.load, load.width, load.height, load.error)
	}

	private fun reportSize(drawable: Drawable): Pair<Int, Int> {
		val part = part
		val width = part?.width() ?: drawable.intrinsicWidth
		val height = part?.height() ?: drawable.intrinsicHeight
		host.imageLoaded(node, width, height)
		return width to height
	}

	private fun show(drawable: Drawable) {
		// Mutate before setting colorFilter so shared resource drawables are not tinted globally.
		drawable.mutate().colorFilter = if (grayscale) GRAY else null
		onInvalidate()
		val activeSourceRect = sourceRect?.takeIf { imageSpec?.size == Size.ORIGINAL || image?.isSampled == false }
		part = activeSourceRect?.let { cut(it, drawable) }
		place(drawable, fit, width.toFloat(), height.toFloat(), host.resources.displayMetrics.density, rtl, placement, part)
	}

	private companion object {
		const val LOADING_DELAY = 200L
	}
}

internal class ImageNodeView(
	context: Context,
	node: Int,
	host: GpuiView,
	drags: Drags,
	val renderer: ImageRenderer = ImageRenderer(node, host, {}),
) : ContainerView(context, node, host, drags),
	DrawingView {
	override var mirrored: Boolean
		get() = renderer.mirrored
		set(value) {
			renderer.mirrored = value
		}

	var cachePolicy: Int
		get() = renderer.cachePolicy
		set(value) {
			renderer.cachePolicy = value
		}

	var reportsLoad: Boolean
		get() = renderer.reportsLoad
		set(value) {
			renderer.reportsLoad = value
		}

	init {
		setWillNotDraw(false)
		renderer.rebindView(this)
	}

	override fun onDraw(canvas: Canvas) =
		renderer.draw(canvas, width, height, overflow.x, overflow.y, background as? Box)

	// Hide placeholder children immediately once the image loads, before Rust removes them on the next batch.
	override fun dispatchDraw(canvas: Canvas) {
		if (!renderer.hasDrawable) super.dispatchDraw(canvas)
	}

	override fun verifyDrawable(who: Drawable): Boolean = super.verifyDrawable(who) || renderer.verifyDrawable(who)

	override fun getAccessibilityClassName(): CharSequence = ImageView::class.java.name

	fun source(value: String) = renderer.source(value)

	fun request(value: String) = renderer.request(value)

	fun styledWidth(tag: Int, value: Float) = renderer.styledWidth(tag, value)

	fun styledHeight(tag: Int, value: Float) = renderer.styledHeight(tag, value)

	override fun setScaleX(scaleX: Float) {
		val changed = this.scaleX != scaleX
		super.setScaleX(scaleX)
		if (changed) renderer.setScale(this.scaleX, this.scaleY)
	}

	override fun setScaleY(scaleY: Float) {
		val changed = this.scaleY != scaleY
		super.setScaleY(scaleY)
		if (changed) renderer.setScale(this.scaleX, this.scaleY)
	}

	fun stopLoading() = renderer.stopLoading()

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		renderer.onAttached()
	}

	override fun onDetachedFromWindow() {
		renderer.onDetached()
		super.onDetachedFromWindow()
	}

	fun fit(value: Int) = renderer.fit(value)

	fun grayscale(value: Boolean) = renderer.grayscale(value)

	fun sourceRect(value: Wire.SourceRect?) = renderer.sourceRect(value)

	override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
		super.onSizeChanged(width, height, oldWidth, oldHeight)
		renderer.setSize(width, height, layoutDirection == LAYOUT_DIRECTION_RTL)
	}
}

// Where the load of an image node's image stands, as the host reports it to the app.
internal class ImageLoadReport(val load: Int, val width: Int = 0, val height: Int = 0, val error: String = "")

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

internal fun place(drawable: Drawable, fit: Int, width: Float, height: Float, natural: Float, fromRight: Boolean, placement: Matrix, part: Rect? = null) {
	placement.reset()
	if (drawable.intrinsicWidth <= 0 || drawable.intrinsicHeight <= 0) return drawable.setBounds(0, 0, width.roundToInt(), height.roundToInt())
	drawable.setBounds(0, 0, drawable.intrinsicWidth, drawable.intrinsicHeight)
	val shown = part ?: drawable.bounds
	if (shown.isEmpty) return
	val imageWidth = shown.width()
	val imageHeight = shown.height()
	val across = width / imageWidth
	val down = height / imageHeight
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
