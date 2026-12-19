package io.github.namecallfilter.gpui

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import android.graphics.RectF
import android.view.View
import android.view.ViewGroup

// Matches GPUI's Style::overflow_mask: clipping on either axis clips to a rect on both, inset by non-overlay borders.
internal class Overflow(private val view: View) {
	var x = Wire.Overflow.VISIBLE
		set(value) {
			field = value
			view.invalidate()
		}

	var y = Wire.Overflow.VISIBLE
		set(value) {
			field = value
			view.invalidate()
		}

	val cuts: Boolean get() = x != Wire.Overflow.VISIBLE || y != Wire.Overflow.VISIBLE

	private val mask = RectF()

	fun clip(canvas: Canvas) =
		clipOverflow(canvas, view.width.toFloat(), view.height.toFloat(), x, y, view.background as? Box, mask)
}

internal fun clipOverflow(canvas: Canvas, width: Float, height: Float, x: Int, y: Int, box: Box?, mask: RectF) {
	mask.set(0f, 0f, width, height)
	if (box != null && !box.borderOverlay && Color.alpha(box.borderColor) != 0) {
		if (x == Wire.Overflow.VISIBLE || y != Wire.Overflow.VISIBLE) {
			mask.left += box.borderWidth(Box.LEFT)
			mask.right -= box.borderWidth(Box.RIGHT)
		}
		if (y == Wire.Overflow.VISIBLE || x != Wire.Overflow.VISIBLE) {
			mask.top += box.borderWidth(Box.TOP)
			mask.bottom -= box.borderWidth(Box.BOTTOM)
		}
	}
	canvas.clipRect(mask)
}

internal interface OverflowView {
	val overflow: Overflow
}

internal inline fun View.drawCut(canvas: Canvas, overflow: Overflow, draw: (Canvas) -> Unit) {
	if (!overflow.cuts) return draw(canvas)
	val saved = canvas.save()
	overflow.clip(canvas)
	draw(canvas)
	canvas.restoreToCount(saved)
}

internal inline fun View.dispatchDrawInBounds(canvas: Canvas, dispatchDraw: (Canvas) -> Unit) {
	val saved = canvas.save()
	canvas.clipRect(scrollX, scrollY, scrollX + width, scrollY + height)
	dispatchDraw(canvas)
	canvas.restoreToCount(saved)
}

// ViewGroup.getChildVisibleRect only intersects with ancestors whose parent has clipChildren=true;
// since host views disable clipChildren for shadows, intersect with the nearest clipping/scrolling ancestor manually.
internal fun ViewGroup.inSight(visible: Boolean, rect: Rect): Boolean {
	if (!visible) return false
	var view: View = this
	while (!view.cutsChildren) view = view.parent as? View ?: return true
	val sight = Rect()
	return view.getGlobalVisibleRect(sight) && rect.intersect(sight)
}

private val View.cutsChildren: Boolean
	get() = when (this) {
		is ScrollYView, is ScrollXView, is ListView -> true
		is OverflowView -> overflow.cuts
		else -> false
	}
