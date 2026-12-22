package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Point
import android.graphics.Rect
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.accessibility.AccessibilityEvent
import kotlin.math.max
import kotlin.math.min

internal interface PassesTouches {
	fun takes(x: Float, y: Float): Boolean
}

internal class Overlays(context: Context, private val gpui: GpuiView) :
	ViewGroup(context),
	PassesTouches,
	ViewTreeObserver.OnPreDrawListener {
	private val all = ArrayList<OverlayView>()
	private var modal: OverlayView? = null
	private var trap: OverlayView? = null
	private var outsideOf: OverlayView? = null
	private val point = FloatArray(2)
	private val anchor = RectF()
	private val content = RectF()
	private val area = RectF()
	private val areaX = AnchorArea()
	private val areaY = AnchorArea()

	init {
		clipChildren = false
	}

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		viewTreeObserver.addOnPreDrawListener(this)
	}

	override fun onDetachedFromWindow() {
		viewTreeObserver.removeOnPreDrawListener(this)
		super.onDetachedFromWindow()
	}

	// Sync overlay visibility and anchor positions every frame (e.g. list rows or running transitions).
	override fun onPreDraw(): Boolean {
		if (update()) gpui.backHandlersChanged()
		follow()
		return true
	}

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) = Unit

	override fun takes(x: Float, y: Float): Boolean {
		if (topmostModal() != null) return true
		point[0] = x
		point[1] = y
		return gpui.childAt(this, point) != null
	}

	// Intercept touches falling outside a modal overlay's animated bounds (e.g. scaled-down entrance).
	override fun onInterceptTouchEvent(event: MotionEvent): Boolean {
		if (event.actionMasked == MotionEvent.ACTION_DOWN) outsideOf = modalOutside(event.x, event.y)
		return outsideOf != null
	}

	override fun onTouchEvent(event: MotionEvent): Boolean {
		val modal = outsideOf ?: return super.onTouchEvent(event)
		if (indexOfChild(modal) < 0) {
			outsideOf = null
			return super.onTouchEvent(event)
		}
		if (event.actionMasked == MotionEvent.ACTION_UP) modal.liftedOutside(event.x, event.y)
		return true
	}

	// Also swallow mouse/wheel/hover events outside a modal overlay's bounds.
	override fun dispatchGenericPointerEvent(event: MotionEvent): Boolean =
		modalOutside(event.x, event.y) != null || super.dispatchGenericPointerEvent(event) || topmostModal() != null

	override fun onInterceptHoverEvent(event: MotionEvent): Boolean =
		modalOutside(event.x, event.y) != null || super.onInterceptHoverEvent(event)

	override fun dispatchHoverEvent(event: MotionEvent): Boolean =
		super.dispatchHoverEvent(event) || topmostModal() != null

	fun childAt(point: FloatArray): View? {
		val modal = modalOutside(point[0], point[1]) ?: return gpui.childAt(this, point)
		return modal.takeIf { gpui.toChild(this, it, point) }
	}

	fun wentDown(x: Float, y: Float) {
		point[0] = x
		point[1] = y
		val on = if (gpui.toChild(gpui, this, point)) childAt(point) else null
		for (index in 0 until childCount) {
			val overlay = getChildAt(index) as OverlayView
			if (!overlay.modal && overlay !== on && overlay.visibility == VISIBLE) gpui.outsideClick(overlay.node)
		}
	}

	private fun modalOutside(x: Float, y: Float): OverlayView? {
		val modal = topmostModal() ?: return null
		point[0] = x
		point[1] = y
		val child = gpui.childAt(this, point)
		return if (child == null || indexOfChild(child) < indexOfChild(modal)) modal else null
	}

	private fun topmostModal(): OverlayView? = topmost { it.modal }

	private inline fun topmost(which: (OverlayView) -> Boolean): OverlayView? {
		for (child in childCount - 1 downTo 0) {
			val overlay = getChildAt(child) as OverlayView
			if (which(overlay) && overlay.visibility == VISIBLE) return overlay
		}
		return null
	}

	override fun drawChild(canvas: Canvas, child: View, drawingTime: Long): Boolean {
		drawShadows(canvas, child)
		return super.drawChild(canvas, child, drawingTime)
	}

	fun order(overlay: OverlayView, order: Int) {
		overlay.order = order
		restack(overlay)
	}

	fun zIndex(overlay: OverlayView, zIndex: Int) {
		overlay.zIndex = zIndex
		restack(overlay)
	}

	// A shown overlay moves by a temporary detach, so it keeps its focus, IME and touches.
	private fun restack(overlay: OverlayView) {
		all.remove(overlay)
		var index = all.size
		while (index > 0 && isAbove(all[index - 1], overlay)) index--
		all.add(index, overlay)
		if (overlay.parent !== this) return
		val child = (0 until index).count { all[it].parent === this }
		if (indexOfChild(overlay) == child) return
		overlay.dispatchStartTemporaryDetach()
		detachViewFromParent(overlay)
		attachViewToParent(overlay, child, overlay.layoutParams)
		overlay.dispatchFinishTemporaryDetach()
		invalidate()
	}

	private fun isAbove(a: OverlayView, b: OverlayView): Boolean =
		if (a.zIndex != b.zIndex) a.zIndex > b.zIndex else Integer.compareUnsigned(a.order, b.order) > 0

	fun remove(overlay: OverlayView) {
		all.remove(overlay)
		overlay.declaredIn = null
		if (overlay.parent === this) {
			removeViewInLayout(overlay)
			invalidate()
		}
	}

	fun clear() {
		all.clear()
		removeAllViewsInLayout()
		modal = null
		trap = null
	}

	fun update(): Boolean {
		var index = 0
		var changed = false
		for (overlay in all) {
			if (isDeclaredInShown(overlay)) {
				if (overlay.parent !== this) {
					addViewInLayout(overlay, index, generateDefaultLayoutParams(), true)
					changed = true
				}
				index++
			} else if (overlay.parent === this) {
				removeViewInLayout(overlay)
				changed = true
			}
		}
		if (changed) invalidate()
		val modal = topmostModal()
		if (modal !== this.modal) {
			this.modal = modal
			gpui.parent?.notifySubtreeAccessibilityStateChanged(gpui, gpui, AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE)
		}
		trap = topmost { it.trapsFocus }
		return changed
	}

	private fun isDeclaredInShown(overlay: OverlayView): Boolean {
		var view: View = overlay.declaredIn ?: return false
		while (view !== gpui) {
			if (view.visibility != VISIBLE) return false
			view = view.parent as? View ?: return false
		}
		return true
	}

	fun place() {
		for (overlay in all) {
			gpui.place(overlay, width)
			// Always re-layout content to clear PFLAG_FORCE_LAYOUT even if overlay's own bounds didn't change,
			// otherwise subsequent requestLayout() calls from animated descendants get swallowed.
			overlay.content.layout(0, 0, overlay.width, overlay.height)
		}
		follow()
	}

	fun follow() {
		for (index in 0 until childCount) {
			val overlay = getChildAt(index) as OverlayView
			val shown = overlay.content
			val side = overlay.anchorSide
			if (side == null || !drawnBounds(overlay.declaredIn!!, gpui, anchor) || !childBounds(shown, content)) {
				shown.translationX = 0f
				shown.translationY = 0f
				overlay.resetPivot()
				for (child in 0 until shown.childCount) shown.getChildAt(child).resetPivot()
				continue
			}
			anchor.offset(-overlay.left.toFloat(), -overlay.top.toFloat())
			gpui.anchorArea(area)
			area.offset(-overlay.left.toFloat(), -overlay.top.toFloat())
			val density = resources.displayMetrics.density
			val rtl = gpui.rtl
			if (rtl) {
				anchor.set(overlay.width - anchor.right, anchor.top, overlay.width - anchor.left, anchor.bottom)
				content.set(overlay.width - content.right, content.top, overlay.width - content.left, content.bottom)
			}
			areaX.set(area.left, area.right, overlay.edgeMarginX * density)
			areaY.set(area.top, area.bottom, overlay.edgeMarginY * density)
			val width = content.width()
			val height = content.height()
			val align = overlay.anchorAlign
			val along = overlay.anchorAlong * density
			val away = overlay.anchorAway * density
			val x: Float
			val y: Float
			if (side == Wire.AnchorSide.TOP || side == Wire.AnchorSide.BOTTOM) {
				x = AnchorPlacement.along(align, along, anchor.left, anchor.right, width, areaX)
				y = AnchorPlacement.across(side, away, anchor.top, anchor.bottom, height, areaY)
			} else {
				x = AnchorPlacement.across(side, away, anchor.left, anchor.right, width, areaX)
				y = AnchorPlacement.along(align, along, anchor.top, anchor.bottom, height, areaY)
			}
			shown.translationX = if (rtl) content.left - x else x - content.left
			shown.translationY = y - content.top
			val pivotX = x + AnchorPlacement.pivot(x, x + width, anchor.left, anchor.right)
			overlay.pivotX = if (rtl) overlay.width - pivotX else pivotX
			overlay.pivotY = y + AnchorPlacement.pivot(y, y + height, anchor.top, anchor.bottom)
			for (child in 0 until shown.childCount) {
				val view = shown.getChildAt(child)
				view.pivotX = overlay.pivotX - shown.translationX - view.left
				view.pivotY = overlay.pivotY - shown.translationY - view.top
			}
		}
	}

	private fun childBounds(group: ViewGroup, out: RectF): Boolean {
		out.setEmpty()
		var any = false
		for (index in 0 until group.childCount) {
			val child = group.getChildAt(index)
			if (child.visibility == GONE) continue
			val left = child.left.toFloat()
			val top = child.top.toFloat()
			val right = child.right.toFloat()
			val bottom = child.bottom.toFloat()
			if (any) out.union(left, top, right, bottom) else out.set(left, top, right, bottom)
			any = true
		}
		return any
	}

	fun isBeneathModal(view: View): Boolean = isBeneath(view, modal)

	private fun isBeneath(view: View, overlay: OverlayView?): Boolean {
		overlay ?: return false
		var child = view
		while (child.parent !== this) child = child.parent as? View ?: return true
		return indexOfChild(child) < indexOfChild(overlay)
	}

	override fun addChildrenForAccessibility(outChildren: ArrayList<View>) {
		if (gpui.probingIncludeNotImportant) return
		val from = outChildren.size
		super.addChildrenForAccessibility(outChildren)
		dropBeneathModal(outChildren, from)
	}

	fun dropBeneathModal(views: ArrayList<View>, from: Int) = dropBeneath(views, from, modal)

	fun dropBeneathTrap(views: ArrayList<View>, from: Int) = dropBeneath(views, from, trap)

	private fun dropBeneath(views: ArrayList<View>, from: Int, overlay: OverlayView?) {
		for (index in views.size - 1 downTo from) {
			val view = views[index]
			if (view !== this && isBeneath(view, overlay)) views.removeAt(index)
		}
	}
}

