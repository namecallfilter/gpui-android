package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.BlendMode
import android.graphics.Canvas
import android.graphics.ColorMatrixColorFilter
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PathMeasure
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.Drawable
import android.util.DisplayMetrics
import android.util.TypedValue
import android.view.View
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.json.JSONObject

internal class CanvasNodeView(context: Context, override val node: Int, private val host: GpuiView) :
	View(context), DrawingView {
	class InspectionCompanion : NodeInspection<CanvasNodeView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
	override var occludes = false
	override var mirrored = false
		set(value) {
			field = value
			invalidate()
		}

	val shown = NodeDrawing(this, host, node, redraw = this)

	override fun post(action: Runnable?): Boolean = AsyncTouch.post(this, action) || super.post(action)

	override fun removeCallbacks(action: Runnable?): Boolean {
		AsyncTouch.remove(this, action)
		return super.removeCallbacks(action)
	}

	override fun onDetachedFromWindow() {
		AsyncTouch.clear(this)
		super.onDetachedFromWindow()
	}

	override fun verifyDrawable(who: Drawable): Boolean = super.verifyDrawable(who) || shown.holds(who)

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
	}

	fun place(x: Int, y: Int, width: Int, height: Int) {
		layout(x, y, x + width, y + height)
		shown.place(width, height)
	}

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun onDraw(canvas: Canvas) = drawMirrored(canvas) { shown.draw(it, width.toFloat(), height.toFloat(), mirrored) }
}

// An image that a brush fills a path with is drawn into a software bitmap, which can hold no hardware bitmap.
internal data class CanvasImage(val source: String, val grayscale: Boolean, val software: Boolean = false)

internal class Drawing(val list: Wire.DisplayList) {
	private val steps: List<Step>
	private val structure: ByteArray
	private val values: FloatArray
	private val shown: FloatArray
	private var hasShown = false
	private val cursor: ChannelCursor

	val images: Set<CanvasImage>

	private val blends: Boolean

	// Whether it combines only what it draws in layers of its own, so that what it shows can be faded as one.
	val isLayer: Boolean

	init {
		val places = Places()
		val reader = StepReader(list.commands, places)
		steps = List(list.count) { reader.step() }
		blends = reader.blendsInLayers || reader.blendsOutsideOfLayers
		isLayer = reader.blendsInLayers && !reader.blendsOutsideOfLayers
		structure = places.structure(list.commands)
		values = FloatArray(places.channelCount).also { places.read(list.commands, it) }
		shown = FloatArray(values.size)
		cursor = ChannelCursor(values)
		images = steps.mapNotNullTo(HashSet()) { step ->
			when (step) {
				is Step.Image -> step.image
				is Step.Fill -> (step.paint as? CompiledPaint.Image)?.image
				is Step.Stroke -> (step.paint as? CompiledPaint.Image)?.image
				is Step.Quad -> (step.fill as? CompiledPaint.Image)?.image
				else -> null
			}
		}
	}

	fun matches(other: Drawing): Boolean =
		list.width == other.list.width && list.height == other.list.height && structure.contentEquals(other.structure)

	fun channels(): FloatArray = values.copyOf()

	fun channels(into: FloatArray) = values.copyInto(into)

	fun show(value: FloatArray): Boolean {
		if (hasShown && shown.contentEquals(value)) return false
		value.copyInto(shown)
		hasShown = true
		cursor.reset(value)
		for (step in steps) step.update(cursor)
		check(cursor.position == values.size) { "consumed ${cursor.position} of ${values.size} drawing channels" }
		return true
	}

	fun draw(
		canvas: Canvas,
		width: Float,
		height: Float,
		display: DisplayMetrics,
		mirrored: Boolean,
		image: (CanvasImage) -> Drawable?,
		content: (Canvas) -> Unit,
	) {
		if (width <= 0f || height <= 0f || list.width <= 0f || list.height <= 0f) {
			if (steps.any { it is Step.Content }) content(canvas)
			return
		}
		if (steps.isEmpty()) return
		val saved = canvas.save()
		canvas.scale(width / list.width, height / list.height)
		if (blends) canvas.clipRect(0f, 0f, list.width, list.height)
		for (step in steps) {
			when (step) {
				is Step.Fill -> step.paint.ready(display.density, image)?.let { canvas.drawPath(step.path.path, it) }
				is Step.Stroke -> step.draw(canvas, display.density, image)
				is Step.Clip -> {
					canvas.save()
					canvas.clipRect(step.rect)
				}
				is Step.Transform -> {
					canvas.save()
					canvas.translate(step.translateX + step.originX, step.translateY + step.originY)
					canvas.rotate(step.rotation)
					canvas.scale(step.scaleX, step.scaleY)
					canvas.translate(-step.originX, -step.originY)
				}
				is Step.ClipPath -> {
					canvas.save()
					canvas.clipPath(step.path.path)
				}
				is Step.Layer -> step.open(canvas)
				is Step.Blend -> canvas.save()
				is Step.End -> repeat(step.saves) { canvas.restore() }
				is Step.Content -> {
					val unscaled = if (step.layer == null) canvas.save() else canvas.saveLayer(null, step.layer)
					canvas.scale(list.width / width, list.height / height)
					content(canvas)
					canvas.restoreToCount(unscaled)
				}
				is Step.Quad -> step.draw(canvas, display.density, image)
				is Step.Shadow -> step.draw(canvas)
				is Step.Text -> step.draw(canvas, display, mirrored)
				is Step.Image -> image(step.image)?.let { step.draw(canvas, display.density, it) }
				is Step.Custom -> step.draw(canvas)
			}
		}
		canvas.restoreToCount(saved)
	}
}

