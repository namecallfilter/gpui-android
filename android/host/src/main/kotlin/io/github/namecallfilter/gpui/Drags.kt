package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Matrix
import android.util.SparseArray
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import androidx.core.view.ViewCompat
import java.util.WeakHashMap
import kotlin.math.abs
import kotlin.math.roundToInt

internal const val NO_SNAP = -1

internal const val NO_DRAG = -1

internal class Drags(context: Context, private val host: Host, private val values: DrivenValues) {
	interface Host {
		// Visits the nodes that a touch at (x, y) goes through, where one that `wants` holds for takes it.
		fun forEachNodeAt(
			x: Float,
			y: Float,
			wants: (node: Int, view: View) -> Boolean,
			visit: (node: Int, view: View, x: Float, y: Float) -> Unit,
		)

		fun take()

		// Guard against stale views kept alive for exit animations after their node id is reused.
		fun isViewOf(node: Int, view: View): Boolean

		val rtl: Boolean
	}

	private val declared = SparseArray<Wire.Drag>()
	private val declaredAcross = SparseArray<Wire.Drag>()

	private val slop: Float
	private val minFling: Float
	private val maxFling: Float
	private val density = context.resources.displayMetrics.density

	init {
		val configuration = ViewConfiguration.get(context)
		slop = configuration.scaledTouchSlop.toFloat()
		minFling = configuration.scaledMinimumFlingVelocity.toFloat()
		maxFling = configuration.scaledMaximumFlingVelocity.toFloat()
	}

	private var pointer = MotionEvent.INVALID_POINTER_ID
	private var downX = 0f
	private var downY = 0f
	private var horizontal: Candidate? = null
	private var vertical: Candidate? = null
	private val velocity = VelocityTracker.obtain()
	private var lifted = MotionEvent.INVALID_POINTER_ID
	private val vector = FloatArray(2)
	private var tapping = false
	private val held = ArrayList<Held>(2)
	private var takenBy = NO_DRAG

	val taken get() = takenBy != NO_DRAG

	// Weak keys so detached views do not leak if their nested scroll never dispatches onStopNestedScroll.
	private val scrolls = WeakHashMap<View, NestedScroll>()

	fun declare(node: Int, drag: Wire.Drag?) = declare(declared, node, drag)

	fun declareAcross(node: Int, drag: Wire.Drag?) = declare(declaredAcross, node, drag)

	private fun declare(drags: SparseArray<Wire.Drag>, node: Int, drag: Wire.Drag?) {
		if (drag == null) drags.remove(node) else drags.put(node, drag)
		for (index in held.indices.reversed()) redeclare(held[index], drags, node, drag)
		for (scroll in scrolls.values) scroll.held?.let { redeclare(it, drags, node, drag) }
	}

	private fun redeclare(held: Held, drags: SparseArray<Wire.Drag>, node: Int, drag: Wire.Drag?) {
		if (held.node != node || held.drags !== drags || !held.holding) return
		if (drag?.value == held.drag.value) return held.redeclare(drag)
		// A list that scrolls under a held element recycles the row that the finger picked it up from.
		if (!held.drag.afterLongPress) release(held, 0f, cancelled = true)
	}

	fun forget(node: Int) {
		declare(node, null)
		declareAcross(node, null)
	}

	inline fun watch(event: MotionEvent, dispatch: () -> Boolean): Boolean {
		follow(event)
		val handled = dispatch()
		lifted = MotionEvent.INVALID_POINTER_ID
		return handled
	}

	private fun follow(event: MotionEvent) {
		velocity.addMovement(event)
		val action = event.actionMasked
		// Track the lifting pointer during dispatch so nested scroll stop/fling can read its velocity.
		val lifting = action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP
		if (lifting) lifted = event.getPointerId(event.actionIndex)
		when (action) {
			MotionEvent.ACTION_DOWN -> down(event)
			MotionEvent.ACTION_MOVE -> move(event)
			MotionEvent.ACTION_POINTER_DOWN -> tapping = false
			MotionEvent.ACTION_POINTER_UP -> if (event.getPointerId(event.actionIndex) == pointer) up(event, true)
			MotionEvent.ACTION_UP -> up(event, true)
			MotionEvent.ACTION_CANCEL -> up(event, false)
		}
	}

	fun letGo() {
		if (taken) return
		end()
	}

	fun leaveTouchTo(node: Int) = !taken || takenBy == node

