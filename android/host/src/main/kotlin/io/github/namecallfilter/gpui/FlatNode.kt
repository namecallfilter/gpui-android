package io.github.namecallfilter.gpui

import android.graphics.Canvas
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.RenderNode
import android.os.Build
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import kotlin.math.max
import kotlin.math.min

internal sealed class FlatNode(val node: Int) {
	var localX = 0
	var localY = 0
	var ownerX = 0
	var ownerY = 0
	var effectiveX = 0
	var effectiveY = 0
	var width = 0
	var height = 0
	var clipLeft = Int.MIN_VALUE
	var clipTop = Int.MIN_VALUE
	var clipRight = Int.MAX_VALUE
	var clipBottom = Int.MAX_VALUE
	var placed = false
	var hidden = false
	var effectiveHidden = false
	var effectiveA11yHidden = false
	var alpha = 1f
	var scaleX = 1f
	var scaleY = 1f
	var rotation = 0f
	var translationX = 0f
	var translationY = 0f
	var box: Box? = null
	var overflowX = Wire.Overflow.VISIBLE
	var overflowY = Wire.Overflow.VISIBLE
	var accessibilityHidden = false
	var owner: ChildrenView? = null

	val overflowCuts: Boolean get() = overflowX != Wire.Overflow.VISIBLE || overflowY != Wire.Overflow.VISIBLE
	val hasTransform: Boolean get() = scaleX != 1f || scaleY != 1f || rotation != 0f || translationX != 0f || translationY != 0f
	val hasVisualClipOrEffect: Boolean
		get() = hidden || alpha < 1f || hasTransform || overflowCuts || accessibilityHidden ||
			box?.let { it.hasRadius || it.clipShape != null } == true

	fun drawSubtree(canvas: Canvas, drawX: Int, drawY: Int, paintAlpha: Float, shadowAncestorAlpha: Float, maskRect: RectF) {
		if (hidden) return
		val effAlpha = paintAlpha * alpha
		val box = box
		val w = width.toFloat()
		val h = height.toFloat()
		if (box != null && box.castsShadows) {
			val savedShadow = canvas.save()
			canvas.translate(drawX.toFloat(), drawY.toFloat())
			applyTransform(canvas)
			box.drawShadows(canvas, w, h, effAlpha, shadowAncestorAlpha)
			canvas.restoreToCount(savedShadow)
		}
		val saved = canvas.save()
		canvas.translate(drawX.toFloat(), drawY.toFloat())
		applyTransform(canvas)
		val hasChildren = when (this) {
			is FlatContainer -> flatChildren.isNotEmpty()
			is FlatImage -> flatChildren.isNotEmpty()
			else -> false
		}
		val needsFlatClip = box != null && (box.clipShape != null || (box.hasRadius && (hasChildren || this !is FlatContainer)))
		if (needsFlatClip) {
			box.clipFlat(canvas, w, h)
		}
		box?.drawFill(canvas, w, h, effAlpha)
		when (this) {
			is FlatContainer -> drawChildren(canvas, flatChildren, w, h, effAlpha, shadowAncestorAlpha, maskRect)
			is FlatText -> renderer.draw(canvas, width, effAlpha)
			is FlatSvg -> renderer.draw(canvas, width, height, overflowX, overflowY, box, effAlpha)
			is FlatImage -> {
				renderer.draw(canvas, width, height, overflowX, overflowY, box, effAlpha)
				if (!renderer.hasDrawable) drawChildren(canvas, flatChildren, w, h, effAlpha, shadowAncestorAlpha, maskRect)
			}
		}
		if (box != null && box.needsBorder) {
			box.drawBorder(canvas, w, h, effAlpha)
		}
		canvas.restoreToCount(saved)
	}