private class ChannelCursor(private val values: FloatArray) {
	private var source = values
	var position = 0
		private set
	private val rgba = FloatArray(4)

	fun reset(next: FloatArray) {
		source = next
		position = 0
	}

	fun number(): Float {
		val value = source[position]
		values[position++] = value
		return value
	}

	fun atLeastZero(): Float {
		val value = max(source[position], 0f)
		values[position++] = value
		return value
	}

	fun color(): Int {
		val start = position
		rgba[0] = source[start]
		rgba[1] = source[start + 1]
		rgba[2] = source[start + 2]
		rgba[3] = source[start + 3]
		val argb = color(rgba)
		channels(argb, rgba)
		values[start] = rgba[0]
		values[start + 1] = rgba[1]
		values[start + 2] = rgba[2]
		values[start + 3] = rgba[3]
		position = start + 4
		return argb
	}

	// Reads `numbers.size` numbers into `numbers`, and returns whether any changed.
	fun numbers(numbers: FloatArray): Boolean {
		var changed = false
		for (index in numbers.indices) {
			val next = number()
			if (next != numbers[index]) {
				numbers[index] = next
				changed = true
			}
		}
		return changed
	}
}

// Reads each stop's place and color, and returns whether any changed.
private fun GradientStops.update(cursor: ChannelCursor): Boolean {
	var changed = false
	for (index in positions.indices) {
		val position = cursor.number()
		val color = cursor.color()
		if (position != positions[index] || color != colors[index]) {
			positions[index] = position
			colors[index] = color
			changed = true
		}
	}
	return changed
}

private sealed class CompiledPaint {
	val paint = Paint(Paint.ANTI_ALIAS_FLAG)

	abstract fun update(cursor: ChannelCursor)

	// The paint to draw with, at `density` px to a dp, or null for nothing.
	open fun ready(density: Float, image: (CanvasImage) -> Drawable?): Paint? = paint

	class Solid(color: Int) : CompiledPaint() {
		init {
			paint.color = color
		}

		override fun update(cursor: ChannelCursor) {
			paint.color = cursor.color()
		}
	}

	// [shape] is the numbers of a gradient's kind, which [shade] builds it from for a box at the origin, and of which the
	// one at [radius], if any, is at least zero. [area] is the left, top, width and height of the box it fills.
	class Gradient(
		private val shape: FloatArray,
		private val radius: Int?,
		private val tile: Int,
		private val stops: GradientStops,
		private val area: FloatArray,
		private val shade: (shape: FloatArray, tile: Int, stops: GradientStops, width: Float, height: Float) -> Shader?,
	) : CompiledPaint() {
		init {
			refresh()
		}

		override fun update(cursor: ChannelCursor) {
			var changed = cursor.numbers(stops.offsets)
			for (index in shape.indices) {
				val next = if (index == radius) cursor.atLeastZero() else cursor.number()
				if (next != shape[index]) {
					shape[index] = next
					changed = true
				}
			}
			if (stops.update(cursor)) changed = true
			if (cursor.numbers(area)) changed = true
			if (changed) refresh()
		}

		private fun refresh() {
			val shader = boxed(area[0], area[1], area[2], area[3]) { width, height -> shade(shape, tile, stops, width, height) }
			paint.shader = shader
			paint.alpha = if (shader == null) 0 else 255
		}
	}

	// A pattern from the top left of [area], the left, top, width and height of its box.
	class Pattern(private val pattern: Wire.BrushPattern, private val area: FloatArray) : CompiledPaint() {
		private var color = argb(pattern.color)
		private val lengths = floatArrayOf(pattern.size, pattern.gap)
		private var drawnAt = 0f

		override fun update(cursor: ChannelCursor) {
			color = cursor.color()
			for (index in lengths.indices) lengths[index] = cursor.atLeastZero()
			cursor.numbers(area)
			drawnAt = 0f
		}

		override fun ready(density: Float, image: (CanvasImage) -> Drawable?): Paint? {
			if (density != drawnAt) {
				drawnAt = density
				paint.shader = boxed(area[0], area[1], area[2], area[3]) { _, _ ->
					patternShader(pattern.shape, color, lengths[0], lengths[1], pixel = 1 / density)
				}
			}
			return paint.takeIf { it.shader != null }
		}
	}

	// An image that fills [area], the left, top, width and height of its box, once it is loaded.
	class Image(val image: CanvasImage, brush: Wire.BrushImage, private val area: FloatArray) : CompiledPaint() {
		private var opacity = brush.opacity
		private val shading = ImageShading(brush)

		override fun update(cursor: ChannelCursor) {
			opacity = cursor.number()
			cursor.numbers(area)
		}

		override fun ready(density: Float, image: (CanvasImage) -> Drawable?): Paint? {
			val drawable = image(this.image) ?: return null
			paint.shader = shading.shader(drawable, area[0], area[1], area[2], area[3], density, density) ?: return null
			paint.alpha = (opacity.coerceIn(0f, 1f) * 255).roundToInt()
			return paint
		}
	}
}

