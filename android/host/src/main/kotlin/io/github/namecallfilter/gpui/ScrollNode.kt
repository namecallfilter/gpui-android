package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Point
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import android.view.Choreographer
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.View.MeasureSpec
import android.view.accessibility.AccessibilityNodeInfo
import android.view.animation.AnimationUtils
import android.widget.HorizontalScrollView
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import androidx.core.widget.NestedScrollView
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToInt

internal interface ScrollNode : ParentView {
	val host: GpuiView

	override val content: ScrollContent

	var target: ScrollTarget?

	var reveal: Reveal?

	val glide: Glide<*>

	val layoutReport: ScrollLayoutReport<*>

	// Suppresses movement values while the host repositions or glides the view.
	var placing: Boolean

	val offsetX: Int

	fun scrollFromStart(x: Int, y: Int)

	fun smoothScrollBy(dx: Int, dy: Int)

	fun scrollbarColor(color: Int?)

	// Two zero-distance smooth scrolls stop an active fling without the focus steal HorizontalScrollView.fling(0) triggers.
	fun stopFling() {
		smoothScrollBy(0, 0)
		smoothScrollBy(0, 0)
	}
}

internal class ScrollContent(context: Context) : NodeContent(context) {
	var contentWidth = 0
	var contentHeight = 0

	init {
		clipChildren = false
	}

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) =
		setMeasuredDimension(contentWidth, contentHeight)

	// `GpuiView.place` places every node's view, at any depth.
	override fun gpuiHost(): GpuiView? = (parent as? ScrollNode)?.host

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) = Unit
}

// Uses Android's ScrollView style for its scrollbar; framework themes give NestedScrollView no style.
internal class ScrollYView(context: Context, override val node: Int, override val host: GpuiView) :
	NestedScrollView(context, null, android.R.attr.scrollViewStyle),
	ScrollNode {
	class InspectionCompanion : NodeInspection<ScrollYView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
	override var occludes = false
	override val content = ScrollContent(context).also { addView(it) }
	override var target: ScrollTarget? = null
	override var reveal: Reveal? = null
	override val glide = Glide(this)
	override val layoutReport = ScrollLayoutReport(this)
	override var placing = false
	override val offsetX get() = scrollX

	private var fitsOnDown = false

	val scrollAccessibility: AccessibilityDelegateCompat = checkNotNull(ViewCompat.getAccessibilityDelegate(this))

	private val themeThumb = verticalScrollbarThumbDrawable

	init {
		clipChildren = false
		focusable = FOCUSABLE
		// `NestedScrollView` reads this only as it brings its focused view into sight on a size change, which it does only
		// if the view was in sight at the old height. Keyboard avoidance shrinks this view on frame after frame, faster
		// than a smooth scroll, so it scrolls at once.
		isSmoothScrollingEnabled = false
	}

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
	}

	// What goes past the end of a view that is shown from right to left is to its left, where `NestedScrollView` never
	// scrolls.
	override fun scrollFromStart(x: Int, y: Int) = scrollTo(if (host.rtl) 0 else x, y)

	override fun scrollbarColor(color: Int?) {
		verticalScrollbarThumbDrawable = color?.let(::ColorDrawable) ?: themeThumb
	}

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	// Android's `ScrollView` leaves a touch to the views in it while it has nothing to scroll, where `NestedScrollView`
	// takes any that moves past touch slop. `NestedScrollView` starts and ends following a touch, and moves from a finger
	// that lifts to another, on the down, up, cancel and pointer up it is given, so it is given each, or it would measure
	// a move from the down of a touch before or follow a finger that has lifted. While nothing scrolls, the down starts no
	// nested scroll: one would keep a scroll view around this one from taking a touch that this one leaves, and stopping
	// it after it started would stop the nested scroll of each scroll view around this one too.
	override fun onInterceptTouchEvent(ev: MotionEvent): Boolean {
		if (canScrollVertically(-1) || canScrollVertically(1)) return super.onInterceptTouchEvent(ev)
		when (ev.actionMasked) {
			MotionEvent.ACTION_DOWN -> {
				fitsOnDown = true
				super.onInterceptTouchEvent(ev)
				fitsOnDown = false
			}
			MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> super.onInterceptTouchEvent(ev)
		}
		return false
	}

	override fun startNestedScroll(axes: Int, type: Int) = !fitsOnDown && super.startNestedScroll(axes, type)

	override fun onNestedScroll(
		target: View,
		dxConsumed: Int,
		dyConsumed: Int,
		dxUnconsumed: Int,
		dyUnconsumed: Int,
		type: Int,
		consumed: IntArray,
	) {
		if ((target as? ListView)?.jumping == true) return
		super.onNestedScroll(target, dxConsumed, dyConsumed, dxUnconsumed, dyUnconsumed, type, consumed)
	}

	private var touch: MotionEvent? = null

	override fun onTouchEvent(ev: MotionEvent): Boolean {
		touch = ev
		return super.onTouchEvent(ev).also { touch = null }
	}

	override fun getLocationInWindow(outLocation: IntArray) {
		val touch = touch ?: return super.getLocationInWindow(outLocation)
		locationFromFinger(this, touch, outLocation)
	}

	override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
		if (ev.actionMasked == MotionEvent.ACTION_DOWN) glide.stop()
		return super.dispatchTouchEvent(ev)
	}

	// Android's arrow keys look for the next view to focus in the scroll view itself first.
	override fun addFocusables(views: ArrayList<View>, direction: Int, focusableMode: Int) {
		val from = views.size
		super.addFocusables(views, direction, focusableMode)
		host.tabOrder.arrange(views, from, direction)
	}

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun dispatchDraw(canvas: Canvas) = dispatchDrawInBounds(canvas) { super.dispatchDraw(it) }

	override fun onScrollChanged(left: Int, top: Int, oldLeft: Int, oldTop: Int) {
		super.onScrollChanged(left, top, oldLeft, oldTop)
		scrolled(this, host, left - oldLeft, top - oldTop)
	}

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