	fun drawSplitFill(canvas: Canvas, drawX: Int, drawY: Int, paintAlpha: Float, shadowAncestorAlpha: Float) {
		if (hidden) return
		val box = box ?: return
		val effAlpha = paintAlpha * alpha
		val w = width.toFloat()
		val h = height.toFloat()
		val saved = canvas.save()
		canvas.translate(drawX.toFloat(), drawY.toFloat())
		if (box.castsShadows) box.drawShadows(canvas, w, h, effAlpha, shadowAncestorAlpha)
		box.drawFill(canvas, w, h, effAlpha)
		canvas.restoreToCount(saved)
	}

	fun drawSplitBorder(canvas: Canvas, drawX: Int, drawY: Int, paintAlpha: Float) {
		if (hidden) return
		val box = box ?: return
		if (!box.needsBorder) return
		val saved = canvas.save()
		canvas.translate(drawX.toFloat(), drawY.toFloat())
		box.drawBorder(canvas, width.toFloat(), height.toFloat(), paintAlpha * alpha)
		canvas.restoreToCount(saved)
	}

	private fun drawChildren(
		canvas: Canvas,
		children: ArrayList<FlatNode>,
		w: Float,
		h: Float,
		effAlpha: Float,
		shadowAncestorAlpha: Float,
		maskRect: RectF,
	) {
		if (children.isEmpty()) return
		val cut = overflowCuts
		val savedCut = if (cut) {
			canvas.save().also { clipOverflow(canvas, w, h, overflowX, overflowY, box, maskRect) }
		} else {
			0
		}
		for (index in 0 until children.size) {
			val child = children[index]
			child.drawSubtree(canvas, child.localX, child.localY, effAlpha, shadowAncestorAlpha, maskRect)
		}
		if (cut) canvas.restoreToCount(savedCut)
	}

	private fun applyTransform(canvas: Canvas) {
		if (translationX != 0f || translationY != 0f) canvas.translate(translationX, translationY)
		if (rotation != 0f || scaleX != 1f || scaleY != 1f) {
			val px = width / 2f
			val py = height / 2f
			if (rotation != 0f) canvas.rotate(rotation, px, py)
			if (scaleX != 1f || scaleY != 1f) canvas.scale(scaleX, scaleY, px, py)
		}
	}
}

internal class FlatContainer(node: Int) : FlatNode(node) {
	val flatChildren = ArrayList<FlatNode>()
}

internal class FlatText(node: Int, val renderer: TextRenderer) : FlatNode(node)

internal class FlatSvg(node: Int, val renderer: SvgRenderer) : FlatNode(node)

internal class FlatImage(node: Int, val renderer: ImageRenderer) : FlatNode(node) {
	val flatChildren = ArrayList<FlatNode>()
}

internal class FlatOp {
	var kind = KIND_SUBTREE
	var node: FlatNode? = null
	var x = 0
	var y = 0

	companion object {
		const val KIND_SUBTREE = 0
		const val KIND_SPLIT_FILL = 1
		const val KIND_SPLIT_BORDER = 2
	}
}

internal class FlatSegment {
	private val ops = ArrayList<FlatOp>()
	var size = 0
		private set
	private var renderNode: RenderNode? = null
	private var dirty = true
	private var recordedWidth = -1
	private var recordedHeight = -1
	private var recordedAlpha = -1f
	private var maskRect: RectF? = null

	val isEmpty: Boolean get() = size == 0

	fun reset() {
		size = 0
	}

	fun add(kind: Int, node: FlatNode, x: Int, y: Int): Boolean {
		val changed: Boolean
		if (size < ops.size) {
			val op = ops[size]
			changed = op.kind != kind || op.node !== node || op.x != x || op.y != y
			op.kind = kind
			op.node = node
			op.x = x
			op.y = y
		} else {
			ops.add(
				FlatOp().apply {
					this.kind = kind
					this.node = node
					this.x = x
					this.y = y
				},
			)
			changed = true
		}
		size++
		return changed
	}