private class CompiledPath(
	private val ops: ByteArray,
	private val coords: FloatArray,
	private val fillType: Path.FillType = Path.FillType.WINDING,
) {
	val path = Path()

	init {
		rebuild()
	}

	fun update(cursor: ChannelCursor): Boolean {
		var changed = false
		for (index in coords.indices) {
			val next = cursor.number()
			if (next != coords[index]) {
				coords[index] = next
				changed = true
			}
		}
		if (changed) rebuild()
		return changed
	}

	private fun rebuild() {
		path.rewind()
		path.fillType = fillType
		var coord = 0
		for (op in ops) {
			when (op.toInt()) {
				Wire.PathSegment.MOVE_TO -> {
					path.moveTo(coords[coord], coords[coord + 1])
					coord += 2
				}
				Wire.PathSegment.LINE_TO -> {
					path.lineTo(coords[coord], coords[coord + 1])
					coord += 2
				}
				Wire.PathSegment.QUAD_TO -> {
					path.quadTo(coords[coord], coords[coord + 1], coords[coord + 2], coords[coord + 3])
					coord += 4
				}
				Wire.PathSegment.CUBIC_TO -> {
					path.cubicTo(
						coords[coord],
						coords[coord + 1],
						coords[coord + 2],
						coords[coord + 3],
						coords[coord + 4],
						coords[coord + 5],
					)
					coord += 6
				}
				Wire.PathSegment.CLOSE -> path.close()
			}
		}
	}
}

private sealed interface Step {
	fun update(cursor: ChannelCursor)

	class Fill(val path: CompiledPath, val paint: CompiledPaint) : Step {
		override fun update(cursor: ChannelCursor) {
			paint.update(cursor)
			path.update(cursor)
		}
	}

	class Stroke(
		stroke: Wire.Stroke,
		private val dashes: FloatArray,
		val paint: CompiledPaint,
		private val path: CompiledPath,
	) : Step {
		private var width = stroke.width
		private var trimStart = stroke.trimStart
		private var trimEnd = stroke.trimEnd
		private var dashPhase = stroke.dashPhase
		private var trimDirty = true
		private var trimmedPath: Path? = null
		private var measure: PathMeasure? = null
		private var drawnPath: Path = path.path

		init {
			paint.paint.style = Paint.Style.STROKE
			paint.paint.strokeWidth = stroke.width
			paint.paint.strokeCap = when (stroke.cap) {
				Wire.LineCap.SQUARE -> Paint.Cap.SQUARE
				Wire.LineCap.ROUND -> Paint.Cap.ROUND
				else -> Paint.Cap.BUTT
			}
			paint.paint.strokeJoin = when (stroke.join) {
				Wire.LineJoin.ROUND -> Paint.Join.ROUND
				Wire.LineJoin.BEVEL -> Paint.Join.BEVEL
				else -> Paint.Join.MITER
			}
			paint.paint.strokeMiter = stroke.miterLimit
			if (dashes.isNotEmpty()) paint.paint.pathEffect = DashPathEffect(dashes, dashPhase)
			refreshTrim()
		}

		override fun update(cursor: ChannelCursor) {
			width = cursor.atLeastZero()
			paint.paint.strokeWidth = width
			paint.paint.strokeMiter = cursor.atLeastZero()
			val nextTrimStart = cursor.number()
			val nextTrimEnd = cursor.number()
			if (nextTrimStart != trimStart || nextTrimEnd != trimEnd) {
				trimStart = nextTrimStart
				trimEnd = nextTrimEnd
				trimDirty = true
			}
			val nextDashPhase = cursor.number()
			var dashesChanged = nextDashPhase != dashPhase
			dashPhase = nextDashPhase
			for (index in dashes.indices) {
				val next = cursor.atLeastZero()
				if (next != dashes[index]) {
					dashes[index] = next
					dashesChanged = true
				}
			}
			if (dashesChanged && dashes.isNotEmpty()) paint.paint.pathEffect = DashPathEffect(dashes, dashPhase)
			paint.update(cursor)
			if (path.update(cursor)) trimDirty = true
			refreshTrim()
		}

		fun draw(canvas: Canvas, density: Float, image: (CanvasImage) -> Drawable?) {
			// Android draws 0-width strokes as 1px hairlines; skip drawing instead.
			if (width <= 0f) return
			paint.ready(density, image)?.let { canvas.drawPath(drawnPath, it) }
		}

		private fun refreshTrim() {
			if (width <= 0f || !trimDirty) return
			trimDirty = false
			if (trimStart <= 0f && trimEnd >= 1f) {
				drawnPath = path.path
				return
			}
			val out = trimmedPath ?: Path().also { trimmedPath = it }
			val pathMeasure = measure ?: PathMeasure().also { measure = it }
			trimInto(path.path, trimStart, trimEnd, pathMeasure, out)
			drawnPath = out
		}
	}

	class Clip(val rect: RectF) : Step {
		override fun update(cursor: ChannelCursor) {
			val x = cursor.number()
			val y = cursor.number()
			val width = cursor.atLeastZero()
			val height = cursor.atLeastZero()
			rect.set(x, y, x + width, y + height)
		}
	}

