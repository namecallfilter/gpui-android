package io.github.namecallfilter.gpui

import android.graphics.Outline
import android.view.MotionEvent
import android.view.View
import android.view.ViewOutlineProvider
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import androidx.recyclerview.widget.ItemTouchHelper
import androidx.recyclerview.widget.RecyclerView
import kotlin.math.max
import kotlin.math.min

internal fun movedRow(row: Int, from: Int, to: Int): Int = when (row) {
	from -> to
	in from + 1..to -> row - 1
	in to until from -> row + 1
	else -> row
}

// Tracks an optimistic UI-thread reorder until Rust confirms with ListMove (or another versioned op reverts it).
internal class Drag(val version: Int, val from: Int, var to: Int) {
	fun shown(row: Int) = movedRow(row, from, to)

	fun ofApp(row: Int) = movedRow(row, to, from)

	fun coverStart(start: Int, end: Int) = if (overlaps(start, end)) min(start, min(from, to)) else start

	fun coverEnd(start: Int, end: Int) = if (overlaps(start, end)) max(end, max(from, to) + 1) else end

	private fun overlaps(start: Int, end: Int) = start <= max(from, to) && end > min(from, to)

	fun answeredBy(version: Int, from: Int, to: Int) = version == this.version + 1 && from == this.from && to == this.to
}

internal class ListReorder(private val list: ListView, private val report: (version: Int, from: Int, to: Int) -> Unit) {
	var drag: Drag? = null
		private set

	private var lifted: RecyclerView.ViewHolder? = null

	val dragging get() = lifted != null

	private var helper: ItemTouchHelper? = null

	val enabled get() = helper != null

	private val callback = object : ItemTouchHelper.Callback() {
		override fun getMovementFlags(list: RecyclerView, slot: RecyclerView.ViewHolder): Int {
			val directions = if (drag != null && !dragging) 0 else this@ListReorder.list.dragDirections(slot)
			return makeMovementFlags(directions, 0)
		}

		override fun canDropOver(list: RecyclerView, slot: RecyclerView.ViewHolder, target: RecyclerView.ViewHolder) =
			this@ListReorder.list.dropsOver(slot.bindingAdapterPosition, target)

		override fun onMove(list: RecyclerView, slot: RecyclerView.ViewHolder, target: RecyclerView.ViewHolder): Boolean {
			val from = slot.bindingAdapterPosition
			val to = target.bindingAdapterPosition
			if (from == RecyclerView.NO_POSITION || to == RecyclerView.NO_POSITION) return false
			this@ListReorder.list.moveRows(from, to)
			drag = drag?.also { it.to = to } ?: Drag(this@ListReorder.list.version, from, to)
			return true
		}

		override fun onSwiped(slot: RecyclerView.ViewHolder, direction: Int) {}

		override fun onSelectedChanged(slot: RecyclerView.ViewHolder?, actionState: Int) {
			super.onSelectedChanged(slot, actionState)
			when {
				actionState == ItemTouchHelper.ACTION_STATE_DRAG -> {
					lifted = slot
					slot?.itemView?.let(::lift)
				}
				actionState == ItemTouchHelper.ACTION_STATE_IDLE && dragging -> dropped()
			}
		}

		// Called once a dropped or cancelled row has settled back into its place.
		override fun clearView(list: RecyclerView, slot: RecyclerView.ViewHolder) {
			super.clearView(list, slot)
			flatten(slot.itemView)
		}
	}

	// Registered before ItemTouchHelper's own listener, so that the helper intercepts the touch-down that a handle starts
	// a drag on, before the row under the finger is pressed.
	private val handles = object : RecyclerView.SimpleOnItemTouchListener() {
		override fun onInterceptTouchEvent(view: RecyclerView, event: MotionEvent): Boolean {
			if (event.actionMasked == MotionEvent.ACTION_DOWN) list.slotWithHandleAt(event.x, event.y)?.let { helper?.startDrag(it) }
			return false
		}
	}

	private val density = list.resources.displayMetrics.density

	private val liftedOutline = object : ViewOutlineProvider() {
		override fun getOutline(view: View, outline: Outline) = outline.setRoundRect(0, 0, view.width, view.height, LIFTED_CORNER * density)
	}

	private fun lift(slot: View) {
		slot.outlineProvider = liftedOutline
		slot.clipToOutline = true
		slot.translationZ = LIFTED_ELEVATION * density
	}

	private fun flatten(slot: View) {
		slot.outlineProvider = ViewOutlineProvider.BACKGROUND
		slot.clipToOutline = false
		slot.translationZ = 0f
	}

	private fun dropped() {
		lifted = null
		val drag = drag ?: return
		if (drag.from == drag.to) {
			this.drag = null
		} else {
			report(drag.version, drag.from, drag.to)
		}
	}

	fun reorderable(reorderable: Boolean) {
		if (reorderable == (helper != null)) return
		if (reorderable) {
			list.addOnItemTouchListener(handles)
			helper = ItemTouchHelper(callback).also { it.attachToRecyclerView(list) }
			return
		}
		// Detaching ItemTouchHelper mid-drag leaves the item visually lifted and retains internal state if re-attached.
		helper?.attachToRecyclerView(null)
		helper = null
		list.removeOnItemTouchListener(handles)
		lifted?.let { callback.clearView(list, it) }
		lifted = null
		undo()
	}

	fun answered(version: Int, from: Int, to: Int): Boolean {
		if (drag?.answeredBy(version, from, to) != true) return false
		drag = null
		return true
	}

	fun undo() {
		val drag = drag ?: return
		this.drag = null
		list.moveRows(drag.to, drag.from)
	}

	// A service's move goes to the app as a drag does, and the list makes it with the ListMove that answers it.
	fun offerMoves(slot: RowView, info: AccessibilityNodeInfo) {
		val row = rowOf(slot) ?: return
		for ((id, label, by) in MOVES) {
			if (list.movesTo(row, row + by)) info.addAction(AccessibilityAction(id, list.resources.getString(label)))
		}
	}

	fun move(slot: RowView, action: Int): Boolean {
		val by = MOVES.firstOrNull { it.id == action }?.by ?: return false
		val row = rowOf(slot) ?: return false
		if (!list.movesTo(row, row + by)) return false
		report(list.version, row, row + by)
		return true
	}

	// While a drag is shown, rows are not where the app has them.
	private fun rowOf(slot: RowView): Int? {
		if (helper == null || drag != null || dragging) return null
		return list.getChildAdapterPosition(slot).takeIf { it != RecyclerView.NO_POSITION }
	}

	private data class Move(val id: Int, val label: Int, val by: Int)

	private companion object {
		// Material 3's elevation of a dragged component, level 4, and the large corners that an Expressive list item takes
		// while it is pressed.
		const val LIFTED_ELEVATION = 8f
		const val LIFTED_CORNER = 16f

		val MOVES = listOf(Move(R.id.gpui_move_up, R.string.gpui_move_up, -1), Move(R.id.gpui_move_down, R.string.gpui_move_down, 1))
	}
}
