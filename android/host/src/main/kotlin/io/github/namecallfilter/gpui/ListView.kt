package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Point
import android.graphics.Rect
import android.graphics.RectF
import android.os.Bundle
import android.util.SparseArray
import android.util.SparseIntArray
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.EdgeEffect
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.recyclerview.widget.DefaultItemAnimator
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.ItemTouchHelper
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.LinearSmoothScroller
import androidx.recyclerview.widget.LinearSnapHelper
import androidx.recyclerview.widget.PagerSnapHelper
import androidx.recyclerview.widget.RecyclerView
import androidx.recyclerview.widget.RecyclerViewAccessibilityDelegate
import androidx.recyclerview.widget.StaggeredGridLayoutManager
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

internal class ListView(context: Context, override val node: Int, private val host: GpuiView) :
	RecyclerView(context),
	InteractiveView {
	class InspectionCompanion : NodeInspection<ListView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
	override var occludes = false

	private var needsRowsLayout = true
	private var layingOutRows = false
	val isLayingOutRows: Boolean get() = layingOutRows
	private var suppressingRequestLayout = false

	init {
		clipChildren = false
		clipToPadding = false
		focusable = FOCUSABLE
		setAccessibilityDelegateCompat(ListAccessibility())
	}

	// Keeps what RecyclerView tells of the list, its rows and its scrolls, and adds what the node tells.
	private inner class ListAccessibility : RecyclerViewAccessibilityDelegate(this) {
		override fun onInitializeAccessibilityNodeInfo(view: View, info: AccessibilityNodeInfoCompat) {
			super.onInitializeAccessibilityNodeInfo(view, info)
			accessibility?.tell(view, info.unwrap())
		}

		override fun performAccessibilityAction(view: View, action: Int, args: Bundle?): Boolean {
			val accessibility = accessibility ?: return super.performAccessibilityAction(view, action, args)
			return accessibility.perform(view, action, args) { super.performAccessibilityAction(view, action, args) }
		}
	}

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		if (suppressingRequestLayout) return
		if (!layingOutRows) needsRowsLayout = true
		if (host != null && !layingOutRows) {
			host.requestListLayout(this) { super.requestLayout() }
		} else {
			super.requestLayout()
		}
	}

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	override fun addFocusables(views: ArrayList<View>, direction: Int, focusableMode: Int) {
		val from = views.size
		super.addFocusables(views, direction, focusableMode)
		host.tabOrder.arrange(views, from, direction)
	}

	private var touch: MotionEvent? = null

	override fun onTouchEvent(e: MotionEvent): Boolean {
		touch = e
		return refresh.touched(e) { super.onTouchEvent(e) }.also { touch = null }
	}

	override fun onInterceptTouchEvent(e: MotionEvent): Boolean = refresh.touched(e) { super.onInterceptTouchEvent(e) }

	// Below API 31 an edge effect cannot tell RecyclerView how far it is pulled, so RecyclerView would let go of the pull and
	// scroll the rows as soon as the finger moves back up.
	override fun dispatchNestedPreScroll(dx: Int, dy: Int, consumed: IntArray?, offsetInWindow: IntArray?, type: Int): Boolean {
		val back = refresh.pullBack(dy)
		val taken = super.dispatchNestedPreScroll(dx, dy - back, consumed, offsetInWindow, type)
		if (back == 0) return taken
		if (!taken) offsetInWindow?.fill(0)
		if (consumed != null) consumed[1] += back
		return true
	}

	override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
		// RecyclerView drops its edge effects as its size changes, and would never let go of a pull that one of them holds.
		if (refresh.pulling) super.onSizeChanged(w, h, w, h) else super.onSizeChanged(w, h, oldw, oldh)
	}

	override fun getLocationInWindow(outLocation: IntArray) {
		val touch = touch ?: return super.getLocationInWindow(outLocation)
		locationFromFinger(this, touch, outLocation)
	}

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun dispatchDraw(canvas: Canvas) = dispatchDrawInBounds(canvas) {
		super.dispatchDraw(it)
		refresh.draw(it)
	}

	// RecyclerView keeps its own AccessibilityDelegate, so wrap accessibility actions here to tag ClickSource.ACCESSIBILITY.
	override fun performAccessibilityAction(action: Int, arguments: Bundle?): Boolean =
		host.accessibilityAction { super.performAccessibilityAction(action, arguments) }

	var version = 0
		private set
	private var count = 0
	private var rows = SparseIntArray()
	private val boundSlots = SparseArray<RowView>()
	private var wantedStart = 0
	private var wantedEnd = 0
	private val target = ListTarget()
	private var glide: Glide? = null

	// How far toward its end the app asked the list to scroll from where it is, in px, and has yet to be scrolled.
	private var jump = 0f

	// Whether the list is scrolled by a jump and not by the finger that can be on it meanwhile, so what is left of the jump
	// at the list's end is not for the views around the list to scroll by.
	var jumping = false
		private set

	private var toldVersion = 0
	private var toldFirst = 0
	private var toldEnd = 0
	private var toldOffset = 0
	private var toldAtStart = true
	private var toldScrollable = false
	private var toldAtEnd = false
	private var toldFollowing = false

	// Whether the app is yet to be told where a jump took the list, even if that is where it was.
	private var jumped = false

	// The left, top, width and height in dp of the list in the window, then of each row told of: those last told and those to
	// tell, swapped as they are told so that a scroll allocates none.
	private var toldFrames = FloatArray(0)
	private var frames = FloatArray(0)
	private val laidOut = RectF()

	// Between a batch and the layout that it asks for, the rows are not yet where the batch has them, and that layout tells
	// of them.
	private val framesAtRest = AtRest(this) { if (host.shows(this) && !isLayoutRequested) rowsMoved() }

	private var estimate = 1
	private var measured = 0
	private var laidOutLength = 0

	var horizontal = false
		private set

	private var lanes = 1
	private var laneGapPx = 0
	private var contentPaddingStartPx = 0
	private var contentPaddingEndPx = 0
	private var alongStartPx = 0
	private var alongEndPx = 0
	private var itemGapPx = 0
	private var overscroll = true
	private var staggered = false
	private var follows = false

	val refresh = ListRefresh(this, { host.pulledToRefresh(node) }, host::refreshPulled, host::refreshPressed)
	var reportsScrollState = false
	val reorder = ListReorder(this) { version, from, to -> host.reordered(node, version, from, to) }

	private var headers = IntArray(0)
	private var fullSpans = IntArray(0)
	private var reorderable = IntArray(0)
	private var pinned: RowView? = null
	private val pages = PagerSnapHelper()
	private var paged = false
	private val rowSnap = RowSnap()

	val pageLength: Int? get() = if (!paged) null else length

	private val edges = object : EdgeEffectFactory() {
		override fun createEdgeEffect(view: RecyclerView, direction: Int): EdgeEffect = when {
			direction == DIRECTION_TOP && refresh.state.refreshable && !horizontal -> refresh.edge
			overscroll -> super.createEdgeEffect(view, direction)
			else -> object : EdgeEffect(view.context) {
				override fun onPull(deltaDistance: Float) {}

				override fun onPull(deltaDistance: Float, displacement: Float) {}

				override fun onPullDistance(deltaDistance: Float, displacement: Float) = 0f

				override fun getDistance() = 0f

				override fun onAbsorb(velocity: Int) {}

				override fun isFinished() = true

				override fun draw(canvas: Canvas) = false
			}
		}
	}

	private val animator = DefaultItemAnimator().apply {
		// Disable crossfade change animations so rows swap cleanly when a placeholder gets its real node.
		supportsChangeAnimations = false
	}

	private val moved = ArrayList<Int>()

	private val gaps = object : ItemDecoration() {
		override fun getItemOffsets(outRect: Rect, view: View, parent: RecyclerView, state: State) {
			outRect.setEmpty()
			if (view === pinned) return
			laneOffsets(outRect, view)
			val before = gapBefore((view.layoutParams as LayoutParams).viewLayoutPosition)
			when {
				!horizontal -> outRect.top = before
				host.rtl -> outRect.right = before
				else -> outRect.left = before
			}
		}

		private fun laneOffsets(outRect: Rect, view: View) {
			if (laneGapPx <= 0 || lanes <= 1) return
			val parentAcross = if (horizontal) rowLayout.height else rowLayout.width
			val contentAcross = max(parentAcross - contentPaddingStartPx - contentPaddingEndPx, 0)
			when (val params = view.layoutParams) {
				is GridLayoutManager.LayoutParams -> {
					val spanIndex = params.spanIndex
					if (params.spanSize >= lanes || spanIndex < 0) return
					val physicalLane = if (!horizontal && host.rtl) lanes - 1 - spanIndex else spanIndex
					val offsets = gridLaneOffsets(contentAcross, lanes, laneGapPx, physicalLane)
					if (horizontal) outRect.set(0, offsets.start, 0, offsets.end) else outRect.set(offsets.start, 0, offsets.end, 0)
				}
				is StaggeredGridLayoutManager.LayoutParams -> {
					val spanIndex = params.spanIndex
					if (params.isFullSpan || spanIndex < 0) return
					val logicalLane = if (!horizontal && host.rtl) lanes - 1 - spanIndex else spanIndex
					val offsets = staggeredLaneOffsets(contentAcross, lanes, laneGapPx, logicalLane)
					when {
						horizontal -> outRect.set(0, offsets.start, 0, offsets.end)
						host.rtl -> outRect.set(offsets.end, 0, offsets.start, 0)
						else -> outRect.set(offsets.start, 0, offsets.end, 0)
					}
				}
			}
		}
	}

	private val line = object : LinearLayoutManager(context) {
		override fun onLayoutChildren(recycler: Recycler, state: State) = layOut(this, recycler) {
			super.onLayoutChildren(recycler, state)
		}

		// Disable predictive animations: place() and pin() assume a single post-change layout pass.
		override fun supportsPredictiveItemAnimations() = false

		override fun onLayoutCompleted(state: State) {
			super.onLayoutCompleted(state)
			laidOut()
		}

		override fun scrollVerticallyBy(dy: Int, recycler: Recycler, state: State) = scroll(this, recycler) {
			super.scrollVerticallyBy(dy, recycler, state)
		}

		override fun onFocusSearchFailed(focused: View, direction: Int, recycler: Recycler, state: State) =
			unpinned(this) { super.onFocusSearchFailed(focused, direction, recycler, state) }

		override fun computeVerticalScrollOffset(state: State) = unpinned(this) { super.computeVerticalScrollOffset(state) }

		override fun computeVerticalScrollExtent(state: State) = unpinned(this) { super.computeVerticalScrollExtent(state) }

		override fun computeVerticalScrollRange(state: State) = unpinned(this) { super.computeVerticalScrollRange(state) }

		override fun onInitializeAccessibilityEvent(event: AccessibilityEvent) = unpinned(this) { super.onInitializeAccessibilityEvent(event) }
	}

	private val grid = object : GridLayoutManager(context, 2) {
		override fun onLayoutChildren(recycler: Recycler, state: State) = layOut(this, recycler) {
			super.onLayoutChildren(recycler, state)
		}

		override fun supportsPredictiveItemAnimations() = false

		override fun onLayoutCompleted(state: State) {
			super.onLayoutCompleted(state)
			laidOut()
		}

		override fun scrollVerticallyBy(dy: Int, recycler: Recycler, state: State) = scroll(this, recycler) {
			super.scrollVerticallyBy(dy, recycler, state)
		}

		override fun onFocusSearchFailed(focused: View, direction: Int, recycler: Recycler, state: State) =
			unpinned(this) { super.onFocusSearchFailed(focused, direction, recycler, state) }

		override fun computeVerticalScrollOffset(state: State) = unpinned(this) { super.computeVerticalScrollOffset(state) }

		override fun computeVerticalScrollExtent(state: State) = unpinned(this) { super.computeVerticalScrollExtent(state) }

		override fun computeVerticalScrollRange(state: State) = unpinned(this) { super.computeVerticalScrollRange(state) }

		override fun onInitializeAccessibilityEvent(event: AccessibilityEvent) = unpinned(this) { super.onInitializeAccessibilityEvent(event) }
	}

	private val masonry = object : StaggeredGridLayoutManager(2, VERTICAL) {
		override fun onLayoutChildren(recycler: Recycler, state: State) {
			place()
			prepareDirtyRows()
			// A splice moves the rows after it without binding them again.
			for (index in 0 until childCount) {
				val child = getChildAt(index) ?: continue
				(child.layoutParams as? StaggeredGridLayoutManager.LayoutParams)?.isFullSpan = spansLanes(getChildViewHolder(child).layoutPosition)
			}
			super.onLayoutChildren(recycler, state)
		}

		override fun supportsPredictiveItemAnimations() = false

		override fun onLayoutCompleted(state: State) {
			super.onLayoutCompleted(state)
			laidOut()
		}
	}

	private var rowLayout: LayoutManager = line

	private val slots = object : Adapter<Slot>() {
		override fun getItemCount(): Int = count

		override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Slot {
			val view = RowView(context, this@ListView, host)
			view.layoutParams = slotLayoutParams()
			return Slot(view)
		}

		override fun onBindViewHolder(slot: Slot, position: Int) {
			val view = slot.itemView as RowView
			syncSlotLayoutParams(view, position)
			bindSlot(view, rows.get(position, NO_NODE))
		}

		override fun onViewRecycled(slot: Slot) {
			val view = slot.itemView as RowView
			if (view.leaving) return view.stopLeaving()
			view.resetMeasurement()
			val row = unbindSlot(view)
			if (row == NO_NODE) return
			val index = rows.indexOfValue(row)
			if (index >= 0 && !wants(rows.keyAt(index))) {
				rows.removeAt(index)
				release(row)
			}
		}
	}

	init {
		layoutManager = rowLayout
		adapter = slots
		itemAnimator = null
		setItemViewCacheSize(ITEM_VIEW_CACHE_SIZE)
		line.isItemPrefetchEnabled = true
		grid.isItemPrefetchEnabled = true
		// GridLayoutManager's second pass stretches shorter siblings with an EXACTLY along-axis spec,
		// but RecyclerView's measurement cache treats UNSPECIFIED as always up-to-date and skips
		// Pass 1 re-measures on later layouts; View.mMeasureCache + RowView still cache natural sizes.
		grid.isMeasurementCacheEnabled = false
		masonry.isItemPrefetchEnabled = true
		estimateRowHeight(Wire.Defaults.ROW_HEIGHT_ESTIMATE)
		addItemDecoration(gaps)
		edgeEffectFactory = edges
		grid.spanSizeLookup = object : GridLayoutManager.SpanSizeLookup() {
			override fun getSpanSize(position: Int) = if (spansLanes(position)) grid.spanCount else 1

			// O(log H) lookup instead of SpanSizeLookup's default O(position) scan.
			override fun getSpanIndex(position: Int, spanCount: Int): Int {
				val start = max(headerOf(position), lastAtOrBefore(fullSpans, position))
				return if (start == position) 0 else (position - start - 1) % spanCount
			}
		}
	}

	fun align(alignment: Int) {
		val stack = alignment == Wire.ListAlignment.BOTTOM
		if (line.stackFromEnd == stack) return
		line.stackFromEnd = stack
		needsRowsLayout = true
		requestLayout()
	}

	fun follow(follows: Boolean) {
		this.follows = follows
		if (!follows) target.following = false
	}

	fun orient(axis: Int) {
		val next = axis == Wire.Axis.HORIZONTAL
		if (horizontal == next) return
		horizontal = next
		arrange()
		for (index in 0 until childCount) {
			val child = getChildAt(index)
			child.layoutParams?.let {
				it.width = slotWidth
				it.height = slotHeight
			}
		}
		applyPadding()
		invalidateGaps()
		invalidateAllRows()
		edgeEffectFactory = edges
		requestLayout()
	}

	// Fill the cross axis with MATCH_PARENT so LayoutManagers pass an EXACTLY spec and re-measure
	// when a slot moves to a wider lane (WRAP_CONTENT yields AT_MOST, which skips widening re-measures).
	private val slotWidth get() = if (horizontal) LayoutParams.WRAP_CONTENT else LayoutParams.MATCH_PARENT

	private val slotHeight get() = if (horizontal) LayoutParams.MATCH_PARENT else LayoutParams.WRAP_CONTENT

	private fun slotLayoutParams(): LayoutParams = if (rowLayout === masonry) {
		StaggeredGridLayoutManager.LayoutParams(slotWidth, slotHeight)
	} else {
		LayoutParams(slotWidth, slotHeight)
	}

	private fun syncSlotLayoutParams(view: RowView, position: Int) {
		val params = if (rowLayout === masonry) {
			(view.layoutParams as? StaggeredGridLayoutManager.LayoutParams
				?: StaggeredGridLayoutManager.LayoutParams(slotWidth, slotHeight).also { view.layoutParams = it }).also {
				it.isFullSpan = spansLanes(position)
			}
		} else {
			view.layoutParams ?: LayoutParams(slotWidth, slotHeight).also { view.layoutParams = it }
		}
		params.width = slotWidth
		params.height = slotHeight
	}

	fun refreshable(refreshable: Boolean) {
		if (refresh.state.refreshable == refreshable) return
		refresh.state.refreshable = refreshable
		// Reassigning forces RecyclerView to recreate its cached EdgeEffect instances.
		edgeEffectFactory = edges
	}

	fun lanes(lanes: Int) {
		if (this.lanes == lanes) return
		this.lanes = lanes
		arrange()
		if (laneGapPx > 0 || itemGapPx > 0) invalidateItemDecorations()
		invalidateAllRows()
		requestLayout()
	}

	fun laneGap(dp: Float) {
		val next = max((dp * resources.displayMetrics.density).roundToInt(), 0)
		if (laneGapPx == next) return
		laneGapPx = next
		invalidateItemDecorations()
		invalidateAllRows()
		requestLayout()
	}

	fun contentPaddingStart(dp: Float) {
		val next = max((dp * resources.displayMetrics.density).roundToInt(), 0)
		if (contentPaddingStartPx == next) return
		contentPaddingStartPx = next
		applyCrossAxisPadding()
	}

	fun contentPaddingEnd(dp: Float) {
		val next = max((dp * resources.displayMetrics.density).roundToInt(), 0)
		if (contentPaddingEndPx == next) return
		contentPaddingEndPx = next
		applyCrossAxisPadding()
	}

	private fun applyCrossAxisPadding() {
		applyPadding()
		invalidateGaps()
		invalidateAllRows()
		requestLayout()
	}

	fun contentPaddingAlongStart(dp: Float) {
		val next = max((dp * resources.displayMetrics.density).roundToInt(), 0)
		if (alongStartPx == next) return
		alongStartPx = next
		applyPadding()
	}

	fun contentPaddingAlongEnd(dp: Float) {
		val next = max((dp * resources.displayMetrics.density).roundToInt(), 0)
		if (alongEndPx == next) return
		alongEndPx = next
		applyPadding()
	}

	private fun applyPadding() {
		if (horizontal) {
			setPadding(
				if (host.rtl) alongEndPx else alongStartPx,
				contentPaddingStartPx,
				if (host.rtl) alongStartPx else alongEndPx,
				contentPaddingEndPx,
			)
		} else {
			setPadding(
				if (host.rtl) contentPaddingEndPx else contentPaddingStartPx,
				alongStartPx,
				if (host.rtl) contentPaddingStartPx else contentPaddingEndPx,
				alongEndPx,
			)
		}
	}

	fun itemGap(dp: Float) {
		val next = max((dp * resources.displayMetrics.density).roundToInt(), 0)
		if (itemGapPx == next) return
		itemGapPx = next
		invalidateItemDecorations()
	}

	private fun invalidateGaps() {
		if (laneGapPx > 0 && lanes > 1 || itemGapPx > 0) invalidateItemDecorations()
	}

	// The first line of lanes is the rows before the first that spans them or fills the last lane, as GridLayoutManager
	// and StaggeredGridLayoutManager lay them out from the start.
	private fun gapBefore(row: Int) =
		if (itemGapPx == 0 || row <= 0 || row < lanes && (0..row).none(::spansLanes)) 0 else itemGapPx

	fun overscroll(overscroll: Boolean) {
		if (this.overscroll == overscroll) return
		this.overscroll = overscroll
		// Reassigning forces RecyclerView to recreate its cached EdgeEffect instances.
		edgeEffectFactory = edges
	}

	fun snap(at: Int) {
		if (rowSnap.at == at) return
		rowSnap.at = at
		attachSnap()
	}

	fun stagger(staggered: Boolean) {
		if (this.staggered == staggered) return
		this.staggered = staggered
		arrange()
		invalidateGaps()
		invalidateAllRows()
		requestLayout()
	}

	fun stick(headers: IntArray) {
		if (this.headers.contentEquals(headers)) return
		this.headers = headers
		releaseUnwanted()
		invalidateGaps()
		invalidateAllRows()
		requestLayout()
	}

	fun spanLanes(rows: IntArray) {
		if (fullSpans.contentEquals(rows)) return
		fullSpans = rows
		masonry.invalidateSpanAssignments()
		invalidateGaps()
		invalidateAllRows()
		requestLayout()
	}

	fun page(paged: Boolean) {
		if (this.paged == paged) return
		this.paged = paged
		attachSnap()
		invalidateAllRows()
		requestLayout()
	}

	// A RecyclerView takes one OnFlingListener, and a batch that swaps a pager for a row snap may apply either first.
	private fun attachSnap() {
		pages.attachToRecyclerView(null)
		rowSnap.attachToRecyclerView(null)
		when {
			paged -> pages.attachToRecyclerView(this)
			rowSnap.at != Wire.ListSnap.NONE -> rowSnap.attachToRecyclerView(this)
		}
	}

	fun animate(animated: Boolean) {
		itemAnimator = if (animated) animator else null
	}

	fun reorderableRows(rows: IntArray) {
		reorderable = rows
	}

	fun dragDirections(slot: ViewHolder): Int {
		val view = slot.itemView as RowView
		if (view === pinned || view.leaving || view.rowNode == NO_NODE || !movable(slot.bindingAdapterPosition)) return 0
		val along = if (horizontal) ItemTouchHelper.LEFT or ItemTouchHelper.RIGHT else ItemTouchHelper.UP or ItemTouchHelper.DOWN
		return if (lanes > 1) ItemTouchHelper.UP or ItemTouchHelper.DOWN or ItemTouchHelper.LEFT or ItemTouchHelper.RIGHT else along
	}

	// The slot of the row that has a drag handle at (x, y), found as a touch there would be.
	fun slotWithHandleAt(x: Float, y: Float): ViewHolder? {
		val point = floatArrayOf(x, y)
		val slot = host.childAt(this, point) as? RowView ?: return null
		var view: View? = slot
		while (view is ViewGroup) {
			view = host.childAt(view, point)
			if (view?.getTag(R.id.gpui_drag_handle) != null) return getChildViewHolder(slot)
		}
		return null
	}

	// Whether a long press at (x, y) lifts the row there to reorder it.
	fun liftsRowAt(x: Float, y: Float): Boolean {
		val slot = host.childAt(this, floatArrayOf(x, y)) as? RowView ?: return false
		return reorder.enabled && dragDirections(getChildViewHolder(slot)) != 0
	}

	fun dropsOver(from: Int, target: ViewHolder) =
		dragDirections(target) != 0 && headerOf(from) == headerOf(target.bindingAdapterPosition)

	fun movesTo(from: Int, to: Int) = to in 0 until count && movable(from) && movable(to) && headerOf(from) == headerOf(to)

	private fun movable(row: Int) =
		headers.binarySearch(row) < 0 && (reorderable.isEmpty() || row >= reorderable[0] && row < reorderable[1])

	private fun headerOf(row: Int) = lastAtOrBefore(headers, row)

	private fun spansLanes(row: Int) = headers.binarySearch(row) >= 0 || fullSpans.binarySearch(row) >= 0

	// The last of `rows`, which are in ascending order, at or before `row`, or -1 if none is.
	private fun lastAtOrBefore(rows: IntArray, row: Int): Int {
		val found = rows.binarySearch(row)
		val index = if (found >= 0) found else -found - 2
		return if (index >= 0) rows[index] else -1
	}

	private inline fun layOut(manager: LayoutManager, recycler: Recycler, layOut: () -> Unit) {
		unpinned(manager) {
			place()
			prepareDirtyRows()
			layOut()
		}
		pin(manager, recycler, laidOut = true)
	}

	// View.layout() clears PFLAG_FORCE_LAYOUT right after onLayout() returns, wiping any
	// invalidateLayout() triggered synchronously during placeRow() (e.g. cached image size report).
	private fun prepareDirtyRows() {
		for (index in 0 until boundSlots.size()) {
			val slot = boundSlots.valueAt(index)
			if (slot.needsLayoutPass) slot.forceLayout()
		}
	}

	private inline fun scroll(manager: LayoutManager, recycler: Recycler, scroll: () -> Int): Int {
		val scrolled = unpinned(manager, scroll)
		pin(manager, recycler, laidOut = false)
		return scrolled
	}

	// Temporarily detach `pinned` so LayoutManager only sees real list slots (re-entrant safe via parent check).
	private inline fun <T> unpinned(manager: LayoutManager, run: () -> T): T {
		val slot = pinned?.takeIf { it.parent != null } ?: return run()
		manager.detachView(slot)
		val result = run()
		manager.attachView(slot)
		return result
	}

	private fun pin(manager: LayoutManager, recycler: Recycler, laidOut: Boolean) {
		var first: View? = null
		for (index in 0 until manager.childCount) {
			val slot = manager.getChildAt(index)!!
			if (slot !== pinned && endOf(slot) > alongStartPx) {
				first = slot
				break
			}
		}
		val header = first?.let { headerOf(manager.getPosition(it)) } ?: -1
		val node = rows.get(header, NO_NODE)
		val own = slotOf(manager, header)
		if (node == NO_NODE || own != null && startOf(own) >= alongStartPx) return unpin(manager, recycler)
		var slot = pinned
		val shown = slot != null && manager.getPosition(slot) == header && slot.rowNode == node
		if (slot == null) {
			slot = recycler.getViewForPosition(header) as RowView
			manager.addView(slot)
			manager.ignoreView(slot)
			pinned = slot
		} else if (!shown) {
			unpinRow(manager, slot)
			recycler.bindViewToPosition(slot, header)
		}
		if (!shown) releaseUnwanted()
		if (laidOut || !shown) {
			manager.measureChildWithMargins(slot, 0, 0)
			manager.layoutDecoratedWithMargins(slot, paddingLeft, alongStartPx, paddingLeft + slot.measuredWidth, alongStartPx + slot.measuredHeight)
		}
		val next = headers.getOrNull(headers.binarySearch(header) + 1)?.let { slotOf(manager, it) }
		slot.translationY = if (next == null) 0f else min(placeOf(next) - slot.measuredHeight, 0).toFloat()
	}

	private fun unpin(manager: LayoutManager, recycler: Recycler) {
		val slot = pinned ?: return
		pinned = null
		unpinRow(manager, slot)
		// Reset push-out translation before recycling so reused slots draw at y=0.
		slot.translationY = 0f
		manager.stopIgnoringView(slot)
		manager.removeAndRecycleView(slot, recycler)
		releaseUnwanted()
	}

	private fun unpinRow(manager: LayoutManager, slot: RowView) {
		val node = unbindSlot(slot)
		if (node == NO_NODE) return
		val index = rows.indexOfValue(node)
		if (index < 0) return
		val own = slotOf(manager, rows.keyAt(index)) as RowView? ?: return
		own.rowNode = node
		boundSlots.put(node, own)
		host.fillRow(own, node)
		if (own.isLaidOut) {
			host.placeRow(node, own.width)
			own.markPlaced(node, own.width)
			own.layout(own.left, own.top, own.right, own.bottom)
		} else {
			own.invalidateLayout()
		}
	}

	fun attachIfUnbound(slot: RowView) {
		if (slot === pinned || slot.rowNode != NO_NODE) return
		val position = getChildLayoutPosition(slot)
		if (position == NO_POSITION) return
		val row = rows.get(position, NO_NODE)
		if (row == NO_NODE || boundSlots[row] != null) return
		slot.rowNode = row
		boundSlots.put(row, slot)
		host.fillRow(slot, row)
		slot.invalidateLayout()
	}

	fun pinnedNodeOf(slot: RowView): Int {
		val node = pinned?.rowNode ?: return NO_NODE
		if (node == NO_NODE || slot === pinned) return NO_NODE
		return if (rows.get(getChildLayoutPosition(slot), NO_NODE) == node) node else NO_NODE
	}

	fun boundSlotOf(rowNode: Int): RowView? = boundSlots[rowNode]

	private fun bindSlot(slot: RowView, rowNode: Int) {
		if (slot.rowNode == rowNode) {
			if (rowNode == NO_NODE) slot.invalidateLayout()
			return
		}
		val previous = unbindSlot(slot)
		slot.invalidateLayout()
		if (previous != NO_NODE) releaseUnwanted()
		if (rowNode == NO_NODE) return
		// Never steal a sticky header from `pinned` during prefetch or off-screen bind; unpinRow hands it back.
		val current = boundSlots[rowNode]
		if (pinned != null && current === pinned && slot !== pinned) return
		if (current != null && current !== slot) {
			unbindSlot(current)
			current.invalidateLayout()
		}
		slot.rowNode = rowNode
		boundSlots.put(rowNode, slot)
		host.fillRow(slot, rowNode)
	}

	private fun unbindSlot(slot: RowView): Int {
		val node = slot.rowNode
		if (node == NO_NODE) return NO_NODE
		if (boundSlots[node] === slot) boundSlots.remove(node)
		slot.rowNode = NO_NODE
		slot.touchDelegate = null
		slot.clearFlat()
		slot.removeAllViews()
		return node
	}

	private fun slotOf(manager: LayoutManager, row: Int): View? {
		for (index in 0 until manager.childCount) {
			val slot = manager.getChildAt(index)!!
			if (slot !== pinned && manager.getPosition(slot) == row) return slot
		}
		return null
	}

	private fun arrange() {
		val orientation = if (horizontal) HORIZONTAL else VERTICAL
		val manager = when {
			lanes == 1 -> line.also { it.orientation = orientation }
			staggered -> masonry.also {
				it.spanCount = lanes
				it.orientation = orientation
			}
			else -> grid.also {
				it.spanCount = lanes
				it.orientation = orientation
			}
		}
		if (manager !== rowLayout) {
			// Switching LayoutManager detaches all children, including `pinned`.
			pinned?.let(::unbindSlot)
			pinned = null
			rowLayout = manager
			layoutManager = manager
		}
	}

	// Wanted-range adjustment must match wanted_after in crates/gpui-android-core/src/tree/list.rs.
	fun splice(version: Int, start: Int, removed: Int, inserted: Int) {
		versioned(version)
		count += inserted - removed
		target.splice(start, removed, inserted)
		moveGlide { it.after(start, removed, inserted) }
		val new = if (start in wantedStart..wantedEnd) min(inserted, wantedEnd - wantedStart) else 0
		wantedEnd = min(wantedEnd, start) + new
		wantedStart = min(wantedStart, wantedEnd)
		val kept = SparseIntArray(rows.size())
		for (index in 0 until rows.size()) {
			val row = rows.keyAt(index)
			if (row < start) {
				kept.append(row, rows.valueAt(index))
			} else if (row >= start + removed) {
				kept.append(row - removed + inserted, rows.valueAt(index))
			} else {
				remove(rows.valueAt(index))
			}
		}
		rows = kept
		needsRowsLayout = true
		invalidateGaps()
		slots.notifyItemRangeRemoved(start, removed)
		slots.notifyItemRangeInserted(start, inserted)
	}

	private fun remove(row: Int) {
		val slot = boundSlots[row]
		if (itemAnimator == null || !isAttachedToWindow || slot == null || slot.parent !== this || slot === pinned) {
			if (slot != null) {
				unbindSlot(slot)
				slot.invalidateLayout()
			}
			return
		}
		boundSlots.remove(row)
		slot.rowNode = NO_NODE
		slot.leaving = true
		host.keepRemovedRow(slot)
	}

	fun move(version: Int, from: Int, to: Int) {
		if (reorder.answered(version, from, to)) {
			this.version = version
			return
		}
		versioned(version)
		val row = rows.get(from, NO_NODE)
		if (row != NO_NODE) moved.add(row)
		moveRows(from, to)
	}

	fun moveRows(from: Int, to: Int) {
		target.moveRow(from, to)
		moveGlide { it.afterMove(from, to) }
		val after = SparseIntArray(rows.size())
		for (index in 0 until rows.size()) after.put(movedRow(rows.keyAt(index), from, to), rows.valueAt(index))
		rows = after
		needsRowsLayout = true
		invalidateGaps()
		slots.notifyItemMoved(from, to)
	}

	private fun versioned(version: Int) {
		reorder.undo()
		this.version = version
	}

	fun jump(dp: Float) {
		if (glide != null) stopScroll()
		jump += dp * resources.displayMetrics.density
		jumped = true
		// What is less than a pixel waits for the next jump, so that small ones add up.
		val px = jump.toInt()
		if (target.jump(px, count)) jump -= px
		needsRowsLayout = true
		requestLayout()
	}

	fun scrollTo(version: Int, row: Int, offset: Float, animated: Boolean) {
		versioned(version)
		stopScroll()
		jump = 0f
		val px = (offset * resources.displayMetrics.density).roundToInt()
		if (animated && DurationScale.current() != 0f) target.glideTo(ListTarget.Row(row, px)) else target.scrollTo(row, px)
		needsRowsLayout = true
		requestLayout()
	}

	fun reveal(version: Int, row: Int, at: Int, animated: Boolean) {
		versioned(version)
		stopScroll()
		jump = 0f
		if (animated && DurationScale.current() != 0f) target.glideTo(ListTarget.Reveal(row, at, moving = false)) else target.reveal(row, at)
		needsRowsLayout = true
		requestLayout()
	}

	fun scrollToStart(version: Int) {
		versioned(version)
		stopScroll()
		jump = 0f
		target.scrollToStart()
		needsRowsLayout = true
		requestLayout()
	}

	fun pauseFollowing(version: Int) {
		versioned(version)
		target.following = false
		needsRowsLayout = true
		requestLayout()
	}

	fun want(start: Int, end: Int) {
		val drag = reorder.drag
		wantedStart = drag?.coverStart(start, end) ?: start
		wantedEnd = drag?.coverEnd(start, end) ?: end
		releaseUnwanted()
	}

	// Anchors on the first visible non-blank row so late-arriving nodes don't shift visible rows, or on the end of a list
	// that follows it, unless resizing would push the focused row out of sight (let LinearLayoutManager keep focus visible).
	private fun place() {
		target.glide?.let { return approach(it) }
		val next = target.next(count)
		if (losesFocusedRow(next)) return
		when (next) {
			is ListTarget.Row -> scrollRowTo(next.row, -next.offset)
			is ListTarget.Reveal -> reveal(next)
			ListTarget.End -> holdEnd()
			ListTarget.Start -> if (count > 0) rowLayout.scrollToPosition(if (fromEnd) count - 1 else 0)
			// ItemTouchHelper anchors the dragged item itself during drag relayouts.
			null -> if (!reorder.dragging) stay()
		}
	}

	private fun stay() = if (target.following) holdEnd() else keepRowInSight()

	// Puts the end of the last row at the end of the list, which LinearLayoutManager moves to the start of the list along
	// with rows that do not fill it. In lanes, where a line is as long as its longest row, it puts the line there itself.
	private fun holdEnd() {
		if (count == 0) return
		if (rowLayout !== line) return rowLayout.scrollToPosition(count - 1)
		scrollRowTo(count - 1, contentLength - lengthOf(count - 1))
	}

	private fun reveal(reveal: ListTarget.Reveal) {
		val row = reveal.row
		val rowLength = lengthOf(row)
		var at = reveal.at
		if (!reveal.moving) {
			val start = rowLayout.findViewByPosition(row)?.let(::placeOf)
			if (start != null && start >= 0 && start + rowLength <= contentLength) return stay()
			if (at == Wire.RevealAt.NEAREST) {
				val first = rowLayout.getChildAt(0)?.let(rowLayout::getPosition) ?: 0
				val before = if (start == null) row < first else start < 0
				at = if (before || rowLength > contentLength) Wire.RevealAt.START else Wire.RevealAt.END
			}
			target.move(at)
		}
		scrollRowTo(row, revealedStart(at, rowLength, contentLength))
	}

	private fun revealedStart(at: Int, rowLength: Int, listLength: Int) = when (at) {
		Wire.RevealAt.START -> 0
		Wire.RevealAt.CENTER -> (listLength - rowLength) / 2
		else -> listLength - rowLength
	}

	// LinearSmoothScroller moves at a fixed speed, so a row many screens away would take seconds to reach: jump to a few
	// screens short of it first.
	private fun approach(place: ListTarget.Asked) {
		val row = min(place.row, count - 1)
		val inSight = rowsInSight()
		val reach = max(inSight.last - inSight.first + 1, 1) * GLIDE_SCREENS
		when {
			row > inSight.last + reach -> scrollRowTo(row - reach, 0)
			row < inSight.first - reach -> scrollRowTo(row + reach, 0)
			else -> stay()
		}
	}

	private fun startGlide(place: ListTarget.Asked) {
		if (count == 0) return
		val glide = Glide(place)
		glide.targetPosition = min(place.row, count - 1)
		this.glide = glide
		rowLayout.startSmoothScroll(glide)
	}

	// A glide that is past its seek phase scrolls a set distance, which a splice leaves as it is.
	private fun moveGlide(move: (ListTarget.Asked) -> ListTarget.Asked) {
		val glide = glide?.takeIf { it.isRunning } ?: return
		glide.place = move(glide.place)
		glide.targetPosition = min(glide.place.row, count - 1)
	}

	// Where the row of `place`, `rowLength` long and `start` from the start of a list `listLength` long, ends up. A row
	// past the last stands for the end of the last, as `ListTarget.End` does.
	private fun glidedStart(place: ListTarget.Asked, start: Int, rowLength: Int, listLength: Int): Int {
		if (place is ListTarget.Row && place.row < count) return -place.offset
		if (start >= 0 && start + rowLength <= listLength) return start
		val at = when {
			place !is ListTarget.Reveal -> Wire.RevealAt.END
			place.at != Wire.RevealAt.NEAREST -> place.at
			start < 0 || rowLength > listLength -> Wire.RevealAt.START
			else -> Wire.RevealAt.END
		}
		return revealedStart(at, rowLength, listLength)
	}

	private fun landGlide(place: ListTarget.Asked) {
		when (place) {
			is ListTarget.Row -> target.scrollTo(place.row, place.offset)
			is ListTarget.Reveal -> target.reveal(place.row, place.at)
		}
		requestLayout()
	}

	// LinearSnapHelper aligns the centers of rows' bounds, which take the gap before a row in, with the list's own.
	private inner class RowSnap : LinearSnapHelper() {
		var at = Wire.ListSnap.NONE

		override fun calculateDistanceToFinalSnap(manager: LayoutManager, target: View): IntArray {
			val distance = distanceToSnap(target)
			return when {
				!horizontal -> intArrayOf(0, distance)
				host.rtl -> intArrayOf(-distance, 0)
				else -> intArrayOf(distance, 0)
			}
		}

		override fun findSnapView(manager: LayoutManager): View? {
			// At an end that no row can be moved to align with, the list rests at that end.
			if (at != Wire.ListSnap.END && !canScrollAlong(1) || at != Wire.ListSnap.START && !canScrollAlong(-1)) return null
			var nearest: View? = null
			var nearestDistance = Int.MAX_VALUE
			for (index in 0 until manager.childCount) {
				val slot = manager.getChildAt(index) ?: continue
				if (slot === pinned) continue
				val distance = abs(distanceToSnap(slot))
				if (distance < nearestDistance) {
					nearest = slot
					nearestDistance = distance
				}
			}
			return nearest
		}

		private fun canScrollAlong(toEnd: Int) = when {
			!horizontal -> canScrollVertically(toEnd)
			host.rtl -> canScrollHorizontally(-toEnd)
			else -> canScrollHorizontally(toEnd)
		}

		private fun distanceToSnap(view: View): Int {
			val start = placeOf(view)
			val rowLength = if (horizontal) view.width else view.height
			return when (at) {
				Wire.ListSnap.START -> start
				Wire.ListSnap.END -> start + rowLength - contentLength
				else -> start + rowLength / 2 - contentLength / 2
			}
		}
	}

	private inner class Glide(var place: ListTarget.Asked) : LinearSmoothScroller(context) {
		// LinearSmoothScroller measures from the left, which is a horizontal list's end in a right-to-left locale.
		override fun calculateDtToFit(viewStart: Int, viewEnd: Int, boxStart: Int, boxEnd: Int, snapPreference: Int): Int {
			val mirrored = horizontal && host.rtl
			// The view's bounds here take the gap before its row in.
			val gap = gapBefore(targetPosition)
			val start = (if (mirrored) boxEnd - viewEnd else viewStart - boxStart) + gap
			val shift = glidedStart(place, start, viewEnd - viewStart - gap, boxEnd - boxStart) - start
			return if (mirrored) -shift else shift
		}

		// A glide with nothing to scroll stops without leaving SCROLL_STATE_IDLE, so onScrollStateChanged never hears of it.
		override fun onStop() {
			super.onStop()
			if (glide === this && scrollState != SCROLL_STATE_SETTLING) glide = null
		}
	}

	private fun lengthOf(row: Int): Int {
		pageLength?.let { return it }
		val node = rows.get(row, NO_NODE)
		if (node == NO_NODE) return blankLength()
		val parentAcross = if (horizontal) rowLayout.height else rowLayout.width
		val contentAcross = max(parentAcross - contentPaddingStartPx - contentPaddingEndPx, 0)
		val across = if (spansLanes(row) || lanes <= 1) {
			contentAcross
		} else {
			max((contentAcross - (lanes - 1) * laneGapPx) / lanes, 0)
		}
		return host.layoutRow(node, across)
	}

	// Puts the start of the row's view `offset` past the padding at the start of the list.
	private fun scrollRowTo(row: Int, offset: Int) {
		// Layout managers place a row's bounds with the gap before it.
		val decorated = offset - gapBefore(row)
		when (val manager = rowLayout) {
			is LinearLayoutManager -> manager.scrollToPositionWithOffset(row, decorated)
			is StaggeredGridLayoutManager -> manager.scrollToPositionWithOffset(row, decorated)
		}
	}

	private val fromEnd get() = line.stackFromEnd

	private fun losesFocusedRow(next: ListTarget.Place?): Boolean {
		val row = rowLayout.focusedChild ?: return false
		if (length == laidOutLength || next != null && next != ListTarget.Start) return false
		val moved = when {
			next == ListTarget.Start -> if (fromEnd) length - laidOutLength else 0
			// The rows of a list that follows its end move as far as the end of the last is past the list's end, and not at
			// all while they fit.
			target.following -> {
				val end = rowLayout.findViewByPosition(count - 1)?.let(::endOf) ?: (laidOutLength - alongEndPx)
				min(length - alongEndPx - end, 0)
			}
			else -> 0
		}
		return startOf(row) + moved < 0 || endOf(row) + moved > length
	}

	private fun keepRowInSight() {
		var held: View? = null
		for (index in 0 until rowLayout.childCount) {
			val slot = rowLayout.getChildAt(index) as RowView
			val row = slot.rowNode
			if (endOf(slot) <= 0 || startOf(slot) >= length || row in moved || rowLayout.getPosition(slot) == NO_POSITION) continue
			if (row != NO_NODE && !slot.leaving) {
				held = slot
				break
			}
			held = held ?: slot
		}
		held?.let { scrollRowTo(rowLayout.getPosition(it), placeOf(it)) }
	}

	private fun laidOut() {
		moved.clear()
		laidOutLength = length
		// A list that is laid out with no length, as a hidden one is, shows no rows, so where it was asked to scroll to waits
		// for a layout that shows them.
		if (length == 0) return
		target.laidOut(count) { rows.indexOfKey(it) >= 0 }
		target.startGlide()?.let(::startGlide)
	}

	private val length get() = if (horizontal) width else height

	private fun startOf(view: View) = when {
		!horizontal -> view.top
		host.rtl -> laidOutLength - view.right
		else -> view.left
	}

	private fun endOf(view: View) = startOf(view) + if (horizontal) view.width else view.height

	// Where the view starts past the padding at the start of the list, as scrollRowTo places it.
	private fun placeOf(view: View) = startOf(view) - alongStartPx

	private val contentLength get() = max(length - alongStartPx - alongEndPx, 0)

	fun giveRow(ofApp: Int, row: Int) {
		val index = reorder.drag?.shown(ofApp) ?: ofApp
		val had = rows.get(index, NO_NODE)
		if (had == NO_NODE && !wants(index)) {
			release(row)
			return
		}
		if (had != NO_NODE && had != row) {
			boundSlots[had]?.let {
				unbindSlot(it)
				it.invalidateLayout()
			}
		}
		rows.put(index, row)
		needsRowsLayout = true
		slots.notifyItemChanged(index)
	}

	fun markRowDirty(rowNode: Int): Boolean {
		val slot = boundSlots[rowNode] ?: return false
		slot.invalidateLayout()
		if (slot === pinned) {
			val index = rows.indexOfValue(rowNode)
			if (index >= 0) (slotOf(rowLayout, rows.keyAt(index)) as? RowView)?.invalidateLayout()
		}
		if (slot.parent === this || slot === pinned) {
			needsRowsLayout = true
			return true
		}
		return false
	}

	fun invalidateAllRows() {
		needsRowsLayout = true
		for (index in 0 until boundSlots.size()) {
			boundSlots.valueAt(index).invalidateLayout()
		}
		for (index in 0 until childCount) {
			(getChildAt(index) as? RowView)?.invalidateLayout()
		}
		pinned?.invalidateLayout()
	}

	fun layoutRows(left: Int, top: Int, width: Int, height: Int) {
		val sizeChanged = width != this.width || height != this.height
		if (!needsRowsLayout && !sizeChanged && !isLayoutRequested && isLaidOut) {
			val dx = left - this.left
			val dy = top - this.top
			if (dx != 0) offsetLeftAndRight(dx)
			if (dy != 0) offsetTopAndBottom(dy)
			rowsMoved()
			return
		}
		needsRowsLayout = false
		layingOutRows = true
		try {
			// StaggeredGridLayoutManager can reassign attached/cached tiles to different lanes
			// without rebinding (on giveRow, row resize, or checkForGaps), so refresh insets before layout.
			if (laneGapPx > 0 && lanes > 1 && (sizeChanged || rowLayout === masonry)) {
				suppressingRequestLayout = true
				try {
					invalidateItemDecorations()
				} finally {
					suppressingRequestLayout = false
				}
			}
			forceLayout()
			measure(
				MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
				MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY),
			)
			layout(left, top, left + width, top + height)
		} finally {
			layingOutRows = false
		}
	}

	fun estimateRowHeight(height: Float) {
		// Clamp >= 1px so placeholder rows do not all pile into the initial viewport.
		val next = max((height * resources.displayMetrics.density).roundToInt(), 1)
		if (estimate == next) return
		estimate = next
		if (measured == 0) {
			invalidateAllRows()
			requestLayout()
		}
	}

	fun blankLength(): Int {
		var shown = 0
		var length = 0
		for (index in 0 until childCount) {
			val slot = getChildAt(index) as RowView
			if (slot !== pinned && slot.rowNode != NO_NODE && !slot.leaving) {
				shown++
				length += if (horizontal) slot.measuredWidth else slot.measuredHeight
			}
		}
		if (shown > 0) measured = max(length / shown, 1)
		return if (measured > 0) measured else estimate
	}

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
		super.onLayout(changed, left, top, right, bottom)
		runJump()
		rowsMoved()
		// Layout can shift row 0 without changing the visible range, which does not invoke onScrolled.
		host.scrolled(node, 0, 0)
	}

	private fun runJump() {
		val px = jump.toInt()
		if (px == 0 || length == 0) return
		jump -= px
		jumping = true
		when {
			!horizontal -> scrollBy(0, px)
			host.rtl -> scrollBy(-px, 0)
			else -> scrollBy(px, 0)
		}
		jumping = false
	}

	// Returns Float.MAX_VALUE when row 0 is scrolled out of the laid-out window so scroll bindings clamp to their top stop.
	fun offset(): Float {
		// The view's own `childCount` has the removed rows that still fade out too.
		if (rowLayout.childCount == 0) return 0f
		val first = rowLayout.findViewByPosition(0) ?: return Float.MAX_VALUE
		return max(-placeOf(first), 0) / resources.displayMetrics.density
	}

	override fun post(action: Runnable?): Boolean = AsyncTouch.post(this, action) || super.post(action)

	override fun removeCallbacks(action: Runnable?): Boolean {
		AsyncTouch.remove(this, action)
		return super.removeCallbacks(action)
	}

	override fun onDetachedFromWindow() {
		AsyncTouch.clear(this)
		super.onDetachedFromWindow()
		// Clean up rows removed after the last layout that never started an exit fade animation.
		for (index in 0 until childCount) (getChildAt(index) as RowView).takeIf { it.leaving }?.stopLeaving()
	}

	override fun stopScroll() {
		glide = null
		super.stopScroll()
		// PagerSnapHelper kicks off a settle scroll when stopScroll transitions to IDLE; call again to actually stop.
		if (scrollState != SCROLL_STATE_IDLE) super.stopScroll()
	}

	override fun onScrollStateChanged(state: Int) {
		super.onScrollStateChanged(state)
		host.scrollStateChanged(this, state)
		// The glide measured its last stretch to blanks of estimated length that may since have got their nodes: the jump
		// to its place lands exactly once the row's node is laid out.
		if (state == SCROLL_STATE_IDLE) glide?.let { landGlide(it.place) }
		if (state != SCROLL_STATE_SETTLING) glide = null
		when (state) {
			// RecyclerView only calls requestDisallowInterceptTouchEvent once it actually scrolls, which
			// would let an ancestor drag steal touches when dragging at a scroll boundary.
			SCROLL_STATE_DRAGGING -> parent?.requestDisallowInterceptTouchEvent(true)
			// stopScroll() halts flings without ending the associated TYPE_NON_TOUCH nested scroll.
			SCROLL_STATE_IDLE -> stopNestedScroll(ViewCompat.TYPE_NON_TOUCH)
		}
	}

	override fun onScrolled(dx: Int, dy: Int) {
		val along = when {
			!horizontal -> dy
			host.rtl -> -dx
			else -> dx
		}
		if (along != 0) target.scrolled()
		rowsMoved()
		// Scroll-linked values on lists always bind along the vertical channel regardless of list orientation. Like a jump,
		// a glide moves no movement value.
		host.scrolled(node, 0, if (jumping || glide != null && scrollState == SCROLL_STATE_SETTLING) 0 else along)
	}

	private fun rowsMoved() {
		// A list that is laid out with no length, as a hidden one is, shows no rows, so it is still where it was and wants the
		// rows it wanted.
		if (length == 0) return
		val inSight = rowsInSight()
		askForRows(inSight.first, inSight.last + 1)
		tellOfScroll(inSight.first, inSight.last + 1)
	}

	private fun rowsInSight(): IntRange {
		// StaggeredGridLayoutManager does not order child views by adapter position.
		var first = Int.MAX_VALUE
		var end = 0
		for (index in 0 until rowLayout.childCount) {
			val slot = rowLayout.getChildAt(index) as RowView
			if (slot === pinned || endOf(slot) <= 0 || startOf(slot) >= length) continue
			val row = rowLayout.getPosition(slot)
			// RecyclerView gives the slots of the rows that a splice from the first row removes NO_POSITION until the layout
			// that follows recycles them.
			if (row == NO_POSITION) continue
			first = min(first, row)
			end = max(end, row + 1)
		}
		return (if (end > 0) first else 0) until end
	}

	private fun askForRows(first: Int, end: Int) {
		val around = end - first
		val near = max(first - around, 0)
		val nearEnd = min(end + around, count)
		val drag = reorder.drag
		val start = drag?.coverStart(near, nearEnd) ?: near
		val past = drag?.coverEnd(near, nearEnd) ?: nearEnd
		if (start == wantedStart && past == wantedEnd) return
		wantedStart = start
		wantedEnd = past
		// Report the new wanted range before releasing rows, otherwise Rust would re-emit released rows it still thinks are wanted.
		Bridge.nativeListRange(host.attachmentId, node, version, start, past)
		releaseUnwanted()
	}

	private fun releaseUnwanted() {
		for (index in rows.size() - 1 downTo 0) {
			val row = rows.valueAt(index)
			if (!wants(rows.keyAt(index)) && boundSlots[row] == null) {
				rows.removeAt(index)
				release(row)
			}
		}
	}

	private fun tellOfScroll(firstInSight: Int, end: Int) {
		// A row all in the padding at the start of the list is drawn there but is not yet the one the list is scrolled to.
		val first = (firstInSight until end).firstOrNull { row ->
			rowLayout.findViewByPosition(row)?.let { endOf(it) > alongStartPx } == true
		} ?: firstInSight
		val edge = rowLayout.findViewByPosition(if (fromEnd) count - 1 else 0)
		val atStart = when {
			edge == null -> count == 0
			fromEnd -> endOf(edge) <= length - alongEndPx
			else -> placeOf(edge) >= 0
		}
		target.atStart = atStart
		// The rows end at the end of the list, or before it if they do not fill it. Measured from the padding at the start, as
		// holdEnd places the last row, a list shorter than its padding is at its end too.
		// In staggered lanes, a row before the last can end past it.
		val last = rowLayout.findViewByPosition(count - 1)
		val atEnd = if (last == null) {
			count == 0
		} else {
			(0 until rowLayout.childCount).all { endOf(rowLayout.getChildAt(it)!!) - alongStartPx <= contentLength }
		}
		val following = follows && atEnd
		target.following = following
		if (target.asking) return
		val offset = rowLayout.findViewByPosition(first)?.let { -placeOf(it) } ?: 0
		val zero = rowLayout.findViewByPosition(0)
		val scrollable = count > 0 && (!atEnd || zero == null || placeOf(zero) < 0)
		val drag = reorder.drag
		val firstOfApp = drag?.ofApp(first) ?: first
		val endOfApp = drag?.coverEnd(first, end) ?: end
		val size = 4 * (1 + endOfApp - firstOfApp)
		if (frames.size < size) frames = FloatArray(size)
		frameOf(this, 0)
		for (row in firstOfApp until endOfApp) frameOf(rowLayout.findViewByPosition(drag?.shown(row) ?: row), 4 * (1 + row - firstOfApp))
		val tellsOfMove = (toldFrames.size < size || !frames.sameAs(toldFrames, size)) && framesAtRest.tellsOfMove()
		if (!tellsOfMove && !jumped && version == toldVersion && first == toldFirst && end == toldEnd && offset == toldOffset &&
			atStart == toldAtStart && scrollable == toldScrollable && atEnd == toldAtEnd && following == toldFollowing
		) {
			return
		}
		jumped = false
		toldVersion = version
		toldFirst = first
		toldEnd = end
		toldOffset = offset
		toldAtStart = atStart
		toldScrollable = scrollable
		toldAtEnd = atEnd
		toldFollowing = following
		val dp = offset / resources.displayMetrics.density
		Bridge.nativeListScroll(host.attachmentId, node, version, firstOfApp, endOfApp, dp, atStart, scrollable, atEnd, following, frames)
		frames = toldFrames.also { toldFrames = frames }
	}

	private fun FloatArray.sameAs(other: FloatArray, size: Int): Boolean {
		for (index in 0 until size) if (this[index].toRawBits() != other[index].toRawBits()) return false
		return true
	}

	// Puts where `view` is in the window, in dp, into `frames` at `at`, or NaN if it is not laid out there.
	private fun frameOf(view: View?, at: Int) {
		if (view == null || !drawnBounds(view, host, laidOut, transformed = false)) {
			frames.fill(Float.NaN, at, at + 4)
			return
		}
		val density = resources.displayMetrics.density
		frames[at] = (if (host.rtl) host.width - laidOut.right else laidOut.left) / density
		frames[at + 1] = laidOut.top / density
		frames[at + 2] = laidOut.width() / density
		frames[at + 3] = laidOut.height() / density
	}

	// Must match header_before in crates/gpui-android-core/src/tree/list.rs.
	private fun wants(index: Int): Boolean =
		index >= wantedStart && index < wantedEnd || index < wantedStart && wantedStart < wantedEnd && index == headerOf(wantedStart)

	private fun release(row: Int) {
		host.rowReleased(row)
		Bridge.nativeRowReleased(host.attachmentId, node, row)
	}

	private class Slot(view: RowView) : ViewHolder(view)

	private companion object {
		const val NO_NODE = -1
		const val GLIDE_SCREENS = 3
		const val ITEM_VIEW_CACHE_SIZE = 6
	}
}