// HorizontalScrollView always scrolls from the left and flips its offset in RTL on attach.
// Force LTR here, keep RTL on content, and track offsetX from the logical start edge.
internal class ScrollXView(context: Context, override val node: Int, override val host: GpuiView) :
	HorizontalScrollView(context),
	ScrollNode {
	class InspectionCompanion : NodeInspection<ScrollXView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
	override var occludes = false
	override val content = ScrollContent(context).also { addView(it) }
	override var target: ScrollTarget? = null
	override var reveal: Reveal? = null
	override val glide = Glide(this)
	override val layoutReport = ScrollLayoutReport(this)
	override var placing = false
	override var offsetX = 0
		private set

	// In dp from content start, ascending.
	var snapOffsets = FloatArray(0)

	private val rtl = host.rtl

	private var caught = false

	private val endX get() = max(0, content.width - width)

	private val themeThumb = horizontalScrollbarThumbDrawable

	init {
		clipChildren = false
		focusable = FOCUSABLE
		if (rtl) (content.layoutParams as LayoutParams).gravity = Gravity.TOP or Gravity.END
	}

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
	}

	override fun setLayoutDirection(layoutDirection: Int) {
		super.setLayoutDirection(LAYOUT_DIRECTION_LTR)
		content.layoutDirection = layoutDirection
	}

	override fun scrollFromStart(x: Int, y: Int) = scrollTo(if (rtl) endX - x else x, y)

	override fun scrollbarColor(color: Int?) {
		horizontalScrollbarThumbDrawable = color?.let(::ColorDrawable) ?: themeThumb
	}

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
		if (rtl) {
			// The offset from the right holds as the content or the view takes another width, before `HorizontalScrollView`
			// brings a view that took the focus into sight.
			val contentLeft = max(0, width - content.measuredWidth)
			content.layout(contentLeft, 0, contentLeft + content.measuredWidth, content.measuredHeight)
			val before = scrollX
			scrollFromStart(offsetX, scrollY)
			// A fling that is under way would scroll on from where it was.
			if (scrollX != before) stopFling()
		}
		super.onLayout(changed, left, top, right, bottom)
		// Content that is narrower can move its start under a view that stays where it is.
		moved(0)
	}

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	// A touch that a child takes ends here too.
	override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
		if (ev.actionMasked == MotionEvent.ACTION_DOWN) {
			caught = glide.running && glide.settling
			glide.stop()
			if (caught) parent?.requestDisallowInterceptTouchEvent(true)
		}
		val handled = super.dispatchTouchEvent(ev)
		val ended = ev.actionMasked == MotionEvent.ACTION_UP || ev.actionMasked == MotionEvent.ACTION_CANCEL
		// A fling has started a settle of its own.
		if (ended && snapOffsets.isNotEmpty() && !glide.running) settle(snapPoint(offsetX, 0f, flung = false), 0f)
		return handled
	}

	override fun post(action: Runnable?): Boolean = AsyncTouch.post(this, action) || super.post(action)

	override fun removeCallbacks(action: Runnable?): Boolean {
		AsyncTouch.remove(this, action)
		return super.removeCallbacks(action)
	}

	override fun onDetachedFromWindow() {
		AsyncTouch.clear(this)
		super.onDetachedFromWindow()
	}

	// A touch that stops a settle is the view's, as one that stops a fling is `HorizontalScrollView`'s, and clicks no child.
	override fun onInterceptTouchEvent(ev: MotionEvent) =
		ev.actionMasked == MotionEvent.ACTION_DOWN && caught || super.onInterceptTouchEvent(ev)

	override fun fling(velocityX: Int) {
		if (snapOffsets.isEmpty()) return super.fling(velocityX)
		val velocity = (if (rtl) -velocityX else velocityX).toFloat()
		settle(snapPoint(offsetX, velocity, flung = true), velocity)
	}

	// `HorizontalScrollView` scrolls a width at a time, forward and right growing its scroll from the left.
	override fun performAccessibilityAction(action: Int, arguments: Bundle?): Boolean {
		val right = when (action) {
			AccessibilityNodeInfo.ACTION_SCROLL_FORWARD, android.R.id.accessibilityActionScrollRight -> true
			AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD, android.R.id.accessibilityActionScrollLeft -> false
			else -> null
		}
		if (right == null || snapOffsets.isEmpty() || !isEnabled) return super.performAccessibilityAction(action, arguments)
		return settle(snapPoint(offsetX, if (right != rtl) 1f else -1f, flung = true), 0f)
	}

	override fun computeScrollDeltaToGetChildRectOnScreen(rect: Rect): Int {
		val delta = super.computeScrollDeltaToGetChildRectOnScreen(rect)
		if (snapOffsets.isEmpty()) return delta
		val points = snapPoints().map { point -> if (rtl) endX - point.toInt() else point.toInt() }
		val showing = points.filter { it <= rect.left && rect.right <= it + width }
		return showing.ifEmpty { points }.minBy { abs(it - scrollX - delta) } - scrollX
	}

	// Android's arrow keys look for the next view to focus in the scroll view itself first.
	override fun addFocusables(views: ArrayList<View>, direction: Int, focusableMode: Int) {
		val from = views.size
		super.addFocusables(views, direction, focusableMode)
		host.tabOrder.arrange(views, from, direction)
	}

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun dispatchDraw(canvas: Canvas) = dispatchDrawInBounds(canvas) { super.dispatchDraw(it) }

	override fun onScrollChanged(left: Int, top: Int, oldLeft: Int, oldTop: Int) {
		super.onScrollChanged(left, top, oldLeft, oldTop)
		moved(top - oldTop)
	}

	private fun snapPoints(): FloatArray {
		val density = resources.displayMetrics.density
		val end = endX
		val points = FloatArray(snapOffsets.size + 2)
		for ((index, offset) in snapOffsets.withIndex()) {
			points[index + 1] = (offset * density).roundToInt().coerceIn(0, end).toFloat()
		}
		points[points.lastIndex] = end.toFloat()
		return points
	}

	private fun snapPoint(from: Int, velocity: Float, flung: Boolean): Float {
		val points = snapPoints()
		return points[snapPoint(points, from.toFloat(), velocity, flung, threshold = null)]
	}

	private fun settle(target: Float, velocity: Float): Boolean {
		if (target == offsetX.toFloat()) return false
		glide.settle(target, velocity)
		return true
	}

	private fun moved(dy: Int) {
		val dx = (if (rtl) endX - scrollX else scrollX) - offsetX
		if (dx == 0 && dy == 0) return
		offsetX += dx
		scrolled(this, host, dx, dy)
	}
}

