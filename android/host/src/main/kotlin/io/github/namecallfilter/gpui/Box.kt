package io.github.namecallfilter.gpui

import android.graphics.BlendMode
import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorFilter
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.RectF
import android.graphics.RenderNode
import android.graphics.drawable.Drawable
import android.os.Build
import android.view.View
import android.view.ViewGroup
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

internal class Box : Drawable(), Drawable.Callback {
	var color = Color.TRANSPARENT
		set(value) {
			field = value
			invalidateSelf()
		}

	var background: BrushFill? = null
		set(value) {
			replaceFill(field, value)
			field = value
		}

	var borderBrush: BrushFill? = null
		set(value) {
			replaceFill(field, value)
			field = value
		}

	var clipShape: Wire.Outline? = null
		set(value) {
			field = value
			changed = true
			invalidateSelf()
		}

	var onState: ((pressed: Boolean, focused: Boolean) -> Unit)? = null

	var borderColor = Color.TRANSPARENT
		set(value) {
			field = value
			invalidateSelf()
		}

	var borderDashed = false
		set(value) {
			field = value
			borderShaped = false
			invalidateSelf()
		}

	var borderOverlay = false
		set(value) {
			field = value
			invalidateSelf()
		}

	var gapEdge = TOP
		set(value) {
			field = value
			invalidateSelf()
		}

	var gapFromRight = false

	var gapStart = 0f
		set(value) {
			field = value
			invalidateSelf()
		}

	var gapLength = 0f
		set(value) {
			field = value
			invalidateSelf()
		}

	var shadows = emptyList<Shadow>()
		set(value) {
			field = value
			changed = true
		}

	var insetShadows = emptyList<Shadow>()
		set(value) {
			field = value
			changed = true
			invalidateSelf()
		}

	var elevation = 0f

	val raised: Boolean get() = elevation > 0f

	var blur = 0f
		set(value) {
			field = value
			invalidateSelf()
		}

	var blurTileMode = Wire.TileMode.DECAL

	var mask: BrushFill? = null
		set(value) {
			replaceFill(field, value)
			field = value
		}

	var layer = false

	var blendMode: BlendMode? = null

	var colorFilter: ColorMatrixColorFilter? = null

	var around: NodeDrawing? = null
		set(value) {
			field?.unload()
			field = value
			invalidateSelf()
		}

	val isLayer: Boolean
		get() = layer || mask != null || blendMode != null || colorFilter != null || around?.drawing?.isLayer == true

	val castsShadows: Boolean get() = shadows.isNotEmpty() || raised

	private var caster: ShadowCaster? = null

	private val radii = FloatArray(4)

	private val borderWidths = FloatArray(4)

	var hasRadius = false
		private set
	private var uniformRadius = true
	private var hasBorder = false

	val isEmpty: Boolean
		get() = color == Color.TRANSPARENT && onState == null && borderColor == Color.TRANSPARENT &&
			shadows.isEmpty() && insetShadows.isEmpty() && elevation == 0f && blur == 0f && blurTileMode == Wire.TileMode.DECAL && radii[0] == 0f && uniformRadius && !hasBorder &&
			!borderOverlay && !borderDashed && gapEdge == TOP && gapStart == 0f && gapLength == 0f && background == null && borderBrush == null && clipShape == null && !isLayer && around == null

	// Outline clipping supports uniform radii on all APIs and asymmetric paths on API 33+,
	// and clips blur spread, what a blend mode takes away in the corners and what is drawn around the content, so fall back
	// to drawBox path clipping otherwise.
	val roundsOutline: Boolean
		get() = hasRadius && blur == 0f && blendMode == null && around == null && (uniformRadius || Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU)

	val needsClip: Boolean get() = (!roundsOutline && hasRadius) || clipShape != null

	val showsBorder: Boolean get() = Color.alpha(borderColor) != 0 || borderBrush != null

	val needsBorder: Boolean get() = hasBorder && showsBorder