internal class OverlayView(context: Context, override val node: Int, private val gpui: GpuiView) :
	ViewGroup(context),
	ParentView,
	OverflowView,
	PassesTouches {
	class InspectionCompanion : NodeInspection<OverlayView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
	override var occludes = false
	override val content = OverlayContent(context, gpui).also { addView(it) }
	override val overflow = Overflow(this)

	init {
		clipChildren = false
	}

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (gpui != null && gpui.ignoringVisualRequestLayout) return
		super.requestLayout()
	}

	var modal = false
	var trapsFocus = false
	var anchorSide: Int? = null
	var anchorAlign = Wire.AnchorAlign.START
	var anchorAlong = 0f
	var anchorAway = 0f
	var edgeMarginX = 0f
	var edgeMarginY = 0f
	var order = 0
	var zIndex = 0
	var declaredIn: View? = null
	private var outside = false
	private val point = FloatArray(2)

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) =
		content.layout(0, 0, right - left, bottom - top)

	override fun shouldDelayChildPressedState(): Boolean = false

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun dispatchDraw(canvas: Canvas) = drawCut(canvas, overflow) { super.dispatchDraw(it) }

	override fun post(action: Runnable?): Boolean = AsyncTouch.post(this, action) || super.post(action)

	override fun removeCallbacks(action: Runnable?): Boolean {
		AsyncTouch.remove(this, action)
		return super.removeCallbacks(action)
	}

	override fun onDetachedFromWindow() {
		AsyncTouch.clear(this)
		super.onDetachedFromWindow()
	}

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	// Enable focusableInTouchMode so programmatic focus moves to an overlay that traps focus succeed in touch mode.
	override fun setFocusable(focusable: Int) {
		super.setFocusable(focusable)
		isFocusableInTouchMode = focusable == FOCUSABLE
	}

	override fun takes(x: Float, y: Float): Boolean = modal || isOnChild(x, y)

	private fun isOnChild(x: Float, y: Float): Boolean {
		point[0] = x
		point[1] = y
		val content = gpui.childAt(this, point) as? ViewGroup ?: return false
		return gpui.childAt(content, point) != null
	}

	fun liftedOutside(x: Float, y: Float) {
		if (!modal) return
		point[0] = x
		point[1] = y
		if (!gpui.toChild(parent as ViewGroup, this, point) || !isOnChild(point[0], point[1])) gpui.outsideClick(node)
	}

	override fun dispatchTouchEvent(event: MotionEvent): Boolean {
		if (event.actionMasked == MotionEvent.ACTION_DOWN) outside = !isOnChild(event.x, event.y)
		if (!outside) {
			super.dispatchTouchEvent(event)
			return true
		}
		if (modal && event.actionMasked == MotionEvent.ACTION_UP && !isOnChild(event.x, event.y)) gpui.outsideClick(node)
		return modal
	}

	override fun dispatchGenericPointerEvent(event: MotionEvent): Boolean =
		super.dispatchGenericPointerEvent(event) || takes(event.x, event.y)

	override fun dispatchHoverEvent(event: MotionEvent): Boolean = super.dispatchHoverEvent(event) || takes(event.x, event.y)
}