	fun finish(previousSize: Int, changed: Boolean) {
		for (index in size until ops.size) ops[index].node = null
		if (changed || size != previousSize) dirty = true
		if (size == 0) discardDisplayList()
	}

	fun invalidate() {
		dirty = true
	}

	fun discardDisplayList() {
		renderNode?.discardDisplayList()
		dirty = true
	}

	fun draw(canvas: Canvas, ownerWidth: Int, ownerHeight: Int, ancestorAlpha: Float) {
		if (size == 0 || ownerWidth <= 0 || ownerHeight <= 0) return
		if (canvas.isHardwareAccelerated && shouldCache()) {
			val node = renderNode ?: RenderNode("gpui-flat").also {
				it.clipToBounds = false
				renderNode = it
			}
			if (dirty || !node.hasDisplayList() || recordedWidth != ownerWidth || recordedHeight != ownerHeight || recordedAlpha != ancestorAlpha) {
				node.setPosition(0, 0, ownerWidth, ownerHeight)
				val recording = node.beginRecording(ownerWidth, ownerHeight)
				try {
					drawOps(recording, ancestorAlpha)
				} finally {
					node.endRecording()
				}
				dirty = false
				recordedWidth = ownerWidth
				recordedHeight = ownerHeight
				recordedAlpha = ancestorAlpha
			}
			canvas.drawRenderNode(node)
		} else {
			drawOps(canvas, ancestorAlpha)
		}
	}

	internal fun shouldCache(): Boolean {
		if (size > 1) return true
		val op = ops[0]
		if (op.kind != FlatOp.KIND_SUBTREE) return false
		val node = op.node ?: return false
		return node !is FlatContainer || node.flatChildren.isNotEmpty()
	}

	private fun drawOps(canvas: Canvas, shadowAncestorAlpha: Float) {
		val mask = maskRect ?: RectF().also { maskRect = it }
		for (index in 0 until size) {
			val op = ops[index]
			val node = op.node ?: continue
			when (op.kind) {
				FlatOp.KIND_SUBTREE -> node.drawSubtree(canvas, op.x, op.y, 1f, shadowAncestorAlpha, mask)
				FlatOp.KIND_SPLIT_FILL -> node.drawSplitFill(canvas, op.x, op.y, 1f, shadowAncestorAlpha)
				FlatOp.KIND_SPLIT_BORDER -> node.drawSplitBorder(canvas, op.x, op.y, 1f)
			}
		}
	}
}

internal class FlatLayer(private val owner: ChildrenView) {
	private val segments = ArrayList<FlatSegment>()
	private var activeSegments = 0
	private var previousSizes = IntArray(0)
	private var segmentChanged = BooleanArray(0)
	private val ownedNodes = ArrayList<FlatNode>()
	private val images = ArrayList<FlatImage>()
	private val previousImages = ArrayList<FlatImage>()
	internal val accessibleTexts = ArrayList<FlatText>()
	internal val accessibleOrder = ArrayList<Any>()
	private var importantAccessibleTextCount = 0
	private var previousAccessibleTextCount = 0
	private var previousA11ySignature = 0L
	private var provider: FlatAccessibilityProvider? = null

	val isEmpty: Boolean
		get() {
			for (index in 0 until activeSegments) {
				if (!segments[index].isEmpty) return false
			}
			return true
		}

	val segmentCount: Int get() = activeSegments

	val hasAccessibleTexts: Boolean get() = accessibleTexts.isNotEmpty()

	val hasImportantAccessibleTexts: Boolean get() = importantAccessibleTextCount > 0