	private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
	private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG)
	private val brushPaint = Paint(Paint.ANTI_ALIAS_FLAG)
	private val corners = FloatArray(8)
	private val innerCorners = FloatArray(8)
	private val outline = Path()
	private val border = Path()
	private val gap = Path()
	private val gapped = Path()
	private val clip = Path()
	private val clipMatrix = Matrix()
	private val rect = RectF()
	private var shapedWidth = 0f
	private var shapedHeight = 0f
	private var changed = true
	private var borderShaped = false

	fun radius(corner: Int): Float = radii[corner]

	fun setRadius(corner: Int, radius: Float) {
		if (radii[corner] == radius) return
		radii[corner] = radius
		hasRadius = radii[0] > 0f || radii[1] > 0f || radii[2] > 0f || radii[3] > 0f
		uniformRadius = radii[0] == radii[1] && radii[0] == radii[2] && radii[0] == radii[3]
		changed = true
		invalidateSelf()
	}

	fun borderWidth(edge: Int): Float = borderWidths[edge]

	fun setBorderWidth(edge: Int, width: Float) {
		if (borderWidths[edge] == width) return
		borderWidths[edge] = width
		hasBorder = borderWidths[0] != 0f || borderWidths[1] != 0f || borderWidths[2] != 0f || borderWidths[3] != 0f
		borderShaped = false
		invalidateSelf()
	}

	// Stateful so the host view forwards pressed/focused state changes; returning false avoids redrawing.
	override fun isStateful(): Boolean = true

	override fun onStateChange(state: IntArray): Boolean {
		onState?.invoke(android.R.attr.state_pressed in state, android.R.attr.state_focused in state)
		return false
	}

	override fun draw(canvas: Canvas) = drawFill(canvas, bounds.width().toFloat(), bounds.height().toFloat())

	fun drawFill(canvas: Canvas, width: Float, height: Float, alpha: Float = 1f) {
		brushed(background, width, height, alpha)?.let { drawShape(canvas, width, height, it) }
		paint.color = color
		if (paint.alpha != 0) {
			if (alpha < 1f) paint.alpha = (paint.alpha * alpha).roundToInt()
			drawShape(canvas, width, height, paint)
		}
		if (insetShadows.isNotEmpty()) drawInsetShadows(canvas, width, height, alpha)
	}

	private fun drawInsetShadows(canvas: Canvas, width: Float, height: Float, alpha: Float) {
		shape(width, height)
		val saved = canvas.save()
		if (hasRadius) canvas.clipPath(outline) else canvas.clipRect(0f, 0f, width, height)
		for (shadow in insetShadows) shadow.draw(canvas, alpha)
		canvas.restoreToCount(saved)
	}

	fun drawShape(canvas: Canvas, width: Float, height: Float, paint: Paint) {
		when {
			!hasRadius -> canvas.drawRect(0f, 0f, width, height, paint)
			uniformRadius -> {
				val radius = min(radii[0], min(width, height) / 2f)
				canvas.drawRoundRect(0f, 0f, width, height, radius, radius, paint)
			}
			else -> {
				shape(width, height)
				canvas.drawPath(outline, paint)
			}
		}
	}

	private fun brushed(fill: BrushFill?, width: Float, height: Float, alpha: Float): Paint? {
		val brush = fill?.brush ?: return null
		rect.set(0f, 0f, width, height)
		val shader = fill.shader(rect)
		if (shader == null && brush !is Brush.Solid) return null
		brushPaint.shader = shader
		brushPaint.color = if (brush is Brush.Solid) argb(brush.color) else Color.BLACK
		if (alpha < 1f) brushPaint.alpha = (brushPaint.alpha * alpha).roundToInt()
		return brushPaint
	}

	private fun replaceFill(before: BrushFill?, after: BrushFill?) {
		before?.unload()
		after?.load()
		invalidateSelf()
	}

	override fun invalidateDrawable(who: Drawable) = invalidateSelf()

	override fun scheduleDrawable(who: Drawable, what: Runnable, whenMillis: Long) = scheduleSelf(what, whenMillis)

	override fun unscheduleDrawable(who: Drawable, what: Runnable) = unscheduleSelf(what)

	override fun getOutline(outline: Outline) {
		val width = bounds.width().toFloat()
		val height = bounds.height().toFloat()
		when {
			bounds.isEmpty || !hasRadius -> outline.setRect(bounds)
			uniformRadius -> outline.setRoundRect(bounds, min(radii[0], min(width, height) / 2f))
			Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> {
				shape(width, height)
				outline.setPath(this.outline)
			}
			else -> outline.setRect(bounds)
		}
	}

	// Android gives a view that is larger than a texture no layer, nor one that is drawn into a bitmap.
	fun openLayer(canvas: Canvas, width: Float, height: Float) {
		if (!isLayer) return
		canvas.clipRect(0f, 0f, width, height)
		if (!canvas.isHardwareAccelerated) {
			if (mask != null) canvas.saveLayer(null, null)
		} else if (width > canvas.maximumBitmapWidth || height > canvas.maximumBitmapHeight) {
			canvas.saveLayer(null, layerPaint(blendMode))
		}
	}

	// A layer's paint filters its colors after it fades them, so they are filtered in a layer of their own.
	fun openFilter(canvas: Canvas) {
		val filter = colorFilter ?: return
		canvas.saveLayer(null, Paint().apply { colorFilter = filter })
	}

	// A mask whose image is not loaded hides all.
	fun drawMask(canvas: Canvas, width: Float, height: Float) {
		if (mask == null) return
		val paint = brushed(mask, width, height, 1f)
		if (paint == null) {
			canvas.drawColor(Color.TRANSPARENT, BlendMode.CLEAR)
			return
		}
		paint.blendMode = BlendMode.DST_IN
		canvas.drawRect(0f, 0f, width, height, paint)
		paint.blendMode = null
	}

	fun clip(canvas: Canvas, width: Float, height: Float) {
		val cutsCorners = !roundsOutline && hasRadius
		if (!cutsCorners && clipShape == null) return
		shape(width, height)
		if (cutsCorners) canvas.clipPath(outline)
		if (clipShape != null) canvas.clipPath(clip)
	}

	fun clipFlat(canvas: Canvas, width: Float, height: Float) {
		if (!hasRadius && clipShape == null) return
		shape(width, height)
		if (hasRadius) canvas.clipPath(outline)
		if (clipShape != null) canvas.clipPath(clip)
	}

	fun drawBorder(canvas: Canvas, width: Float, height: Float, alpha: Float = 1f) {
		if (!needsBorder) return
		shape(width, height)
		shapeBorder(width, height)
		val path = if (gapLength > 0f) cutGap(width, height) else border
		brushed(borderBrush, width, height, alpha)?.let { canvas.drawPath(path, it) }
		borderPaint.color = borderColor
		if (borderPaint.alpha == 0) return
		if (alpha < 1f) borderPaint.alpha = (borderPaint.alpha * alpha).roundToInt()
		canvas.drawPath(path, borderPaint)
	}

	// Subtract the gap from the border path rather than using canvas clipOutPath, which triggers
	// expensive GPU shader compilation (~200ms on emulator) on first draw.
	private fun cutGap(width: Float, height: Float): Path {
		val edge = gapEdge
		val horizontal = edge == TOP || edge == BOTTOM
		val along = if (horizontal) width else height
		val (first, last) = when (edge) {
			TOP -> TOP_LEFT to TOP_RIGHT
			RIGHT -> TOP_RIGHT to BOTTOM_RIGHT
			BOTTOM -> BOTTOM_LEFT to BOTTOM_RIGHT
			else -> TOP_LEFT to BOTTOM_LEFT
		}
		val firstArc = corners[2 * first]
		val lastArc = corners[2 * last]
		val straightFrom = max(firstArc, borderWidths[if (horizontal) LEFT else TOP])
		val straightTo = along - max(lastArc, borderWidths[if (horizontal) RIGHT else BOTTOM])
		val from = if (horizontal && gapFromRight) along - gapStart - gapLength else gapStart
		val to = from + gapLength
		val across = borderWidths[edge]
		gap.rewind()
		cut(width, height, from, min(to, straightFrom), max(across, firstArc))
		cut(width, height, max(from, straightFrom), min(to, straightTo), across)
		cut(width, height, max(from, straightTo), to, max(across, lastArc))
		check(gapped.op(border, gap, Path.Op.DIFFERENCE)) { "the gap is cut out of the border" }
		return gapped
	}

	private fun cut(width: Float, height: Float, from: Float, to: Float, depth: Float) {
		if (to <= from) return
		when (gapEdge) {
			TOP -> gap.addRect(from, 0f, to, depth, Path.Direction.CW)
			RIGHT -> gap.addRect(width - depth, from, width, to, Path.Direction.CW)
			BOTTOM -> gap.addRect(from, height - depth, to, height, Path.Direction.CW)
			else -> gap.addRect(0f, from, depth, to, Path.Direction.CW)
		}
	}

	fun drawShadows(canvas: Canvas, width: Float, height: Float, alpha: Float, fadedBy: Float) {
		shape(width, height)
		if (raised && canvas.isHardwareAccelerated) {
			val caster = caster ?: ShadowCaster().also { caster = it }
			outline(caster.outline)
			// Ancestor view alpha does not automatically attenuate RenderNode elevation shadows.
			caster.draw(canvas, width.toInt(), height.toInt(), elevation, alpha * fadedBy)
		}
		for (shadow in shadows) shadow.draw(canvas, alpha)
	}

	private fun outline(to: Outline) {
		when {
			uniformRadius -> to.setRoundRect(0, 0, shapedWidth.toInt(), shapedHeight.toInt(), corners[0])
			Build.VERSION.SDK_INT >= Build.VERSION_CODES.R -> to.setPath(outline)
			// API 29 only casts shadows from convex paths; a rounded rect is always convex.
			else -> @Suppress("DEPRECATION") to.setConvexPath(outline)
		}
	}

	private fun shape(width: Float, height: Float) {
		if (!changed && width == shapedWidth && height == shapedHeight) return
		changed = false
		borderShaped = false
		shapedWidth = width
		shapedHeight = height
		val half = min(width, height) / 2
		for (corner in 0 until 4) {
			val radius = min(radii[corner], half)
			corners[2 * corner] = radius
			corners[2 * corner + 1] = radius
		}
		rect.set(0f, 0f, width, height)
		outline.rewind()
		outline.addRoundRect(rect, corners, Path.Direction.CW)

		clipShape?.let { shape ->
			clipMatrix.setScale(width / shape.width, height / shape.height)
			shape.segments.transform(clipMatrix, clip)
			clip.fillType = fillType(shape.rule)
		}

		for (shadow in shadows) {
			rect.set(0f, 0f, width, height)
			rect.offset(shadow.dx, shadow.dy)
			rect.inset(-shadow.spread, -shadow.spread)
			shadow.shape(rect, corners)
		}
		for (shadow in insetShadows) {
			rect.set(0f, 0f, width, height)
			shadow.shapeInside(rect, corners)
		}
	}

	private fun shapeBorder(width: Float, height: Float) {
		if (borderShaped) return
		borderShaped = true
		if (borderDashed) {
			border.rewind()
			border.addDashes(width, height, corners, borderWidths)
			return
		}
		// Inner edge winds CCW so non-zero fill punches out the interior.
		val top = borderWidths[TOP]
		val right = borderWidths[RIGHT]
		val bottom = borderWidths[BOTTOM]
		val left = borderWidths[LEFT]
		border.rewind()
		border.addPath(outline)
		rect.set(left, top, width - right, height - bottom)
		if (!rect.isEmpty) {
			innerCorners[0] = max(corners[0] - left, 0f)
			innerCorners[1] = max(corners[1] - top, 0f)
			innerCorners[2] = max(corners[2] - right, 0f)
			innerCorners[3] = max(corners[3] - top, 0f)
			innerCorners[4] = max(corners[4] - right, 0f)
			innerCorners[5] = max(corners[5] - bottom, 0f)
			innerCorners[6] = max(corners[6] - left, 0f)
			innerCorners[7] = max(corners[7] - bottom, 0f)
			border.addRoundRect(rect, innerCorners, Path.Direction.CCW)
		}
	}

	override fun setAlpha(alpha: Int) = Unit

	override fun setColorFilter(colorFilter: ColorFilter?) = Unit

	@Deprecated("Deprecated in Java")
	override fun getOpacity(): Int = PixelFormat.TRANSLUCENT

	companion object {
		const val TOP_LEFT = 0
		const val TOP_RIGHT = 1
		const val BOTTOM_RIGHT = 2
		const val BOTTOM_LEFT = 3

		const val TOP = Wire.Edge.TOP
		const val RIGHT = Wire.Edge.RIGHT
		const val BOTTOM = Wire.Edge.BOTTOM
		const val LEFT = Wire.Edge.LEFT
	}
}