internal class OverlayContent(context: Context, private val host: GpuiView) : NodeContent(context) {
	init {
		clipChildren = false
	}

	override fun gpuiHost(): GpuiView = host

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) = Unit

	override fun shouldDelayChildPressedState(): Boolean = false
}

internal class AnchorArea(var start: Float = 0f, var end: Float = 0f, var margin: Float = 0f) {
	fun set(start: Float, end: Float, margin: Float) {
		this.start = start
		this.end = end
		this.margin = margin
	}

	fun fits(at: Float, size: Float): Boolean = at >= start + margin && at + size <= end - margin

	fun nearerEdge(anchorStart: Float, anchorEnd: Float, size: Float): Float = when {
		size >= end - start - 2 * margin -> start + (end - start - size) / 2
		anchorStart + anchorEnd < start + end -> start + margin
		else -> end - margin - size
	}
}

// Matches Compose DropdownMenuPositionProvider fallback order and calculateTransformOrigin.
internal object AnchorPlacement {
	fun across(side: Int, away: Float, anchorStart: Float, anchorEnd: Float, size: Float, area: AnchorArea): Float {
		val after = side == Wire.AnchorSide.RIGHT || side == Wire.AnchorSide.BOTTOM
		val beside = if (after) anchorEnd + away else anchorStart - size - away
		val opposite = if (after) anchorStart - size - away else anchorEnd + away
		val centered = anchorStart - size / 2
		val vertical = side == Wire.AnchorSide.TOP || side == Wire.AnchorSide.BOTTOM
		return when {
			area.fits(beside, size) -> beside
			area.fits(opposite, size) -> opposite
			vertical && area.fits(centered, size) -> centered
			else -> area.nearerEdge(anchorStart, anchorEnd, size)
		}
	}