	class Transform(transform: Wire.Transform) : Step {
		var translateX = transform.translateX
			private set
		var translateY = transform.translateY
			private set
		var rotation = transform.rotation
			private set
		var scaleX = transform.scaleX
			private set
		var scaleY = transform.scaleY
			private set
		var originX = transform.originX
			private set
		var originY = transform.originY
			private set

		override fun update(cursor: ChannelCursor) {
			translateX = cursor.number()
			translateY = cursor.number()
			rotation = cursor.number()
			scaleX = cursor.number()
			scaleY = cursor.number()
			originX = cursor.number()
			originY = cursor.number()
		}
	}

	class ClipPath(val path: CompiledPath) : Step {
		override fun update(cursor: ChannelCursor) {
			path.update(cursor)
		}
	}

	class Layer(private var opacity: Float, private val matrix: FloatArray?, blend: BlendMode?) : Step {
		private val paint = Paint().apply { blendMode = blend }
		private val filter = matrix?.let { Paint() }
		val saves = if (filter == null) 1 else 2

		init {
			show()
		}

		override fun update(cursor: ChannelCursor) {
			val next = cursor.number()
			val changed = next != opacity
			opacity = next
			if (matrix != null && cursor.numbers(matrix) || changed) show()
		}

		private fun show() {
			paint.alpha = (opacity.coerceIn(0f, 1f) * 255f + 0.5f).toInt()
			if (matrix != null) filter?.colorFilter = ColorMatrixColorFilter(matrix)
		}

		// A paint fades a layer before it filters its colors, so the filter has a layer of its own in the one that fades.
		fun open(canvas: Canvas) {
			if (filter == null || paint.alpha != 255 || paint.blendMode != null) canvas.saveLayer(null, paint) else canvas.save()
			if (filter != null) canvas.saveLayer(null, filter)
		}
	}

	class Blend(val mode: BlendMode?) : Step {
		override fun update(cursor: ChannelCursor) = Unit
	}

	class Content(blend: BlendMode?) : Step {
		val layer = layerPaint(blend)

		override fun update(cursor: ChannelCursor) = Unit
	}

	class End(val saves: Int) : Step {
		override fun update(cursor: ChannelCursor) = Unit
	}

	class Quad(quad: Wire.Quad, val fill: CompiledPaint?, private val box: Box, blend: BlendMode?) : Step {
		private var x = quad.x
		private var y = quad.y
		private var width = quad.width
		private var height = quad.height
		private val layer = layerPaint(blend)

		override fun update(cursor: ChannelCursor) {
			fill?.update(cursor)
			x = cursor.number()
			y = cursor.number()
			width = cursor.atLeastZero()
			height = cursor.atLeastZero()
			box.setRadius(Box.TOP_LEFT, cursor.atLeastZero())
			box.setRadius(Box.TOP_RIGHT, cursor.atLeastZero())
			box.setRadius(Box.BOTTOM_RIGHT, cursor.atLeastZero())
			box.setRadius(Box.BOTTOM_LEFT, cursor.atLeastZero())
			box.color = cursor.color()
			box.setBorderWidth(Box.TOP, cursor.atLeastZero())
			box.setBorderWidth(Box.RIGHT, cursor.atLeastZero())
			box.setBorderWidth(Box.BOTTOM, cursor.atLeastZero())
			box.setBorderWidth(Box.LEFT, cursor.atLeastZero())
			box.borderColor = cursor.color()
		}

		fun draw(canvas: Canvas, density: Float, image: (CanvasImage) -> Drawable?) {
			val saved = canvas.save()
			canvas.translate(x, y)
			if (layer != null) {
				canvas.clipRect(0f, 0f, width, height)
				box.clipFlat(canvas, width, height)
				canvas.saveLayer(null, layer)
			}
			if (fill == null) {
				box.drawFill(canvas, width, height)
			} else {
				fill.ready(density, image)?.let { box.drawShape(canvas, width, height, it) }
			}
			box.drawBorder(canvas, width, height)
			canvas.restoreToCount(saved)
		}
	}

	class Shadow(shadow: Wire.QuadShadow, private val inset: Boolean, private val blend: BlendMode?) : Step {
		private var x = shadow.x
		private var y = shadow.y
		private var width = shadow.width
		private var height = shadow.height
		private var shown = Shadow(argb(shadow.color), shadow.offsetX, shadow.offsetY, shadow.blur, shadow.spread, blend)
		private val box = Box()

		init {
			box.setRadius(Box.TOP_LEFT, shadow.topLeftRadius)
			box.setRadius(Box.TOP_RIGHT, shadow.topRightRadius)
			box.setRadius(Box.BOTTOM_RIGHT, shadow.bottomRightRadius)
			box.setRadius(Box.BOTTOM_LEFT, shadow.bottomLeftRadius)
			show(shown)
		}