internal class RowView(context: Context, val list: ListView, private val host: GpuiView) :
	NodeContent(context),
	PassesTouches {
	var rowNode = NO_NODE
	private var measuredNode = NO_NODE
	private var measuredAcross = -1
	private var measuredPageLength = -1
	private var measuredAlong = 0
	private var layoutDirty = true
	private var placedNode = NO_NODE
	private var placedWidth = -1
	private var needsPlace = true
	private var placingRow = false

	init {
		clipChildren = false
	}

	var leaving = false
		set(leaving) {
			field = leaving
			importantForAccessibility = if (leaving) IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS else IMPORTANT_FOR_ACCESSIBILITY_AUTO
		}

	val needsLayoutPass: Boolean get() = layoutDirty || needsPlace

	fun invalidateLayout() {
		layoutDirty = true
		needsPlace = true
		forceLayout()
	}

	fun resetMeasurement() {
		measuredNode = NO_NODE
		measuredAcross = -1
		measuredPageLength = -1
		measuredAlong = 0
		layoutDirty = true
		placedNode = NO_NODE
		placedWidth = -1
		needsPlace = true
	}

	fun markPlaced(node: Int, width: Int) {
		placedNode = node
		placedWidth = width
		needsPlace = false
	}

	fun stopLeaving() {
		touchDelegate = null
		clearFlat()
		removeAllViews()
		leaving = false
		resetMeasurement()
		host.endRemovedRow(this)
	}

	override fun gpuiHost(): GpuiView = host

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
		if (!placingRow && !leaving) {
			layoutDirty = true
			needsPlace = true
		}
	}

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		if (!leaving && rowNode == NO_NODE) {
			list.attachIfUnbound(this)
			if (rowNode == NO_NODE) invalidateLayout()
		}
	}

	override fun takes(x: Float, y: Float) = !leaving

	fun offerMoves(info: AccessibilityNodeInfo) = list.reorder.offerMoves(this, info)

	fun move(action: Int) = list.reorder.move(this, action)

	// TalkBack focuses a row's root if it can focus it alone, as it can a clickable one, and the slot otherwise, so
	// NodeAccessibility offers the moves on the root as well.
	override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
		super.onInitializeAccessibilityNodeInfo(info)
		offerMoves(info)
	}

	override fun performAccessibilityAction(action: Int, arguments: Bundle?) =
		move(action) || super.performAccessibilityAction(action, arguments)

	override fun dispatchTouchEvent(event: MotionEvent) = !leaving && super.dispatchTouchEvent(event)

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
		if (leaving) return setMeasuredDimension(measuredWidth, measuredHeight)
		val horizontal = list.horizontal
		val across = MeasureSpec.getSize(if (horizontal) heightMeasureSpec else widthMeasureSpec)
		val alongSpec = if (horizontal) widthMeasureSpec else heightMeasureSpec
		val row = if (rowNode != NO_NODE) rowNode else list.pinnedNodeOf(this)
		val pageLength = list.pageLength
		val pageKey = pageLength ?: -1
		val laidOut = if (row == NO_NODE) {
			measuredNode = NO_NODE
			measuredAcross = across
			measuredPageLength = pageKey
			layoutDirty = false
			list.blankLength()
		} else {
			if (rowNode != NO_NODE && !layoutDirty && measuredNode == row && measuredAcross == across && measuredPageLength == pageKey) {
				measuredAlong
			} else {
				val along = host.layoutRow(row, across)
				measuredNode = row
				measuredAcross = across
				measuredPageLength = pageKey
				measuredAlong = along
				layoutDirty = false
				needsPlace = true
				along
			}
		}
		// Respect GridLayoutManager's second-pass EXACTLY remeasure matching the tallest item in the row.
		val along = pageLength ?: if (MeasureSpec.getMode(alongSpec) == MeasureSpec.EXACTLY) MeasureSpec.getSize(alongSpec) else laidOut
		if (horizontal) setMeasuredDimension(along, across) else setMeasuredDimension(across, along)
	}

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
		if (leaving) return
		val row = rowNode
		if (row == NO_NODE) return
		val width = right - left
		if (!needsPlace && placedNode == row && placedWidth == width) return
		placedNode = row
		placedWidth = width
		needsPlace = false
		placingRow = true
		try {
			host.placeRow(row, width)
		} finally {
			placingRow = false
		}
	}

	private companion object {
		const val NO_NODE = -1
	}
}