	fun stop() {
		while (held.isNotEmpty()) release(held[0], 0f, cancelled = true)
		end()
	}

	fun finish() {
		stop()
		for (scroll in scrolls.values) scroll.held?.takeIf { it.holding }?.let { release(it, 0f, cancelled = true) }
		scrolls.clear()
	}

	fun clear() {
		declared.clear()
		declaredAcross.clear()
		held.clear()
		scrolls.clear()
		end()
	}

	private fun down(event: MotionEvent) {
		end()
		host.forEachNodeAt(event.x, event.y, ::startsAsItMoves) { node, view, x, y ->
			if (view is NativeSlotView && view.keepsTouches) {
				horizontal = null
				vertical = null
				return@forEachNodeAt
			}
			if (leavesTouchTo(horizontal, view)) horizontal = null
			if (leavesTouchTo(vertical, view)) vertical = null
			if (!startsAsItMoves(node, view)) return@forEachNodeAt
			val drag = candidate(declared, node, view, x, y) ?: return@forEachNodeAt
			val across = candidate(declaredAcross, node, view, x, y)
			drag.across = across
			across?.across = drag
			for (candidate in listOfNotNull(drag, across)) {
				if (candidate.horizontal) horizontal = candidate else vertical = candidate
			}
		}
		if (horizontal == null && vertical == null) return
		tapping = true
		pointer = event.getPointerId(0)
		downX = event.x
		downY = event.y
	}

	private fun startsAsItMoves(node: Int, view: View) = dragOf(declared, node, view)?.afterLongPress == false

	fun waitsForHold(node: Int, view: View) = dragOf(declared, node, view)?.afterLongPress == true

	fun held(hold: Hold, pointer: Int, downX: Float, downY: Float, x: Float, y: Float) {
		if (!waitsForHold(hold.node, hold.view)) return
		val drag = candidate(declared, hold.node, hold.view, hold.x, hold.y) ?: return
		drag.across = candidate(declaredAcross, hold.node, hold.view, hold.x, hold.y)
		this.pointer = pointer
		this.downX = downX
		this.downY = downY
		claim(drag, x, y)
	}

	private fun leavesTouchTo(around: Candidate?, view: View): Boolean {
		val drag = around?.let { declared[it.node] } ?: return false
		return around.drags === declared && drag.scrollsContentAt != Wire.ContentScroll.NEVER && scrollsAlong(view, around.horizontal)
	}

	private fun candidate(drags: SparseArray<Wire.Drag>, node: Int, view: View, x: Float, y: Float): Candidate? {
		val drag = dragOf(drags, node, view) ?: return null
		val horizontal = drag.axis == Wire.Axis.HORIZONTAL
		val size = (if (horizontal) view.width else view.height).toFloat()
		val travel = drag.travel * if (drag.travelUnit == Wire.TravelUnit.DP) density else size
		if (travel == 0f) return null
		val along = if (!horizontal) y else if (host.rtl) size - x else x
		return Candidate(drags, node, view, horizontal, travel, size, along, fromHost(view))
	}

	private fun move(event: MotionEvent) {
		val index = event.findPointerIndex(pointer)
		if (index < 0) return
		val x = event.getX(index)
		val y = event.getY(index)
		for (at in held.indices) held[at].follow(x, y)
		if (taken) return
		val horizontal = horizontal
		val vertical = vertical
		// Measure slop in each candidate view's local coordinates to match Android views.
		val dx = along(x - downX, y - downY, (horizontal ?: vertical)?.fromHost, horizontal = true)
		val dy = along(x - downX, y - downY, (vertical ?: horizontal)?.fromHost, horizontal = false)
		if (abs(dx) > slop || abs(dy) > slop) tapping = false
		val node = claimant(horizontal?.node ?: NO_DRAG, vertical?.node ?: NO_DRAG, dx, dy, slop)
		when (node) {
			NO_DRAG -> return
			horizontal?.node -> claim(horizontal, x, y)
			else -> claim(vertical!!, x, y)
		}
	}

	private fun claim(candidate: Candidate, x: Float, y: Float) {
		val drag = dragOf(candidate) ?: return
		takenBy = candidate.node
		host.take()
		// Press before onInterceptTouchEvent unpresses child views so shared pressed values stay pressed.
		hold(candidate, drag, x, y).press()
		val across = candidate.across ?: return
		dragOf(across)?.let { hold(across, it, x, y).press() }
	}

