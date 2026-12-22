package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Point
import android.graphics.Rect
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import org.json.JSONObject

internal class NativeSlotView(context: Context, override val node: Int, private val host: GpuiView) :
	ViewGroup(context),
	InteractiveView,
	OverflowView {
	class InspectionCompanion : NodeInspection<NativeSlotView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
	override var occludes = false
	override val overflow = Overflow(this)

	private val insets = Rect()
	var name = ""
	var arguments = ""
	var key = ""
	private var factory: NativeViewFactory<View>? = null
	private var made = ""
	private var given: String? = null
	private var measured = packed(Float.NaN, Float.NaN)
	private var needsWindow = false

	init {
		// Delegate focus to focusable native children so keyboard focus doesn't stop on the wrapper slot.
		descendantFocusability = FOCUS_AFTER_DESCENDANTS
		clipChildren = false
	}

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	val keepsTouches get() = factory?.keepsTouches == true

	fun show() {
		if (name != made) {
			drop()
			made = name
			given = null
			@Suppress("UNCHECKED_CAST")
			factory = if (name.isEmpty()) null else GpuiView.nativeViewFactory(name) as NativeViewFactory<View>
			factory?.let { factory ->
				val keeper = host.keptNativeView(key)?.takeIf { it !== this && it.made == name }
				given = keeper?.given
				addView(keeper?.giveUp() ?: factory.create(context, givenArguments()))
			}
		}
		if (key.isNotEmpty() && made.isNotEmpty()) host.keepNativeView(this)
		val factory = factory ?: return
		if (arguments == given) return
		given = arguments
		factory.update(getChildAt(0), givenArguments())
	}

	private fun givenArguments() = JSONObject(arguments.ifEmpty { "{}" })

	// Lets go of the native view for good, where giveUp hands it to another slot.
	fun drop() {
		val view = getChildAt(0) ?: return
		removeViewAt(0)
		factory?.dispose(view)
	}

	private fun giveUp(): View {
		val view = getChildAt(0)
		removeViewAt(0)
		made = ""
		given = null
		return view
	}

	fun measure(widthMode: Int, width: Float, heightMode: Int, height: Float): Long {
		val view = getChildAt(0) ?: return 0
		if (needsWindow && !isAttachedToWindow) return measured
		// Suppress re-entrant requestLayout() calls from child measurement during Taffy layout.
		forceLayout()
		try {
			view.measure(MeasureSpec.makeMeasureSpec(width.toInt(), widthMode), MeasureSpec.makeMeasureSpec(height.toInt(), heightMode))
		} catch (e: IllegalStateException) {
			// A Compose view throws outside a window, where a row is until its list shows it. The layout tree takes a view with
			// no size yet for what the other rows are on average.
			if (isAttachedToWindow) throw e
			needsWindow = true
			return measured
		}
		measured = packed(view.measuredWidth.toFloat(), view.measuredHeight.toFloat())
		return measured
	}

	private fun packed(width: Float, height: Float) =
		(width.toRawBits().toLong() shl 32) or (height.toRawBits().toLong() and 0xFFFF_FFFF)

	fun inset(left: Int, top: Int, right: Int, bottom: Int) {
		if (insets.left == left && insets.top == top && insets.right == right && insets.bottom == bottom) return
		insets.set(left, top, right, bottom)
		// Ensure place() re-measures and re-lays out the child even if the slot's own dimensions did not change.
		forceLayout()
	}

	fun place(x: Int, y: Int, width: Int, height: Int) {
		measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY))
		layout(x, y, x + width, y + height)
	}

	override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
		val width = MeasureSpec.getSize(widthMeasureSpec)
		val height = MeasureSpec.getSize(heightMeasureSpec)
		getChildAt(0)?.measure(
			MeasureSpec.makeMeasureSpec((width - insets.left - insets.right).coerceAtLeast(0), MeasureSpec.EXACTLY),
			MeasureSpec.makeMeasureSpec((height - insets.top - insets.bottom).coerceAtLeast(0), MeasureSpec.EXACTLY),
		)
		setMeasuredDimension(width, height)
	}

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
		getChildAt(0)?.layout(insets.left, insets.top, right - left - insets.right, bottom - top - insets.bottom)
	}

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun dispatchDraw(canvas: Canvas) = drawCut(canvas, overflow) { super.dispatchDraw(it) }

	override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
		val handled = super.dispatchTouchEvent(ev)
		if (AsyncTouch.dispatchingUp && !AsyncTouch.postedSync && getChildAt(0)?.let(::hasPressedDescendant) == true) {
			AsyncTouch.postedSync = true
		}
		return handled
	}

	override fun post(action: Runnable?): Boolean = AsyncTouch.post(this, action) || super.post(action)

	override fun removeCallbacks(action: Runnable?): Boolean {
		AsyncTouch.remove(this, action)
		return super.removeCallbacks(action)
	}

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		if (!needsWindow) return
		needsWindow = false
		host.measureAgain(node)
	}

	override fun onDetachedFromWindow() {
		AsyncTouch.clear(this)
		super.onDetachedFromWindow()
	}

	// ViewGroup's constructor calls requestLayout() before `host` is initialized.
	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
		if (host != null) host.measureAgain(node)
	}
}

private fun hasPressedDescendant(view: View): Boolean {
	if (view.isPressed) return true
	if (view !is ViewGroup) return false
	for (index in 0 until view.childCount) if (hasPressedDescendant(view.getChildAt(index))) return true
	return false
}