		override fun update(cursor: ChannelCursor) {
			x = cursor.number()
			y = cursor.number()
			width = cursor.atLeastZero()
			height = cursor.atLeastZero()
			box.setRadius(Box.TOP_LEFT, cursor.atLeastZero())
			box.setRadius(Box.TOP_RIGHT, cursor.atLeastZero())
			box.setRadius(Box.BOTTOM_RIGHT, cursor.atLeastZero())
			box.setRadius(Box.BOTTOM_LEFT, cursor.atLeastZero())
			val color = cursor.color()
			val dx = cursor.number()
			val dy = cursor.number()
			val blur = cursor.atLeastZero()
			val spread = cursor.number()
			if (color != shown.color || dx != shown.dx || dy != shown.dy || blur != shown.blur || spread != shown.spread) {
				show(Shadow(color, dx, dy, blur, spread, blend))
			}
		}

		private fun show(shadow: io.github.namecallfilter.gpui.Shadow) {
			shown = shadow
			if (inset) box.insetShadows = listOf(shadow) else box.shadows = listOf(shadow)
		}

		fun draw(canvas: Canvas) {
			val saved = canvas.save()
			canvas.translate(x, y)
			if (inset) box.drawFill(canvas, width, height) else box.drawShadows(canvas, width, height, alpha = 1f, fadedBy = 1f)
			canvas.restoreToCount(saved)
		}
	}

	class Text(line: Wire.TextLine, private val family: String, private val text: String, blend: BlendMode?) : Step {
		private var x = line.x
		private var y = line.y
		private var anchor = line.anchor
		private var size = line.size
		private var weight = line.weight
		private val italic = line.italic

		// Unhinted linear text stays crisp and proportionally spaced under arbitrary canvas scaling.
		private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
			color = argb(line.color)
			letterSpacing = line.letterSpacing
			isUnderlineText = line.underline
			isStrikeThruText = line.strikethrough
			blendMode = blend
		}
		private val metrics = Paint.FontMetrics()
		private var cachedWeight = Float.NaN
		private var cachedFontVersion = -1
		private var cachedTextSize = Float.NaN
		private var cachedLetterSpacing = Float.NaN
		private var cachedWidth = 0f
		private var cachedBaselineOffset = 0f

		override fun update(cursor: ChannelCursor) {
			x = cursor.number()
			y = cursor.number()
			anchor = cursor.number()
			size = cursor.atLeastZero()
			weight = cursor.number()
			paint.letterSpacing = cursor.number()
			paint.color = cursor.color()
		}

		fun draw(canvas: Canvas, display: DisplayMetrics, mirrored: Boolean) {
			var changed = false
			if (weight != cachedWeight || Fonts.version != cachedFontVersion) {
				paint.typeface = typeface(family, weight, italic, variations = "")
				cachedWeight = weight
				cachedFontVersion = Fonts.version
				changed = true
			}
			val textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, size, display) / display.density
			if (changed || textSize != cachedTextSize || paint.letterSpacing != cachedLetterSpacing) {
				paint.textSize = textSize
				cachedTextSize = textSize
				cachedLetterSpacing = paint.letterSpacing
				paint.getFontMetrics(metrics)
				cachedWidth = paint.measureText(text)
				cachedBaselineOffset = (metrics.ascent + metrics.descent) / 2
			}
			val left = x - cachedWidth * anchor
			if (mirrored) {
				val saved = canvas.save()
				// Un-mirror text locally so glyphs remain readable when the canvas is RTL-mirrored.
				canvas.scale(-1f, 1f, left + cachedWidth / 2, 0f)
				canvas.drawText(text, left, y - cachedBaselineOffset, paint)
				canvas.restoreToCount(saved)
			} else {
				canvas.drawText(text, left, y - cachedBaselineOffset, paint)
			}
		}
	}

	class Image(rect: Wire.ImageRect, val image: CanvasImage, private val blend: BlendMode?) : Step {
		private var x = rect.x
		private var y = rect.y
		private var width = rect.width
		private var height = rect.height
		private var topLeftRadius = rect.topLeftRadius
		private var topRightRadius = rect.topRightRadius
		private var bottomRightRadius = rect.bottomRightRadius
		private var bottomLeftRadius = rect.bottomLeftRadius
		private val fit = rect.fit

		private var hasRadius = topLeftRadius > 0f || topRightRadius > 0f || bottomRightRadius > 0f || bottomLeftRadius > 0f
		private var cutDirty = hasRadius
		private var cut: Path? = null
		private val cutRect = RectF()
		private val cutRadii = FloatArray(8)
		private val placement = Matrix()
		private val layer = layerPaint(blend)

		override fun update(cursor: ChannelCursor) {
			x = cursor.number()
			y = cursor.number()
			val nextWidth = cursor.atLeastZero()
			val nextHeight = cursor.atLeastZero()
			val nextTopLeft = cursor.atLeastZero()
			val nextTopRight = cursor.atLeastZero()
			val nextBottomRight = cursor.atLeastZero()
			val nextBottomLeft = cursor.atLeastZero()
			if (nextWidth != width || nextHeight != height ||
				nextTopLeft != topLeftRadius || nextTopRight != topRightRadius ||
				nextBottomRight != bottomRightRadius || nextBottomLeft != bottomLeftRadius
			) {
				width = nextWidth
				height = nextHeight
				topLeftRadius = nextTopLeft
				topRightRadius = nextTopRight
				bottomRightRadius = nextBottomRight
				bottomLeftRadius = nextBottomLeft
				hasRadius = topLeftRadius > 0f || topRightRadius > 0f || bottomRightRadius > 0f || bottomLeftRadius > 0f
				cutDirty = hasRadius
			}
		}

		fun draw(canvas: Canvas, density: Float, drawable: Drawable) {
			val saved = canvas.save()
			canvas.translate(x, y)
			if (hasRadius) {
				val path = cut ?: Path().also { cut = it }
				if (cutDirty) {
					cutDirty = false
					val half = min(width, height) / 2
					val tl = min(topLeftRadius, half)
					val tr = min(topRightRadius, half)
					val br = min(bottomRightRadius, half)
					val bl = min(bottomLeftRadius, half)
					cutRadii[0] = tl
					cutRadii[1] = tl
					cutRadii[2] = tr
					cutRadii[3] = tr
					cutRadii[4] = br
					cutRadii[5] = br
					cutRadii[6] = bl
					cutRadii[7] = bl
					cutRect.set(0f, 0f, width, height)
					path.rewind()
					path.addRoundRect(cutRect, cutRadii, Path.Direction.CW)
				}
				canvas.clipPath(path)
			} else {
				canvas.clipRect(0f, 0f, width, height)
			}
			// Switch to physical px because place() sets integer bounds on drawables without intrinsic size.
			canvas.scale(1 / density, 1 / density)
			val pixelWidth = (width * density).roundToInt()
			val pixelHeight = (height * density).roundToInt()
			place(drawable, fit, pixelWidth.toFloat(), pixelHeight.toFloat(), density, fromRight = false, placement)
			canvas.concat(placement)
			when {
				layer == null -> drawable.draw(canvas)
				// A layer for each of many sprites would be slow.
				drawable is BitmapDrawable -> {
					drawable.paint.blendMode = blend
					drawable.draw(canvas)
					drawable.paint.blendMode = null
				}
				else -> {
					canvas.clipRect(drawable.bounds)
					canvas.saveLayer(null, layer)
					drawable.draw(canvas)
				}
			}
			canvas.restoreToCount(saved)
		}
	}

	class Custom(
		rect: Wire.CommandRect,
		private val numbers: FloatArray,
		private val command: (Canvas, RectF, FloatArray, JSONObject) -> Unit,
		private val arguments: JSONObject,
		blend: BlendMode?,
	) : Step {
		private val bounds = RectF(rect.x, rect.y, rect.x + rect.width, rect.y + rect.height)
		private val layer = layerPaint(blend)

		override fun update(cursor: ChannelCursor) {
			val x = cursor.number()
			val y = cursor.number()
			bounds.set(x, y, x + cursor.atLeastZero(), y + cursor.atLeastZero())
			cursor.numbers(numbers)
		}

		fun draw(canvas: Canvas) {
			val saved = if (layer == null) canvas.save() else canvas.saveLayer(null, layer)
			command(canvas, bounds, numbers, arguments)
			canvas.restoreToCount(saved)
		}
	}
}

