package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Point
import android.graphics.Rect
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.os.Message
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeProvider
import androidx.core.view.NestedScrollingParent3

internal interface NodeView {
	val node: Int
	var placed: Boolean
}

internal object AppliedProps {
	const val VISIBILITY = 1L shl 0
	const val ALPHA = 1L shl 1
	const val SCALE = 1L shl 2
	const val ROTATION = 1L shl 3
	const val TRANSLATION = 1L shl 4
	const val BOX = 1L shl 5
	const val BLUR = 1L shl 6
	const val FOREGROUND = 1L shl 7
	const val CLICKABLE = 1L shl 8
	const val LONG_PRESSABLE = 1L shl 9
	const val FOCUSABLE = 1L shl 10
	const val DUPLICATES_PARENT_STATE = 1L shl 11
	const val LIVE_REGION = 1L shl 12
	const val TEST_TAG = 1L shl 13
	const val DRAG_HANDLE = 1L shl 14
	const val POINTER_EVENTS = 1L shl 15
	const val TOUCH_TARGET = 1L shl 16
	const val OCCLUDE = 1L shl 17
	const val OVERFLOW = 1L shl 18
	const val ACCESSIBILITY = 1L shl 19
	const val TEXT = 1L shl 20
	const val TEXT_COLOR = 1L shl 21
	const val TEXT_SIZE = 1L shl 22
	const val FONT = 1L shl 23
	const val LINE_HEIGHT = 1L shl 24
	const val LETTER_SPACING = 1L shl 25
	const val PARAGRAPH = 1L shl 26
	const val TEXT_WRAP = 1L shl 27
	const val TEXT_ELLIPSIS = 1L shl 28
	const val LINE_CLAMP = 1L shl 29
	const val UNDERLINE = 1L shl 30
	const val STRIKETHROUGH = 1L shl 31
	const val TEXT_BACKGROUND = 1L shl 32
	const val TEXT_RUNS = 1L shl 33
	const val CLICKABLE_RANGES = 1L shl 34
	const val LONG_PRESS_RANGES = 1L shl 35
	const val SELECTABLE = 1L shl 36
	const val TEXT_LABEL = 1L shl 37
	const val LAYER = 1L shl 38
	const val POINTER_ICON = 1L shl 39
}

internal interface InteractiveView : NodeView {
	var pointerEvents: Int
	var accessibility: NodeAccessibility?
	var touchTarget: Float

	// How far past its left, top, right and bottom edges the view takes touches, in pixels.
	var hitSlop: RectF?
	var occludes: Boolean
}

internal interface ParentView : InteractiveView {
	val content: ChildrenView
}

// Android only forwards parent drawable state to children that had duplicateParentState enabled when added;
// refresh manually because gpui enables it dynamically via props.
internal fun ViewGroup.refreshDuplicates() {
	for (index in 0 until childCount) {
		val child = getChildAt(index)
		if (child.isDuplicateParentStateEnabled) child.refreshDrawableState()
	}
}

internal abstract class ChildrenView(context: Context) : ViewGroup(context) {
	var flatLayer: FlatLayer? = null
	var suppressingChildA11y = false
	private var nextFlatSegment = -1
	private var flatShadowAlpha = 1f

	protected open fun gpuiHost(): GpuiView? = null

	fun ensureFlatLayer(): FlatLayer = flatLayer ?: FlatLayer(this).also { flatLayer = it }

	fun clearFlat() {
		flatLayer?.clear()
		flatLayer = null
	}

	fun invalidateFlat() {
		flatLayer?.invalidate() ?: invalidate()
	}

	internal fun notifyFlatAccessibilityChange() {
		if (!isAttachedToWindow) return
		val accessibility = gpuiHost()?.accessibilityManager ?: return
		notifyAccessibilityChange(this, AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE, accessibility)
	}

