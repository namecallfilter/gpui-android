package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.util.Log
import android.util.LruCache
import android.view.View
import androidx.core.graphics.PathParser
import com.caverock.androidsvg.RenderOptions
import com.caverock.androidsvg.SVG
import com.caverock.androidsvg.SVGParseException
import kotlin.math.roundToInt

internal class SvgRenderer(var onInvalidate: () -> Unit) {
	var mirrored = false
		set(value) {
			if (field == value) return
			field = value
			onInvalidate()
		}

	private var document = ""
	private var vector: VectorPath? = null
	private var mask: Bitmap? = null
	private var width = 0
	private val maskRect = RectF()

	private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
		style = Paint.Style.FILL
		color = argb(Wire.Defaults.TEXT_COLOR)
	}

	fun document(value: String) {
		if (value == document) return
		document = value
		renderMask()
	}

	fun vectorPath(value: Wire.SvgPath?) {
		val next = value?.let(::vectorOf)
		if (next === vector) return
		vector = next
		onInvalidate()
	}

	val color: Int get() = paint.color

	fun color(argb: Int) {
		if (paint.color == argb) return
		paint.color = argb
		onInvalidate()
	}

	fun setSize(width: Int) {
		if (this.width == width) return
		this.width = width
		if (document.isNotEmpty()) renderMask()
	}

	private fun renderMask() {
		mask = if (document.isEmpty() || width == 0) null else maskOf(document, width)
		onInvalidate()
	}

	fun draw(canvas: Canvas, width: Int, height: Int, overflowX: Int, overflowY: Int, box: Box?, alpha: Float = 1f) {
		if (width != this.width) {
			this.width = width
			if (document.isNotEmpty()) mask = if (width == 0) null else maskOf(document, width)
		}
		val vector = vector
		val mask = if (vector == null) mask else null
		if (vector == null && mask == null) return
		if (vector != null && width == 0) return

		val saved = canvas.save()
		if (overflowX != Wire.Overflow.VISIBLE || overflowY != Wire.Overflow.VISIBLE) {
			clipOverflow(canvas, width.toFloat(), height.toFloat(), overflowX, overflowY, box, maskRect)
		}
		if (mirrored) {
			canvas.translate(width.toFloat(), 0f)
			canvas.scale(-1f, 1f)
		}
		val savedColor = paint.color
		if (alpha < 1f) paint.alpha = (paint.alpha * alpha).roundToInt()
		if (vector != null) {
			val scale = width.toFloat() / vector.width
			val dy = (height - vector.height * scale) / 2f
			canvas.translate(0f, dy)
			canvas.scale(scale, scale)
			canvas.clipRect(0f, 0f, vector.width, vector.height)
			canvas.drawPath(vector.path, paint)
		} else if (mask != null) {
			// Paint color tints an ALPHA_8 mask bitmap.
			canvas.drawBitmap(mask, 0f, ((height - mask.height) / 2).toFloat(), paint)
		}
		paint.color = savedColor
		canvas.restoreToCount(saved)
	}

	private class VectorPath(val path: Path, val width: Float, val height: Float)

	private companion object {
		const val TAG = "gpui"
		const val VECTOR_CACHE_SIZE = 256
		const val HIDE_TEXT_CSS = "text, tspan { display: none !important; }"

		val vectors = LruCache<Wire.SvgPath, VectorPath>(VECTOR_CACHE_SIZE)

		val masks by lazy {
			object : LruCache<Pair<String, Int>, Bitmap>(4 shl 20) {
				override fun sizeOf(key: Pair<String, Int>, value: Bitmap) = value.byteCount
			}
		}

		fun vectorOf(spec: Wire.SvgPath): VectorPath? {
			if (spec.data.isEmpty() ||
				!spec.minX.isFinite() ||
				!spec.minY.isFinite() ||
				!spec.width.isFinite() ||
				!spec.height.isFinite() ||
				spec.width <= 0f ||
				spec.height <= 0f
			) {
				return null
			}
			vectors.get(spec)?.let { return it }
			val path = try {
				PathParser.createPathFromPathData(spec.data)
			} catch (error: RuntimeException) {
				Log.e(TAG, "failed to parse SVG path: ${error.message}")
				return null
			}
			if (spec.minX != 0f || spec.minY != 0f) path.offset(-spec.minX, -spec.minY)
			return VectorPath(path, spec.width, spec.height).also { vectors.put(spec, it) }
		}

		fun maskOf(document: String, width: Int): Bitmap? {
			if (width <= 0 || width > MAX_SVG_MASK_DIMENSION) return null
			val key = Pair(document, width)
			masks.get(key)?.let { return it }
			var argb: Bitmap? = null
			return try {
				val svg = SVG.getFromString(document)
				val viewBox = svg.documentViewBox
				val docWidth = svg.documentWidth
				val docHeight = svg.documentHeight
				val (svgWidth, svgHeight) = when {
					docWidth > 0f && docHeight > 0f -> docWidth to docHeight
					viewBox != null && viewBox.width() > 0f && viewBox.height() > 0f -> viewBox.width() to viewBox.height()
					else -> return null
				}
				val scaledHeight = scaledMaskHeight(svgWidth, svgHeight, width) ?: return null
				if (viewBox == null) svg.setDocumentViewBox(0f, 0f, svgWidth, svgHeight)
				svg.setDocumentWidth("100%")
				svg.setDocumentHeight("100%")
				argb = Bitmap.createBitmap(width, scaledHeight, Bitmap.Config.ARGB_8888)
				val options = RenderOptions.create()
					.css(HIDE_TEXT_CSS)
					.viewPort(0f, 0f, width.toFloat(), scaledHeight.toFloat())
				svg.renderToCanvas(Canvas(argb), options)
				argb.extractAlpha().also { masks.put(key, it) }
			} catch (error: SVGParseException) {
				Log.e(TAG, "failed to render an SVG $width pixels wide: ${error.message}")
				null
			} catch (error: IllegalArgumentException) {
				Log.e(TAG, "failed to render an SVG $width pixels wide: ${error.message}")
				null
			} finally {
				argb?.recycle()
			}
		}
	}
}

