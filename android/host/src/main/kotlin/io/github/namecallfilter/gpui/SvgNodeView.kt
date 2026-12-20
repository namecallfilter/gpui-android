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
import com.caverock.androidsvg.PreserveAspectRatio
import com.caverock.androidsvg.RenderOptions
import com.caverock.androidsvg.SVG
import com.caverock.androidsvg.SVGParseException
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

internal class SvgRenderer(private val density: Float, var onInvalidate: () -> Unit) {
	var mirrored = false
		set(value) {
			if (field == value) return
			field = value
			onInvalidate()
		}

	private var document = ""
	private var vector: VectorPath? = null
	private var raster: Raster? = null
	private var rasterX = 0f
	private var rasterY = 0f
	private var width = 0
	private var height = 0
	private var fit: Int? = null
	private var preservesColors = false
	private val maskRect = RectF()

	private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
		style = Paint.Style.FILL
		color = argb(Wire.Defaults.TEXT_COLOR)
	}

	private val colors = Paint(Paint.FILTER_BITMAP_FLAG)

	fun document(value: String) {
		if (value == document) return
		document = value
		render()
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

	fun preservesColors(value: Boolean) {
		if (value == preservesColors) return
		preservesColors = value
		render()
	}

	fun fit(value: Int?) {
		if (value == fit) return
		fit = value
		render()
	}

	fun setSize(width: Int, height: Int) {
		if (this.width == width && this.height == height) return
		this.width = width
		this.height = height
		render()
	}

	private fun render() {
		placeRaster()
		onInvalidate()
	}

	private fun placeRaster() {
		raster = null
		if (document.isEmpty() || width == 0) return
		val (svgWidth, svgHeight) = documentSize(document) ?: return
		val placed = placeSvg(fit, svgWidth, svgHeight, width, height, density) ?: return
		val bitmapWidth = placed.width.roundToInt().coerceAtLeast(1)
		val bitmapHeight = placed.height.roundToInt().coerceAtLeast(1)
		if (!rasterFits(bitmapWidth, bitmapHeight)) return
		rasterX = placed.x.roundToInt().toFloat()
		rasterY = placed.y.roundToInt().toFloat()
		raster = rasterOf(RasterKey(document, bitmapWidth, bitmapHeight, fit == Wire.ObjectFit.FILL, preservesColors))
	}

	fun draw(canvas: Canvas, width: Int, height: Int, overflowX: Int, overflowY: Int, box: Box?, alpha: Float = 1f) {
		if (width != this.width || height != this.height) {
			this.width = width
			this.height = height
			placeRaster()
		}
		val vector = vector
		val raster = if (vector == null) raster else null
		if (vector == null && raster == null) return
		val placed = vector?.let { placeSvg(fit, it.width, it.height, width, height, density) ?: return }

		val saved = canvas.save()
		if (overflowX != Wire.Overflow.VISIBLE || overflowY != Wire.Overflow.VISIBLE) {
			clipOverflow(canvas, width.toFloat(), height.toFloat(), overflowX, overflowY, box, maskRect)
		}
		if (fit != null) canvas.clipRect(0f, 0f, width.toFloat(), height.toFloat())
		if (mirrored) {
			canvas.translate(width.toFloat(), 0f)
			canvas.scale(-1f, 1f)
		}
		val savedColor = paint.color
		if (alpha < 1f) paint.alpha = (paint.alpha * alpha).roundToInt()
		if (vector != null && placed != null) {
			canvas.translate(placed.x, placed.y)
			canvas.scale(placed.width / vector.width, placed.height / vector.height)
			canvas.clipRect(0f, 0f, vector.width, vector.height)
			canvas.drawPath(vector.path, paint)
		} else if (raster != null) {
			if (raster.colored) {
				colors.alpha = (255 * alpha).roundToInt()
				canvas.drawBitmap(raster.bitmap, rasterX, rasterY, colors)
			} else {
				// Paint color tints an ALPHA_8 mask bitmap.
				canvas.drawBitmap(raster.bitmap, rasterX, rasterY, paint)
			}
		}
		paint.color = savedColor
		canvas.restoreToCount(saved)
	}

	private class VectorPath(val path: Path, val width: Float, val height: Float)

	// The bitmap of a document in its own colors, or an ALPHA_8 mask.
	private class Raster(val bitmap: Bitmap, val colored: Boolean)

	// A document drawn [width] by [height] pixels, stretched to them or as large as fits in them.
	private data class RasterKey(val document: String, val width: Int, val height: Int, val stretched: Boolean, val colored: Boolean)

	private companion object {
		const val TAG = "gpui"
		const val VECTOR_CACHE_SIZE = 256
		const val HIDE_TEXT_CSS = "text, tspan { display: none !important; }"

		val vectors = LruCache<Wire.SvgPath, VectorPath>(VECTOR_CACHE_SIZE)

		// The size of each document in its own units, or `unreadable`.
		val sizes = LruCache<String, Pair<Float, Float>>(VECTOR_CACHE_SIZE)
		val unreadable = 0f to 0f

		val rasters by lazy {
			object : LruCache<RasterKey, Raster>(4 shl 20) {
				override fun sizeOf(key: RasterKey, value: Raster) = value.bitmap.byteCount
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

		fun documentSize(document: String): Pair<Float, Float>? {
			val size = sizes.get(document) ?: try {
				svgSize(SVG.getFromString(document)) ?: unreadable
			} catch (error: SVGParseException) {
				Log.e(TAG, "failed to read an SVG: ${error.message}")
				unreadable
			}.also { sizes.put(document, it) }
			return size.takeIf { it != unreadable }
		}

		fun svgSize(svg: SVG): Pair<Float, Float>? {
			val viewBox = svg.documentViewBox
			return when {
				svg.documentWidth > 0f && svg.documentHeight > 0f -> svg.documentWidth to svg.documentHeight
				viewBox != null && viewBox.width() > 0f && viewBox.height() > 0f -> viewBox.width() to viewBox.height()
				else -> null
			}
		}

		fun rasterOf(key: RasterKey): Raster? {
			rasters.get(key)?.let { return it }
			var argb: Bitmap? = null
			return try {
				val svg = SVG.getFromString(key.document)
				val (svgWidth, svgHeight) = svgSize(svg) ?: return null
				if (svg.documentViewBox == null) svg.setDocumentViewBox(0f, 0f, svgWidth, svgHeight)
				svg.setDocumentWidth("100%")
				svg.setDocumentHeight("100%")
				argb = Bitmap.createBitmap(key.width, key.height, Bitmap.Config.ARGB_8888)
				val options = RenderOptions.create()
					.css(HIDE_TEXT_CSS)
					.viewPort(0f, 0f, key.width.toFloat(), key.height.toFloat())
				if (key.stretched) options.preserveAspectRatio(PreserveAspectRatio.STRETCH)
				svg.renderToCanvas(Canvas(argb), options)
				val bitmap = if (key.colored) argb.also { argb = null } else argb.extractAlpha()
				Raster(bitmap, key.colored).also { rasters.put(key, it) }
			} catch (error: SVGParseException) {
				Log.e(TAG, "failed to render an SVG ${key.width} by ${key.height} pixels: ${error.message}")
				null
			} catch (error: IllegalArgumentException) {
				Log.e(TAG, "failed to render an SVG ${key.width} by ${key.height} pixels: ${error.message}")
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
	val renderer: SvgRenderer = SvgRenderer(context.resources.displayMetrics.density) {},
) : View(context),
	DrawingView,
	OverflowView {
	class InspectionCompanion : NodeInspection<SvgNodeView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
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
		renderer.setSize(width, height)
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

internal const val MAX_SVG_RASTER_DIMENSION = 0xFFFF
internal const val MAX_SVG_RASTER_PIXELS = 4L shl 20

internal fun rasterFits(width: Int, height: Int) =
	width in 1..MAX_SVG_RASTER_DIMENSION && height in 1..MAX_SVG_RASTER_DIMENSION && width.toLong() * height <= MAX_SVG_RASTER_PIXELS

internal data class SvgPlacement(val x: Float, val y: Float, val width: Float, val height: Float)

// Where an SVG svgWidth by svgHeight goes in a node width by height pixels, fitted as an image node's
// ObjectFit [fit] says with [natural] pixels for each of the SVG's units, or as wide as the node in the
// middle of its height for none. Null for an SVG or a node with no size.
internal fun placeSvg(fit: Int?, svgWidth: Float, svgHeight: Float, width: Int, height: Int, natural: Float): SvgPlacement? {
	if (width <= 0 || !svgWidth.isFinite() || !svgHeight.isFinite() || svgWidth <= 0f || svgHeight <= 0f) return null
	val across = width / svgWidth
	val down = height / svgHeight
	fun centered(scale: Float) =
		SvgPlacement((width - svgWidth * scale) / 2, (height - svgHeight * scale) / 2, svgWidth * scale, svgHeight * scale)
	return when (fit) {
		null -> centered(across)
		Wire.ObjectFit.FILL -> SvgPlacement(0f, 0f, width.toFloat(), height.toFloat())
		Wire.ObjectFit.CONTAIN -> centered(min(across, down))
		Wire.ObjectFit.COVER -> centered(max(across, down))
		Wire.ObjectFit.SCALE_DOWN -> centered(min(natural, min(across, down)))
		Wire.ObjectFit.NONE -> SvgPlacement(0f, 0f, svgWidth * natural, svgHeight * natural)
		else -> throw IllegalArgumentException("unknown object fit $fit")
	}
}