	fun flatAccessibilityProvider(): AccessibilityNodeProvider? = flatLayer?.accessibilityProvider(gpuiHost())

	override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider? =
		flatAccessibilityProvider() ?: super.getAccessibilityNodeProvider()

	// View.findViewsWithText skips contentDescription when an AccessibilityNodeProvider is present.
	override fun findViewsWithText(outViews: ArrayList<View>, searched: CharSequence?, flags: Int) {
		val before = outViews.size
		super.findViewsWithText(outViews, searched, flags)
		if (flags and FIND_VIEWS_WITH_CONTENT_DESCRIPTION != 0 &&
			!searched.isNullOrEmpty() &&
			!contentDescription.isNullOrEmpty() &&
			contentDescription.toString().contains(searched.toString(), ignoreCase = true) &&
			(outViews.size == before || outViews[before] !== this)
		) {
			outViews.add(before, this)
		}
	}

	override fun addChildrenForAccessibility(outChildren: ArrayList<View>) {
		if (suppressingChildA11y || gpuiHost()?.probingIncludeNotImportant == true) return
		super.addChildrenForAccessibility(outChildren)
	}

	override fun dispatchPopulateAccessibilityEvent(event: AccessibilityEvent): Boolean {
		val populated = super.dispatchPopulateAccessibilityEvent(event)
		if (!populated && event.text.isEmpty() && contentDescription == null) {
			flatLayer?.populateAccessibilityEvent(event)
		}
		return populated
	}

	override fun dispatchHoverEvent(event: MotionEvent): Boolean {
		if (super.dispatchHoverEvent(event)) return true
		return flatLayer?.dispatchHoverEvent(event, gpuiHost()) == true
	}

	override fun dispatchDraw(canvas: Canvas) {
		val layer = flatLayer
		if (layer == null || layer.isEmpty) {
			super.dispatchDraw(canvas)
			return
		}
		flatShadowAlpha = ownerShadowAlpha(this)
		layer.drawSegment(canvas, 0, flatShadowAlpha)
		nextFlatSegment = 1
		try {
			super.dispatchDraw(canvas)
			while (nextFlatSegment < layer.segmentCount) {
				layer.drawSegment(canvas, nextFlatSegment++, flatShadowAlpha)
			}
		} finally {
			nextFlatSegment = -1
		}
	}

	override fun drawChild(canvas: Canvas, child: View, drawingTime: Long): Boolean {
		val layer = flatLayer
		if (layer != null && nextFlatSegment >= 0) {
			val idx = indexOfChild(child)
			if (idx >= 0) {
				while (nextFlatSegment <= idx && nextFlatSegment < layer.segmentCount) {
					layer.drawSegment(canvas, nextFlatSegment++, flatShadowAlpha)
				}
			} else {
				while (nextFlatSegment < layer.segmentCount) {
					layer.drawSegment(canvas, nextFlatSegment++, flatShadowAlpha)
				}
			}
		}
		drawShadows(canvas, child)
		return super.drawChild(canvas, child, drawingTime)
	}

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		flatLayer?.onAttached()
	}

	override fun onDetachedFromWindow() {
		flatLayer?.onDetached()
		super.onDetachedFromWindow()
	}

	override fun drawableStateChanged() {
		super.drawableStateChanged()
		refreshDuplicates()
	}

	// Reparent via temporary detach so the view stays window-attached (preserving focus, IME, and scroll state).
	fun take(view: View, index: Int) {
		val from = view.parent as ChildrenView
		view.dispatchStartTemporaryDetach()
		// Clear old parent's mFocused link so it doesn't later blur the reparented view.
		if (view.hasFocus()) from.clearChildFocus(view)
		from.detachViewFromParent(view)
		attachViewToParent(view, index, view.layoutParams)
		view.dispatchFinishTemporaryDetach()
	}
}

// Intermediate wrapper duplicates parent drawable state so descendants inheriting state still receive it.
internal abstract class NodeContent(context: Context) : ChildrenView(context) {
	init {
		isDuplicateParentStateEnabled = true
	}
}