/** Tells the app where a scroll view and its children are laid out, which is what a `ScrollHandle` knows of them. */
internal class ScrollLayoutReport<V>(private val view: V) where V : View, V : ScrollNode {
	// What `Bridge.nativeScrollLayout` takes: that last told and that to tell, swapped as it is told.
	private var told = NOTHING
	private var numbers = NOTHING
	private val laidOut = RectF()

	// Between a batch and its layout the children have changed and their frames have not, so this tells what was read last.
	private val atRest = AtRest(view) { if (reported && view.host.shows(view) && !numbers.contentEquals(told)) tell() }

	var reported = false
		set(reported) {
			field = reported
			told = NOTHING
			numbers = NOTHING
		}

	fun laidOut() {
		if (reads() && atRest.tellsOfMove()) tell()
	}

	// Reads the numbers, and returns whether they are not those last told. A view laid out with no size, as a hidden one is,
	// is still where it was.
	private fun reads(): Boolean {
		val host = view.host
		if (!reported || !host.shows(view) || view.width == 0 && view.height == 0) return false
		val children = host.childrenOf(view.node)
		val size = OF_VIEW + 4 * children.size
		if (numbers.size != size) numbers = FloatArray(size)
		drawnBounds(view, host, laidOut, transformed = false)
		val density = view.resources.displayMetrics.density
		val left = (if (host.rtl) host.width - laidOut.right else laidOut.left) / density
		val top = laidOut.top / density
		numbers[0] = left
		numbers[1] = top
		numbers[2] = laidOut.width() / density
		numbers[3] = laidOut.height() / density
		numbers[4] = if (view is ScrollXView) view.farthestX / density else 0f
		numbers[5] = if (view is ScrollXView) 0f else view.farthestY / density
		for ((index, child) in children.withIndex()) {
			val at = OF_VIEW + 4 * index
			host.frameOf(child, numbers, at)
			numbers[at] += left
			numbers[at + 1] += top
		}
		return !numbers.contentEquals(told)
	}