internal class Shadow(
	private val color: Int,
	val dx: Float,
	val dy: Float,
	private val blur: Float,
	val spread: Float,
	blend: BlendMode? = null,
) {
	private val path = Path()

	private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
		blendMode = blend
		val radius = blurRadius(blur)
		if (radius > 0f) maskFilter = BlurMaskFilter(radius, BlurMaskFilter.Blur.NORMAL)
	}

	fun shape(rect: RectF, corners: FloatArray) {
		path.rewind()
		if (!rect.isEmpty) path.addRoundRect(rect, corners, Path.Direction.CW)
	}

	// What is around the shadow's box in `box`, and as far past it as the blur of its edge reaches back in.
	fun shapeInside(box: RectF, corners: FloatArray) {
		path.rewind()
		path.fillType = Path.FillType.EVEN_ODD
		val reach = 3 * blur
		path.addRect(box.left - reach, box.top - reach, box.right + reach, box.bottom + reach, Path.Direction.CW)
		box.offset(dx, dy)
		box.inset(spread, spread)
		if (!box.isEmpty) path.addRoundRect(box, FloatArray(8) { max(corners[it] - spread, 0f) }, Path.Direction.CW)
	}

	fun draw(canvas: Canvas, alpha: Float) {
		if (path.isEmpty) return
		paint.color = color
		paint.alpha = (paint.alpha * alpha).roundToInt()
		canvas.drawPath(path, paint)
	}
}