	fun beginBuild(realChildCount: Int) {
		val needed = realChildCount + 1
		if (previousSizes.size < needed) {
			previousSizes = IntArray(needed)
			segmentChanged = BooleanArray(needed)
		}
		while (segments.size < needed) segments.add(FlatSegment())
		for (index in 0 until needed) {
			previousSizes[index] = if (index < activeSegments) segments[index].size else 0
			segmentChanged[index] = false
			segments[index].reset()
		}
		for (index in needed until activeSegments) {
			segments[index].reset()
			segments[index].finish(1, true)
		}
		activeSegments = needed
		for (index in 0 until ownedNodes.size) {
			val node = ownedNodes[index]
			if (node.owner === owner) node.owner = null
		}
		ownedNodes.clear()
		previousImages.clear()
		previousImages.addAll(images)
		images.clear()
		accessibleTexts.clear()
		accessibleOrder.clear()
		importantAccessibleTextCount = 0
	}

	fun own(node: FlatNode) {
		node.owner = owner
		ownedNodes.add(node)
		if (node is FlatImage) images.add(node)
	}

	fun addOp(segmentIndex: Int, kind: Int, node: FlatNode, x: Int, y: Int) {
		val seg = segments[segmentIndex]
		if (seg.add(kind, node, x, y)) segmentChanged[segmentIndex] = true
	}

	fun addAccessibleText(text: FlatText) {
		accessibleTexts.add(text)
		accessibleOrder.add(text)
		if (!text.effectiveA11yHidden) importantAccessibleTextCount++
	}

	fun addAccessibleView(view: View) {
		accessibleOrder.add(view)
	}

	fun finishBuild(forceDirty: Boolean) {
		var anyChanged = forceDirty
		for (index in 0 until activeSegments) {
			val changed = forceDirty || segmentChanged[index]
			if (changed || segments[index].size != previousSizes[index]) anyChanged = true
			segments[index].finish(previousSizes[index], changed)
		}
		// Detach images that are no longer owned by this layer, and attach newly added ones.
		for (index in 0 until previousImages.size) {
			val prev = previousImages[index]
			if (prev !in images && prev.owner == null && !prev.renderer.hasView) prev.renderer.onDetached()
		}
		previousImages.clear()
		if (owner.isAttachedToWindow) {
			for (index in 0 until images.size) {
				val image = images[index]
				if (!image.renderer.hasView && !image.renderer.isAttached) image.renderer.onAttached()
			}
		}
		if (owner is RowView) owner.setWillNotDraw(isEmpty)
		if (anyChanged) owner.invalidate()
		val textCount = accessibleTexts.size
		val a11ySignature = if (textCount > 0) accessibleSignature(accessibleOrder) else 0L
		val a11yChanged = (textCount > 0 || previousAccessibleTextCount > 0) &&
			(textCount != previousAccessibleTextCount || a11ySignature != previousA11ySignature)
		previousAccessibleTextCount = textCount
		previousA11ySignature = a11ySignature
		if (a11yChanged) {
			provider?.pruneFocus()
			owner.notifyFlatAccessibilityChange()
		}
	}

	fun invalidate() {
		for (index in 0 until activeSegments) segments[index].invalidate()
		owner.invalidate()
	}

	fun drawSegment(canvas: Canvas, segmentIndex: Int, ancestorAlpha: Float) {
		if (segmentIndex < activeSegments) {
			segments[segmentIndex].draw(canvas, owner.width, owner.height, ancestorAlpha)
		}
	}

	fun onAttached() {
		for (index in 0 until images.size) {
			val image = images[index]
			if (!image.renderer.hasView) image.renderer.onAttached()
		}
	}

	fun onDetached() {
		for (index in 0 until images.size) {
			val image = images[index]
			if (!image.renderer.hasView) image.renderer.onDetached()
		}
		for (index in 0 until segments.size) segments[index].discardDisplayList()
	}

	fun stopImageLoads() {
		for (index in 0 until images.size) images[index].renderer.stopLoading()
	}