private class StepReader(commands: ByteArray, private val places: Places) {
	private val buffer = ByteBuffer.wrap(commands).order(ByteOrder.LITTLE_ENDIAN)

	// The commands that are not at their end yet, the innermost last.
	private val open = ArrayList<Step>()

	var blendsInLayers = false
		private set
	var blendsOutsideOfLayers = false
		private set

	fun step(): Step {
		val blend = open.lastOrNull { it is Step.Blend || it is Step.Layer } as? Step.Blend
		val step = step(blend?.mode)
		if (step is Step.Blend && step.mode != null) {
			if (open.any { it is Step.Layer }) blendsInLayers = true else blendsOutsideOfLayers = true
		}
		when (step) {
			is Step.Clip, is Step.Transform, is Step.ClipPath, is Step.Layer, is Step.Blend -> open += step
			is Step.End -> open.removeAt(open.lastIndex)
			else -> Unit
		}
		return step
	}

	private fun step(blend: BlendMode?): Step = when (val command = buffer.get().toInt()) {
		Wire.DrawCommand.FILL -> {
			val rule = buffer.get().toInt()
			val paint = paint(blend)
			val path = readCompiledPath(buffer, places, fillType(rule))
			Step.Fill(path, paint)
		}
		Wire.DrawCommand.STROKE -> {
			val stroke = struct(Wire.Fields.STROKE) { Wire.readStroke(it) }
			val dashes = FloatArray(buffer.getInt()) { dash() }
			val paint = paint(blend)
			val path = readCompiledPath(buffer, places)
			Step.Stroke(stroke, dashes, paint, path)
		}
		Wire.DrawCommand.CLIP -> {
			val rect = struct(Wire.Fields.CLIP_RECT) { Wire.readClipRect(it) }
			Step.Clip(RectF(rect.x, rect.y, rect.x + rect.width, rect.y + rect.height))
		}
		Wire.DrawCommand.TRANSFORM -> Step.Transform(struct(Wire.Fields.TRANSFORM) { Wire.readTransform(it) })
		Wire.DrawCommand.CLIP_PATH -> {
			val rule = buffer.get().toInt()
			Step.ClipPath(readCompiledPath(buffer, places, fillType(rule)))
		}
		Wire.DrawCommand.LAYER -> {
			val opacity = number()
			val count = buffer.getInt()
			Step.Layer(opacity, if (count == 0) null else FloatArray(count) { number() }, blend)
		}
		Wire.DrawCommand.BLEND -> Step.Blend(blendMode(buffer.get().toInt()))
		Wire.DrawCommand.CONTENT -> Step.Content(blend)
		Wire.DrawCommand.END -> Step.End((open.last() as? Step.Layer)?.saves ?: 1)
		Wire.DrawCommand.QUAD, Wire.DrawCommand.STYLED_QUAD -> {
			val styled = command == Wire.DrawCommand.STYLED_QUAD
			val dashed = styled && buffer.get().toInt() != 0
			val fill = if (styled) readPaint() else null
			val quad = struct(Wire.Fields.QUAD) { Wire.readQuad(it) }
			val box = Box()
			box.color = argb(quad.background)
			box.borderColor = argb(quad.borderColor)
			box.setRadius(Box.TOP_LEFT, quad.topLeftRadius)
			box.setRadius(Box.TOP_RIGHT, quad.topRightRadius)
			box.setRadius(Box.BOTTOM_RIGHT, quad.bottomRightRadius)
			box.setRadius(Box.BOTTOM_LEFT, quad.bottomLeftRadius)
			box.setBorderWidth(Box.TOP, quad.borderTopWidth)
			box.setBorderWidth(Box.RIGHT, quad.borderRightWidth)
			box.setBorderWidth(Box.BOTTOM, quad.borderBottomWidth)
			box.setBorderWidth(Box.LEFT, quad.borderLeftWidth)
			box.borderDashed = dashed
			Step.Quad(quad, fill, box, blend)
		}
		Wire.DrawCommand.DROP_SHADOW, Wire.DrawCommand.INSET_SHADOW -> {
			val shadow = struct(Wire.Fields.QUAD_SHADOW) { Wire.readQuadShadow(it) }
			Step.Shadow(shadow, inset = command == Wire.DrawCommand.INSET_SHADOW, blend)
		}
		Wire.DrawCommand.TEXT -> {
			val line = struct(Wire.Fields.TEXT_LINE) { Wire.readTextLine(it) }
			Step.Text(line, Wire.readString(buffer), Wire.readString(buffer), blend)
		}
		Wire.DrawCommand.IMAGE -> {
			val rect = struct(Wire.Fields.IMAGE_RECT) { Wire.readImageRect(it) }
			Step.Image(rect, CanvasImage(Wire.readString(buffer), rect.grayscale), blend)
		}
		Wire.DrawCommand.CUSTOM -> {
			val rect = struct(Wire.Fields.COMMAND_RECT) { Wire.readCommandRect(it) }
			val numbers = FloatArray(buffer.getInt()) { number() }
			val command = GpuiHost.canvasCommand(Wire.readString(buffer))
			Step.Custom(rect, numbers, command, JSONObject(Wire.readString(buffer)), blend)
		}
		else -> throw IllegalArgumentException("unknown draw command $command")
	}