	private fun tell() {
		Bridge.nativeScrollLayout(view.host.attachmentId, view.node, numbers)
		numbers = told.also { told = numbers }
	}

	private companion object {
		const val OF_VIEW = 6

		val NOTHING = FloatArray(0)
	}
}

private val <V> V.farthestX: Int where V : View, V : ScrollNode
	get() = max(0, content.contentWidth - width + paddingLeft + paddingRight)

private val <V> V.farthestY: Int where V : View, V : ScrollNode
	get() = max(0, content.contentHeight - height + paddingTop + paddingBottom)

internal class ScrollTarget(val x: Float, val y: Float, val timing: Wire.Timing?)

internal class Reveal(val node: Int, val x: Int, val y: Int)

internal class Glide<V>(private val view: V) : Choreographer.FrameCallback where V : View, V : ScrollNode {
	private val motion = Motion(2, PRECISION)

	var running = false
		private set

	var settling = false
		private set

	var stepping = false
		private set

	fun start(x: Float, y: Float, timing: Wire.Timing) {
		val now = AnimationUtils.currentAnimationTimeMillis()
		if (running) motion.advance(now) else motion.velocity.fill(0f)
		glide(x, y, timing, now, settling = false)
	}

	fun settle(x: Float, velocity: Float) {
		motion.velocity[0] = velocity
		motion.velocity[1] = 0f
		glide(x, view.scrollY.toFloat(), SETTLE, AnimationUtils.currentAnimationTimeMillis(), settling = true)
	}

	private fun glide(x: Float, y: Float, timing: Wire.Timing, now: Long, settling: Boolean) {
		if (!running) {
			running = true
			Choreographer.getInstance().postFrameCallback(this)
		}
		this.settling = settling
		// The view holds a scroll within its content, which can have shrunk under the glide.
		motion.value[0] = view.offsetX.toFloat()
		motion.value[1] = view.scrollY.toFloat()
		motion.start(timing, floatArrayOf(x, y), now)
	}

	fun stop() {
		if (!running) return
		running = false
		Choreographer.getInstance().removeFrameCallback(this)
	}