	private fun hold(candidate: Candidate, drag: Wire.Drag, x: Float, y: Float): Held {
		val movement = drag.kind == Wire.DragKind.MOVEMENT
		val (anchorX, anchorY) = if (movement) x to y else downX to downY
		val held = candidate.run { Held(drags, node, drag, horizontal, travel, fromHost, anchorX, anchorY) }
		this.held.add(held)
		held.start = values.hold(drag.value, held)
		held.number = held.start
		if (!movement) {
			held.start = position(candidate.along, candidate.size, candidate.travel, drag.min, drag.max)
			held.follow(x, y)
		}
		return held
	}

	fun startNested(node: Int, view: View, axes: Int, type: Int): Boolean {
		val drag = dragOf(declared, node, view) ?: return false
		if (drag.scrollsContentAt == Wire.ContentScroll.NEVER) return false
		val horizontal = drag.axis == Wire.Axis.HORIZONTAL
		val axis = if (horizontal) View.SCROLL_AXIS_HORIZONTAL else View.SCROLL_AXIS_VERTICAL
		if ((axes and axis) == 0 || (if (horizontal) this.horizontal else vertical) != null) return false
		val size = if (horizontal) view.width else view.height
		val travel = drag.travel * if (drag.travelUnit == Wire.TravelUnit.DP) density else size.toFloat()
		if (travel == 0f) return false
		val scroll = scrolls[view] ?: NestedScroll(node, horizontal, travel, fromHost(view)).also { scrolls[view] = it }
		scroll.types = scroll.types or (1 shl type)
		return true
	}

	fun preScrollNested(view: View, dx: Int, dy: Int, consumed: IntArray) = moveNested(view, dx, dy, consumed, true)

	fun scrollNested(view: View, dx: Int, dy: Int, consumed: IntArray?) = moveNested(view, dx, dy, consumed, false)

	private fun moveNested(view: View, dx: Int, dy: Int, consumed: IntArray?, first: Boolean) {
		val scroll = scrolls[view] ?: return
		val node = scroll.node
		val drag = dragOf(declared, node, view) ?: return
		val held = scroll.held
		val scrolled = if (scroll.horizontal) dx else dy
		if (scrolled == 0 || held?.holding == false || this.held.any { it.drag.value == drag.value }) return
		// A scroll moves the content the other way from the finger, which moves along a horizontal axis from the start edge.
		val along = if (scroll.horizontal && host.rtl) scrolled else -scrolled
		val change = along / scroll.travel * (drag.max - drag.min)
		val number = held?.number ?: values.number(drag.value)
		val to = nestedNumber(number, change, drag.min, drag.max, contentBound(drag), first)
		if (to == number) return
		val moving = held ?: Held(declared, node, drag, scroll.horizontal, scroll.travel, scroll.fromHost, 0f, 0f).also {
			scroll.held = it
			it.start = values.hold(drag.value, it)
		}
		moving.moveTo(to)
		if (consumed != null) consumed[if (scroll.horizontal) 0 else 1] += (scrolled * (to - number) / change).roundToInt()
	}

	fun preFlingNested(view: View): Boolean {
		val held = scrolls[view]?.held?.takeIf { it.holding } ?: return false
		if (held.number == contentBound(held.drag)) return false
		release(held, speed(lifted, held.fromHost, held.horizontal))
		return true
	}

	fun stopNested(view: View, type: Int) {
		val scroll = scrolls[view] ?: return
		scroll.types = scroll.types and (1 shl type).inv()
		if (scroll.types != 0) return
		scrolls.remove(view)
		val held = scroll.held?.takeIf { it.holding } ?: return
		val touch = type == ViewCompat.TYPE_TOUCH
		val lifting = lifted != MotionEvent.INVALID_POINTER_ID
		val moving = touch && lifting && held.number != contentBound(held.drag)
		release(held, if (moving) speed(lifted, held.fromHost, held.horizontal) else 0f, cancelled = touch && !lifting)
	}

	private fun dragOf(drags: SparseArray<Wire.Drag>, node: Int, view: View): Wire.Drag? =
		drags[node]?.takeIf { host.isViewOf(node, view) }

	private fun dragOf(candidate: Candidate): Wire.Drag? = dragOf(candidate.drags, candidate.node, candidate.view)

	private fun contentBound(drag: Wire.Drag) = if (drag.scrollsContentAt == Wire.ContentScroll.END) drag.max else drag.min