internal data class LaneOffsets(val start: Int, val end: Int)

// Matches AndroidX GridLayoutManager.calculateItemBorders(totalSpace, spanCount) without allocating.
internal fun gridBorderAt(totalSpace: Int, lanes: Int, index: Int): Int {
	if (index <= 0) return 0
	if (index >= lanes) return totalSpace
	val base = totalSpace / lanes
	val remainder = totalSpace % lanes
	var consumed = 0
	var additional = 0
	for (i in 1..index) {
		var size = base
		additional += remainder
		if (additional > 0 && lanes - additional < remainder) {
			size += 1
			additional -= lanes
		}
		consumed += size
	}
	return consumed
}

internal fun gridLaneOffsets(contentAcross: Int, lanes: Int, gap: Int, physicalLane: Int): LaneOffsets {
	if (lanes <= 1 || gap <= 0 || contentAcross <= 0 || physicalLane !in 0 until lanes) return LaneOffsets(0, 0)
	val effectiveGap = min(gap, contentAcross / (lanes - 1))
	val totalTiles = contentAcross - effectiveGap * (lanes - 1)
	val cellStart = gridBorderAt(contentAcross, lanes, physicalLane)
	val cellEnd = gridBorderAt(contentAcross, lanes, physicalLane + 1)
	val laneStart = gridBorderAt(totalTiles, lanes, physicalLane) + physicalLane * effectiveGap
	val laneEnd = gridBorderAt(totalTiles, lanes, physicalLane + 1) + physicalLane * effectiveGap
	return LaneOffsets(laneStart - cellStart, cellEnd - laneEnd)
}

internal fun staggeredLaneOffsets(contentAcross: Int, lanes: Int, gap: Int, lane: Int): LaneOffsets {
	if (lanes <= 1 || gap <= 0 || contentAcross <= 0 || lane !in 0 until lanes) return LaneOffsets(0, 0)
	val cell = contentAcross / lanes
	val effectiveGap = min(gap, (lanes * cell) / (lanes - 1))
	val start = lane * effectiveGap / lanes
	val end = effectiveGap - (lane + 1) * effectiveGap / lanes
	return LaneOffsets(start, end)
}