	override fun doFrame(frameTimeNanos: Long) {
		if (!view.isAttachedToWindow) {
			running = false
			return
		}
		motion.advance(AnimationUtils.currentAnimationTimeMillis())
		view.placing = !settling
		stepping = true
		view.scrollFromStart(motion.value[0].roundToInt(), motion.value[1].roundToInt())
		stepping = false
		view.placing = false
		if (motion.done) running = false else Choreographer.getInstance().postFrameCallback(this)
	}

	private companion object {
		const val PRECISION = 0.5f

		// Matches Compose's Spring.StiffnessMediumLow used for carousel snapping.
		val SETTLE = Wire.Timing(Wire.TimingKind.SPRING, 0f, 0f, 0f, 0f, 0f, 400f, 1f, 0f)
	}
}

// Scroll views only clamp scroll offsets to new content sizes when run through Android's measure/layout pass.
internal fun <V> layoutScroll(view: V, left: Int, top: Int, width: Int, height: Int) where V : View, V : ScrollNode {
	view.placing = true
	placeScroll(view, left, top, width, height)
	view.placing = false
}

private fun <V> placeScroll(view: V, left: Int, top: Int, width: Int, height: Int) where V : View, V : ScrollNode {
	view.forceLayout()
	view.content.forceLayout()
	view.measure(
		MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
		MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY),
	)
	view.layout(left, top, left + width, top + height)

	view.target?.let { scrollTo(view, it) }
	view.target = null
	view.reveal?.let {
		if (!view.host.placesAgain(view.node)) {
			view.reveal = null
			reveal(view, it)
		}
	}
}

private fun <V> reveal(view: V, reveal: Reveal) where V : View, V : ScrollNode {
	val place = view.host.frameIn(view.node, reveal.node) ?: return
	view.glide.stop()
	if (view is ScrollXView) {
		view.scrollFromStart(revealed(reveal.x, place.left, place.right, view.offsetX, view.width), view.scrollY)
	} else {
		view.scrollFromStart(view.offsetX, revealed(reveal.y, place.top, place.bottom, view.scrollY, view.height))
	}
	view.stopFling()
}

private fun revealed(at: Int, start: Int, end: Int, scrolled: Int, length: Int): Int = when (at) {
	Wire.RevealAt.START -> start
	Wire.RevealAt.CENTER -> (start + end - length) / 2
	Wire.RevealAt.END -> end - length
	else -> if (start < scrolled || end - start > length) start else max(scrolled, end - length)
}

private fun <V> scrollTo(view: V, target: ScrollTarget) where V : View, V : ScrollNode {
	val timing = target.timing
	if (timing != null && Motion.moves(timing)) {
		// A fling that is under way would scroll on from where it was.
		view.stopFling()
		view.glide.start(target.x.coerceIn(0f, view.farthestX.toFloat()), target.y.coerceIn(0f, view.farthestY.toFloat()), timing)
		return
	}
	view.glide.stop()
	val x = view.offsetX
	val y = view.scrollY
	// ScrollView's clamping sum overflows for offsets near Int.MAX_VALUE.
	view.scrollFromStart(
		Math.round(target.x).coerceIn(0, view.content.contentWidth),
		Math.round(target.y).coerceIn(0, view.content.contentHeight),
	)
	// Stop any active fling so it doesn't continue from the old offset.
	view.stopFling()
	// Android only fires onScrollChanged when the offset actually changes.
	if (view.offsetX == x && view.scrollY == y) reportScroll(view)
}

// Host-driven placement skips movement deltas; any other scroll except an active settle step stops a glide.
private fun <V> scrolled(view: V, host: GpuiView, dx: Int, dy: Int) where V : View, V : ScrollNode {
	reportScroll(view)
	if (view.placing) {
		host.scrolled(view.node, 0, 0)
	} else {
		if (!view.glide.stepping) view.glide.stop()
		host.scrolled(view.node, dx, dy)
	}
}

private fun <V> reportScroll(view: V) where V : View, V : ScrollNode {
	val density = view.resources.displayMetrics.density
	Bridge.nativeScroll(view.host.attachmentId, view.node, view.offsetX / density, view.scrollY / density)
	// A fling scrolls the view as it is drawn, after the frame's other work: an overlay anchored in it is placed again
	// before it is drawn.
	view.host.scrolled()
}