	private fun up(event: MotionEvent, lifted: Boolean) {
		while (held.isNotEmpty()) {
			val first = held[0]
			val movement = first.drag.kind == Wire.DragKind.MOVEMENT
			release(first, if (lifted && movement) speed(pointer, first.fromHost, first.horizontal) else 0f, cancelled = !lifted)
		}
		if (lifted && tapping) {
			val index = event.findPointerIndex(pointer)
			val x = event.getX(index)
			val y = event.getY(index)
			horizontal?.let { tap(it, x, y) }
			vertical?.let { tap(it, x, y) }
		}
		end()
	}

	private fun speed(pointer: Int, fromHost: Matrix?, horizontal: Boolean): Float {
		velocity.computeCurrentVelocity(1000)
		val speed = along(velocity.getXVelocity(pointer), velocity.getYVelocity(pointer), fromHost, horizontal)
		return speed.coerceIn(-maxFling, maxFling)
	}

	private fun along(x: Float, y: Float, fromHost: Matrix?, horizontal: Boolean): Float {
		val moved = toNode(x, y, fromHost)
		return if (!horizontal) moved[1] else if (host.rtl) -moved[0] else moved[0]
	}

	private fun toNode(x: Float, y: Float, fromHost: Matrix?): FloatArray {
		vector[0] = x
		vector[1] = y
		fromHost?.mapVectors(vector)
		return vector
	}

	private fun tap(candidate: Candidate, x: Float, y: Float) {
		val drag = dragOf(candidate) ?: return
		if (drag.kind != Wire.DragKind.MOVEMENT) release(hold(candidate, drag, x, y), 0f)
	}

	private fun release(held: Held, speed: Float, cancelled: Boolean = false) {
		held.stop()
		this.held.remove(held)
		val drag = held.drag
		val velocity = valueVelocity(speed, held.travel, drag.min, drag.max, held.number)
		val flung = abs(speed) >= (drag.velocityThreshold?.let { it * density } ?: minFling)
		val threshold = drag.positionalThreshold?.let { valueDistance(it * density, held.travel, drag.min, drag.max) }
		val snap = snapPoint(drag.snapPoints, held.number, velocity, flung, threshold)
		val coast = drag.coast
		if (snap == NO_SNAP && coast != null) return values.coast(drag.value, velocity, coast, drag.min, drag.max, cancelled)
		val target = if (snap == NO_SNAP) held.number else drag.snapPoints[snap]
		values.release(drag.value, snap, target, velocity, cancelled, drag.settle)
	}

	private fun end() {
		pointer = MotionEvent.INVALID_POINTER_ID
		horizontal = null
		vertical = null
		tapping = false
		takenBy = NO_DRAG
	}

	private class Candidate(
		val drags: SparseArray<Wire.Drag>,
		val node: Int,
		val view: View,
		val horizontal: Boolean,
		val travel: Float,
		val size: Float,
		val along: Float,
		val fromHost: Matrix?,
	) {
		var across: Candidate? = null
	}

	private class NestedScroll(val node: Int, val horizontal: Boolean, val travel: Float, val fromHost: Matrix?) {
		// Bitmask of active ViewCompat.NestedScrollType values (touch + non-touch fling).
		var types = 0
		var held: Held? = null
	}

	private inner class Held(
		val drags: SparseArray<Wire.Drag>,
		val node: Int,
		var drag: Wire.Drag,
		val horizontal: Boolean,
		val travel: Float,
		val fromHost: Matrix?,
		private val anchorX: Float,
		private val anchorY: Float,
	) : DrivenValues.Holder {
		var start = 0f
		var number = 0f
		var holding = true
			private set
		private var pressed: IntArray? = null

		fun press() {
			pressed = drag.presses.also { values.press(it, true) }
		}

		fun redeclare(drag: Wire.Drag) {
			this.drag = drag
			val pressed = pressed ?: return
			// Press new set before releasing old so overlapping values stay pressed without pulsing.
			values.press(drag.presses, true)
			values.press(pressed, false)
			this.pressed = drag.presses
		}

		fun stop() {
			holding = false
			pressed?.let { values.press(it, false) }
			pressed = null
		}

		fun follow(x: Float, y: Float) {
			val drag = drag
			val moved = along(x - anchorX, y - anchorY, fromHost, horizontal)
			val number = (start + moved / travel * (drag.max - drag.min)).coerceIn(drag.min, drag.max)
			val step = if (drag.kind == Wire.DragKind.STEPS) snapPoint(drag.snapPoints, number, 0f, false, null) else NO_SNAP
			moveTo(if (step == NO_SNAP) number else drag.snapPoints[step])
		}

		fun moveTo(number: Float) {
			this.number = number
			values.drag(drag.value, number)
		}

		override fun lost() {
			stop()
			held.remove(this)
		}
	}
}