	fun clear() {
		for (index in 0 until images.size) {
			val image = images[index]
			if (image.owner === owner && !image.renderer.hasView) image.renderer.onDetached()
		}
		images.clear()
		for (index in 0 until ownedNodes.size) {
			val node = ownedNodes[index]
			if (node.owner === owner) node.owner = null
		}
		ownedNodes.clear()
		accessibleTexts.clear()
		accessibleOrder.clear()
		importantAccessibleTextCount = 0
		for (index in 0 until segments.size) {
			segments[index].reset()
			segments[index].discardDisplayList()
		}
		activeSegments = 0
		val hadAccessibleTexts = previousAccessibleTextCount > 0
		previousAccessibleTextCount = 0
		previousA11ySignature = 0L
		provider?.resetFocus()
		if (owner is RowView) owner.setWillNotDraw(true)
		if (hadAccessibleTexts) owner.notifyFlatAccessibilityChange()
	}

	fun accessibilityProvider(gpui: GpuiView?): AccessibilityNodeProvider? {
		if (accessibleTexts.isEmpty() || gpui == null || gpui.probingIncludeNotImportant) return null
		if ((isHiddenFromAccessibility(owner) || !hasImportantAccessibleTexts) && !gpui.includesNotImportantViews()) {
			return null
		}
		return provider ?: FlatAccessibilityProvider(owner, this, gpui).also { provider = it }
	}

	fun dispatchHoverEvent(event: MotionEvent, gpui: GpuiView?): Boolean {
		if (!hasImportantAccessibleTexts || gpui == null ||
			isHiddenFromAccessibility(owner) ||
			!gpui.accessibilityManager.isTouchExplorationEnabled
		) {
			return false
		}
		val p = provider ?: FlatAccessibilityProvider(owner, this, gpui).also { provider = it }
		return p.dispatchHoverEvent(event)
	}

	fun populateAccessibilityEvent(event: AccessibilityEvent) {
		if (!hasImportantAccessibleTexts || isHiddenFromAccessibility(owner)) {
			return
		}
		for (index in 0 until accessibleTexts.size) {
			val text = accessibleTexts[index]
			if (text.effectiveA11yHidden) continue
			val spoken = text.renderer.label.ifEmpty { text.renderer.text }
			if (spoken.isNotEmpty()) event.text.add(spoken)
		}
	}
}