internal class SvgNodeView(
	context: Context,
	override val node: Int,
	private val host: GpuiView,
	val renderer: SvgRenderer = SvgRenderer {},
) : View(context),
	DrawingView,
	OverflowView {
	class InspectionCompanion : NodeInspection<SvgNodeView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var occludes = false
	override val overflow = Overflow(this)
	override var mirrored: Boolean
		get() = renderer.mirrored
		set(value) {
			renderer.mirrored = value
		}

	init {
		renderer.onInvalidate = ::invalidate
	}

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
	}

	fun document(value: String) = renderer.document(value)

	fun vectorPath(value: Wire.SvgPath?) = renderer.vectorPath(value)

	val color: Int get() = renderer.color

	fun color(argb: Int) = renderer.color(argb)

	override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
		super.onSizeChanged(width, height, oldWidth, oldHeight)
		renderer.setSize(width)
	}

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun post(action: Runnable?): Boolean = AsyncTouch.post(this, action) || super.post(action)

	override fun removeCallbacks(action: Runnable?): Boolean {
		AsyncTouch.remove(this, action)
		return super.removeCallbacks(action)
	}

	override fun onDetachedFromWindow() {
		AsyncTouch.clear(this)
		super.onDetachedFromWindow()
	}

	override fun onDraw(canvas: Canvas) =
		renderer.draw(canvas, width, height, overflow.x, overflow.y, background as? Box)
}

internal const val MAX_SVG_MASK_DIMENSION = 0xFFFF
internal const val MAX_SVG_MASK_PIXELS = 4L shl 20

internal fun scaledMaskHeight(svgWidth: Float, svgHeight: Float, width: Int): Int? {
	if (width <= 0 || width > MAX_SVG_MASK_DIMENSION || !svgWidth.isFinite() || !svgHeight.isFinite() || svgWidth <= 0f || svgHeight <= 0f) {
		return null
	}
	val scaled = svgHeight.toDouble() * width.toDouble() / svgWidth.toDouble()
	if (!scaled.isFinite() || scaled <= 0.0) return null
	val height = scaled.roundToInt().coerceAtLeast(1)
	if (height > MAX_SVG_MASK_DIMENSION || width.toLong() * height > MAX_SVG_MASK_PIXELS) return null
	return height
}