internal open class ContainerView(context: Context, node: Int, protected val host: GpuiView, private val drags: Drags) :
	ChildrenView(context),
	ParentView,
	OverflowView,
	NestedScrollingParent3 {
	class InspectionCompanion : NodeInspection<ContainerView>()

	final override var node = node
	final override var placed = false
	var appliedProps = 0L
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
	override var occludes = false
	override val content: ChildrenView get() = this
	final override val overflow = Overflow(this)

	init {
		clipChildren = false
	}

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
	}

	// Layout is driven top-down by GpuiView.place.
	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) = Unit

	override fun shouldDelayChildPressedState(): Boolean = false

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun dispatchDraw(canvas: Canvas) = drawCut(canvas, overflow) { super.dispatchDraw(it) }

	override fun gpuiHost(): GpuiView = host

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	override fun onStartNestedScroll(child: View, target: View, axes: Int, type: Int) =
		drags.startNested(node, this, axes, type)

	override fun onNestedScrollAccepted(child: View, target: View, axes: Int, type: Int) = Unit

	override fun onNestedPreScroll(target: View, dx: Int, dy: Int, consumed: IntArray, type: Int) =
		drags.preScrollNested(this, dx, dy, consumed)

	override fun onNestedScroll(
		target: View,
		dxConsumed: Int,
		dyConsumed: Int,
		dxUnconsumed: Int,
		dyUnconsumed: Int,
		type: Int,
		consumed: IntArray,
	) {
		if ((target as? ListView)?.jumping != true) drags.scrollNested(this, dxUnconsumed, dyUnconsumed, consumed)
	}

	override fun onNestedScroll(target: View, dxConsumed: Int, dyConsumed: Int, dxUnconsumed: Int, dyUnconsumed: Int, type: Int) =
		drags.scrollNested(this, dxUnconsumed, dyUnconsumed, null)

	override fun onNestedPreFling(target: View, velocityX: Float, velocityY: Float) = drags.preFlingNested(this)

	override fun onStopNestedScroll(target: View, type: Int) = drags.stopNested(this, type)

	override fun post(action: Runnable?): Boolean = AsyncTouch.post(this, action) || super.post(action)

	override fun removeCallbacks(action: Runnable?): Boolean {
		AsyncTouch.remove(this, action)
		return super.removeCallbacks(action)
	}

	override fun onDetachedFromWindow() {
		AsyncTouch.clear(this)
		super.onDetachedFromWindow()
	}
}

// Routes View.onTouchEvent(ACTION_UP) PerformClick / UnsetPressedState runnables through an async
// main-thread Handler so they bypass ViewRootImpl's traversal sync barrier instead of stalling a
// full frame behind ripple/pressed invalidations, while still cancelling on detach.
internal object AsyncTouch {
	private var handler: Handler? = null
	var dispatchingUp = false
	var postedAsync = false
	var postedClick = false
	var postedSync = false

	private fun mainThread(): Handler = handler ?: Handler.createAsync(Looper.getMainLooper()).also { handler = it }

	fun post(view: View, action: Runnable?): Boolean {
		if (!dispatchingUp || !view.isAttachedToWindow || !view.isPressed || action == null) return false
		postedAsync = true
		if (view.hasOnClickListeners()) postedClick = true
		val message = Message.obtain(mainThread(), action)
		message.obj = view
		return mainThread().sendMessage(message)
	}

	fun postSettling(token: Any, action: Runnable) {
		val message = Message.obtain(mainThread(), action)
		message.obj = token
		mainThread().sendMessage(message)
	}

	fun remove(view: View, action: Runnable?) {
		if (action != null) handler?.removeCallbacks(action, view)
	}

	fun clear(token: Any) {
		handler?.removeCallbacksAndMessages(token)
	}
}