	private fun dash(): Float {
		places.atLeastZero(buffer.position())
		return buffer.getFloat()
	}

	private fun number(): Float {
		places.number(buffer.position())
		return buffer.getFloat()
	}

	private inline fun <T> struct(fields: String, read: (ByteBuffer) -> T): T {
		places.struct(buffer.position(), fields)
		return read(buffer)
	}

	private fun paint(blend: BlendMode?): CompiledPaint = readPaint().also { it.paint.blendMode = blend }

	private fun readPaint(): CompiledPaint = when (val brush = readBrush(buffer, places)) {
		is Brush.Solid -> CompiledPaint.Solid(argb(brush.color))
		is Brush.Linear -> gradient(floatArrayOf(brush.angle), null, brush.gradient) { shape, tile, stops, width, height ->
			linearShader(shape[0], tile, stops, width, height)
		}
		is Brush.Radial -> {
			val circle = brush.circle
			gradient(floatArrayOf(circle.centerX, circle.centerY, circle.radius), 2, brush.gradient) { shape, tile, stops, width, height ->
				radialShader(shape[0], shape[1], shape[2], circle.shape, circle.size, tile, stops, width, height)
			}
		}
		is Brush.LinearBetween -> {
			val line = brush.line
			gradient(floatArrayOf(line.startX, line.startY, line.endX, line.endY), null, brush.gradient) { shape, tile, stops, width, height ->
				lineShader(shape[0] * width, shape[1] * height, shape[2] * width, shape[3] * height, tile, stops)
			}
		}
		is Brush.Sweep -> {
			val sweep = brush.sweep
			gradient(floatArrayOf(sweep.centerX, sweep.centerY, sweep.startAngle), null, brush.gradient) { shape, tile, stops, width, height ->
				sweepShader(shape[0] * width, shape[1] * height, shape[2], tile, stops)
			}
		}
		is Brush.Image -> CompiledPaint.Image(CanvasImage(brush.source, grayscale = false, software = true), brush.image, area(brush.area))
		is Brush.Pattern -> CompiledPaint.Pattern(brush.pattern, area(brush.area))
	}

	private fun gradient(
		shape: FloatArray,
		radius: Int?,
		gradient: BrushGradient,
		shade: (FloatArray, Int, GradientStops, Float, Float) -> Shader?,
	): CompiledPaint {
		val stops = GradientStops(gradient, scale = 1f)
		return CompiledPaint.Gradient(shape, radius, gradient.tile, stops, area(gradient.area), shade)
	}