internal fun claimant(horizontal: Int, vertical: Int, dx: Float, dy: Float, slop: Float): Int = when {
	abs(dx) >= abs(dy) -> if (abs(dx) > slop) horizontal else NO_DRAG
	else -> if (abs(dy) > slop) vertical else NO_DRAG
}

internal fun nestedNumber(number: Float, change: Float, min: Float, max: Float, bound: Float, first: Boolean): Float =
	if (first && (bound - number) * change <= 0) number else (number + change).coerceIn(min, max)

private fun fromHost(view: View): Matrix? {
	val toHost = Matrix()
	var at = view
	while (at !is GpuiView) {
		toHost.postConcat(at.matrix)
		at = at.parent as View
	}
	if (toHost.isIdentity) return null
	return Matrix().takeIf { toHost.invert(it) }
}

// androidx measures how far a nested scroll moves a RecyclerView or NestedScrollView with getLocationInWindow, and the view
// takes that off its touches. Those are in its own pixels, which a scaled ancestor draws at another size than the window's.
// From the finger, the movement is right even if the scroll scales or turns the view too.
internal fun locationFromFinger(view: View, touch: MotionEvent, location: IntArray) {
	val finger = floatArrayOf(touch.rawX, touch.rawY)
	Matrix().also(view::transformMatrixToLocal).mapPoints(finger)
	location[0] = Math.round(-finger[0])
	location[1] = Math.round(-finger[1])
}

// RecyclerView dispatches nested scroll even when its items don't fill the viewport; ScrollYView only when scrollable,
// a native view only when scrollable and nested scrolling, which reaches the drag through ContainerView, and
// ScrollXView, a HorizontalScrollView, never.
private fun scrollsAlong(view: View, horizontal: Boolean) =
	view is ListView && view.horizontal == horizontal ||
		!horizontal && view is ScrollYView && scrolls(view, horizontal) ||
		view is NativeSlotView && view.getChildAt(0)?.let { it.isNestedScrollingEnabled && scrolls(it, horizontal) } == true

private fun scrolls(view: View, horizontal: Boolean) =
	if (horizontal) view.canScrollHorizontally(1) || view.canScrollHorizontally(-1) else view.canScrollVertically(1) || view.canScrollVertically(-1)

internal fun position(along: Float, size: Float, travel: Float, min: Float, max: Float): Float =
	min + (along - if (travel > 0) 0f else size) / travel * (max - min)

internal fun valueVelocity(speed: Float, travel: Float, min: Float, max: Float, number: Float): Float {
	val velocity = speed / travel * (max - min)
	return if (velocity > 0 && number >= max || velocity < 0 && number <= min) 0f else velocity
}

internal fun valueDistance(distance: Float, travel: Float, min: Float, max: Float): Float = distance / abs(travel) * (max - min)

// Matches Compose AnchoredDraggable snap selection (ascending snapPoints), except:
// 1) At-rest ties pick the lower point; 2) flinging from a snap point advances to the next rather than staying.
internal fun snapPoint(snapPoints: FloatArray, number: Float, velocity: Float, flung: Boolean, threshold: Float?): Int {
	if (snapPoints.isEmpty()) return NO_SNAP
	if (flung && velocity > 0) return snapPoints.indexOfFirst { it > number }.takeIf { it >= 0 } ?: snapPoints.lastIndex
	if (flung && velocity < 0) return snapPoints.indexOfLast { it < number }.takeIf { it >= 0 } ?: 0
	val below = snapPoints.indexOfLast { it <= number }
	val above = snapPoints.indexOfFirst { it >= number }
	if (below < 0) return above
	if (above < 0) return below
	if (velocity == 0f) return if (number - snapPoints[below] <= snapPoints[above] - number) below else above
	val behind = if (velocity > 0) below else above
	val ahead = if (velocity > 0) above else below
	val past = abs(number - snapPoints[behind])
	return if (past >= (threshold ?: ((snapPoints[above] - snapPoints[below]) / 2))) ahead else behind
}