// Draws an elevation shadow in-order immediately under the child via an empty RenderNode;
// disableZ() flushes the shadow right here instead of deferring it after siblings.
private class ShadowCaster {
	private val node = RenderNode("shadow")
	val outline = Outline()

	fun draw(canvas: Canvas, width: Int, height: Int, elevation: Float, alpha: Float) {
		node.setPosition(0, 0, width, height)
		node.elevation = elevation
		outline.alpha = alpha
		node.setOutline(outline)
		canvas.enableZ()
		canvas.drawRenderNode(node)
		canvas.disableZ()
		// Restore Z-enabled state expected by ViewGroup.dispatchDraw for subsequent children.
		canvas.enableZ()
	}
}

internal inline fun View.drawBox(canvas: Canvas, crossinline drawView: (Canvas) -> Unit) {
	val box = background as? Box
	if (box == null || (!box.needsClip && !box.needsBorder && !box.isLayer && box.around == null)) {
		drawView(canvas)
		return
	}
	val saved = canvas.save()
	// Undo scroll offset so clip, border and mask stay pinned to the view frame rather than scrolling content.
	val x = scrollX.toFloat()
	val y = scrollY.toFloat()
	val width = this.width.toFloat()
	val height = this.height.toFloat()
	if (x != 0f || y != 0f) canvas.translate(x, y)
	box.openLayer(canvas, width, height)
	val picture = canvas.save()
	box.openFilter(canvas)
	val drawContent = { content: Canvas ->
		val unclipped = content.save()
		box.clip(content, width, height)
		if (x != 0f || y != 0f) content.translate(-x, -y)
		drawView(content)
		if (x != 0f || y != 0f) content.translate(x, y)
		box.drawBorder(content, width, height)
		content.restoreToCount(unclipped)
	}
	val around = box.around
	if (around == null) drawContent(canvas) else around.draw(canvas, width, height, content = drawContent)
	canvas.restoreToCount(picture)
	box.drawMask(canvas, width, height)
	canvas.restoreToCount(saved)
}