	// A display list gives each brush but a color its area.
	private fun area(area: Wire.BrushArea?): FloatArray {
		requireNotNull(area) { "a brush in a display list has an area" }
		return floatArrayOf(area.x, area.y, area.width, area.height)
	}
}

internal fun readPath(buffer: ByteBuffer): Path {
	val path = Path()
	repeat(buffer.getInt()) {
		when (val segment = buffer.get().toInt()) {
			Wire.PathSegment.MOVE_TO -> path.moveTo(buffer.getFloat(), buffer.getFloat())
			Wire.PathSegment.LINE_TO -> path.lineTo(buffer.getFloat(), buffer.getFloat())
			Wire.PathSegment.QUAD_TO -> path.quadTo(buffer.getFloat(), buffer.getFloat(), buffer.getFloat(), buffer.getFloat())
			Wire.PathSegment.CUBIC_TO ->
				path.cubicTo(buffer.getFloat(), buffer.getFloat(), buffer.getFloat(), buffer.getFloat(), buffer.getFloat(), buffer.getFloat())
			Wire.PathSegment.CLOSE -> path.close()
			else -> throw IllegalArgumentException("unknown path segment $segment")
		}
	}
	return path
}

private fun readCompiledPath(buffer: ByteBuffer, places: Places, fillType: Path.FillType = Path.FillType.WINDING): CompiledPath {
	val count = buffer.getInt()
	val ops = ByteArray(count)
	var coords = FloatArray(max(count * 2, 8))
	var coordSize = 0
	fun number() {
		places.number(buffer.position())
		if (coordSize == coords.size) coords = coords.copyOf(coords.size * 2)
		coords[coordSize++] = buffer.getFloat()
	}
	for (index in 0 until count) {
		val segment = buffer.get().toInt()
		ops[index] = segment.toByte()
		when (segment) {
			Wire.PathSegment.MOVE_TO, Wire.PathSegment.LINE_TO -> {
				number()
				number()
			}
			Wire.PathSegment.QUAD_TO -> repeat(4) { number() }
			Wire.PathSegment.CUBIC_TO -> repeat(6) { number() }
			Wire.PathSegment.CLOSE -> Unit
			else -> throw IllegalArgumentException("unknown path segment $segment")
		}
	}
	return CompiledPath(ops, if (coordSize == coords.size) coords else coords.copyOf(coordSize), fillType)
}

// Null for drawing over what is under, as a paint has it. The codes are in the order of Android's modes.
internal fun blendMode(code: Int): BlendMode? = if (code == Wire.BlendMode.SOURCE_OVER) null else BLEND_MODES[code]

private val BLEND_MODES = BlendMode.values()

internal fun fillType(rule: Int): Path.FillType =
	if (rule == Wire.FillRule.EVEN_ODD) Path.FillType.EVEN_ODD else Path.FillType.WINDING

private fun trimInto(source: Path, start: Float, end: Float, measure: PathMeasure, out: Path) {
	out.rewind()
	measure.setPath(source, false)
	var length = 0f
	do length += measure.length while (measure.nextContour())
	val from = start * length
	val to = end * length
	measure.setPath(source, false)
	var contourStart = 0f
	do {
		val contourEnd = contourStart + measure.length
		if (from < contourEnd && to > contourStart) {
			measure.getSegment(from - contourStart, to - contourStart, out, true)
		}
		contourStart = contourEnd
	} while (measure.nextContour())
}

internal class Places {
	// Packed as (byteOffset << 2) | kind.
	private var places = IntArray(16)
	private var size = 0

	var channelCount = 0
		private set

	private val colorChannels = FloatArray(4)

	fun number(offset: Int) = add(offset shl 2 or NUMBER, 1)

	fun atLeastZero(offset: Int) = add(offset shl 2 or AT_LEAST_ZERO, 1)

	fun color(offset: Int) = add(offset shl 2 or COLOR, 4)

	fun struct(offset: Int, fields: String) {
		var at = offset
		for (field in fields) {
			when (field) {
				'n' -> number(at)
				'z' -> atLeastZero(at)
				'c' -> color(at)
			}
			at += if (field == 'b') 1 else 4
		}
	}

	private fun add(place: Int, channels: Int) {
		if (size == places.size) places = places.copyOf(size * 2)
		places[size++] = place
		channelCount += channels
	}

	fun structure(commands: ByteArray): ByteArray {
		val structure = commands.copyOf()
		for (index in 0 until size) {
			val offset = places[index] shr 2
			structure.fill(0, offset, offset + 4)
		}
		return structure
	}

	fun read(commands: ByteArray, into: FloatArray) {
		val buffer = ByteBuffer.wrap(commands).order(ByteOrder.LITTLE_ENDIAN)
		var channel = 0
		for (index in 0 until size) {
			val offset = places[index] shr 2
			if (places[index] and KIND != COLOR) {
				into[channel++] = buffer.getFloat(offset)
			} else {
				channels(argb(buffer.getInt(offset)), colorChannels)
				colorChannels.copyInto(into, channel)
				channel += 4
			}
		}
	}

	private companion object {
		const val NUMBER = 0
		const val AT_LEAST_ZERO = 1
		const val COLOR = 2
		const val KIND = 3
	}
}