internal class FlatAccessibilityProvider(
	private val owner: ChildrenView,
	private val layer: FlatLayer,
	private val gpui: GpuiView,
) : AccessibilityNodeProvider() {
	private var focusedVirtualId = View.NO_ID
	private var hoveredVirtualId = View.NO_ID
	private val locationOnScreen = IntArray(2)
	private val locationInWindow = IntArray(2)
	private val visibleRect = Rect()
	private val boundsRect = Rect()
	private val a11yChildren = ArrayList<View>()

	fun resetFocus() {
		focusedVirtualId = View.NO_ID
		hoveredVirtualId = View.NO_ID
	}

	fun pruneFocus() {
		if (focusedVirtualId != View.NO_ID && findText(focusedVirtualId)?.effectiveA11yHidden != false) {
			focusedVirtualId = View.NO_ID
		}
		if (hoveredVirtualId != View.NO_ID && findText(hoveredVirtualId)?.effectiveA11yHidden != false) {
			hoveredVirtualId = View.NO_ID
		}
	}

	override fun createAccessibilityNodeInfo(virtualViewId: Int): AccessibilityNodeInfo? {
		if (virtualViewId == HOST_VIEW_ID) {
			val info = obtainInfo(owner)
			owner.suppressingChildA11y = true
			try {
				owner.onInitializeAccessibilityNodeInfo(info)
			} finally {
				owner.suppressingChildA11y = false
			}
			val includeNotImportant = gpui.includesNotImportantViews()
			val ownerHidden = isHiddenFromAccessibility(owner)
			// A real child's id has HOST_VIEW_ID as its virtual part, which this provider resolves to this host, so a walk
			// that resolves every child through the provider, as DroidSim's dump-views does, meets the host again at each
			// real child. Services look real children up by their views' ids, and Android lets one ask only while
			// accessibility is on.
			val listsViews = gpui.accessibilityManager.isEnabled
			val order = layer.accessibleOrder
			for (index in 0 until order.size) {
				when (val item = order[index]) {
					is View -> if (listsViews) addChildView(info, item, includeNotImportant)
					is FlatText -> if (includeNotImportant || (!ownerHidden && !item.effectiveA11yHidden)) {
						info.addChild(owner, item.node)
					}
				}
			}
			return info
		}
		val flat = findText(virtualViewId) ?: return null
		val important = !flat.effectiveA11yHidden && !isHiddenFromAccessibility(owner)
		if (!important && !gpui.includesNotImportantViews()) return null
		val info = obtainInfo(owner, virtualViewId)
		info.packageName = owner.context.packageName
		info.className = View::class.java.name
		info.setParent(owner)
		info.text = flat.renderer.text
		info.contentDescription = flat.renderer.label.ifEmpty { null }
		info.isImportantForAccessibility = important
		info.isEnabled = owner.isEnabled
		info.isFocusable = false
		info.movementGranularities = 0

		val localLeft = flat.effectiveX
		val localTop = flat.effectiveY
		val localRight = localLeft + flat.width
		val localBottom = localTop + flat.height
		boundsRect.set(localLeft, localTop, localRight, localBottom)
		@Suppress("DEPRECATION")
		info.setBoundsInParent(boundsRect)

		owner.getLocationOnScreen(locationOnScreen)
		val screenLeft = locationOnScreen[0] + localLeft - owner.scrollX
		val screenTop = locationOnScreen[1] + localTop - owner.scrollY
		val screenRight = screenLeft + flat.width
		val screenBottom = screenTop + flat.height

		val clippedLeft = max(localLeft, flat.clipLeft)
		val clippedTop = max(localTop, flat.clipTop)
		val clippedRight = min(localRight, flat.clipRight)
		val clippedBottom = min(localBottom, flat.clipBottom)
		val hasClippedArea = clippedLeft < clippedRight && clippedTop < clippedBottom

		owner.getLocationInWindow(locationInWindow)
		val winOffsetX = locationOnScreen[0] - locationInWindow[0]
		val winOffsetY = locationOnScreen[1] - locationInWindow[1]
		val ownerVisible = owner.isShown && owner.inSight(owner.getGlobalVisibleRect(visibleRect), visibleRect)
		// Convert global visible rect (window coords) to screen coords to intersect with clipped flat bounds.
		val visibleToUser = if (ownerVisible && hasClippedArea && !flat.effectiveHidden) {
			visibleRect.offset(winOffsetX, winOffsetY)
			boundsRect.set(
				locationOnScreen[0] + clippedLeft - owner.scrollX,
				locationOnScreen[1] + clippedTop - owner.scrollY,
				locationOnScreen[0] + clippedRight - owner.scrollX,
				locationOnScreen[1] + clippedBottom - owner.scrollY,
			)
			boundsRect.intersect(visibleRect)
		} else {
			false
		}
		info.isVisibleToUser = visibleToUser
		boundsRect.set(screenLeft, screenTop, screenRight, screenBottom)
		info.setBoundsInScreen(boundsRect)
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
			boundsRect.offset(-winOffsetX, -winOffsetY)
			info.setBoundsInWindow(boundsRect)
		}

		val focused = focusedVirtualId == virtualViewId
		info.isAccessibilityFocused = focused
		@Suppress("DEPRECATION")
		info.addAction(
			if (focused) AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS else AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS,
		)
		info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SHOW_ON_SCREEN)
		return info
	}

	override fun findAccessibilityNodeInfosByText(text: String, virtualViewId: Int): List<AccessibilityNodeInfo> {
		if (text.isEmpty()) return emptyList()
		val results = ArrayList<AccessibilityNodeInfo>()
		val includeNotImportant = gpui.includesNotImportantViews()
		val ownerHidden = isHiddenFromAccessibility(owner)
		if (virtualViewId == HOST_VIEW_ID) {
			if ((includeNotImportant || !ownerHidden) &&
				owner.contentDescription?.toString()?.contains(text, ignoreCase = true) == true
			) {
				createAccessibilityNodeInfo(HOST_VIEW_ID)?.let(results::add)
			}
			val texts = layer.accessibleTexts
			for (index in 0 until texts.size) {
				val flat = texts[index]
				if (!includeNotImportant && (ownerHidden || flat.effectiveA11yHidden)) continue
				if (flat.renderer.text.contains(text, ignoreCase = true) ||
					flat.renderer.label.contains(text, ignoreCase = true)
				) {
					createAccessibilityNodeInfo(flat.node)?.let(results::add)
				}
			}
		} else {
			val flat = findText(virtualViewId)
			if (flat != null &&
				(includeNotImportant || (!ownerHidden && !flat.effectiveA11yHidden)) &&
				(flat.renderer.text.contains(text, ignoreCase = true) ||
					flat.renderer.label.contains(text, ignoreCase = true))
			) {
				createAccessibilityNodeInfo(virtualViewId)?.let(results::add)
			}
		}
		return results
	}

	override fun performAction(virtualViewId: Int, action: Int, arguments: Bundle?): Boolean {
		if (virtualViewId == HOST_VIEW_ID) return owner.performAccessibilityAction(action, arguments)
		val flat = findText(virtualViewId) ?: return false
		return when (action) {
			AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS -> {
				if (flat.effectiveA11yHidden || isHiddenFromAccessibility(owner) || focusedVirtualId == virtualViewId) return false
				val previous = focusedVirtualId
				if (previous != View.NO_ID) {
					focusedVirtualId = View.NO_ID
					sendEvent(previous, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUS_CLEARED)
				}
				focusedVirtualId = virtualViewId
				owner.invalidate()
				sendEvent(virtualViewId, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUSED)
				true
			}
			AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS -> {
				if (focusedVirtualId != virtualViewId) return false
				focusedVirtualId = View.NO_ID
				owner.invalidate()
				sendEvent(virtualViewId, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUS_CLEARED)
				true
			}
			AccessibilityNodeInfo.AccessibilityAction.ACTION_SHOW_ON_SCREEN.id -> {
				boundsRect.set(flat.effectiveX, flat.effectiveY, flat.effectiveX + flat.width, flat.effectiveY + flat.height)
				owner.requestRectangleOnScreen(boundsRect, true)
				true
			}
			else -> false
		}
	}

	fun dispatchHoverEvent(event: MotionEvent): Boolean {
		return when (event.actionMasked) {
			MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE -> {
				val hit = hitTest(event.x + owner.scrollX, event.y + owner.scrollY)
				updateHovered(hit)
				hit != View.NO_ID
			}
			MotionEvent.ACTION_HOVER_EXIT -> {
				if (hoveredVirtualId != View.NO_ID) {
					updateHovered(View.NO_ID)
					true
				} else {
					false
				}
			}
			else -> false
		}
	}

	private fun hitTest(x: Float, y: Float): Int {
		val texts = layer.accessibleTexts
		for (index in texts.size - 1 downTo 0) {
			val flat = texts[index]
			if (flat.effectiveHidden || flat.effectiveA11yHidden) continue
			val left = max(flat.effectiveX, flat.clipLeft)
			val top = max(flat.effectiveY, flat.clipTop)
			val right = min(flat.effectiveX + flat.width, flat.clipRight)
			val bottom = min(flat.effectiveY + flat.height, flat.clipBottom)
			if (x >= left && x < right && y >= top && y < bottom) return flat.node
		}
		return View.NO_ID
	}

	private fun updateHovered(virtualId: Int) {
		if (hoveredVirtualId == virtualId) return
		val previous = hoveredVirtualId
		hoveredVirtualId = virtualId
		if (virtualId != View.NO_ID) sendEvent(virtualId, AccessibilityEvent.TYPE_VIEW_HOVER_ENTER)
		if (previous != View.NO_ID) sendEvent(previous, AccessibilityEvent.TYPE_VIEW_HOVER_EXIT)
	}

	private fun sendEvent(virtualId: Int, eventType: Int) {
		if (!gpui.accessibilityManager.isEnabled || !owner.isAttachedToWindow) return
		val parent = owner.parent ?: return
		@Suppress("DEPRECATION")
		val event = AccessibilityEvent.obtain(eventType)
		event.packageName = owner.context.packageName
		event.className = View::class.java.name
		event.setSource(owner, virtualId)
		findText(virtualId)?.let { flat ->
			val spoken = flat.renderer.label.ifEmpty { flat.renderer.text }
			if (spoken.isNotEmpty()) event.text.add(spoken)
		}
		parent.requestSendAccessibilityEvent(owner, event)
	}

	private fun findText(virtualViewId: Int): FlatText? {
		val texts = layer.accessibleTexts
		for (index in 0 until texts.size) {
			val flat = texts[index]
			if (flat.node == virtualViewId) return flat
		}
		return null
	}

	private fun addChildView(info: AccessibilityNodeInfo, item: View, includeNotImportant: Boolean) {
		if (item.parent !== owner || item.visibility != View.VISIBLE) return
		if (includeNotImportant) {
			info.addChild(item)
			return
		}
		if (item.importantForAccessibility == View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS) return
		if (item.isImportantForAccessibility) {
			info.addChild(item)
		} else if (item is ViewGroup) {
			a11yChildren.clear()
			item.addChildrenForAccessibility(a11yChildren)
			for (index in 0 until a11yChildren.size) {
				info.addChild(a11yChildren[index])
			}
			a11yChildren.clear()
		}
	}

	private fun obtainInfo(host: View): AccessibilityNodeInfo =
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
			AccessibilityNodeInfo(host)
		} else {
			@Suppress("DEPRECATION")
			AccessibilityNodeInfo.obtain(host)
		}

	private fun obtainInfo(host: View, virtualViewId: Int): AccessibilityNodeInfo =
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
			AccessibilityNodeInfo(host, virtualViewId)
		} else {
			@Suppress("DEPRECATION")
			AccessibilityNodeInfo.obtain(host, virtualViewId)
		}
}