internal fun drawShadows(canvas: Canvas, child: View) {
	val box = child.background as? Box ?: return
	if (!box.castsShadows) return
	val saved = canvas.save()
	canvas.translate(child.left.toFloat(), child.top.toFloat())
	if (!child.matrix.isIdentity) canvas.concat(child.matrix)
	box.drawShadows(canvas, child.width.toFloat(), child.height.toFloat(), child.alpha, fadedBy(child))
	canvas.restoreToCount(saved)
}

private fun fadedBy(view: View): Float {
	var alpha = 1f
	var parent = view.parent
	// A view with a layer fades the shadows in it with the layer.
	while (parent is View && parent !is GpuiView && parent.layerType == View.LAYER_TYPE_NONE) {
		if (parent is NodeView) alpha *= parent.alpha
		parent = parent.parent
	}
	return alpha
}

internal fun ownerShadowAlpha(view: View): Float = when {
	view.layerType != View.LAYER_TYPE_NONE -> 1f
	view is NodeView -> view.alpha * fadedBy(view)
	else -> fadedBy(view)
}

internal fun fadeShadows(view: View) {
	(view.parent as? View)?.invalidate()
	if (view is ChildrenView) view.flatLayer?.invalidate()
	if (view is ViewGroup) drawCastShadowsAgain(view)
}

private fun drawCastShadowsAgain(group: ViewGroup) {
	if (group is ChildrenView) group.flatLayer?.invalidate()
	for (index in 0 until group.childCount) {
		val child = group.getChildAt(index)
		if ((child.background as? Box)?.raised == true) group.invalidate()
		if (child is ViewGroup) drawCastShadowsAgain(child)
	}
}