	fun along(align: Int, offset: Float, anchorStart: Float, anchorEnd: Float, size: Float, area: AnchorArea): Float {
		val start = anchorStart + offset
		val end = anchorEnd - size + offset
		val lined = when (align) {
			Wire.AnchorAlign.START -> start
			Wire.AnchorAlign.CENTER -> (anchorStart + anchorEnd - size) / 2 + offset
			else -> end
		}
		val other = if (align == Wire.AnchorAlign.START) end else start
		return when {
			area.fits(lined, size) -> lined
			align != Wire.AnchorAlign.CENTER && area.fits(other, size) -> other
			else -> area.nearerEdge(anchorStart, anchorEnd, size)
		}
	}

	fun pivot(start: Float, end: Float, anchorStart: Float, anchorEnd: Float): Float = when {
		start >= anchorEnd -> 0f
		end <= anchorStart -> end - start
		else -> (max(anchorStart, start) + min(anchorEnd, end)) / 2 - start
	}
}

/**
 * Writes the rect that [view] is drawn in to [out], in the pixels of [within], one of the views it is in, after every
 * view between them scrolls it and is transformed, or, if not [transformed], the rect that the layout and the scrolls give
 * it. Returns `false` if [view] is not in [within].
 */
internal fun drawnBounds(view: View, within: View, out: RectF, transformed: Boolean = true): Boolean {
	out.set(0f, 0f, view.width.toFloat(), view.height.toFloat())
	var child = view
	while (child !== within) {
		val matrix = child.matrix
		if (transformed && !matrix.isIdentity) matrix.mapRect(out)
		val parent = child.parent as? View ?: return false
		out.offset((child.left - parent.scrollX).toFloat(), (child.top - parent.scrollY).toFloat())
		child = parent
	}
	return true
}