internal fun accessibleSignature(order: List<Any>): Long {
	var hash = -3750763034362895579L
	for (index in 0 until order.size) {
		val item = order[index]
		hash = mixAccessibleHash(hash, 1)
		when (item) {
			is FlatNode -> {
				hash = mixAccessibleHash(hash, item.node)
				hash = mixAccessibleHash(hash, item.effectiveX)
				hash = mixAccessibleHash(hash, item.effectiveY)
				hash = mixAccessibleHash(hash, item.width)
				hash = mixAccessibleHash(hash, item.height)
				hash = mixAccessibleHash(hash, item.clipLeft)
				hash = mixAccessibleHash(hash, item.clipTop)
				hash = mixAccessibleHash(hash, item.clipRight)
				hash = mixAccessibleHash(hash, item.clipBottom)
				hash = mixAccessibleHash(hash, if (item.effectiveA11yHidden) 1 else 0)
			}
			else -> hash = mixAccessibleHash(hash, System.identityHashCode(item))
		}
	}
	return hash
}

private fun isHiddenFromAccessibility(view: View): Boolean {
	var current: View? = view
	while (current != null) {
		if (current.importantForAccessibility == View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS) return true
		current = current.parent as? View
	}
	return false
}

private fun mixAccessibleHash(hash: Long, value: Int): Long = (hash xor value.toLong()) * 1099511628211L
