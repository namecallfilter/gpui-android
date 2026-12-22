package io.github.namecallfilter.gpui

import android.app.Activity
import android.app.UiModeManager
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.content.res.Resources
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorMatrixColorFilter
import android.graphics.Insets
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Point
import android.graphics.PointF
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.RippleDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.LocaleList
import android.os.Looper
import android.os.SystemClock
import android.os.Trace
import android.text.format.DateFormat
import android.util.AttributeSet
import android.util.SparseArray
import android.util.SparseBooleanArray
import android.util.SparseIntArray
import android.view.Choreographer
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.RoundedCorner
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.ViewParent
import android.view.ViewTreeObserver
import android.view.WindowInsets
import android.view.WindowInsetsAnimation
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.InputMethodManager
import androidx.annotation.RequiresApi
import androidx.annotation.RestrictTo
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.accessibility.AccessibilityEventCompat
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import java.time.LocalDate
import java.time.temporal.WeekFields
import java.util.BitSet
import java.util.concurrent.ExecutionException
import java.util.concurrent.FutureTask
import kotlin.math.max
import kotlin.math.roundToInt
import org.json.JSONObject

/**
 * Renders the Rust application loaded by [load] as a tree of native Android views.
 *
 * Shows the window that the app opened with the name [windowName], or with no name if that is `null`.
 * Several views can show the app at once, each another of its windows, in one Activity or in several.
 * A layout gives the name with the `gpuiWindowName` attribute:
 *
 * ```xml
 * <io.github.namecallfilter.gpui.GpuiView
 *     android:layout_width="match_parent"
 *     android:layout_height="match_parent"
 *     app:gpuiWindowName="settings" />
 * ```
 *
 * Only one [GpuiView] hosts a window at a time across the process. A view takes ownership of its
 * window on its first layout (detaching the window's previous host) and hands it back to the most
 * recently active view of that window in a started Activity when detached. The views of other
 * windows are left as they are.
 *
 * While nothing in an Activity has input focus, a hardware key goes to the window whose view was
 * added last. A view cannot be inside a native view of another [GpuiView].
 *
 * When attached to a newly created window, the first draw is held until the app applies its first
 * batch (or for up to 1 second) so the Android starting window remains visible instead of flashing
 * an empty frame.
 */
class GpuiView private constructor(
	context: Context,
	attrs: AttributeSet?,
	defStyleAttr: Int,
	val windowName: String?,
) : ViewGroup(context, attrs, defStyleAttr) {
	@JvmOverloads
	constructor(context: Context, windowName: String? = null) : this(context, null, 0, windowName)

	@JvmOverloads
	constructor(context: Context, attrs: AttributeSet?, defStyleAttr: Int = 0) :
		this(context, attrs, defStyleAttr, windowNameIn(context, attrs, defStyleAttr))

	private var attachment: Int? = null

	// Outlives `attachment` in detach(), which still reports how gestures and animations ended.
	internal var attachmentId = 0
		private set

	private var applied = 0

	internal val accessibilityManager: AccessibilityManager = context.getSystemService(AccessibilityManager::class.java)

	private val uiModeManager: UiModeManager = context.getSystemService(UiModeManager::class.java)

	internal val touchSlop: Int = ViewConfiguration.get(context).scaledTouchSlop

	internal val textSetting = TextSetting(resources)

	internal val textHighlightPaint: Paint = Paint().apply { color = resolveTextHighlightColor() }

	internal var ignoringVisualRequestLayout = false
		private set

	private var mainLayoutDirty = true

	private var mainPlaceDirty = false

	private var otherRequestLayout = false

	private var requestingHostLayout = false

	private var requestingListLayout = false

	private val dirtyInBatch = SparseBooleanArray()

	private var needsInvalidateInBatch = false

	private var overlaysFollowDirtyInBatch = false

	private var layingOutRow = NO_NODE

	private val dirtyLists = ArrayList<ListView>()

	private val announcements = ArrayList<String>()

	private val layoutListsScratch = ArrayList<ListView>()

	private val containerPool = ArrayList<ContainerView>()

	private val textPool = ArrayList<TextNodeView>()

	private val onNodeClick = OnClickListener { taps.click((it as NodeView).node, clickSource) }

	private val onNodeLongClick = OnLongClickListener {
		val node = (it as NodeView).node
		if (clickSource == Wire.ClickSource.TOUCH && taps.touched && leavesLongPressToHolds(it)) return@OnLongClickListener false
		taps.longPress(node, clickSource)
		true
	}

	private val windowLocation = IntArray(2)

	private var lastEnvWidth = -1

	private var lastEnvHeight = -1

	private var lastRootWidth = -1

	private var lastRootHeight = -1

	private var lastWindowX = Int.MIN_VALUE

	private var lastWindowY = Int.MIN_VALUE

	private var lastUiMode = Int.MIN_VALUE

	private var lastFontScale = Float.NaN

	private var lastDensity = Float.NaN

	private var lastLayoutDirection = -1

	private var lastLocales: LocaleList? = null

	private var lastRootInsets: WindowInsets? = null

	private var environmentDirty = true

	private var environment: Environment? = null

	// Rust/wire/layout coordinates always measure from the start edge (called "left" on the wire);
	// when rtl is true, the host mirrors x when placing, drawing, and reporting coordinates.
	internal val rtl: Boolean get() = environment!!.rtl

	private var palette: IntArray? = null

	private var prewarmedPalette: FutureTask<IntArray?>? = null

	private var settlingTouches = 0

	private var settlingClicks = 0

	private val settlingToken = Any()

	private val pendingBatches = ArrayDeque<PendingBatch>()

	private var batchFramePosted = false

	private var drawing = false

	private val applyPendingOnFrame = Choreographer.FrameCallback { time ->
		batchFramePosted = false
		drainPendingBatches(time)
	}

	private val waiting = ArrayDeque<MotionEvent>()

	private var pointer = MotionEvent.INVALID_POINTER_ID

	private val pointerAt = PointF()

	private var clickSource = Wire.ClickSource.TOUCH

	private var reportedFocus = NO_NODE

	private var applying = false

	private val reportedInBatch = ArrayList<() -> Unit>()

	private var keyboardStale = false

	// Deferred until after batch focus moves: Android hides the IME immediately when a focused
	// input is disabled, which would flicker if the batch moves focus to another input.
	private val disabledOnceFocusMoves = ArrayList<TextInputView>()

	// Whether the view that had focus is gone since the last report, and Android has focused another already.
	private var refocused = false

	private val focusMoves = ViewTreeObserver.OnGlobalFocusChangeListener { old, new ->
		highlightFocus()
		// Android names no old view when it focuses another as the focused one is removed, is hidden or gives focus up.
		if (old == null && new != null) refocused = true
		if (attachment != null && !applying) {
			reportFocus(always = false)
			hideStrayKeyboard()
		}
	}

	// Touch-mode transitions do not trigger drawable state changes on views that keep focus (e.g.
	// TextInputView), even though focus visuals depend on touch mode.
	private val touchModeChanges = ViewTreeObserver.OnTouchModeChangeListener {
		for (index in 0 until viewStates.size()) {
			val state = viewStates.valueAt(index)
			if (state.isFocused) propsOf(viewStates.keyAt(index)) { showState(state) }
		}
		highlightFocus()
	}

	// Global layout can shift this view within its window and change inset overlap; also wait for
	// initial layout before attaching so the first Rust render sees real bounds and insets.
	private val layoutsInWindow = ViewTreeObserver.OnGlobalLayoutListener {
		if (attachesAtLayout && isLaidOut) {
			attach()
		} else if (attachment != null && hasEnvironmentGeometryChanged()) {
			reportAndLayOut()
		}
	}

	// After every pre-draw listener, as Overlays moves anchored overlays in its own.
	private val placesInWindow = ViewTreeObserver.OnDrawListener {
		reportPlaces()
		reportSelections()
	}

	private var attachesAtLayout = false

	private var firstDrawDeadline = 0L

	// Holds the window's first draw until the first batch applies (up to firstDrawDeadline) so the
	// system starting window stays up instead of showing a blank frame.
	private val firstDraw = object : ViewTreeObserver.OnPreDrawListener {
		override fun onPreDraw(): Boolean {
			val holds = attachment != null && applied == 0 && SystemClock.uptimeMillis() < firstDrawDeadline
			if (!holds) viewTreeObserver.removeOnPreDrawListener(this)
			return !holds
		}
	}

	private fun reportAndLayOut(force: Boolean = false) {
		if (force) environmentDirty = true
		if (attachment == null) return
		val reported = reportEnvironment()
		val padded = padKeyboard(keyboardMoving ?: environment!!.keyboard)
		val root = root
		if ((reported || padded) && root != null) {
			markAllListsDirty()
			mainLayoutDirty = false
			mainPlaceDirty = false
			otherRequestLayout = false
			dirtyLists.clear()
			traced("gpui:layout") { layOut() }
			placeAll(root)
		}
	}

	private fun hasEnvironmentGeometryChanged(): Boolean {
		if (environmentDirty) return true
		val configuration = resources.configuration
		val locales = configuration.locales
		val root = rootView
		val insets = rootWindowInsets
		getLocationInWindow(windowLocation)
		return width != lastEnvWidth ||
			height != lastEnvHeight ||
			root.width != lastRootWidth ||
			root.height != lastRootHeight ||
			windowLocation[0] != lastWindowX ||
			windowLocation[1] != lastWindowY ||
			configuration.uiMode != lastUiMode ||
			configuration.fontScale != lastFontScale ||
			resources.displayMetrics.density != lastDensity ||
			layoutDirection != lastLayoutDirection ||
			(locales !== lastLocales && locales != lastLocales) ||
			(insets !== lastRootInsets && insets != lastRootInsets)
	}

	private fun resolveTextHighlightColor(): Int {
		val attributes = context.obtainStyledAttributes(intArrayOf(android.R.attr.textColorHighlight))
		val color = attributes.getColor(0, 0)
		attributes.recycle()
		return color
	}

	private var keyboardMoving: Float? = null

	private var keyboardPadded = 0f

	// Indexed by node id. Containers, texts, SVGs, and images omit a View while purely visual;
	// flatNodes holds their lightweight draw state until keepView materializes a View.
	private val nodes = ArrayList<View?>()

	private val flatNodes = ArrayList<FlatNode?>()

	private var nodeKinds = ByteArray(INITIAL_NODE_KINDS)

	private val hidden = BitSet()

	private val translations = SparseArray<Translation>()

	private val layoutLengths = SparseArray<LayoutLengths>()

	private val debugNames = SparseArray<String>()

	private val measuringAuto = ArrayList<Int>()

	private val shownInBatch = SparseBooleanArray()

	private var placing = false

	private var shownWhilePlacing = false

	// Tracks nodes that snapped to a frame-driven length during the first layout pass so the second
	// pass (before draw) snaps too instead of starting a transition.
	private val shownAtOnce = SparseBooleanArray()

	private val viewStates = SparseArray<ViewState>()

	private val backHandlers = SparseIntArray()

	private val backValues = SparseIntArray()

	private val inlineAt = SparseIntArray()

	private var backStart: Int? = null

	private var backGesture: BackGesture? = null

	private var backSettle: BackGesture? = null

	private var backHandlersPosted = false

	private val rowLists = SparseArray<ListView>()

	// The slot that last showed the view of each key, which may be deleted in the batch being applied, so that
	// a slot shown with that key takes the view rather than having its factory make one.
	private val keyedNativeViews = HashMap<String, NativeSlotView>()

	private val children = ArrayList<IntArray?>()

	private val parents = SparseIntArray()

	private val focusShownOtherwise = SparseBooleanArray()

	// The color and the bounds of each node's ripple, kept so that a change of either makes it anew.
	private val rippleColors = SparseIntArray()
	private val unboundedRipples = SparseBooleanArray()

	// Allocate a fresh FocusHighlight per newly focused view so Android fades it in on focus gain.
	private var focusHighlight: FocusHighlight? = null

	private val exits = SparseArray<List<AnimatedValue>>()

	private val leaving = ArrayList<View>()

	private val kept = BitSet()

	// Exiting views are keyed by negative ids (-1, -2, ...) so transitions can animate them after
	// their original node id is freed.
	private val exiting = SparseArray<View>()

	private val overlays = Overlays(context, this).also { addView(it) }

	internal val tabOrder = TabOrder(overlays)

	internal val keys = Keys(this)

	private val backCallback = BackCallback(this)

	private val resumed: Boolean get() = activity()?.let(GpuiHost::resumed) ?: false

	private val started: Boolean get() = activity()?.let(GpuiHost::started) ?: true

	private var frameWaits = false

	private var drawnWaits = false

	/**
	 * Shows a once-per-second overlay reporting frame timings, Rust turn durations, batch apply times,
	 * and live view count. Collection is disabled while `false`.
	 */
	var performanceOverlay = false
		set(value) {
			if (field == value) return
			field = value
			if (isAttachedToWindow) if (value) showPerformance() else hidePerformance()
		}

	private var performance: PerformanceOverlay? = null

	init {
		clipChildren = false
		GpuiHost.start(context)
		activity()?.let(GpuiHost::shows)
		if (loaded) Bridge.nativeStart(framePeriodNanos())
		prewarmStartup()
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) setWindowInsetsAnimationCallback(KeyboardMoves())
		addOnUnhandledKeyEventListener { _, event -> attachment != null && keys.offerUnhandled(event) }
	}

	private fun prewarmStartup() {
		val localeTask = LocaleStrings.preparePrewarm(resources)
		val paletteTask = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
			FutureTask { systemPalette(resources) }.also { prewarmedPalette = it }
		} else {
			null
		}
		if (localeTask == null && paletteTask == null) return
		Thread({
			localeTask?.run()
			paletteTask?.run()
		}, "gpui-startup-prewarm").apply {
			isDaemon = true
			start()
		}
	}

	private fun takePrewarmedPalette(): IntArray? {
		val task = prewarmedPalette ?: return systemPalette(resources)
		prewarmedPalette = null
		task.run()
		return try {
			task.get()
		} catch (e: ExecutionException) {
			throw e.cause ?: e
		}
	}

	private fun framePeriodNanos(): Long {
		val rate = display?.refreshRate ?: if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
			runCatching { context.display.refreshRate }.getOrNull()
		} else {
			null
		}
		return if (rate != null && rate > 0f) (1_000_000_000.0 / rate).toLong() else DEFAULT_FRAME_PERIOD_NANOS
	}

	override fun getChildVisibleRect(child: View, r: Rect, offset: Point?) =
		inSight(super.getChildVisibleRect(child, r, offset), r)

	// Tracks per-frame IME height on Android 11+; older APIs jump straight to the target inset.
	@RequiresApi(Build.VERSION_CODES.R)
	private inner class KeyboardMoves : WindowInsetsAnimation.Callback(DISPATCH_MODE_STOP) {
		// Insets jump to the target height before onProgress begins; hold the previous height until then.
		override fun onPrepare(animation: WindowInsetsAnimation) {
			if (movesKeyboard(animation)) keyboardMoving = keyboardPadded
		}

		override fun onProgress(insets: WindowInsets, running: List<WindowInsetsAnimation>): WindowInsets {
			if (running.any(::movesKeyboard)) {
				val keyboard = fromWindowBottom(insets.getInsets(WindowInsets.Type.ime()).bottom)
				keyboardMoving = keyboard
				if (attachment != null && padKeyboard(keyboard)) {
					markAllListsDirty()
					requestMainLayout()
				}
			}
			return insets
		}

		override fun onEnd(animation: WindowInsetsAnimation) {
			if (!movesKeyboard(animation)) return
			keyboardMoving = null
			val imeBottom = rootWindowInsets?.getInsets(WindowInsets.Type.ime())?.bottom ?: 0
			if (attachment != null && padKeyboard(fromWindowBottom(imeBottom))) {
				markAllListsDirty()
				requestMainLayout()
			}
		}

		private fun movesKeyboard(animation: WindowInsetsAnimation) = animation.typeMask and WindowInsets.Type.ime() != 0
	}

	private fun padKeyboard(keyboard: Float): Boolean {
		if (keyboard == keyboardPadded) return false
		keyboardPadded = keyboard
		overlays.follow()
		return Bridge.nativeKeyboard(attachmentId, keyboard)
	}

	private var root: Int? = null

	// [x, y, width, height] in px at index 4 * nodeId, backed by a direct buffer shared with Rust.
	private var framesBytes: ByteBuffer = ByteBuffer.allocateDirect(INITIAL_FRAMES_FLOATS * Float.SIZE_BYTES).order(ByteOrder.nativeOrder())
	private var frames: FloatBuffer = framesBytes.asFloatBuffer()

	// Reusable direct buffer carrying packed scrollContent/insets/valueRanges/frameLengths from Rust.
	private var resultsBytes: ByteBuffer = ByteBuffer.allocateDirect(INITIAL_RESULTS_BYTES).order(ByteOrder.LITTLE_ENDIAN)
	private var hasPendingFollowed = false

	// Last layout constraint in px; NaN means unbounded.
	private var spaceWidth = Float.NaN
	private var spaceHeight = Float.NaN

	private val reportedFrames = SparseArray<FloatArray>()

	// [x from the start edge, y, width, height] in dp, as last reported.
	private val reportedPlaces = SparseArray<FloatArray>()
	private val reportedSelections = SparseArray<SelectionLayout?>()
	private val selectedParts = LineParts()
	private val drawnPlace = RectF()

	private val reportedTexts = SparseArray<TextReport>()

	private val props = Props()

	private val transitions = Transitions(object : Transitions.Host {
		override fun shown(node: Int, prop: Int, into: FloatArray) {
			props.node = node
			props.shown(prop, into)
		}

		override fun show(node: Int, prop: Int, value: FloatArray) {
			props.node = node
			props.show(prop, value)
		}

		override fun settled(node: Int) {
			if (node < 0) endExit(node)
		}
	})

	// A value that presses or scrolls move can move while another node's props are read.
	private val drivenValues = DrivenValues(object : DrivenValues.Host {
		override fun show(node: Int, prop: Int, value: FloatArray) = propsOf(node) { show(prop, value) }

		override fun draw(node: Int, drawing: Drawing, value: FloatArray?) =
			(nodes[node] as CanvasNodeView).shown.follow(drawing, value)

		override fun images(node: Int, images: Set<CanvasImage>) = (nodes[node] as CanvasNodeView).shown.images(images)

		override fun hide(node: Int, hidden: Boolean) {
			if (this@GpuiView.hidden[node] == hidden) return
			propsOf(node) { this.hidden(hidden) }
			// After the frame or event that moved the value: a back gesture whose value hides its own node as it settles
			// has settled by then, and goes to the node.
			if (backHandlersPosted) return
			backHandlersPosted = true
			post {
				backHandlersPosted = false
				backHandlersChanged()
			}
		}

		override fun measureIn(node: Int, prop: Int, tag: Int) {
			if (LayoutLengths.has(prop)) {
				val lengths = layoutLengths[node] ?: LayoutLengths(attachmentId).also { layoutLengths.put(node, it) }
				return lengths.bindIn(prop, tag)
			}
			val translation = translations[node] ?: Translation().also { translations.put(node, it) }
			if (prop == Wire.PropId.TRANSLATE_X) translation.xTag = tag else translation.yTag = tag
		}

		override fun isShown(node: Int) = isShownHere(nodes[node]!!)

		override fun isInShown(node: Int) = containerOf(nodes[node]!!)?.let(::isShownHere) ?: false

		override fun scrollOffset(node: Int, axis: Int): Float {
			val view = nodes[node]!!
			if (view is ListView) return view.offset()
			val offset = if (axis == Wire.Axis.HORIZONTAL) (view as ScrollNode).offsetX else view.scrollY
			return offset / resources.displayMetrics.density
		}

		override fun report(value: Int, number: Float) = Bridge.nativeValueChanged(attachmentId, applied, value, number)

		override fun settled(value: Int, token: Int, completed: Boolean, number: Float) =
			Bridge.nativeValueSettled(attachmentId, value, token, completed, number)

		override fun dragStarted(value: Int) = Bridge.nativeDragStarted(attachmentId, value)

		override fun dragReleased(value: Int, snap: Int, target: Float, velocity: Float, cancelled: Boolean) =
			Bridge.nativeDragReleased(attachmentId, value, snap, target, velocity, cancelled)

		override fun dragEnded(value: Int, cancelled: Boolean, snap: Int, number: Float) =
			Bridge.nativeDragEnded(attachmentId, applied, value, cancelled, snap, number)
	})

	private val touchHost: Drags.Host = object : Drags.Host {
		override fun forEachNodeAt(
			x: Float,
			y: Float,
			wants: (node: Int, view: View) -> Boolean,
			visit: (node: Int, view: View, x: Float, y: Float) -> Unit,
		) = forEachViewAt(x, y, { it is NodeView && wants(it.node, it) }) {
			if (it is NodeView) visit(it.node, it, pointIn[0], pointIn[1])
		}

		override fun take() {
			parent?.requestDisallowInterceptTouchEvent(true)
			holds.letGo()
			cancelPointer()
		}

		override fun isViewOf(node: Int, view: View) = nodes.getOrNull(node) === view

		override val rtl get() = this@GpuiView.rtl
	}

	private val drags = Drags(context, touchHost, drivenValues)
	private val pinches = Pinches(this, touchHost, drivenValues, drags)

	private val holds: Holds = Holds(this, object : Holds.Host {
		override fun holdAt(x: Float, y: Float): Hold? {
			var hold: Hold? = null
			forEachViewAt(x, y, { it is NodeView && waitsForHold(it.node, it) }) {
				if (it is NodeView && waitsForHold(it.node, it)) {
					hold = Hold(it.node, it, pointIn[0], pointIn[1])
				} else if (usesLongPress(it, pointIn[0], pointIn[1])) {
					hold = null
				}
			}
			return hold
		}

		override fun waits(hold: Hold) = waitsForHold(hold.node, hold.view)

		override fun held(hold: Hold, pointer: Int, downX: Float, downY: Float, x: Float, y: Float) {
			if (taps.takesLongPress(hold.node)) {
				hold.view.sendAccessibilityEvent(AccessibilityEvent.TYPE_VIEW_LONG_CLICKED)
				taps.longPress(hold.node, Wire.ClickSource.TOUCH)
			}
			performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
			rawPointers.held(hold.node)
			drags.letGo()
			drags.held(hold, pointer, downX, downY, x, y)
			pinches.letGo()
			touchHost.take()
			cancelTouchOfViews()
		}
	})

	private fun waitsForHold(node: Int, view: View) =
		touchHost.isViewOf(node, view) && (drags.waitsForHold(node, view) || rawPointers.waitsForHold(node))

	// Whether a finger's long press of `view` is of a node that waits for a hold, `view`'s or one around it, so that
	// `holds` makes it. The view would make one for a second finger too, or for one that moved within it.
	private fun leavesLongPressToHolds(view: View): Boolean {
		val pressed = generateSequence(view) { it.parent as? View }
			.filterIsInstance<NodeView>()
			.firstOrNull { taps.takesLongPress(it.node) || waitsForHold(it.node, it as View) }
		return pressed != null && waitsForHold(pressed.node, pressed as View)
	}

	// Whether `view` itself does something with a long press at (x, y), or keeps one from the views around it.
	private fun usesLongPress(view: View, x: Float, y: Float) = when (view) {
		is ListView -> view.liftsRowAt(x, y)
		is NativeSlotView -> view.keepsTouches
		is TextNodeView -> view.usesLongPressAt(x, y)
		is TextInputView -> true
		else -> false
	} || view is NodeView && taps.takesLongPress(view.node) || view is InteractiveView && view.occludes

	private fun cancelTouchOfViews() {
		val now = SystemClock.uptimeMillis()
		val cancel = MotionEvent.obtain(now, now, MotionEvent.ACTION_CANCEL, 0f, 0f, 0)
		super.dispatchTouchEvent(cancel)
		cancel.recycle()
	}

	private val taps = Taps(this, object : Taps.Host {
		override fun isAt(node: Int, x: Float, y: Float): Boolean {
			var at = false
			forEachViewAt(x, y, { false }) { if (it is NodeView && it.node == node) at = true }
			return at
		}

		override fun click(node: Int, source: Int, finger: Taps.Finger?) {
			val density = resources.displayMetrics.density
			if (finger != null) {
				val x = fromStart(finger.lastX) / density
				Bridge.nativeClick(attachmentId, applied, node, source, x, finger.lastY / density, finger.meta, finger.count)
				return
			}
			val view = nodes[node] ?: return
			val drawn = RectF()
			drawnBounds(view, this@GpuiView, drawn)
			val x = fromStart(if (rtl) drawn.right else drawn.left) / density
			Bridge.nativeClick(attachmentId, applied, node, source, x, drawn.bottom / density, 0, 1)
		}

		override fun clickOutside(node: Int, finger: Taps.Finger) {
			val density = resources.displayMetrics.density
			val x = fromStart(finger.lastX) / density
			Bridge.nativeOutsideClick(attachmentId, applied, node, finger.source, x, finger.lastY / density, finger.meta)
		}

		override fun longPress(node: Int, source: Int, x: Float, y: Float) {
			val density = resources.displayMetrics.density
			Bridge.nativeLongPress(attachmentId, applied, node, source, fromStart(x) / density, y / density)
		}

		override fun doubleTap(node: Int, x: Float, y: Float) {
			val density = resources.displayMetrics.density
			Bridge.nativeDoubleTap(attachmentId, applied, node, fromStart(x) / density, y / density)
		}
	})

	private val hover = Hover(object : Hover.Host {
		override fun nodesUnder(x: Float, y: Float, reports: (node: Int) -> Boolean): List<Int> {
			val under = ArrayList<Int>()
			forEachViewAt(x, y, { it is NodeView && (viewStates[it.node] != null || reports(it.node)) }) {
				if (it !is InteractiveView) return@forEachViewAt
				if (it.occludes) under.clear()
				under.add(it.node)
			}
			return under
		}

		override fun show(node: Int, hovered: Boolean) {
			val state = viewStates[node] ?: return
			state.isHovered = hovered
			propsOf(node) { showState(state) }
		}

		override fun report(node: Int, hovered: Boolean) = Bridge.nativeHover(attachmentId, applied, node, hovered)

		override fun move(x: Float, y: Float) {
			val node = pointerTarget(x, y, moved = true)
			if (node == NO_NODE) return
			val density = resources.displayMetrics.density
			val phase = Wire.PointerPhase.HOVER
			Bridge.nativePointer(attachmentId, applied, node, phase, NONE_UNDER, fromStart(x) / density, y / density)
		}
	})

	private var claiming = false

	private val rawPointers = RawPointers(object : RawPointers.Host {
		override fun nodeAt(x: Float, y: Float, wants: (node: Int) -> Boolean): Int {
			var node = NO_NODE
			forEachViewAt(x, y, { it is InteractiveView && wants(it.node) }) {
				if (it !is InteractiveView) return@forEachViewAt
				if (it.occludes) node = NO_NODE
				if (wants(it.node)) node = it.node
			}
			return node
		}

		override fun claim(node: Int) {
			claiming = true
			nodes[node]?.parent?.requestDisallowInterceptTouchEvent(true)
			claiming = false
		}

		override fun toDp(values: FloatArray, at: Int) {
			val density = resources.displayMetrics.density
			values[at] = fromStart(values[at]) / density
			values[at + 1] /= density
		}

		override fun report(
			node: Int,
			action: Int,
			time: Long,
			pointer: Int,
			buttons: Int,
			meta: Int,
			scrollX: Float,
			scrollY: Float,
			ids: IntArray,
			values: FloatArray,
			history: LongArray,
		) = Bridge.nativeRawPointer(attachmentId, applied, node, action, time, pointer, buttons, meta, scrollX, scrollY, ids, values, history)
	})

	internal val animatedImages = AnimatedImages(this)

	// Below Android 13, DurationScale only starts tracking once watched, so initialize before attach().
	private lateinit var scaleWatch: AutoCloseable

	private lateinit var timeoutsWatch: AutoCloseable

	private lateinit var touchExplorationWatch: AutoCloseable

	private lateinit var contrastWatch: AutoCloseable

	private lateinit var dateWatch: AutoCloseable

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		if (loaded) Bridge.nativeStart(framePeriodNanos())
		scaleWatch = DurationScale.watch(context) {
			drivenValues.wake()
			animatedImages.update()
			reportAndLayOut(force = true)
		}
		timeoutsWatch = watchTimeouts()
		touchExplorationWatch = watchTouchExploration()
		contrastWatch = watchContrast()
		dateWatch = watchDate(context) { reportAndLayOut(force = true) }
		inWindows.add(0, this)
		drivenValues.started = started
		attachesAtLayout = true
		viewTreeObserver.addOnGlobalFocusChangeListener(focusMoves)
		viewTreeObserver.addOnTouchModeChangeListener(touchModeChanges)
		viewTreeObserver.addOnGlobalLayoutListener(layoutsInWindow)
		viewTreeObserver.addOnPreDrawListener(animatedImages)
		viewTreeObserver.addOnDrawListener(placesInWindow)
		// A window that was laid out before the view joined it goes on drawing what else it shows.
		if (!rootView.isLaidOut) {
			firstDrawDeadline = SystemClock.uptimeMillis() + FIRST_DRAW_HOLD
			viewTreeObserver.addOnPreDrawListener(firstDraw)
		}
		if (performanceOverlay) showPerformance()
	}

	private fun showPerformance() {
		performance = PerformanceOverlay(this, activity()?.window).also { it.show() }
	}

	private fun hidePerformance() {
		performance?.hide()
		performance = null
	}

	private fun reattach() {
		if (attachment != null || !started || !isLaidOut || hostOf(windowName)?.started == true) return
		attach()
	}

	private fun attach() {
		hostOf(windowName)?.detach()
		inWindows.remove(this)
		inWindows.add(this)
		activity()?.let {
			GpuiHost.shows(it)
			PictureInPicture.shown.value = it.isInPictureInPictureMode
			Prompts.shownIn(windowName, it)
		}
		// Views created after Activity.onCreate never receive savedInstanceState.
		SavedState.app.restore(null)
		attachesAtLayout = false
		applied = 0
		reportedFocus = NO_NODE
		textSetting.update()
		mainLayoutDirty = true
		mainPlaceDirty = false
		otherRequestLayout = false
		palette = takePrewarmedPalette()
		val environment = environment()
		this.environment = environment
		keyboardPadded = environment.keyboard
		attachmentId = Bridge.nativeAttach(windowName, environment.pack(withStrings = true), framePeriodNanos())
		attachment = attachmentId
		Bridge.nativeSetFramesBuffer(attachmentId, framesBytes)
		Bridge.nativeSetResultsBuffer(attachmentId, resultsBytes)
		if (hasWindowFocus()) Bridge.nativeWindowActive(attachmentId, true)
		if (started) Bridge.nativeActivityStarted(attachmentId, true)
		if (resumed) Bridge.nativeActivityResumed(attachmentId, true)
	}

	override fun onDetachedFromWindow() {
		hidePerformance()
		viewTreeObserver.removeOnGlobalFocusChangeListener(focusMoves)
		viewTreeObserver.removeOnTouchModeChangeListener(touchModeChanges)
		viewTreeObserver.removeOnGlobalLayoutListener(layoutsInWindow)
		viewTreeObserver.removeOnPreDrawListener(animatedImages)
		viewTreeObserver.removeOnPreDrawListener(firstDraw)
		viewTreeObserver.removeOnDrawListener(placesInWindow)
		scaleWatch.close()
		timeoutsWatch.close()
		touchExplorationWatch.close()
		contrastWatch.close()
		dateWatch.close()
		// Detached views do not receive WindowInsetsAnimation.onEnd.
		keyboardMoving = null
		inWindows.remove(this)
		if (attachment != null) {
			detach()
			// Defer handoff until sibling views detaching in the same pass finish detaching.
			mainThread.post(::handOff)
		}
		// A view that another took the window from can still have added its callback since.
		backCallback.release()
		super.onDetachedFromWindow()
	}

	// Hidden windows stop drawing frames, so update animated image scheduling.
	override fun onWindowVisibilityChanged(visibility: Int) {
		super.onWindowVisibilityChanged(visibility)
		animatedImages.update()
	}

	override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
		super.onWindowFocusChanged(hasWindowFocus)
		if (attachment == null) return
		Bridge.nativeWindowActive(attachmentId, hasWindowFocus)
		if (!hasWindowFocus) keys.clear()
		// Below Android 13 there is no listener for accessibility timeout changes made in Settings.
		if (hasWindowFocus && Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) reportAndLayOut(force = true)
	}

	// An app-set OnApplyWindowInsetsListener bypasses onApplyWindowInsets, but not dispatchApplyWindowInsets.
	override fun dispatchApplyWindowInsets(insets: WindowInsets): WindowInsets {
		environmentDirty = true
		if (attachment != null) hideStrayKeyboard()
		return super.dispatchApplyWindowInsets(insets)
	}

	private fun watchTimeouts(): AutoCloseable {
		if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return AutoCloseable {}
		val listener = AccessibilityManager.AccessibilityServicesStateChangeListener { reportAndLayOut(force = true) }
		accessibilityManager.addAccessibilityServicesStateChangeListener(context.mainExecutor, listener)
		return AutoCloseable { accessibilityManager.removeAccessibilityServicesStateChangeListener(listener) }
	}

	private fun watchTouchExploration(): AutoCloseable {
		val listener = AccessibilityManager.TouchExplorationStateChangeListener { reportAndLayOut(force = true) }
		accessibilityManager.addTouchExplorationStateChangeListener(listener)
		return AutoCloseable { accessibilityManager.removeTouchExplorationStateChangeListener(listener) }
	}

	private fun watchContrast(): AutoCloseable {
		if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return AutoCloseable {}
		val listener = UiModeManager.ContrastChangeListener { reportAndLayOut(force = true) }
		uiModeManager.addContrastChangeListener(context.mainExecutor, listener)
		return AutoCloseable { uiModeManager.removeContrastChangeListener(listener) }
	}

	override fun onConfigurationChanged(newConfig: Configuration) {
		super.onConfigurationChanged(newConfig)
		prewarmedPalette = null
		textHighlightPaint.color = resolveTextHighlightColor()
		environmentDirty = true
		val reported = environment ?: return
		if (attachment == null) return
		val density = resources.displayMetrics.density
		val fontScale = newConfig.fontScale
		val locales = newConfig.locales.toLanguageTags()
		// Layout caches density, text views cache px sizes, and text/native views depend on locale,
		// so re-attach to rebuild the tree when any of these change.
		if (density != reported.density || fontScale != reported.fontScale || locales != reported.locales) {
			attachAgain()
		} else {
			palette = systemPalette(resources)
			reportAndLayOut(force = true)
		}
	}

	override fun onRtlPropertiesChanged(layoutDirection: Int) {
		super.onRtlPropertiesChanged(layoutDirection)
		if (attachment != null && rtl != (layoutDirection == LAYOUT_DIRECTION_RTL)) attachAgain()
	}

	private fun attachAgain() {
		detach()
		attachAtLayout()
	}

	private fun attachAtLayout() {
		attachesAtLayout = true
		requestLayout()
	}

	private fun reportEnvironment(): Boolean {
		val previous = this.environment
		val environment = environment()
		if (environment == previous) return false
		this.environment = environment
		val packed = environment.pack(withStrings = previous?.locales != environment.locales)
		return Bridge.nativeEnvironment(attachmentId, packed, framePeriodNanos())
	}

	private fun environment(): Environment {
		val configuration = resources.configuration
		val dark = configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
		val insets = rootWindowInsets
		getLocationInWindow(windowLocation)
		val window = rootView
		val x = windowLocation[0]
		val y = windowLocation[1]
		val windowWidth = window.width
		val windowHeight = window.height
		lastEnvWidth = width
		lastEnvHeight = height
		lastRootWidth = windowWidth
		lastRootHeight = windowHeight
		lastWindowX = x
		lastWindowY = y
		if (lastUiMode != Int.MIN_VALUE && configuration.uiMode != lastUiMode) palette = systemPalette(resources)
		lastUiMode = configuration.uiMode
		lastFontScale = configuration.fontScale
		lastDensity = resources.displayMetrics.density
		lastLayoutDirection = layoutDirection
		lastLocales = configuration.locales
		lastRootInsets = insets
		environmentDirty = false
		fun fromLeft(inset: Int) = (inset - x).coerceIn(0, width).toFloat()
		fun fromTop(inset: Int) = (inset - y).coerceIn(0, height).toFloat()
		fun fromRight(inset: Int) = (x + width - (windowWidth - inset)).coerceIn(0, width).toFloat()
		fun fromBottom(inset: Int) = (y + height - (windowHeight - inset)).coerceIn(0, height).toFloat()
		val rtl = layoutDirection == LAYOUT_DIRECTION_RTL
		val edges = FloatArray(Environment.EDGES)
		var edge = 0
		fun put(left: Int, top: Int, right: Int, bottom: Int) {
			edges[edge++] = fromTop(top)
			edges[edge++] = if (rtl) fromLeft(left) else fromRight(right)
			edges[edge++] = fromBottom(bottom)
			edges[edge++] = if (rtl) fromRight(right) else fromLeft(left)
		}
		fun put(inset: Insets) = put(inset.left, inset.top, inset.right, inset.bottom)
		@Suppress("DEPRECATION")
		when {
			insets == null -> repeat(Environment.EDGES / 4) { put(0, 0, 0, 0) }
			Build.VERSION.SDK_INT >= Build.VERSION_CODES.R -> {
				val covering = WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout()
				put(insets.getInsets(covering))
				put(insets.getInsets(WindowInsets.Type.statusBars()))
				put(insets.getInsets(WindowInsets.Type.navigationBars()))
				put(insets.getInsets(WindowInsets.Type.displayCutout()))
				put(insets.getInsets(WindowInsets.Type.systemGestures()))
				put(insets.getInsets(WindowInsets.Type.ime()))
				put(insets.getInsetsIgnoringVisibility(covering))
			}
			else -> {
				// Before Android 11, IME height is only exposed as the excess of systemWindowInsetBottom over stableInsetBottom.
				val bars = minOf(insets.systemWindowInsetBottom, insets.stableInsetBottom)
				val cutout = insets.displayCutout
				val cutoutLeft = cutout?.safeInsetLeft ?: 0
				val cutoutTop = cutout?.safeInsetTop ?: 0
				val cutoutRight = cutout?.safeInsetRight ?: 0
				val cutoutBottom = cutout?.safeInsetBottom ?: 0
				put(
					maxOf(insets.systemWindowInsetLeft, cutoutLeft),
					maxOf(insets.systemWindowInsetTop, cutoutTop),
					maxOf(insets.systemWindowInsetRight, cutoutRight),
					maxOf(bars, cutoutBottom),
				)
				put(0, insets.systemWindowInsetTop, 0, 0)
				put(insets.systemWindowInsetLeft, 0, insets.systemWindowInsetRight, bars)
				put(cutoutLeft, cutoutTop, cutoutRight, cutoutBottom)
				put(insets.systemGestureInsets)
				put(0, 0, 0, if (insets.systemWindowInsetBottom > bars) insets.systemWindowInsetBottom else 0)
				put(
					maxOf(insets.stableInsetLeft, cutoutLeft),
					maxOf(insets.stableInsetTop, cutoutTop),
					maxOf(insets.stableInsetRight, cutoutRight),
					maxOf(insets.stableInsetBottom, cutoutBottom),
				)
			}
		}
		val corners = FloatArray(4)
		if (insets != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
			fun radius(position: Int) = insets.getRoundedCorner(position)?.radius?.toFloat() ?: 0f
			val topLeft = radius(RoundedCorner.POSITION_TOP_LEFT)
			val topRight = radius(RoundedCorner.POSITION_TOP_RIGHT)
			val bottomRight = radius(RoundedCorner.POSITION_BOTTOM_RIGHT)
			val bottomLeft = radius(RoundedCorner.POSITION_BOTTOM_LEFT)
			corners[0] = if (rtl) topRight else topLeft
			corners[1] = if (rtl) topLeft else topRight
			corners[2] = if (rtl) bottomLeft else bottomRight
			corners[3] = if (rtl) bottomRight else bottomLeft
		}
		val locales = configuration.locales.toLanguageTags()
		val locale = configuration.locales[0]
		return Environment(
			width = width.toFloat(),
			height = height.toFloat(),
			density = resources.displayMetrics.density,
			fontScale = configuration.fontScale,
			durationScale = DurationScale.current(),
			interactiveTimeout = accessibilityManager.getRecommendedTimeoutMillis(0, AccessibilityManager.FLAG_CONTENT_CONTROLS),
			nonInteractiveTimeout = accessibilityManager.getRecommendedTimeoutMillis(0, AccessibilityManager.FLAG_CONTENT_TEXT),
			touchExploration = accessibilityManager.isTouchExplorationEnabled,
			edges = edges,
			cornerRadii = corners,
			dialogWidth = if (PREF_DIALOG_WIDTH == 0) 0f else resources.getDimension(PREF_DIALOG_WIDTH),
			dark = dark,
			rtl = rtl,
			is24HourFormat = DateFormat.is24HourFormat(context),
			contrast = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) uiModeManager.contrast else 0f,
			fontWeightAdjustment = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
				configuration.fontWeightAdjustment.takeIf { it != Configuration.FONT_WEIGHT_ADJUSTMENT_UNDEFINED } ?: 0
			} else {
				0
			},
			palette = palette,
			locales = locales,
			packedStrings = LocaleStrings.get(resources, locales, locale),
			firstDayOfWeek = WeekFields.of(locale).firstDayOfWeek.value,
			today = LocalDate.now().toEpochDay(),
		)
	}

	private fun fromWindowBottom(inset: Int): Float {
		getLocationInWindow(windowLocation)
		return (windowLocation[1] + height - (rootView.height - inset)).coerceIn(0, height).toFloat()
	}

	internal fun detach() {
		if (attachment == null) return
		attachment = null
		Prompts.shownIn(windowName, null)
		if (batchFramePosted) {
			Choreographer.getInstance().removeFrameCallback(applyPendingOnFrame)
			batchFramePosted = false
		}
		releasePendingBatches()
		AsyncTouch.clear(settlingToken)
		settlingTouches = 0
		settlingClicks = 0
		hasPendingFollowed = false
		// Flush end notifications for gestures and animations before nativeDetach tears down the host.
		backStart = null
		taps.settle()
		hover.end()
		holds.letGo()
		drags.finish()
		pinches.finish()
		drivenValues.finish()
		backGesture = null
		backSettle = null
		Bridge.nativeDetach(attachmentId)
		keys.clear()
		// Clear before removing views so detach-triggered unpresses do not write to removed nodes.
		viewStates.clear()
		waiting.forEach(MotionEvent::recycle)
		waiting.clear()
		while (exiting.size() > 0) endExit(exiting.keyAt(0))
		if (root != null) removeViewAt(0)
		overlays.clear()
		for (view in nodes) (view as? NativeSlotView)?.drop()
		nodes.clear()
		for (index in 0 until flatNodes.size) {
			val flat = flatNodes[index]
			if (flat is FlatImage) flat.renderer.onDetached()
			flat?.owner = null
		}
		flatNodes.clear()
		hidden.clear()
		containerPool.clear()
		textPool.clear()
		dirtyInBatch.clear()
		needsInvalidateInBatch = false
		overlaysFollowDirtyInBatch = false
		layingOutRow = NO_NODE
		dirtyLists.clear()
		layoutListsScratch.clear()
		reportedFrames.clear()
		reportedPlaces.clear()
		reportedSelections.clear()
		reportedTexts.clear()
		translations.clear()
		layoutLengths.clear()
		debugNames.clear()
		measuringAuto.clear()
		exits.clear()
		transitions.clear()
		drivenValues.clear()
		drags.clear()
		pinches.clear()
		taps.clear()
		hover.clear()
		rawPointers.clear()
		backHandlers.clear()
		backValues.clear()
		rowLists.clear()
		children.clear()
		keyedNativeViews.clear()
		parents.clear()
		tabOrder.clear()
		focusShownOtherwise.clear()
		spaceWidth = Float.NaN
		spaceHeight = Float.NaN
		mainLayoutDirty = true
		mainPlaceDirty = false
		otherRequestLayout = false
		lastEnvWidth = -1
		lastEnvHeight = -1
		lastRootWidth = -1
		lastRootHeight = -1
		lastWindowX = Int.MIN_VALUE
		lastWindowY = Int.MIN_VALUE
		lastUiMode = Int.MIN_VALUE
		lastFontScale = Float.NaN
		lastDensity = Float.NaN
		lastLayoutDirection = -1
		lastLocales = null
		lastRootInsets = null
		environmentDirty = true
		frameWaits = false
		drawnWaits = false
		root = null
		backCallback.release()
	}

	private fun submit(slot: Int, batch: ByteBuffer, len: Int) {
		if (attachment == null) {
			Bridge.nativeReleaseBatch(slot)
			return
		}
		if (pendingBatches.isEmpty() && canApplyNow()) {
			applyBatch(slot, batch, len, null)
			return
		}
		pendingBatches.addLast(PendingBatch(slot, batch, len))
		schedulePendingBatches()
	}

	private fun canApplyNow() = !holdsBatches() && !isInLayout && !applying && !placing && !drawing

	private fun schedulePendingBatches() {
		if (batchFramePosted || pendingBatches.isEmpty() || holdsBatches()) return
		batchFramePosted = true
		Choreographer.getInstance().postFrameCallback(applyPendingOnFrame)
	}

	private fun drainPendingBatches(frameTime: Long?) {
		if (attachment == null) {
			releasePendingBatches()
			return
		}
		if (!canApplyNow()) {
			schedulePendingBatches()
			return
		}
		while (attachment != null && pendingBatches.isNotEmpty() && canApplyNow()) {
			val batch = pendingBatches.removeFirst()
			applyBatch(batch.slot, batch.buffer, batch.len, frameTime)
		}
		if (pendingBatches.isNotEmpty()) {
			schedulePendingBatches()
		} else if (batchFramePosted) {
			Choreographer.getInstance().removeFrameCallback(applyPendingOnFrame)
			batchFramePosted = false
		}
	}

	private fun releasePendingBatches() {
		while (pendingBatches.isNotEmpty()) Bridge.nativeReleaseBatch(pendingBatches.removeFirst().slot)
	}

	private class PendingBatch(val slot: Int, val buffer: ByteBuffer, val len: Int)

	private fun holdsBatches() = settlingClicks > 0 || waiting.isNotEmpty()

	override fun dispatchTouchEvent(event: MotionEvent): Boolean {
		// UnsetPressedState is posted on lift and can run after a rapid next finger-down, clearing
		// pressed state and dropping its click; queue new touches until settling touches drain.
		val action = event.actionMasked
		val fingerDown = action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN
		if (waiting.isNotEmpty() || fingerDown && settlingTouches > 0) {
			waiting.addLast(MotionEvent.obtain(event))
			return true
		}
		return dispatch(event)
	}

	// Claim every touch while hosting an app so pointer tracking sees the full gesture to UP/CANCEL.
	private fun dispatch(event: MotionEvent): Boolean {
		if (root != null) {
			reportPointer(event)
			rawPointers.touch(event)
		}
		taps.follow(event)
		if (event.actionMasked == MotionEvent.ACTION_DOWN) overlays.wentDown(event.x, event.y)
		pinches.follow(event)
		holds.follow(event)
		val action = event.actionMasked
		val lifting = action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP
		val handled: Boolean
		var postedAsync = false
		var postedClick = false
		var postedSync = false
		if (lifting) {
			val prevUp = AsyncTouch.dispatchingUp
			val prevAsync = AsyncTouch.postedAsync
			val prevClick = AsyncTouch.postedClick
			val prevSync = AsyncTouch.postedSync
			AsyncTouch.dispatchingUp = true
			AsyncTouch.postedAsync = false
			AsyncTouch.postedClick = false
			AsyncTouch.postedSync = false
			try {
				handled = drags.watch(event) { super.dispatchTouchEvent(event) } || root != null
				postedAsync = AsyncTouch.postedAsync
				postedClick = AsyncTouch.postedClick
				postedSync = AsyncTouch.postedSync
			} finally {
				AsyncTouch.dispatchingUp = prevUp
				AsyncTouch.postedAsync = prevAsync
				AsyncTouch.postedClick = prevClick
				AsyncTouch.postedSync = prevSync
			}
		} else {
			handled = drags.watch(event) { super.dispatchTouchEvent(event) } || root != null
		}
		rawPointers.wentDown(event)
		if (lifting) {
			val pointerId = event.getPointerId(event.actionIndex)
			if (!postedAsync && !postedSync) {
				taps.clicked(pointerId)
			} else {
				// View.performClick / UnsetPressedState are posted on UP; wait for them to run on
				// the current tree before applying incoming batches or starting the next finger-down.
				val clicks = postedClick || (postedSync && clickPosted(this))
				val attached = attachment
				settlingTouches++
				if (clicks) settlingClicks++
				val settle = Runnable {
					if (attachment != attached) return@Runnable
					settlingTouches--
					if (clicks) settlingClicks--
					taps.clicked(pointerId)
					while (settlingTouches == 0) {
						val next = waiting.removeFirstOrNull() ?: break
						dispatch(next)
						next.recycle()
					}
					if (!holdsBatches()) drainPendingBatches(null)
				}
				if (postedSync) post(settle) else AsyncTouch.postSettling(settlingToken, settle)
			}
		}
		return handled
	}

	private fun clickPosted(view: View): Boolean {
		if (view.isPressed && view.hasOnClickListeners()) return true
		if (view !is ViewGroup) return false
		for (index in 0 until view.childCount) if (clickPosted(view.getChildAt(index))) return true
		return false
	}

	override fun dispatchHoverEvent(event: MotionEvent): Boolean {
		if (root != null) {
			hover.follow(event)
			rawPointers.hoverOrScroll(event)
		}
		return super.dispatchHoverEvent(event)
	}

	// A hover reaches dispatchHoverEvent through here too, so only a scroll is followed here.
	override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
		if (root != null && event.actionMasked == MotionEvent.ACTION_SCROLL) rawPointers.hoverOrScroll(event)
		return super.dispatchGenericMotionEvent(event)
	}

	private fun reportPointer(event: MotionEvent) {
		val phase = when (event.actionMasked) {
			MotionEvent.ACTION_DOWN -> {
				pointer = event.getPointerId(0)
				Wire.PointerPhase.DOWN
			}
			MotionEvent.ACTION_MOVE -> Wire.PointerPhase.MOVE
			MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
				if (event.getPointerId(event.actionIndex) != pointer) return
				Wire.PointerPhase.UP
			}
			MotionEvent.ACTION_CANCEL -> Wire.PointerPhase.CANCEL
			else -> return
		}
		val index = event.findPointerIndex(pointer)
		if (index < 0) return
		// ACTION_CANCEL is not transformed into view coordinates by Android; keep last known position.
		if (phase != Wire.PointerPhase.CANCEL) pointerAt.set(event.getX(index), event.getY(index))
		val lifted = phase == Wire.PointerPhase.UP || phase == Wire.PointerPhase.CANCEL
		if (lifted) pointer = MotionEvent.INVALID_POINTER_ID

		// Always deliver DOWN/UP/CANCEL even outside targets, for the elements that listen for them outside.
		val moved = phase == Wire.PointerPhase.MOVE
		val node = pointerTarget(pointerAt.x, pointerAt.y, moved)
		if (node == NO_NODE && moved) return
		val under = if (phase == Wire.PointerPhase.DOWN) nodesUnder(pointerAt.x, pointerAt.y) else NONE_UNDER
		val density = resources.displayMetrics.density
		Bridge.nativePointer(attachmentId, applied, node, phase, under, fromStart(pointerAt.x) / density, pointerAt.y / density)
	}

	// The nodes told of the pointer whose bounds (x, y) is in, whatever is over them.
	private fun nodesUnder(x: Float, y: Float): IntArray {
		val under = ArrayList<Int>()
		pointIn[0] = x
		pointIn[1] = y
		addNodesUnder(this, pointIn, under)
		return under.toIntArray()
	}

	private fun addNodesUnder(parent: ViewGroup, point: FloatArray, under: ArrayList<Int>) {
		val x = point[0]
		val y = point[1]
		for (index in 0 until parent.childCount) {
			val child = parent.getChildAt(index)
			if (isOn(parent, child, point)) {
				if (child is InteractiveView && child.pointerEvents >= Wire.PointerEvents.EDGES) under.add(child.node)
				if (child is ViewGroup) addNodesUnder(child, point, under)
			}
			point[0] = x
			point[1] = y
		}
	}

	private fun fromStart(x: Float) = if (rtl) width - x else x

	// Intercepting cancels child pressed state so drags/pinches do not also fire child clicks.
	override fun onInterceptTouchEvent(event: MotionEvent) = drags.taken || pinches.taken

	// Child claimed the gesture (e.g. scroll); cancel host pointer/drag/pinch tracking.
	override fun requestDisallowInterceptTouchEvent(disallowIntercept: Boolean) {
		super.requestDisallowInterceptTouchEvent(disallowIntercept)
		if (!disallowIntercept) return
		holds.letGo()
		drags.letGo()
		pinches.letGo()
		// A node that claims the touch keeps its mouse listeners and its raw pointers.
		if (!claiming) cancelPointer()
	}

	private fun cancelPointer() {
		rawPointers.cancel()
		if (pointer == MotionEvent.INVALID_POINTER_ID) return
		pointer = MotionEvent.INVALID_POINTER_ID
		val density = resources.displayMetrics.density
		val x = fromStart(pointerAt.x) / density
		Bridge.nativePointer(attachmentId, applied, NO_NODE, Wire.PointerPhase.CANCEL, NONE_UNDER, x, pointerAt.y / density)
	}

	private fun pointerTarget(x: Float, y: Float, moved: Boolean): Int {
		val least = if (moved) Wire.PointerEvents.ALL else Wire.PointerEvents.EDGES
		var node = NO_NODE
		forEachViewAt(x, y, { it is InteractiveView && it.pointerEvents >= least }) {
			if (it !is InteractiveView) return@forEachViewAt
			if (it.occludes) node = NO_NODE
			if (it.pointerEvents >= least) node = it.node
		}
		return node
	}

	// Visits the views that a touch at (x, y) goes through, from the outermost in. As Android's dispatch does, the walk
	// passes a view in which nothing takes the touch for one beneath it in which something does. A view that `wants` holds
	// for counts as one that takes it.
	private inline fun forEachViewAt(x: Float, y: Float, noinline wants: (View) -> Boolean, visit: (View) -> Unit) {
		pointIn[0] = x
		pointIn[1] = y
		var view: View? = this
		while (view is ViewGroup) {
			view = if (view === overlays) overlays.childAt(pointIn) else takerAt(view, pointIn, wants) ?: childAt(view, pointIn)
			if (view != null) visit(view)
		}
	}

	// The topmost child at `point` that takes the touch or that a view in it does, into whose coordinates `point` goes.
	private fun takerAt(parent: ViewGroup, point: FloatArray, wants: (View) -> Boolean): View? {
		val x = point[0]
		val y = point[1]
		for (index in parent.childCount - 1 downTo 0) {
			val child = parent.getChildAt(index)
			if (isOn(parent, child, point) && leadsToTaker(child, point, wants)) return child
			point[0] = x
			point[1] = y
		}
		val boxed = boxAt(parent, point) ?: return null
		if (leadsToTaker(boxed, point, wants)) return boxed
		point[0] = x
		point[1] = y
		return null
	}

	private fun leadsToTaker(view: View, point: FloatArray, wants: (View) -> Boolean): Boolean {
		if (takesTouch(view, point) || wants(view)) return true
		if (view !is ViewGroup) return false
		val x = point[0]
		val y = point[1]
		val taken = takerAt(view, point, wants) != null
		point[0] = x
		point[1] = y
		return taken
	}

	// Whether `view` itself keeps a touch at `point` from the views beneath it.
	private fun takesTouch(view: View, point: FloatArray): Boolean = when (view) {
		is PassesTouches, is ScrollNode, is ListView -> true
		// What a native view does with a touch is not known before it has it.
		is NativeSlotView -> true
		is TextNodeView -> view.takesTouchAt(point[0], point[1])
		else -> view.isClickable || view.isLongClickable
	} || view is InteractiveView && (view.occludes || rawPointers.claims(view.node))

	private val pointIn = FloatArray(2)
	private val inverse = Matrix()

	// The farthest any box has reached past its view, past which no view holds a box that reaches a point.
	private var touchReach = 0f

	// Mirrors Android hit-testing with TouchTargets fallback; mutates `point` into child coordinates.
	internal fun childAt(parent: ViewGroup, point: FloatArray): View? {
		val x = point[0]
		val y = point[1]
		for (index in parent.childCount - 1 downTo 0) {
			val child = parent.getChildAt(index)
			if (isOn(parent, child, point)) return child
			point[0] = x
			point[1] = y
		}
		return boxAt(parent, point)
	}

	// Whether `point` is on `child`, into whose coordinates it goes.
	private fun isOn(parent: ViewGroup, child: View, point: FloatArray): Boolean =
		child.visibility == VISIBLE && toChild(parent, child, point) &&
			point[0] >= 0 && point[0] < child.width && point[1] >= 0 && point[1] < child.height &&
			(child !is PassesTouches || child.takes(point[0], point[1]))

	// The child whose box, or a box in it, holds `point`, the nearest where several do, and none where `point` is on a
	// child that takes touches. `point` goes into the child's coordinates, at the nearest point of its bounds if the box
	// is its own, and as it is otherwise so that a walk on into the child finds the box.
	internal fun boxAt(parent: ViewGroup, point: FloatArray): View? {
		val x = point[0]
		val y = point[1]
		var nearest: View? = null
		var nearestDistance = Float.POSITIVE_INFINITY
		for (index in parent.childCount - 1 downTo 0) {
			val child = parent.getChildAt(index)
			if (child.visibility != VISIBLE) continue
			point[0] = x
			point[1] = y
			if (!toChild(parent, child, point)) continue
			if (point[0] >= 0 && point[0] < child.width && point[1] >= 0 && point[1] < child.height) {
				if (child is PassesTouches && !child.takes(point[0], point[1])) continue
				point[0] = x
				point[1] = y
				return null
			}
			val distance = reachOf(child, point)
			if (distance < nearestDistance && !isCoveredByDirectSibling(parent, child, x, y)) {
				nearest = child
				nearestDistance = distance
			}
		}
		point[0] = x
		point[1] = y
		if (nearest == null || !toChild(parent, nearest, point)) return null
		if (touchDistance(nearest, point).isFinite()) {
			point[0] = clamp(point[0], nearest.width)
			point[1] = clamp(point[1], nearest.height)
		}
		return nearest
	}

	private fun isCoveredByDirectSibling(parent: ViewGroup, child: View, x: Float, y: Float): Boolean {
		val childNode = (child as? NodeView)?.node ?: return false
		if (parents.indexOfKey(childNode) < 0) return false
		val anc = parents[childNode]
		val siblings = children[anc] ?: return false
		val parentNode = when (parent) {
			is NodeView -> parent.node
			is RowView -> parent.rowNode
			is ScrollContent -> (parent.parent as? ScrollNode)?.node ?: NO_NODE
			else -> NO_NODE
		}
		val ancWidth = if (anc == parentNode && parent is ScrollContent) {
			parent.width
		} else {
			frames.get(4 * anc + 2).toInt()
		}
		val ancLeft = child.left - leftOf(childNode, ancWidth)
		val ancTop = child.top - frames.get(4 * childNode + 1).toInt()
		val px = x + parent.scrollX
		val py = y + parent.scrollY
		for (sib in siblings) {
			if (sib == childNode || nodes[sib] != null || flatNodes.getOrNull(sib)?.hidden == true) continue
			val sibLeft = ancLeft + leftOf(sib, ancWidth)
			val sibTop = ancTop + frames.get(4 * sib + 1).toInt()
			val sibWidth = frames.get(4 * sib + 2).toInt()
			val sibHeight = frames.get(4 * sib + 3).toInt()
			if (px >= sibLeft && px < sibLeft + sibWidth && py >= sibTop && py < sibTop + sibHeight) {
				return true
			}
		}
		return false
	}

	// How far `point` is from the view whose box holds it, of `view` and the views in it that boxes reach out of.
	private fun reachOf(view: View, point: FloatArray): Float {
		val own = touchDistance(view, point)
		if (own.isFinite() || !view.letsBoxesOut || beyond(view, point) > touchReach) return own
		view as ViewGroup
		val x = point[0]
		val y = point[1]
		var nearest = Float.POSITIVE_INFINITY
		for (index in 0 until view.childCount) {
			val child = view.getChildAt(index)
			if (child.visibility == VISIBLE && toChild(view, child, point)) nearest = minOf(nearest, reachOf(child, point))
			point[0] = x
			point[1] = y
		}
		return nearest
	}

	// Maps `point` from `ancestor`'s coordinates into `view`'s; false if `view` is not in `ancestor`.
	internal fun toDescendant(ancestor: ViewGroup, view: View, point: FloatArray): Boolean {
		val parent = view.parent as? ViewGroup ?: return false
		if (parent !== ancestor && !toDescendant(ancestor, parent, point)) return false
		return toChild(parent, view, point)
	}

	// Returns false when the child's transform matrix is singular (e.g. zero scale).
	internal fun toChild(parent: ViewGroup, child: View, point: FloatArray): Boolean {
		point[0] += parent.scrollX - child.left
		point[1] += parent.scrollY - child.top
		if (child.matrix.isIdentity) return true
		if (!child.matrix.invert(inverse)) return false
		inverse.mapPoints(point)
		return true
	}

	// A box can reach past the views around it, so each of them up to this one passes on the touches in it that no view
	// in it takes.
	private fun delegateTouches(parent: ViewGroup) {
		var view: ViewParent? = parent
		while (view is ViewGroup && view !== this && view.touchDelegate !is TouchTargets) {
			view.touchDelegate = TouchTargets(view, this)
			view = view.parent
		}
	}

	internal fun outsideClick(node: Int) = taps.clickOutside(node)

	internal fun scrolled() = overlays.follow()

	// Safe area above the keyboard, with x measured from the start edge (RTL-aware).
	internal fun anchorArea(out: RectF) = with(environment!!) {
		out.set(left, top, width - right, height - max(bottom, keyboardPadded))
	}

	internal fun backHandlersChanged() {
		backCallback.update(backNode() != null)
		backStart?.let { if (!handlesBack(it)) backStart = null }
		backGesture?.let { if (!handlesBack(it.node)) drivenValues.cancelBack(it.value) }
		val settle = backSettle ?: return
		if (handlesBack(settle.node)) return
		backSettle = null
		drivenValues.cancelBack(settle.value)
	}

	internal var probingIncludeNotImportant = false
		private set

	private val a11yProbe = ArrayList<View>(2)

	// Android keeps FLAG_SERVICE_REQUESTS_INCLUDE_NOT_IMPORTANT_VIEWS internal on View.AttachInfo;
	// `overlays` is always a visible, unimportant child of GpuiView, so ViewGroup.addChildrenForAccessibility
	// adds it directly iff the current accessibility query includes unimportant views.
	internal fun includesNotImportantViews(): Boolean {
		if (probingIncludeNotImportant || !isAttachedToWindow) return false
		a11yProbe.clear()
		probingIncludeNotImportant = true
		try {
			super.addChildrenForAccessibility(a11yProbe)
			for (index in 0 until a11yProbe.size) {
				if (a11yProbe[index] === overlays) return true
			}
			return false
		} finally {
			probingIncludeNotImportant = false
			a11yProbe.clear()
		}
	}

	// Hide views beneath the topmost modal overlay from accessibility, and those beneath the topmost overlay that
	// traps focus from keyboard focus traversal.
	override fun addChildrenForAccessibility(outChildren: ArrayList<View>) {
		val from = outChildren.size
		super.addChildrenForAccessibility(outChildren)
		overlays.dropBeneathModal(outChildren, from)
	}

	override fun addFocusables(views: ArrayList<View>, direction: Int, focusableMode: Int) {
		val from = views.size
		super.addFocusables(views, direction, focusableMode)
		overlays.dropBeneathTrap(views, from)
		tabOrder.arrange(views, from, direction)
	}

	// Respect custom tabOrder and focus traps when Android searches for initial focus.
	override fun onRequestFocusInDescendants(direction: Int, previouslyFocusedRect: Rect?): Boolean {
		val forward = direction and FOCUS_FORWARD != 0
		val views = ArrayList<View>()
		addFocusables(views, if (forward) FOCUS_FORWARD else FOCUS_BACKWARD, FOCUSABLES_ALL)
		if (!forward) views.reverse()
		return views.any { it.requestFocus(direction, previouslyFocusedRect) }
	}

	// Key/accessibility clicks fire synchronously during dispatch, unlike touch clicks which are posted.
	override fun dispatchKeyEvent(event: KeyEvent): Boolean = (attachment != null && keys.offer(event)) ||
		clicking(Wire.ClickSource.KEYBOARD) { super.dispatchKeyEvent(event) }.also { releaseLongPressOnly(event) }

	// View lets go of a confirm key only on a clickable view, so one that only long-presses would stay pressed and long-press after a tap.
	private fun releaseLongPressOnly(event: KeyEvent) {
		if (event.action != KeyEvent.ACTION_UP || event.keyCode !in CONFIRM_KEYS) return
		val view = findFocus() ?: return
		if (view.isPressed && view.isLongClickable && !view.isClickable) {
			view.isPressed = false
			view.cancelLongPress()
		}
	}

	private inline fun clicking(source: Int, dispatch: () -> Boolean): Boolean {
		val before = clickSource
		clickSource = source
		try {
			return dispatch()
		} finally {
			clickSource = before
		}
	}

	internal fun accessibilityAction(dispatch: () -> Boolean): Boolean = clicking(Wire.ClickSource.ACCESSIBILITY, dispatch)

	internal fun rangeAction(node: Int, action: Int, value: Float) =
		Bridge.nativeAccessibilityAction(attachmentId, applied, node, action, value)

	internal fun dismissAction(node: Int) =
		Bridge.nativeAccessibilityAction(attachmentId, applied, node, Wire.AccessibilityAction.DISMISS, 0f)

	internal fun customAction(node: Int, index: Int, label: String) =
		Bridge.nativeCustomAction(attachmentId, applied, node, index, label)

	private inline fun <T> traced(name: String, block: () -> T): T {
		Trace.beginSection(name)
		try {
			return block()
		} finally {
			Trace.endSection()
		}
	}

	private fun applyBatch(slot: Int, batch: ByteBuffer, len: Int, frameTime: Long?) {
		val performance = performance
		val started = if (performance != null) System.nanoTime() else 0L
		traced("gpui:apply") { apply(slot, batch, len, frameTime) }
		performance?.applied(System.nanoTime() - started)
	}

	private fun apply(slot: Int, buffer: ByteBuffer, len: Int, frameTime: Long?) {
		var released = false
		try {
			buffer.order(ByteOrder.LITTLE_ENDIAN)
			buffer.limit(len)
			buffer.position(ATTACHMENT_AT) // Skip wire version (verified in load()).
			if (buffer.getInt() != attachment) return
			val seq = buffer.getInt()

			hasPendingFollowed = traced("gpui:decode") { Bridge.nativeApply(attachmentId, slot, len) }
			// Block descendant focus during mutations so removing/blurring the focused view does not
			// cause Android to auto-focus an arbitrary sibling before an explicit Focus op runs.
			applying = true
			val focusability = descendantFocusability
			descendantFocusability = FOCUS_BLOCK_DESCENDANTS
			var focus = NO_NODE
			var commandsFocus = false
			var hidesKeyboard = false
			var asksFrame = false
			var asksDrawn = false
			var attachesAgain = false
			var mainDirty = false
			needsInvalidateInBatch = false
			overlaysFollowDirtyInBatch = false
			while (buffer.hasRemaining()) {
				val op = buffer.get().toInt()
				val node = buffer.getInt()
				when (op) {
					Wire.OpCode.CREATE -> create(node, buffer.get().toInt())
					Wire.OpCode.DELETE -> delete(node)
					Wire.OpCode.SET_PROPS -> setProps(node, buffer)
					Wire.OpCode.ENTER -> {
						keepView(node)
						props.node = node
						props.enter(Wire.readAnimatedValues(buffer))
					}
					Wire.OpCode.SET_CHILDREN -> {
						setChildren(node, buffer)
						dirtyInBatch.put(node, true)
					}
					Wire.OpCode.SET_ROOT -> {
						keepView(node)
						// Root sits at index 0 beneath the overlays container.
						if (root != null) removeViewAt(0)
						addView(nodes[node], 0)
						root = node
						mainDirty = true
					}
					Wire.OpCode.SHOW_OVERLAY -> (nodes[node] as OverlayView).declaredIn = this
					Wire.OpCode.FOCUS -> {
						focus = node
						commandsFocus = true
					}
					Wire.OpCode.BLUR -> {
						nodes[node]!!.findFocus()?.clearFocus()
						commandsFocus = true
					}
					Wire.OpCode.FINISH_ACTIVITY -> activity()?.finish()
					Wire.OpCode.HIDE_KEYBOARD -> hidesKeyboard = true
					Wire.OpCode.ANNOUNCE -> announcements.add(Wire.readString(buffer))
					Wire.OpCode.ATTACH_AGAIN -> attachesAgain = true
					Wire.OpCode.REQUEST_FRAME -> asksFrame = true
					Wire.OpCode.REQUEST_DRAWN -> asksDrawn = true
					Wire.OpCode.SET_SYSTEM_BAR_ICONS -> setSystemBarIcons(activity()?.window, buffer)
					Wire.OpCode.SCROLL_TO, Wire.OpCode.ANIMATE_SCROLL_TO -> {
						val density = resources.displayMetrics.density
						val x = buffer.getFloat() * density
						val y = buffer.getFloat() * density
						val timing = if (op == Wire.OpCode.ANIMATE_SCROLL_TO) Wire.readTiming(buffer) else null
						val view = nodes[node] as ScrollNode
						view.target = ScrollTarget(x, y, timing)
						view.reveal = null
						dirtyInBatch.put(node, true)
					}
					Wire.OpCode.SCROLL_TO_NODE -> {
						(nodes[node] as ScrollNode).reveal = Reveal(buffer.getInt(), buffer.get().toInt(), buffer.get().toInt())
						dirtyInBatch.put(node, true)
					}
					Wire.OpCode.LIST_SPLICE -> {
						val version = buffer.getInt()
						val start = buffer.getInt()
						val removed = buffer.getInt()
						val list = nodes[node] as ListView
						list.splice(version, start, removed, buffer.getInt())
						markListNeedsLayout(list)
					}
					Wire.OpCode.LIST_ROWS -> {
						val list = nodes[node] as ListView
						val start = buffer.getInt()
						val count = buffer.getInt()
						for (offset in 0 until count) {
							val row = buffer.getInt()
							rowLists.put(row, list)
							list.giveRow(start + offset, row)
						}
						if (count > 0) markListNeedsLayout(list)
					}
					Wire.OpCode.LIST_SCROLL_TO, Wire.OpCode.LIST_ANIMATE_SCROLL_TO -> {
						val version = buffer.getInt()
						val row = buffer.getInt()
						val animated = op == Wire.OpCode.LIST_ANIMATE_SCROLL_TO
						val list = nodes[node] as ListView
						list.scrollTo(version, row, buffer.getFloat(), animated)
						markListNeedsLayout(list)
					}
					Wire.OpCode.LIST_SCROLL_TO_START -> {
						val list = nodes[node] as ListView
						list.scrollToStart(buffer.getInt())
						markListNeedsLayout(list)
					}
					Wire.OpCode.LIST_PAUSE_FOLLOWING -> {
						val list = nodes[node] as ListView
						list.pauseFollowing(buffer.getInt())
						markListNeedsLayout(list)
					}
					Wire.OpCode.LIST_SCROLL_BY -> {
						val list = nodes[node] as ListView
						list.jump(buffer.getFloat())
						markListNeedsLayout(list)
					}
					Wire.OpCode.LIST_WANTED -> (nodes[node] as ListView).want(buffer.getInt(), buffer.getInt())
					Wire.OpCode.LIST_REVEAL, Wire.OpCode.LIST_ANIMATE_REVEAL -> {
						val version = buffer.getInt()
						val row = buffer.getInt()
						val animated = op == Wire.OpCode.LIST_ANIMATE_REVEAL
						val list = nodes[node] as ListView
						list.reveal(version, row, buffer.get().toInt(), animated)
						markListNeedsLayout(list)
					}
					Wire.OpCode.LIST_REFRESHED -> (nodes[node] as ListView).refresh.refreshed()
					Wire.OpCode.LIST_MOVE -> {
						val version = buffer.getInt()
						val from = buffer.getInt()
						val list = nodes[node] as ListView
						list.move(version, from, buffer.getInt())
						markListNeedsLayout(list)
					}
					Wire.OpCode.SET_TEXT -> {
						val base = buffer.getInt()
						val forced = buffer.get().toInt() != 0
						val text = Wire.readString(buffer)
						val selection = Wire.readTextRange(buffer)
						(nodes[node] as TextInputView).set(base, forced, text, selection)
						dirtyInBatch.put(node, true)
					}
					// The id of a value op is the value's.
					Wire.OpCode.CREATE_VALUE -> drivenValues.create(node, buffer)
					Wire.OpCode.DELETE_VALUE -> drivenValues.delete(node)
					Wire.OpCode.SET_VALUE -> drivenValues.set(node, buffer.getFloat())
					Wire.OpCode.OBSERVE_VALUE -> drivenValues.observe(node, buffer.get().toInt() != 0)
					Wire.OpCode.ANIMATE_VALUE -> {
						val token = buffer.getInt()
						val target = buffer.getFloat()
						drivenValues.animate(node, token, target, Wire.readTiming(buffer))
					}
					else -> throw IllegalArgumentException("unknown op $op")
				}
			}
			if (keyedNativeViews.isNotEmpty()) dropUntakenNativeViews()
			showFrameLengths()
			for (index in 0 until shownInBatch.size()) {
				val node = shownInBatch.keyAt(index)
				if (layoutLengths[node]?.layOutAll(node) == true) dirtyInBatch.put(node, true)
			}
			shownInBatch.clear()
			val overlaysChanged = overlays.update()
			if (overlaysChanged || overlaysFollowDirtyInBatch) {
				overlaysFollowDirtyInBatch = false
				overlays.follow()
				overlays.invalidate()
			}
			if (focus != NO_NODE && !isShownHere(nodes[focus]!!)) {
				findFocus()?.clearFocus()
				focus = NO_NODE
			}
			if (focus != NO_NODE) {
				descendantFocusability = focusability
				val view = nodes[focus]!!
				// Touch mode refuses it to all but a text input and an overlay, and what is beneath the overlay is not to keep it.
				if (!view.requestFocus()) trapAround(view)?.takeUnless(View::hasFocus)?.requestFocus()
				descendantFocusability = FOCUS_BLOCK_DESCENDANTS
			}
			for (input in disabledOnceFocusMoves) input.disabled(true)
			disabledOnceFocusMoves.clear()
			descendantFocusability = focusability
			if (hidesKeyboard) {
				(findFocus() as? TextInputView)?.keyboardWanted = false
				hideKeyboard()
			} else if (commandsFocus || keyboardStale) {
				keyboardFollowsFocus()
			}
			keyboardStale = false
			// Announce once the batch shows what it announces. No replacement tells what no view shows.
			@Suppress("DEPRECATION")
			for (text in announcements) announceForAccessibility(text)
			announcements.clear()
			applying = false
			var requestMain = mainDirty
			var listsDirty = false
			for (index in 0 until dirtyInBatch.size()) {
				val dirtyNode = dirtyInBatch.keyAt(index)
				if (dirtyNode >= nodes.size) continue
				val row = rowOf(dirtyNode)
				if (row == NO_NODE) {
					requestMain = true
				} else {
					val list = rowLists[row]
					if (list == null) {
						requestMain = true
					} else if (list.markRowDirty(row)) {
						if (list !in dirtyLists) dirtyLists.add(list)
						listsDirty = true
					}
				}
			}
			dirtyInBatch.clear()
			val invalidateNow = needsInvalidateInBatch
			needsInvalidateInBatch = false
			ensureFramesCapacity(4 * nodes.size)
			if (requestMain) {
				requestMainLayout()
			} else if (listsDirty || dirtyLists.isNotEmpty()) {
				for (index in 0 until dirtyLists.size) dirtyLists[index].requestLayout()
			} else if (invalidateNow) {
				invalidate()
			}
			applied = seq
			Bridge.nativeApplied(attachmentId, seq, slot)
			released = true
			if (asksFrame) frameAsked(frameTime)
			if (asksDrawn) drawnAsked(frameTime)
			for (report in reportedInBatch) report()
			reportedInBatch.clear()
			reportFocus(always = commandsFocus)
			backHandlersChanged()
			drivenValues.wake()
			if (attachesAgain) attachAgain()
		} finally {
			if (!released) Bridge.nativeReleaseBatch(slot)
		}
	}

	private fun ensureFramesCapacity(needed: Int) {
		if (frames.capacity() >= needed) return
		val grownBytes = ByteBuffer.allocateDirect(maxOf(needed * 2, INITIAL_FRAMES_FLOATS) * Float.SIZE_BYTES)
			.order(ByteOrder.nativeOrder())
		val grown = grownBytes.asFloatBuffer()
		val oldCount = frames.capacity()
		frames.limit(oldCount)
		frames.position(0)
		grown.put(frames)
		grown.clear()
		framesBytes = grownBytes
		frames = grown
		Bridge.nativeSetFramesBuffer(attachmentId, framesBytes)
	}

	private fun frameAsked(frameTime: Long?) {
		when {
			!started -> frameWaits = true
			frameTime != null -> Bridge.nativeFrame(attachmentId, frameTime)
			else -> tellNextFrame()
		}
	}

	private fun tellNextFrame() {
		val asked = attachment
		Choreographer.getInstance().postFrameCallback { if (attachment == asked) Bridge.nativeFrame(attachmentId, it) }
	}

	private fun drawnAsked(frameTime: Long?) {
		when {
			!started -> drawnWaits = true
			frameTime != null -> tellOnceDrawn()
			else -> tellNextDrawn()
		}
	}

	private fun tellNextDrawn() {
		val asked = attachment
		Choreographer.getInstance().postFrameCallback { if (attachment == asked) tellOnceDrawn() }
	}

	// Choreographer lays out and draws in the same message as its frame callbacks, after them, so what is put
	// at the front of the queue in one runs directly after the draw.
	private fun tellOnceDrawn() {
		val asked = attachment
		mainThread.postAtFrontOfQueue { if (attachment == asked) Bridge.nativeDrawn(attachmentId) }
	}

	private fun backNode(): Int? {
		var handler: Int? = null
		var last = 0
		for (index in 0 until backHandlers.size()) {
			val node = backHandlers.keyAt(index)
			val order = backHandlers.valueAt(index)
			val view = nodes[node]!!
			if ((handler == null || Integer.compareUnsigned(order, last) > 0) && takesBack(view)) {
				handler = node
				last = order
			}
		}
		return handler
	}

	private fun takesBack(view: View) = isShownHere(view) && !overlays.isBeneathModal(view)

	private fun handlesBack(node: Int) = backHandlers.indexOfKey(node) >= 0 && takesBack(nodes[node]!!)

	internal fun backStarted() {
		backStart = backNode()
	}

	internal fun backProgressed(fromRight: Boolean, progress: Float) {
		val side = if (fromRight != rtl) -1f else 1f
		val gesture = backGesture ?: startBackGesture(side) ?: return
		drivenValues.backTo(gesture.value, progress * gesture.side)
	}

	private fun startBackGesture(side: Float): BackGesture? {
		val node = backStart ?: return null
		backStart = null
		val index = backValues.indexOfKey(node)
		if (index < 0) return null
		val value = backValues.valueAt(index)
		if (!drivenValues.startBack(value)) return null
		return BackGesture(node, value, side).also { backGesture = it }
	}

	internal fun back(gesture: Boolean): Boolean {
		backStart = null
		backGesture?.let { moving ->
			backGesture = null
			// Set before endBack because the callback runs synchronously when animations are disabled.
			backSettle = moving
			val held = drivenValues.endBack(moving.value, moving.side) {
				if (backSettle === moving) backSettle = null
				Bridge.nativeBack(attachmentId, applied, moving.node, gesture = true, settled = true)
			}
			if (!held) backSettle = null
			return true
		}
		val node = backNode() ?: return false
		Bridge.nativeBack(attachmentId, applied, node, gesture, settled = false)
		return true
	}

	internal fun backCancelled() {
		backStart = null
		val gesture = backGesture ?: return
		backGesture = null
		drivenValues.endBack(gesture.value, 0f, null)
	}

	private class BackGesture(val node: Int, val value: Int, val side: Float)

	/**
	 * Dispatches a back press to the active Rust back handler if one is visible, returning `true` if
	 * handled.
	 *
	 * In a `ComponentActivity`, this view adds its own `OnBackPressedCallback` to the Activity's
	 * `OnBackPressedDispatcher`, which orders it among the app's other callbacks. In another Activity,
	 * call this from `Activity.onBackPressed()` on Android 12 and lower (falling through to `super`
	 * only when this returns `false`); on Android 13+, this view registers its own
	 * `OnBackInvokedCallback` when `android:enableOnBackInvokedCallback="true"` is set in the manifest.
	 */
	fun onBackPressed(): Boolean = back(gesture = false)

	/**
	 * Notifies the app that its Activity entered (`shown == true`) or exited picture-in-picture mode.
	 * Custom Activities supporting picture-in-picture should forward `Activity.onPictureInPictureModeChanged` here.
	 */
	fun onPictureInPictureModeChanged(shown: Boolean) {
		PictureInPicture.shown.value = shown
	}

	/**
	 * Enters picture-in-picture mode when the user leaves the app if Rust requested auto-PiP.
	 *
	 * Custom Activities supporting picture-in-picture should forward `Activity.onUserLeaveHint` here
	 * for Android 11 and lower; on Android 12+, the system enters PiP automatically and this is a no-op.
	 */
	fun onUserLeaveHint() {
		if (attachment != null) activity()?.let(PictureInPicture::onUserLeaveHint)
	}

	private fun activityStarted(started: Boolean) {
		drivenValues.started = started
		if (attachment != null) Bridge.nativeActivityStarted(attachmentId, started)
		if (started && frameWaits) {
			frameWaits = false
			tellNextFrame()
		}
		if (started && drawnWaits) {
			drawnWaits = false
			tellNextDrawn()
		}
	}

	private fun activityResumed(resumed: Boolean) {
		if (attachment != null) Bridge.nativeActivityResumed(attachmentId, resumed)
	}

	private fun activity(): Activity? {
		var context = context
		while (context !is Activity && context is ContextWrapper) context = context.baseContext
		return context as? Activity
	}

	private fun trapAround(view: View): OverlayView? =
		generateSequence(view.parent) { it.parent }.firstNotNullOfOrNull { (it as? OverlayView)?.takeIf(OverlayView::trapsFocus) }

	private fun keyboardFollowsFocus() {
		val input = (findFocus() as? TextInputView)?.takeIf { it.onCheckIsTextEditor() }
		if (input != null) {
			input.showKeyboard()
		} else if (!editorFocused()) {
			hideKeyboard()
		}
	}

	private fun editorFocused() = rootView.findFocus()?.onCheckIsTextEditor() == true

	private fun hideKeyboard() {
		context.getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(windowToken, 0)
	}

	// Android restores the IME when a window regains focus if it was open previously, even if focus
	// has already moved off the text input.
	private fun hideStrayKeyboard() {
		if (hasWindowFocus() && !editorFocused() &&
			ViewCompat.getRootWindowInsets(this)?.isVisible(WindowInsetsCompat.Type.ime()) == true
		) {
			hideKeyboard()
		}
	}

	private fun reportFocus(always: Boolean) {
		var view: View? = findFocus()
		while (view != null && view !is NodeView) view = view.parent as? View
		val node = (view as? NodeView)?.node ?: NO_NODE
		val lost = refocused && !always && reportedFocus != NO_NODE
		refocused = false
		if (!always && node == reportedFocus) return
		reportedFocus = node
		if (lost) Bridge.nativeFocusChanged(attachmentId, applied, NO_NODE, false)
		if (!lost || node != NO_NODE) {
			Bridge.nativeFocusChanged(attachmentId, applied, node, node == NO_NODE && rootView.findFocus() != null)
		}
	}

	private fun highlightFocus() {
		val view = findFocus()?.takeIf {
			USES_FOCUS_HIGHLIGHT && !isInTouchMode && it is NodeView && !focusShownOtherwise[it.node] &&
				(it.foreground == null || it.foreground === focusHighlight)
		}
		val over = focusHighlight?.callback as? View
		if (over === view) return
		withoutVisualLayout {
			over?.foreground = null
			focusHighlight = view?.let {
				markApplied(it, AppliedProps.FOREGROUND)
				FocusHighlight(context).also { highlight -> it.foreground = highlight }
			}
		}
	}

	// Android allows requestFocus() inside an INVISIBLE/GONE ancestor; check ancestor visibility
	// explicitly so hidden nodes cannot take focus (detached list rows look up their owning ListView).
	private fun isShownHere(view: View): Boolean {
		var shown = view
		while (shown !== this) {
			if (shown.visibility != VISIBLE) return false
			shown = containerOf(shown) ?: return false
		}
		return true
	}

	/**
	 * Returns the view of the native view element that the app gave [key] with Rust `NativeView::key`,
	 * or `null` while this view shows no such element. Call on the main thread.
	 */
	fun findNativeView(key: String): View? = keptNativeView(key)?.getChildAt(0)

	internal fun keptNativeView(key: String): NativeSlotView? =
		if (key.isEmpty()) null else keyedNativeViews[key]?.takeIf { it.key == key }

	internal fun keepNativeView(slot: NativeSlotView) {
		keyedNativeViews[slot.key] = slot
	}

	// A view that no slot took in the batch goes with the slot that was deleted.
	private fun dropUntakenNativeViews() {
		keyedNativeViews.entries.removeAll { (key, slot) ->
			val deleted = nodes.getOrNull(slot.node) !== slot
			if (deleted) slot.drop()
			deleted || slot.key != key
		}
	}

	internal fun rowReleased(row: Int) {
		rowLists.delete(row)
		if (!applying) backHandlersChanged()
	}

	private fun containerOf(view: View): View? {
		(view.parent as? View)?.let { return it }
		// RecyclerView keeps the slots it caches or prefetches out of the list, with their rows still in them.
		if (view is RowView) return view.list
		var node = (view as NodeView).node
		while (parents.indexOfKey(node) >= 0) {
			node = parents[node]
			nodes[node]?.let { return it }
		}
		return rowLists[node]
	}

	private fun delete(node: Int) {
		children[node] = null
		parents.delete(node)
		rowLists.delete(node)
		debugNames.remove(node)
		hidden.clear(node)
		dirtyInBatch.delete(node)
		reportedFrames.remove(node)
		reportedPlaces.remove(node)
		reportedSelections.remove(node)
		reportedTexts.remove(node)
		measuringAuto.remove(node)
		val flat = flatNodes[node]
		if (flat != null) {
			flatNodes[node] = null
			val owner = flat.owner
			if (owner != null && isInExit(owner)) {
				(flat as? FlatImage)?.renderer?.stopLoading()
			} else {
				(flat as? FlatImage)?.renderer?.onDetached()
				flat.owner = null
				owner?.invalidateFlat()
			}
		}
		val view = nodes[node] ?: run {
			translations.remove(node)
			transitions.forget(node)
			return layoutLengths.remove(node)
		}
		val exit = exits[node]
		if (view is OverlayView) {
			val declaredIn = view.declaredIn as? NodeView
			if (exit != null && view.parent === overlays && declaredIn != null && nodes[declaredIn.node] === declaredIn) {
				overlays.startViewTransition(view)
				leaving.add(view)
			}
			overlays.remove(view)
		}
		val runsExit = leaving.remove(view)
		if (!runsExit && !isInExit(view)) {
			if (view is NativeSlotView && view.key.isEmpty()) view.drop()
			(view as? ParentView)?.content?.let { content ->
				content.clearFlat()
				content.removeAllViews()
				endExitsIn(content)
			}
		}
		// Clear before detachment can fire drawableStateChanged and unpress a freed node.
		(view.background as? Box)?.onState = null
		// Exiting views stay attached via view transition, so manually release any pressed driven values.
		viewStates[node]?.let { if (it.isPressed) drivenValues.press(it.values, false) }
		viewStates.remove(node)
		nodes[node] = null
		layoutLengths.remove(node)
		drivenValues.forget(node)
		(view as? ListView)?.refresh?.values = IntArray(0)
		drags.forget(node)
		pinches.declare(node, null)
		taps.forget(node)
		hover.forget(node)
		rawPointers.declare(node, Wire.RawPointer.OFF)
		backHandlers.delete(node)
		inlineAt.delete(node)
		backValues.delete(node)
		tabOrder.forget(node)
		focusShownOtherwise.delete(node)
		rippleColors.delete(node)
		unboundedRipples.delete(node)
		exits.remove(node)
		if (runsExit) {
			exit(node, view, exit!!)
		} else {
			translations.remove(node)
			transitions.forget(node)
			if (!isInExit(view) && view.parent == null) poolView(view)
		}
	}

	private fun poolView(view: View) {
		if (view.foreground === focusHighlight) {
			focusHighlight = null
			withoutVisualLayout { view.foreground = null }
		}
		if (view.isPressed) view.isPressed = false
		if (view.isHovered) view.isHovered = false
		if (view.touchDelegate != null) view.touchDelegate = null
		view.resetPivot()
		(view as NodeView).placed = false
		when {
			// What a decorator set on a view stays, so a view that had one is not given to another node.
			view.getTag(R.id.gpui_view_decorators) != null -> Unit
			view is ContainerView && view::class.java === ContainerView::class.java && view.childCount == 0 &&
				containerPool.size < VIEW_POOL_CAPACITY -> {
				view.clearFlat()
				containerPool.add(view)
			}
			view is TextNodeView && textPool.size < VIEW_POOL_CAPACITY -> {
				view.clearForPool()
				textPool.add(view)
			}
		}
	}

	private fun exit(node: Int, view: View, to: List<AnimatedValue>) {
		val id = exitId()
		exiting.put(id, view)
		translations[node]?.let { translations.put(id, it) }
		translations.remove(node)
		// Drop layout transitions since exiting views are no longer laid out.
		transitions.rename(node, id) { !laysOut(it, view) }
		still(view)
		props.node = id
		props.leave(to)
		if (!transitions.isMoving(id)) endExit(id)
	}

	private fun exitId() = if (exiting.size() == 0) -1 else exiting.keyAt(0) - 1

	// Keeps a spliced-out list row intact during its fade-out so later Delete ops do not strip it.
	internal fun keepRemovedRow(row: View) {
		exiting.put(exitId(), row)
		still(row)
	}

	internal fun endRemovedRow(row: View) {
		val index = exiting.indexOfValue(row)
		if (index >= 0) endExit(exiting.keyAt(index))
	}

	private fun endExit(id: Int) {
		val view = exiting[id]
		exiting.remove(id)
		translations.remove(id)
		layoutLengths.remove(id)
		transitions.forget(id)
		(view as? ChildrenView)?.clearFlat()
		(view.parent as ViewGroup?)?.endViewTransition(view)
	}

	private fun endExitsIn(container: ViewGroup) {
		for (index in exiting.size() - 1 downTo 0) {
			if (exiting.valueAt(index).parent === container) endExit(exiting.keyAt(index))
		}
	}

	private fun isInExit(view: View): Boolean {
		if (exiting.size() == 0) return false
		var at: View? = view
		while (at != null) {
			if (exiting.indexOfValue(at) >= 0) return true
			at = at.parent as? View
		}
		return false
	}

	// Stop async callbacks (image loads, flings) and drop native children whose node ids are now free.
	private fun still(view: View) {
		when (view) {
			is ImageNodeView -> view.stopLoading()
			is ScrollNode -> {
				view.stopFling()
				view.glide.stop()
			}
			is ListView -> view.stopScroll()
			is NativeSlotView -> if (view.key.isEmpty()) view.drop()
		}
		if (view is ChildrenView) view.flatLayer?.stopImageLoads()
		if (view is ViewGroup) for (index in 0 until view.childCount) still(view.getChildAt(index))
	}

	private fun setChildren(node: Int, buffer: ByteBuffer) {
		val count = buffer.getInt()
		val parent = nodes[node] as ParentView?
		if (exits.size() > 0 && parent != null) keepLeaving(parent.content, buffer, count)
		val listed = IntArray(count) { buffer.getInt() }
		children[node] = listed
		for (child in listed) if (nodes[child] !is OverlayView) parents.put(child, node)
		keepViewsIn(node)
		for (child in listed) (nodes[child] as? OverlayView)?.declaredIn = nodes[node]
	}

	private fun hasTouchBox(node: Int) = (nodes[node] as? InteractiveView)?.let { it.touchTarget > 0f || it.hitSlop != null } == true

	private fun invalidateFlat(node: Int) {
		val flat = flatNodes.getOrNull(node) ?: return
		flat.owner?.invalidateFlat()
	}

	private fun markFlatDirty(node: Int) {
		if (applying) dirtyInBatch.put(node, true) else markNodeLayoutDirty(node)
	}

	private fun flatOrCreate(node: Int): FlatNode {
		flatNodes[node]?.let { return it }
		val created = when (nodeKinds[node].toInt()) {
			Wire.NodeKind.CONTAINER -> FlatContainer(node)
			Wire.NodeKind.TEXT -> FlatText(node, TextRenderer(textSetting, rtl) { invalidateFlat(node) })
			Wire.NodeKind.SVG -> FlatSvg(node, SvgRenderer(resources.displayMetrics.density) { invalidateFlat(node) })
			Wire.NodeKind.IMAGE -> FlatImage(
				node,
				ImageRenderer(node, this, onInvalidate = { invalidateFlat(node) }, onAnimatedLoaded = { promoteAnimatedImage(node) }),
			)
			else -> throw IllegalStateException("node $node kind ${nodeKinds[node]} cannot be flat")
		}
		flatNodes[node] = created
		markFlatDirty(node)
		return created
	}

	private fun promoteAnimatedImage(node: Int) {
		if (node >= flatNodes.size || flatNodes[node] !is FlatImage || nodes[node] != null) return
		keepView(node)
		if (placing) {
			shownWhilePlacing = true
		} else {
			markFlatDirty(node)
		}
	}

	private fun hasMaterializedDescendant(node: Int): Boolean {
		val listed = children.getOrNull(node) ?: return false
		for (child in listed) {
			val view = nodes.getOrNull(child)
			if (view != null && view !is OverlayView) return true
			if (view == null && hasMaterializedDescendant(child)) return true
		}
		return false
	}

	private fun ensureFlatAncestorsMaterialized(node: Int) {
		var cur = node
		while (parents.indexOfKey(cur) >= 0) {
			val anc = parents[cur]
			if (nodes[anc] != null) return
			val flat = flatNodes[anc]
			if (flat != null && (flat is FlatImage || flat.hasVisualClipOrEffect)) {
				keepView(anc)
				return
			}
			cur = anc
		}
	}

	private fun keepView(node: Int) {
		if (nodes[node] != null) return
		val flat = flatNodes[node]
		flatNodes[node] = null
		if (flat != null) {
			flat.owner?.invalidateFlat()
			flat.owner = null
		}
		val kind = nodeKinds[node].toInt()
		createView(node, kind, flat)
		ensureFlatAncestorsMaterialized(node)
		showChildren(parents.get(node, node))
	}

	// Materialize container views when needed for overlay anchoring, exit transitions, or clipped/effect flat ancestors.
	private fun keepViewsIn(node: Int) {
		val listed = children[node]!!
		if (listed.any { nodes[it] is OverlayView || exits[it] != null }) {
			if (nodes[node] == null) keepView(node)
		}
		if (nodes[node] is OverlayView) {
			for (child in listed) if (nodes[child] == null) keepView(child)
		}
		if (nodes[node] == null && hasMaterializedDescendant(node)) {
			val flat = flatNodes[node]
			if (flat != null && (flat is FlatImage || flat.hasVisualClipOrEffect)) {
				keepView(node)
			} else {
				ensureFlatAncestorsMaterialized(node)
			}
		} else if (nodes[node] == null) {
			val flat = flatNodes[node]
			if (flat is FlatContainer && flat.alpha < 1f && listed.isNotEmpty()) keepView(node)
		}
		showChildren(node)
	}

	private fun showChildren(node: Int) {
		var holder = node
		while ((nodes[holder] !is ParentView || nodes[holder]?.parent == null) && parents.indexOfKey(holder) >= 0) holder = parents[holder]
		val view = nodes[holder]
		if (view is ParentView && view.parent != null) {
			fill(holder)
		} else if (rowLists[holder] != null) {
			val slot = rowLists[holder]?.boundSlotOf(holder)
			if (slot != null) {
				fillRow(slot, holder)
			} else if (view is ParentView) {
				fill(holder)
			}
		} else if (view is ParentView) {
			fill(holder)
		}
	}

	internal fun fillRow(slot: RowView, row: Int) {
		val view = nodes[row]
		val end = if (view != null && view !is OverlayView) {
			if (hasTouchBox(row) || view.touchDelegate is TouchTargets) delegateTouches(slot)
			attachIn(slot, 0, row, view)
			1
		} else {
			fill(slot, 0, row)
		}
		while (slot.childCount > end) slot.removeViewAt(end)
	}

	private fun fill(node: Int) {
		val container = (nodes[node] as ParentView).content
		val end = fill(container, 0, node)
		// Remove one-by-one: removeViews() clears mParent on view-transitioned exiting children.
		while (container.childCount > end) container.removeViewAt(end)
	}

	// Preserves existing attached views in place so active touches are not cancelled by detach/reattach.
	private fun fill(container: ChildrenView, start: Int, node: Int): Int {
		var index = start
		for (child in children[node] ?: return start) {
			val view = nodes[child]
			if (view is OverlayView) continue
			if (view == null) {
				index = fill(container, index, child)
				continue
			}
			if (hasTouchBox(child) || view.touchDelegate is TouchTargets) delegateTouches(container)
			attachIn(container, index, child, view)
			index++
		}
		return index
	}

	private fun attachIn(container: ChildrenView, index: Int, node: Int, view: View) {
		when (view.parent) {
			container -> while (container.getChildAt(index) !== view) container.removeViewAt(index)
			null -> {
				container.addView(view, index)
				if (view is ParentView) fill(node)
			}
			else -> {
				// Temporarily unblock so reparenting a focused view updates ancestor mFocused links.
				descendantFocusability = FOCUS_BEFORE_DESCENDANTS
				container.take(view, index)
				descendantFocusability = FOCUS_BLOCK_DESCENDANTS
			}
		}
	}

	private fun keepLeaving(container: ViewGroup, buffer: ByteBuffer, count: Int) {
		val start = buffer.position()
		repeat(count) { kept.set(buffer.getInt()) }
		buffer.position(start)
		for (index in 0 until container.childCount) {
			val child = container.getChildAt(index)
			val node = (child as NodeView).node
			if (!kept[node] && exits[node] != null) {
				container.startViewTransition(child)
				leaving.add(child)
			}
		}
		kept.clear()
	}

	private fun create(node: Int, kind: Int) {
		if (node == nodes.size) {
			nodes.add(null)
			flatNodes.add(null)
			children.add(null)
		}
		if (node >= nodeKinds.size) {
			nodeKinds = nodeKinds.copyOf(max(nodeKinds.size * 2, node + 1))
		}
		nodeKinds[node] = kind.toByte()
		when (kind) {
			Wire.NodeKind.CONTAINER -> Unit
			Wire.NodeKind.TEXT -> flatNodes[node] = FlatText(node, TextRenderer(textSetting, rtl) { invalidateFlat(node) })
			Wire.NodeKind.SVG -> flatNodes[node] = FlatSvg(node, SvgRenderer(resources.displayMetrics.density) { invalidateFlat(node) })
			Wire.NodeKind.IMAGE -> flatNodes[node] = FlatImage(
				node,
				ImageRenderer(node, this, onInvalidate = { invalidateFlat(node) }, onAnimatedLoaded = { promoteAnimatedImage(node) }),
			)
			else -> createView(node, kind)
		}
	}

	private fun createView(node: Int, kind: Int, fromFlat: FlatNode? = null) {
		val recycled = when {
			fromFlat != null -> null
			kind == Wire.NodeKind.CONTAINER -> containerPool.removeLastOrNull()?.also { it.node = node }
			kind == Wire.NodeKind.TEXT -> textPool.removeLastOrNull()?.also { it.node = node }
			else -> null
		}
		val view = if (recycled != null) {
			resetRecycled(recycled)
			recycled
		} else {
			when (kind) {
				Wire.NodeKind.CONTAINER -> ContainerView(context, node, this, drags)
				Wire.NodeKind.TEXT -> if (fromFlat is FlatText) {
					TextNodeView(context, node, this, fromFlat.renderer).also { it.appliedProps = ALL_TEXT_PROPS }
				} else {
					TextNodeView(context, node, this)
				}
				Wire.NodeKind.SCROLL_X -> ScrollXView(context, node, this)
				Wire.NodeKind.SCROLL_Y -> ScrollYView(context, node, this)
				Wire.NodeKind.LIST -> ListView(context, node, this)
				Wire.NodeKind.IMAGE -> if (fromFlat is FlatImage) {
					ImageNodeView(context, node, this, drags, fromFlat.renderer)
				} else {
					ImageNodeView(context, node, this, drags)
				}
				Wire.NodeKind.SVG -> if (fromFlat is FlatSvg) {
					SvgNodeView(context, node, this, fromFlat.renderer)
				} else {
					SvgNodeView(context, node, this)
				}
				Wire.NodeKind.TEXT_INPUT -> TextInputView(context, node, this)
				Wire.NodeKind.NATIVE_VIEW -> NativeSlotView(context, node, this)
				Wire.NodeKind.CANVAS -> CanvasNodeView(context, node, this)
				Wire.NodeKind.OVERLAY -> OverlayView(context, node, this).also { overlays.order(it, 0) }
				else -> throw IllegalArgumentException("unknown node kind $kind")
			}.apply {
				// Disable implicit saveLayer on alpha < 1 so shadows/overflowing children are not clipped to bounds.
				forceHasOverlappingRendering(false)
				// Android only evaluates defaultFocusHighlight on focus gain; highlightFocus manages it explicitly.
				defaultFocusHighlightEnabled = false
				// Android propagates layoutDirection during measure, which the host bypasses for most views.
				if (rtl) layoutDirection = LAYOUT_DIRECTION_RTL
			}
		}
		if (fromFlat != null) {
			applyFlatStateToView(fromFlat, view)
		} else {
			(view as NodeView).placed = false
		}
		nodes[node] = view
		if (applying) dirtyInBatch.put(node, true) else markNodeLayoutDirty(node)
	}

	private fun applyFlatStateToView(flat: FlatNode, view: View) {
		(view as NodeView).placed = flat.placed
		flat.box?.let { box ->
			markApplied(view, AppliedProps.BOX)
			withoutVisualLayout { view.background = box }
			if (view.clipToOutline != box.roundsOutline) view.clipToOutline = box.roundsOutline
			view.invalidateOutline()
		}
		if (flat.overflowX != Wire.Overflow.VISIBLE || flat.overflowY != Wire.Overflow.VISIBLE) {
			markApplied(view, AppliedProps.OVERFLOW)
			(view as? OverflowView)?.overflow?.let {
				it.x = flat.overflowX
				it.y = flat.overflowY
			}
		}
		if (flat.alpha != Wire.Defaults.OPACITY) {
			markApplied(view, AppliedProps.ALPHA)
			view.alpha = flat.alpha
		}
		if (flat.scaleX != Wire.Defaults.SCALE_X || flat.scaleY != Wire.Defaults.SCALE_Y) {
			markApplied(view, AppliedProps.SCALE)
			view.scaleX = flat.scaleX
			view.scaleY = flat.scaleY
		}
		if (flat.rotation != 0f) {
			markApplied(view, AppliedProps.ROTATION)
			view.rotation = flat.rotation
		}
		if (flat.translationX != 0f || flat.translationY != 0f) {
			markApplied(view, AppliedProps.TRANSLATION)
			view.translationX = flat.translationX
			view.translationY = flat.translationY
		}
		if (flat.hidden) {
			markApplied(view, AppliedProps.VISIBILITY)
			view.visibility = INVISIBLE
		}
		if (flat.accessibilityHidden && view is InteractiveView) {
			val accessibility = view.accessibility ?: NodeAccessibility(this).also {
				markApplied(view, AppliedProps.ACCESSIBILITY)
				view.accessibility = it
			}
			accessibility.hidden = true
			accessibility.applyTo(view, AccessibilityEvent.CONTENT_CHANGE_TYPE_UNDEFINED)
		}
	}

	private fun resetRecycled(view: View) {
		val mask = when (view) {
			is ContainerView -> view.appliedProps.also { view.appliedProps = 0L }
			is TextNodeView -> view.appliedProps.also { view.appliedProps = 0L }
			else -> return
		}
		if (mask == 0L) return
		withoutVisualLayout {
			if (mask and AppliedProps.VISIBILITY != 0L && view.visibility != VISIBLE) view.visibility = VISIBLE
			if (mask and AppliedProps.BOX != 0L) {
				(view.background as? Box)?.let {
					it.background = null
					it.borderBrush = null
					it.mask = null
					it.around = null
				}
				if (view.background != null) view.background = null
				if (view.clipToOutline) view.clipToOutline = false
				view.invalidateOutline()
			}
			if (mask and AppliedProps.FOREGROUND != 0L && view.foreground != null) view.foreground = null
		}
		if (mask and AppliedProps.ALPHA != 0L && view.alpha != Wire.Defaults.OPACITY) view.alpha = Wire.Defaults.OPACITY
		if (mask and AppliedProps.SCALE != 0L) {
			if (view.scaleX != Wire.Defaults.SCALE_X) view.scaleX = Wire.Defaults.SCALE_X
			if (view.scaleY != Wire.Defaults.SCALE_Y) view.scaleY = Wire.Defaults.SCALE_Y
		}
		if (mask and AppliedProps.ROTATION != 0L && view.rotation != 0f) view.rotation = 0f
		if (mask and AppliedProps.TRANSLATION != 0L) {
			if (view.translationX != 0f) view.translationX = 0f
			if (view.translationY != 0f) view.translationY = 0f
		}
		if (mask and AppliedProps.BLUR != 0L && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) hostRenderEffect(view, "")
		if (mask and AppliedProps.LAYER != 0L) view.setLayerType(LAYER_TYPE_NONE, null)
		if (mask and AppliedProps.CLICKABLE != 0L) {
			view.setOnClickListener(null)
			view.isClickable = false
		}
		if (mask and AppliedProps.LONG_PRESSABLE != 0L) {
			view.setOnLongClickListener(null)
			view.isLongClickable = false
		}
		if (mask and AppliedProps.FOCUSABLE != 0L && view.focusable != FOCUSABLE_AUTO) view.focusable = FOCUSABLE_AUTO
		if (mask and AppliedProps.DUPLICATES_PARENT_STATE != 0L && view.isDuplicateParentStateEnabled) {
			view.isDuplicateParentStateEnabled = false
		}
		if (mask and AppliedProps.LIVE_REGION != 0L && view.accessibilityLiveRegion != ACCESSIBILITY_LIVE_REGION_NONE) {
			view.accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_NONE
		}
		if (mask and AppliedProps.TEST_TAG != 0L && view.tag != null) view.tag = null
		if (mask and AppliedProps.DRAG_HANDLE != 0L) view.setTag(R.id.gpui_drag_handle, null)
		if (view is ContainerView) {
			if (mask and AppliedProps.POINTER_EVENTS != 0L) view.pointerEvents = Wire.PointerEvents.NONE
			if (mask and AppliedProps.TOUCH_TARGET != 0L) {
				view.touchTarget = 0f
				view.hitSlop = null
			}
			if (mask and AppliedProps.OCCLUDE != 0L) {
				view.occludes = false
				view.setOnTouchListener(null)
				view.setOnGenericMotionListener(null)
			}
			if (mask and AppliedProps.OVERFLOW != 0L) {
				view.overflow.x = Wire.Overflow.VISIBLE
				view.overflow.y = Wire.Overflow.VISIBLE
			}
			if (mask and AppliedProps.ACCESSIBILITY != 0L) {
				view.accessibility = null
				view.contentDescription = null
				view.accessibilityPaneTitle = null
				view.accessibilityDelegate = null
				view.importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_AUTO
				view.isScreenReaderFocusable = false
			}
		} else if (view is TextNodeView) {
			view.resetApplied(mask)
		}
	}

	private fun markApplied(view: View?, bit: Long) {
		when (view) {
			is ContainerView -> view.appliedProps = view.appliedProps or bit
			is TextNodeView -> view.appliedProps = view.appliedProps or bit
		}
	}

	private inline fun withoutVisualLayout(block: () -> Unit) {
		val was = ignoringVisualRequestLayout
		ignoringVisualRequestLayout = true
		try {
			block()
		} finally {
			ignoringVisualRequestLayout = was
		}
	}

	private fun setProps(node: Int, buffer: ByteBuffer) {
		props.node = node
		var inParent = false
		while (true) {
			val entry = buffer.getShort().toInt() and 0xFFFF
			when {
				entry == Wire.PROP_END -> {
					// Apply new transitions after reading props so props changed in the same batch use the previous transitions.
					props.applyTransitions()
					(nodes[node] as? NativeSlotView)?.show()
					props.imagePropsApplied()
					(nodes[node] as? TextInputView)?.propsApplied()
					props.decorate()
					if (inParent && parents.indexOfKey(node) >= 0) keepViewsIn(parents[node])
					return
				}
				entry and Wire.PROP_BIND != 0 -> {
					val prop = entry xor Wire.PROP_BIND
					keepView(node)
					transitions.stop(node, prop)
					drivenValues.bind(node, prop, buffer)
					if (RELAYOUT_PROPS[prop]) dirtyInBatch.put(node, true)
				}
				entry and Wire.PROP_RESET != 0 -> {
					val prop = entry xor Wire.PROP_RESET
					drivenValues.unbind(node, prop)
					props.reset(prop)
					if (RELAYOUT_PROPS[prop]) dirtyInBatch.put(node, true)
				}
				else -> {
					if (!LAYOUT_PROPS[entry] && !isFlatProp(node, entry)) keepView(node)
					drivenValues.unbind(node, entry)
					props.read(entry, buffer)
					if (RELAYOUT_PROPS[entry]) dirtyInBatch.put(node, true)
					if (entry == Wire.PropId.EXIT) inParent = true
				}
			}
		}
	}

	private fun isFlatProp(node: Int, prop: Int): Boolean =
		FLAT_VISUAL_PROPS[prop] || (prop == Wire.PropId.ACCESSIBILITY_LABEL && nodeKinds[node].toInt() == Wire.NodeKind.TEXT)

	// JNI callback from nativeLayout/nativeLayoutRow; returns packed (width, height) floats in a Long.
	@Suppress("unused")
	private fun measureNode(node: Int, widthMode: Int, width: Float, heightMode: Int, height: Float): Long =
		when (val view = nodes[node]) {
			is TextNodeView -> view.measure(if (widthMode == MeasureSpec.UNSPECIFIED) Float.POSITIVE_INFINITY else width)
			is NativeSlotView -> view.measure(widthMode, width, heightMode, height)
			is TextInputView -> view.measure(if (widthMode == MeasureSpec.UNSPECIFIED) Float.POSITIVE_INFINITY else width)
			null -> (flatNodes[node] as? FlatText)?.renderer?.measure(
				if (widthMode == MeasureSpec.UNSPECIFIED) Float.POSITIVE_INFINITY else width,
			) ?: throw IllegalArgumentException("node $node is not measured")
			else -> throw IllegalArgumentException("node $node is not measured")
		}

	internal fun pulledToRefresh(node: Int) = Bridge.nativeListRefresh(attachmentId, applied, node)

	internal fun refreshPulled(values: IntArray, number: Float) = drivenValues.pull(values, number)

	// The views stay for a while after the host is detached or their nodes are deleted.
	internal fun shows(view: NodeView): Boolean = attachment != null && nodes.getOrNull(view.node) === view

	internal fun scrollStateChanged(list: ListView, state: Int) {
		// Detaching removes the views after the host is detached, which stops a list that scrolls.
		if (!shows(list) || !list.reportsScrollState) return
		// Deferred as text edits are, and asked again then, as the batch may remove the list or stop its reports.
		if (applying) {
			reportedInBatch.add { scrollStateChanged(list, state) }
			return
		}
		Bridge.nativeListScrollState(attachmentId, applied, list.node, state)
	}

	internal fun reordered(node: Int, version: Int, from: Int, to: Int) = Bridge.nativeListReorder(attachmentId, applied, node, version, from, to)

	internal fun scrolled(node: Int, dx: Int, dy: Int) {
		val density = resources.displayMetrics.density
		drivenValues.scrolled(node, dx / density, dy / density)
	}

	private fun fontsAdded(families: Set<String>) {
		textSetting.update()
		textPool.clear()
		for ((node, view) in nodes.withIndex()) {
			if (view is CanvasNodeView || (view?.background as? Box)?.around != null) view?.invalidate()
			if (view is TextNodeView && view.fontsAdded(families) || view is TextInputView && view.fontsAdded(families)) {
				measureAgain(node)
				markNodeLayoutDirty(node)
			}
		}
		for ((node, flat) in flatNodes.withIndex()) {
			if (flat is FlatText && flat.renderer.fontsAdded(families)) {
				measureAgain(node)
				markNodeLayoutDirty(node)
			}
		}
	}

	internal fun debugName(node: Int): String? = debugNames[node]

	internal fun measureAgain(node: Int) {
		if (attachment != null) {
			Bridge.nativeMeasureAgain(attachmentId, node)
			markNodeLayoutDirty(node, request = false)
		}
	}

	internal fun textClicked(node: Int, range: Int) = Bridge.nativeTextClick(attachmentId, applied, node, range)

	internal fun textLongPressed(node: Int, range: Int) = Bridge.nativeTextLongPress(attachmentId, applied, node, range)

	internal fun contentReceived(node: Int, uri: String, mimeType: String) =
		Bridge.nativeReceiveContent(attachmentId, applied, node, uri, mimeType)

	internal fun selectionActed(node: Int, action: Int, start: Int, end: Int) =
		Bridge.nativeSelectionAction(attachmentId, applied, node, action, start, end)

	private fun scrollContent(node: Int, width: Float, height: Float) {
		val content = (nodes[node] as ScrollNode).content
		content.contentWidth = width.toInt()
		content.contentHeight = height.toInt()
	}

	private fun insets(node: Int, start: Float, top: Float, end: Float, bottom: Float) {
		val left = if (rtl) end else start
		val right = if (rtl) start else end
		when (val view = nodes[node]) {
			is NativeSlotView -> view.inset(left.toInt(), top.toInt(), right.toInt(), bottom.toInt())
			else -> (view as TextInputView).inset(left.toInt(), top.toInt(), right.toInt(), bottom.toInt())
		}
	}

	internal fun textEdited(node: Int, revision: Int, text: String, start: Int, end: Int) {
		// Defer until batch completes so Rust sees the new batch seq instead of rejecting a stale seq.
		if (applying) {
			reportedInBatch.add { textEdited(node, revision, text, start, end) }
			return
		}
		Bridge.nativeTextChanged(attachmentId, applied, node, revision, text, start, end)
		markNodeLayoutDirty(node)
	}

	internal fun textSelected(node: Int, revision: Int, start: Int, end: Int) =
		Bridge.nativeSelectionChanged(attachmentId, applied, node, revision, start, end)

	internal fun textSubmitted(node: Int, revision: Int, text: String) = Bridge.nativeSubmit(attachmentId, applied, node, revision, text)

	internal fun imageLoaded(node: Int, width: Int, height: Int) {
		if (Bridge.nativeImageSize(attachmentId, node, width.toFloat(), height.toFloat())) markNodeLayoutDirty(node)
	}

	override fun requestLayout() {
		if (ignoringVisualRequestLayout) return
		if (!requestingHostLayout && !requestingListLayout) {
			otherRequestLayout = true
		}
		super.requestLayout()
	}

	private fun requestMainLayout() {
		mainLayoutDirty = true
		mainPlaceDirty = true
		val was = requestingHostLayout
		requestingHostLayout = true
		try {
			super.requestLayout()
		} finally {
			requestingHostLayout = was
		}
	}

	internal inline fun requestListLayout(list: ListView, propagate: () -> Unit) {
		if (list !in dirtyLists) dirtyLists.add(list)
		val was = requestingListLayout
		requestingListLayout = true
		try {
			propagate()
		} finally {
			requestingListLayout = was
		}
	}

	private fun markListNeedsLayout(list: ListView) {
		if (list !in dirtyLists) dirtyLists.add(list)
	}

	private fun markAllListsDirty() {
		for (index in 0 until nodes.size) {
			val list = nodes[index] as? ListView ?: continue
			list.invalidateAllRows()
		}
	}

	private fun markNodeLayoutDirty(node: Int, request: Boolean = true) {
		if (applying) {
			dirtyInBatch.put(node, true)
			return
		}
		val row = rowOf(node)
		if (layingOutRow != NO_NODE && row == layingOutRow) return
		if (row == NO_NODE) {
			mainLayoutDirty = true
			mainPlaceDirty = true
			if (request) requestMainLayout()
		} else {
			val list = rowLists[row]
			if (list == null) {
				mainLayoutDirty = true
				mainPlaceDirty = true
				if (request) requestMainLayout()
			} else if (list.markRowDirty(row)) {
				if (list !in dirtyLists) dirtyLists.add(list)
				// Always request list layout because markRowDirty sets PFLAG_FORCE_LAYOUT on RowView,
				// which stops a caller's own bubbling requestLayout() from reaching ListView.
				if (list.isInLayout || list.isLayingOutRows) {
					if (!placing && !list.isLayingOutRows) list.post { list.requestLayout() }
				} else {
					list.requestLayout()
				}
			}
		}
	}

	override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
		var width = 0f
		var height = 0f
		val root = root
		if (root != null) {
			val nextWidth = available(widthMeasureSpec)
			val nextHeight = available(heightMeasureSpec)
			val sizeChanged = !sameSpace(spaceWidth, nextWidth) || !sameSpace(spaceHeight, nextHeight)
			if (mainLayoutDirty || sizeChanged) {
				spaceWidth = nextWidth
				spaceHeight = nextHeight
				mainLayoutDirty = false
				mainPlaceDirty = true
				traced("gpui:layout") { layOut() }
			}
			width = frames.get(4 * root + 2)
			height = frames.get(4 * root + 3)
		}
		setMeasuredDimension(
			resolveSize(width.toInt(), widthMeasureSpec),
			resolveSize(height.toInt(), heightMeasureSpec),
		)
	}

	private fun sameSpace(a: Float, b: Float) = a == b || (a.isNaN() && b.isNaN())

	private fun layOut() {
		hasPendingFollowed = Bridge.nativeLayout(attachmentId, spaceWidth, spaceHeight, this)
		readResults()?.let(::applyScrollAndInsets)
	}

	// Non-scrolling root: show pressed state immediately unless inside a scrollable descendant.
	override fun shouldDelayChildPressedState(): Boolean = false

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
		val root = root
		if (root == null) {
			overlays.layout(0, 0, right - left, bottom - top)
			mainPlaceDirty = false
			otherRequestLayout = false
			dirtyLists.clear()
			return
		}
		if (!changed && !mainPlaceDirty && !otherRequestLayout && !hasPendingFollowed && measuringAuto.isEmpty() && layoutDirtyListsOnly()) {
			return
		}
		mainPlaceDirty = false
		otherRequestLayout = false
		dirtyLists.clear()
		overlays.layout(0, 0, right - left, bottom - top)
		placeAll(root)
	}

	private fun layoutDirtyListsOnly(): Boolean {
		if (dirtyLists.isEmpty()) return false
		for (pass in 0 until 2) {
			for (index in 0 until dirtyLists.size) {
				val list = dirtyLists[index]
				if (!list.placed || !hasContainerAncestorsOnly(list)) return false
			}
			layoutListsScratch.clear()
			layoutListsScratch.addAll(dirtyLists)
			dirtyLists.clear()
			for (index in 0 until layoutListsScratch.size) {
				val list = layoutListsScratch[index]
				clearContainerForceLayout(list)
				list.layoutRows(list.left, list.top, list.width, list.height)
			}
			layoutListsScratch.clear()
			if (dirtyLists.isEmpty()) break
		}
		if (dirtyLists.isNotEmpty()) postOnAnimation { requestMainLayout() }
		overlays.follow()
		return true
	}

	private fun hasContainerAncestorsOnly(view: View): Boolean {
		var parent = view.parent
		while (parent != null && parent !== this) {
			if (parent !is ContainerView) return false
			parent = parent.parent
		}
		return parent === this
	}

	// Clearing PFLAG_FORCE_LAYOUT on ContainerView ancestors prevents subsequent child requestLayout() calls from being swallowed.
	private fun clearContainerForceLayout(view: View) {
		var parent = view.parent
		while (parent is ContainerView) {
			parent.layout(parent.left, parent.top, parent.right, parent.bottom)
			parent = parent.parent
		}
	}

	// Placing scroll/list views, frame-driven lengths, or auto-size transitions can dirty layout props
	// mid-pass while requestLayout() is suppressed. Re-run layout at most once synchronously (never
	// looping), deferring any further change via postOnAnimation so it isn't queued behind next vsync.
	private fun placeAll(root: Int) {
		placeOnce(root)
		if (shownWhilePlacing) {
			traced("gpui:layout again") { layOut() }
			placeOnce(root)
			if (shownWhilePlacing) postOnAnimation { requestMainLayout() }
		}
		if (dirtyLists.isNotEmpty()) {
			if (!layoutDirtyListsOnly()) {
				post { requestMainLayout() }
			} else if (dirtyLists.isNotEmpty()) {
				postOnAnimation { requestMainLayout() }
			}
		}
		shownAtOnce.clear()
	}

	private fun placeOnce(root: Int) {
		placing = true
		shownWhilePlacing = false
		showFrameLengths()
		if (!moveToAutoSizes(NO_NODE) || !shownWhilePlacing) {
			place(nodes[root]!!, width)
			overlays.place()
		}
		placing = false
	}

	override fun dispatchDraw(canvas: Canvas) {
		drawing = true
		try {
			super.dispatchDraw(canvas)
		} finally {
			drawing = false
		}
	}

	override fun drawChild(canvas: Canvas, child: View, drawingTime: Long): Boolean {
		drawShadows(canvas, child)
		return super.drawChild(canvas, child, drawingTime)
	}

	// Re-lays out once if frame-driven lengths or auto-size measurements resolved during the first pass,
	// since RecyclerView lays out rows inside measure where requestLayout() cannot propagate back.
	internal fun layoutRow(row: Int, across: Int): Int {
		val previousRow = layingOutRow
		layingOutRow = row
		try {
			var along = traced("gpui:layout row") { Bridge.nativeLayoutRow(attachmentId, row, across.toFloat(), this) }
			hasPendingFollowed = false
			val laidOutAtOnce = readResults()?.let { buffer ->
				applyScrollAndInsets(buffer)
				applyFollowed(buffer)
			} ?: false
			if (laidOutAtOnce or moveToAutoSizes(row)) {
				along = traced("gpui:layout row again") { Bridge.nativeLayoutRow(attachmentId, row, across.toFloat(), this) }
				hasPendingFollowed = false
				readResults()?.let { buffer ->
					applyScrollAndInsets(buffer)
					applyFollowed(buffer)
				}
			}
			return along.toInt()
		} finally {
			layingOutRow = previousRow
		}
	}

	private fun showFrameLengths(): Boolean {
		if (!hasPendingFollowed) return false
		hasPendingFollowed = false
		Bridge.nativeDrainFollowed(attachmentId)
		return readResults()?.let(::applyFollowed) ?: false
	}

	private fun readResults(): ByteBuffer? {
		val status = resultsBytes.getInt(0)
		if (status == 0) return null
		val len = if (status < 0) {
			val needed = -status
			val capacity = maxOf(resultsBytes.capacity() * 2, Int.SIZE_BYTES + needed)
			resultsBytes = ByteBuffer.allocateDirect(capacity).order(ByteOrder.LITTLE_ENDIAN)
			Bridge.nativeSetResultsBuffer(attachmentId, resultsBytes)
			needed
		} else {
			status
		}
		resultsBytes.limit(Int.SIZE_BYTES + len)
		resultsBytes.position(Int.SIZE_BYTES)
		return resultsBytes
	}

	private fun applyScrollAndInsets(buffer: ByteBuffer) {
		repeat(buffer.getInt()) {
			scrollContent(buffer.getInt(), buffer.getFloat(), buffer.getFloat())
		}
		repeat(buffer.getInt()) {
			insets(buffer.getInt(), buffer.getFloat(), buffer.getFloat(), buffer.getFloat(), buffer.getFloat())
		}
	}

	private fun applyFollowed(buffer: ByteBuffer): Boolean {
		val rangeCount = buffer.getInt()
		if (rangeCount > 0) drivenValues.ranges(buffer, rangeCount)
		val followedBytes = buffer.getInt()
		if (followedBytes == 0) return false
		val end = buffer.position() + followedBytes
		var laidOutAtOnce = false
		while (buffer.position() < end) {
			propsOf(buffer.getInt()) { if (follow(buffer)) laidOutAtOnce = true }
		}
		return laidOutAtOnce
	}

	private fun moveToAutoSizes(row: Int): Boolean {
		var moved = false
		val each = measuringAuto.iterator()
		while (each.hasNext()) {
			val node = each.next()
			if (rowOf(node) != row) continue
			each.remove()
			val lengths = layoutLengths[node] ?: continue
			for (prop in Wire.PropId.WIDTH..Wire.PropId.HEIGHT) {
				if (!lengths.isMeasuring(prop)) continue
				val size = frames.get(4 * node + 2 + prop - Wire.PropId.WIDTH) / resources.displayMetrics.density
				propsOf(node) { moveToAuto(prop, size) }
				moved = true
			}
		}
		return moved
	}

	// Whether the node is laid out and placed again after this pass, for a length that changed while it ran. What is in a
	// row is not: layoutRow repeats a row's layout before the row is placed.
	internal fun placesAgain(node: Int) = shownWhilePlacing && rowOf(node) == NO_NODE

	private fun rowOf(node: Int): Int {
		var top = node
		while (parents.indexOfKey(top) >= 0) top = parents[top]
		return if (rowLists[top] != null) top else NO_NODE
	}

	internal fun place(view: View, within: Int) = place(view, 0, 0, within)

	private class FlatBuildCursor(val layer: FlatLayer) {
		var segmentIndex = 0
		var forceDirty = false
	}

	private fun hasFlatInSubtree(node: Int): Boolean {
		val listed = children.getOrNull(node) ?: return false
		for (child in listed) {
			val view = nodes.getOrNull(child)
			if (view != null) continue
			if (flatNodes.getOrNull(child) != null || hasFlatInSubtree(child)) return true
		}
		return false
	}

	internal fun placeRow(row: Int, width: Int) {
		val view = nodes[row]
		val slot = rowLists[row]?.boundSlotOf(row)
		if (view != null) {
			slot?.clearFlat()
			place(view, 0, 0, width)
		} else if (slot != null) {
			reportedFrames[row]?.let { reportFrame(row, it) }
			val rowFlat = flatNodes[row]
			if (rowFlat != null || hasFlatInSubtree(row)) {
				val layer = slot.ensureFlatLayer()
				layer.beginBuild(slot.childCount)
				val cursor = FlatBuildCursor(layer)
				if (rowFlat != null) {
					placeFlatNode(
						cursor, row, rowFlat, 0, 0, width, null, 0, 0, 0, 0,
						Int.MIN_VALUE, Int.MIN_VALUE, Int.MAX_VALUE, Int.MAX_VALUE,
						a11yHidden = false, hidden = false,
					)
				} else {
					placeFlatChildren(
						cursor, row, leftOf(row, width), frames.get(4 * row + 1).toInt(), frames.get(4 * row + 2).toInt(),
						null, 0, 0, 0, 0,
						Int.MIN_VALUE, Int.MIN_VALUE, Int.MAX_VALUE, Int.MAX_VALUE,
						a11yHidden = false, hidden = false,
					)
				}
				layer.finishBuild(cursor.forceDirty)
			} else {
				slot.clearFlat()
				placeIn(row, leftOf(row, width), frames.get(4 * row + 1).toInt(), frames.get(4 * row + 2).toInt())
			}
		} else {
			reportedFrames[row]?.let { reportFrame(row, it) }
			placeIn(row, leftOf(row, width), frames.get(4 * row + 1).toInt(), frames.get(4 * row + 2).toInt())
		}
	}

	private fun place(view: View, left: Int, top: Int, within: Int) {
		val nodeView = view as NodeView
		val node = nodeView.node
		val x = left + leftOf(node, within)
		val y = top + frames.get(4 * node + 1).toInt()
		val width = frames.get(4 * node + 2).toInt()
		val height = frames.get(4 * node + 3).toInt()
		when (view) {
			is ScrollNode -> layoutScroll(view, x, y, width, height)
			is ListView -> view.layoutRows(x, y, width, height)
			is TextInputView -> view.place(x, y, width, height)
			is NativeSlotView -> view.place(x, y, width, height)
			is CanvasNodeView -> view.place(x, y, width, height)
			else -> view.layout(x, y, x + width, y + height)
		}
		(view.background as? Box)?.around?.place(width, height)
		nodeView.placed = true
		translations[node]?.moveBy(view, resources.displayMetrics.density, rtl)
		reportedFrames[node]?.let { reportFrame(node, it) }
		if (view is TextNodeView) reportText(node, view.renderer, width, height)
		if (view is ParentView) {
			val content = view.content
			val contentWidth = if (view is ScrollNode) content.width else width
			placeOwnerChildren(content, node, 0, 0, contentWidth)
		}
		if (view is ScrollNode) view.layoutReport.laidOut()
	}

	private fun placeOwnerChildren(owner: ChildrenView, node: Int, left: Int, top: Int, within: Int) {
		if (!hasFlatInSubtree(node)) {
			if (owner.flatLayer != null) owner.clearFlat()
			placeIn(node, left, top, within)
			return
		}
		val layer = owner.ensureFlatLayer()
		layer.beginBuild(owner.childCount)
		val cursor = FlatBuildCursor(layer)
		placeFlatChildren(
			cursor, node, left, top, within, null, 0, 0, 0, 0,
			Int.MIN_VALUE, Int.MIN_VALUE, Int.MAX_VALUE, Int.MAX_VALUE,
			a11yHidden = false, hidden = false,
		)
		layer.finishBuild(cursor.forceDirty)
	}

	private fun placeFlatChildren(
		cursor: FlatBuildCursor,
		node: Int,
		left: Int,
		top: Int,
		within: Int,
		parentFlat: FlatNode?,
		localBaseX: Int,
		localBaseY: Int,
		ancTransX: Int,
		ancTransY: Int,
		clipL: Int,
		clipT: Int,
		clipR: Int,
		clipB: Int,
		a11yHidden: Boolean,
		hidden: Boolean,
	) {
		val listed = children[node] ?: return
		for (child in listed) {
			if (inlineAt.indexOfKey(child) >= 0) placeInline(child, listed[0])
			val view = nodes[child]
			if (view is OverlayView) continue
			if (view != null) {
				place(view, left, top, within)
				cursor.layer.addAccessibleView(view)
				cursor.segmentIndex++
				continue
			}
			val flat = flatNodes[child]
			if (flat == null) {
				placeFlatChildren(
					cursor, child,
					left + leftOf(child, within), top + frames.get(4 * child + 1).toInt(), frames.get(4 * child + 2).toInt(),
					parentFlat, localBaseX, localBaseY, ancTransX, ancTransY, clipL, clipT, clipR, clipB, a11yHidden, hidden,
				)
			} else {
				placeFlatNode(
					cursor, child, flat, left, top, within, parentFlat, localBaseX, localBaseY, ancTransX, ancTransY,
					clipL, clipT, clipR, clipB, a11yHidden, hidden,
				)
			}
		}
	}

	private fun placeFlatNode(
		cursor: FlatBuildCursor,
		node: Int,
		flat: FlatNode,
		left: Int,
		top: Int,
		within: Int,
		parentFlat: FlatNode?,
		localBaseX: Int,
		localBaseY: Int,
		ancTransX: Int,
		ancTransY: Int,
		clipL: Int,
		clipT: Int,
		clipR: Int,
		clipB: Int,
		a11yHidden: Boolean,
		hidden: Boolean,
	) {
		val cx = left + leftOf(node, within)
		val cy = top + frames.get(4 * node + 1).toInt()
		val cw = frames.get(4 * node + 2).toInt()
		val ch = frames.get(4 * node + 3).toInt()
		val lx = cx - localBaseX
		val ly = cy - localBaseY
		if (flat.ownerX != cx || flat.ownerY != cy || flat.localX != lx || flat.localY != ly || flat.width != cw || flat.height != ch) {
			cursor.forceDirty = true
		}
		flat.ownerX = cx
		flat.ownerY = cy
		flat.localX = lx
		flat.localY = ly
		flat.width = cw
		flat.height = ch
		flat.placed = true
		translations[node]?.let { tr ->
			val prevX = flat.translationX
			val prevY = flat.translationY
			tr.moveFlat(flat, resources.displayMetrics.density, rtl)
			if (flat.translationX != prevX || flat.translationY != prevY) cursor.forceDirty = true
		}
		val effTransX = ancTransX + flat.translationX.roundToInt()
		val effTransY = ancTransY + flat.translationY.roundToInt()
		val effX = cx + effTransX
		val effY = cy + effTransY
		flat.effectiveX = effX
		flat.effectiveY = effY
		flat.clipLeft = clipL
		flat.clipTop = clipT
		flat.clipRight = clipR
		flat.clipBottom = clipB
		when (flat) {
			is FlatSvg -> flat.renderer.setSize(cw, ch)
			is FlatImage -> {
				flat.renderer.setSize(cw, ch, rtl)
				if (nodes[node] != null) {
					cursor.forceDirty = true
					return
				}
			}
			else -> Unit
		}
		cursor.layer.own(flat)
		val nextClipL = if (flat.overflowCuts) max(clipL, effX) else clipL
		val nextClipT = if (flat.overflowCuts) max(clipT, effY) else clipT
		val nextClipR = if (flat.overflowCuts) kotlin.math.min(clipR, effX + cw) else clipR
		val nextClipB = if (flat.overflowCuts) kotlin.math.min(clipB, effY + ch) else clipB
		val nextHidden = hidden || flat.hidden
		flat.effectiveHidden = nextHidden
		val nextA11yHidden = a11yHidden || flat.accessibilityHidden || nextHidden
		flat.effectiveA11yHidden = nextA11yHidden

		if (parentFlat == null && flat is FlatContainer && hasMaterializedDescendant(node)) {
			cursor.layer.addOp(cursor.segmentIndex, FlatOp.KIND_SPLIT_FILL, flat, cx, cy)
			placeFlatChildren(
				cursor, node, cx, cy, cw, null, 0, 0, effTransX, effTransY,
				nextClipL, nextClipT, nextClipR, nextClipB, nextA11yHidden, nextHidden,
			)
			cursor.layer.addOp(cursor.segmentIndex, FlatOp.KIND_SPLIT_BORDER, flat, cx, cy)
			return
		}

		if (parentFlat == null) {
			cursor.layer.addOp(cursor.segmentIndex, FlatOp.KIND_SUBTREE, flat, cx, cy)
		} else if (parentFlat is FlatContainer) {
			parentFlat.flatChildren.add(flat)
		} else if (parentFlat is FlatImage) {
			parentFlat.flatChildren.add(flat)
		}

		if (flat is FlatText) {
			reportText(node, flat.renderer, cw, ch)
			if (!nextHidden) cursor.layer.addAccessibleText(flat)
		}

		val flatChildren = when (flat) {
			is FlatContainer -> flat.flatChildren
			is FlatImage -> flat.flatChildren
			else -> null
		}
		if (flatChildren != null) {
			val prevHash = hashFlatChildren(flatChildren)
			flatChildren.clear()
			placeFlatChildren(
				cursor, node, cx, cy, cw, flat, cx, cy, effTransX, effTransY,
				nextClipL, nextClipT, nextClipR, nextClipB, nextA11yHidden, nextHidden,
			)
			if (hashFlatChildren(flatChildren) != prevHash) cursor.forceDirty = true
		}
	}

	private fun hashFlatChildren(children: ArrayList<FlatNode>): Int {
		var hash = children.size
		for (index in 0 until children.size) {
			val child = children[index]
			hash = 31 * hash + child.node
			hash = 31 * hash + child.localX
			hash = 31 * hash + child.localY
			hash = 31 * hash + child.width
			hash = 31 * hash + child.height
		}
		return hash
	}

	private fun placeIn(node: Int, left: Int, top: Int, within: Int) {
		val listed = children[node] ?: return
		for (child in listed) {
			if (inlineAt.indexOfKey(child) >= 0) placeInline(child, listed[0])
			when (val view = nodes[child]) {
				null -> placeIn(child, left + leftOf(child, within), top + frames.get(4 * child + 1).toInt(), frames.get(4 * child + 2).toInt())
				is OverlayView -> Unit
				else -> place(view, left, top, within)
			}
		}
	}

	private fun placeInline(node: Int, text: Int) {
		val textView = nodes[text] as? TextNodeView ?: return
		val image = textView.imageBounds(inlineAt[node])
		val target = nodes[node]
		if (target != null) {
			markApplied(target, AppliedProps.VISIBILITY)
			target.visibility = if (image == null) INVISIBLE else VISIBLE
		} else {
			val shouldHide = hidden[node] || image == null
			val flat = flatNodes[node] ?: if (shouldHide) flatOrCreate(node) else null
			if (flat != null && flat.hidden != shouldHide) {
				flat.hidden = shouldHide
				invalidateFlat(node)
			}
		}
		if (image == null) return
		val at = 4 * node
		frames.put(at, frames.get(4 * text) + if (rtl) textView.width - image.right else image.left)
		frames.put(at + 1, frames.get(4 * text + 1) + image.centerY() - frames.get(at + 3) / 2)
	}

	// Where `inside` is from the start and the top of `node`, or null if a later batch than the one that asked took it out.
	internal fun frameIn(node: Int, inside: Int): Rect? {
		var start = 0
		var top = 0
		var at = inside
		while (at != node) {
			if (parents.indexOfKey(at) < 0) return null
			start += frames.get(4 * at).toInt()
			top += frames.get(4 * at + 1).toInt()
			at = parents[at]
		}
		return Rect(start, top, start + frames.get(4 * inside + 2).toInt(), top + frames.get(4 * inside + 3).toInt())
	}

	internal fun childrenOf(node: Int): IntArray = children[node] ?: IntArray(0)

	// Puts the left, top, width and height of `node` in its parent, in dp, into `out` at `at`, or NaN for an overlay, which
	// is not laid out in it.
	internal fun frameOf(node: Int, out: FloatArray, at: Int) {
		val density = if (nodes[node] is OverlayView) Float.NaN else resources.displayMetrics.density
		for (side in 0 until 4) out[at + side] = frames.get(4 * node + side) / density
	}

	private fun leftOf(node: Int, within: Int): Int {
		val start = frames.get(4 * node).toInt()
		return if (rtl) within - start - frames.get(4 * node + 2).toInt() else start
	}

	private fun reportFrame(node: Int, reported: FloatArray) {
		val at = 4 * node
		val x = frames.get(at)
		val y = frames.get(at + 1)
		val width = frames.get(at + 2)
		val height = frames.get(at + 3)
		if (x == reported[0] && y == reported[1] && width == reported[2] && height == reported[3]) return
		reported[0] = x
		reported[1] = y
		reported[2] = width
		reported[3] = height
		val density = resources.displayMetrics.density
		Bridge.nativeLaidOut(attachmentId, applied, node, x / density, y / density, width / density, height / density)
	}

	private fun reportText(node: Int, renderer: TextRenderer, width: Int, height: Int) {
		val reported = reportedTexts[node] ?: return
		// A text in an element that is not displayed has an empty frame.
		if (width == 0 && height == 0) return
		// A layout is made anew when anything that it depends on changes.
		val layout = renderer.layoutFor(width)
		if (layout === reported.layout && width == reported.width) return
		reported.layout = layout
		reported.width = width
		val metrics = renderer.metrics(layout)
		val density = resources.displayMetrics.density
		Bridge.nativeTextLaidOut(
			attachmentId, applied, node,
			metrics.width / density, metrics.height / density, metrics.lines, metrics.visibleEnd, metrics.truncated,
			width, renderer.imageWidths(),
		)
	}

	private fun reportPlaces() {
		if (attachment == null) return
		val density = resources.displayMetrics.density
		for (index in 0 until reportedPlaces.size()) {
			val node = reportedPlaces.keyAt(index)
			val view = nodes.getOrNull(node) ?: continue
			if (!(view as NodeView).placed || !drawnBounds(view, this, drawnPlace)) continue
			val x = (if (rtl) width - drawnPlace.right else drawnPlace.left) / density
			val y = drawnPlace.top / density
			val placeWidth = drawnPlace.width() / density
			val placeHeight = drawnPlace.height() / density
			val reported = reportedPlaces.valueAt(index)
			if (reported[0] == x && reported[1] == y && reported[2] == placeWidth && reported[3] == placeHeight) continue
			reported[0] = x
			reported[1] = y
			reported[2] = placeWidth
			reported[3] = placeHeight
			Bridge.nativeLaidOutInWindow(attachmentId, applied, node, x, y, placeWidth, placeHeight)
		}
	}

	private fun reportSelections() {
		if (attachment == null) return
		val density = resources.displayMetrics.density
		for (index in 0 until reportedSelections.size()) {
			val node = reportedSelections.keyAt(index)
			val input = nodes.getOrNull(node) as? TextInputView ?: continue
			// The app has let go of the row of a list that is not on screen before the row is deleted here.
			if (!input.placed || !input.isAttachedToWindow) continue
			val layout = input.selectionLayout(density, selectedParts)
			if (layout == reportedSelections.valueAt(index)) continue
			reportedSelections.setValueAt(index, layout)
			Bridge.nativeSelectionLaidOut(attachmentId, applied, node, layout.hasCursor, layout.boxes.toFloatArray())
		}
	}

	private fun available(measureSpec: Int): Float =
		if (MeasureSpec.getMode(measureSpec) == MeasureSpec.UNSPECIFIED) {
			Float.NaN
		} else {
			MeasureSpec.getSize(measureSpec).toFloat()
		}

	private fun stateChanged(node: Int, pressed: Boolean, focused: Boolean) {
		val state = viewStates[node] ?: return
		if (state.isPressed == pressed && state.isFocused == focused) return
		if (state.isPressed != pressed) drivenValues.press(state.values, pressed)
		state.isPressed = pressed
		state.isFocused = focused
		// Drawable state callbacks can fire re-entrantly while reading another node's props.
		propsOf(node) { showState(state) }
	}

	private inline fun propsOf(node: Int, change: Props.() -> Unit) {
		val reading = props.node
		props.node = node
		props.change()
		props.node = reading
	}

	private inner class Props : Wire.PropReader() {
		var node = 0
		private val view: View get() = viewOrNull!!
		private val viewOrNull: View? get() = if (node < 0) exiting[node] else nodes[node]
		private val flatOrNull: FlatNode? get() = if (node < 0) null else flatNodes[node]

		override fun display(value: Int) {
			if (value == Wire.Display.NONE) keepView(node)
			val target = viewOrNull ?: return
			val next = when {
				value == Wire.Display.NONE -> GONE
				hidden[node] -> INVISIBLE
				else -> VISIBLE
			}
			if (next != VISIBLE) markApplied(target, AppliedProps.VISIBILITY)
			target.visibility = next
		}

		override fun flexDirection(value: Int) = Unit

		override fun flexGrow(value: Float) = Unit

		override fun flexShrink(value: Float) = Unit

		override fun width(tag: Int, value: Float) {
			(viewOrNull as? ImageNodeView)?.styledWidth(tag, value)
				?: (flatOrNull as? FlatImage)?.renderer?.styledWidth(tag, value)
			setLayout { it.width(tag, value) }
		}

		override fun height(tag: Int, value: Float) {
			(viewOrNull as? ImageNodeView)?.styledHeight(tag, value)
				?: (flatOrNull as? FlatImage)?.renderer?.styledHeight(tag, value)
			setLayout { it.height(tag, value) }
		}

		override fun paddingTop(tag: Int, value: Float) = setLayout { it.paddingTop(tag, value) }

		override fun paddingRight(tag: Int, value: Float) = setLayout { it.paddingRight(tag, value) }

		override fun paddingBottom(tag: Int, value: Float) = setLayout { it.paddingBottom(tag, value) }

		override fun paddingLeft(tag: Int, value: Float) = setLayout { it.paddingLeft(tag, value) }

		override fun marginTop(tag: Int, value: Float) = setLayout { it.marginTop(tag, value) }

		override fun marginRight(tag: Int, value: Float) = setLayout { it.marginRight(tag, value) }

		override fun marginBottom(tag: Int, value: Float) = setLayout { it.marginBottom(tag, value) }

		override fun marginLeft(tag: Int, value: Float) = setLayout { it.marginLeft(tag, value) }

		override fun columnGap(tag: Int, value: Float) = setLayout { it.columnGap(tag, value) }

		override fun rowGap(tag: Int, value: Float) = setLayout { it.rowGap(tag, value) }

		override fun alignItems(value: Int?) = Unit

		override fun alignSelf(value: Int?) = Unit

		override fun alignContent(value: Int?) = Unit

		override fun justifyContent(value: Int?) = Unit

		override fun flexWrap(value: Int) = Unit

		override fun flexBasis(tag: Int, value: Float) = Unit

		override fun minWidth(tag: Int, value: Float) = Unit

		override fun minHeight(tag: Int, value: Float) = Unit

		override fun maxWidth(tag: Int, value: Float) = Unit

		override fun maxHeight(tag: Int, value: Float) = Unit

		override fun aspectRatio(value: Float?) = Unit

		override fun gridColumns(value: Int?) = Unit

		override fun gridRows(value: Int?) = Unit

		override fun gridColumnStart(tag: Int, value: Int) = Unit

		override fun gridColumnEnd(tag: Int, value: Int) = Unit

		override fun gridRowStart(tag: Int, value: Int) = Unit

		override fun gridRowEnd(tag: Int, value: Int) = Unit

		override fun position(value: Int) = Unit

		override fun insetTop(tag: Int, value: Float) = Unit

		override fun insetRight(tag: Int, value: Float) = Unit

		override fun insetBottom(tag: Int, value: Float) = Unit

		override fun insetLeft(tag: Int, value: Float) = Unit

		override fun trackedFrame(value: Int?) = Unit

		override fun frameLengths(value: List<Wire.FrameLength>) = Unit

		override fun background(rgba: Int) = set { it.background(rgba) }

		override fun backgroundBrush(value: Brush?) = brush(value) { box, fill -> box.background = fill }

		override fun borderBrush(value: Brush?) = brush(value) { box, fill -> box.borderBrush = fill }

		private inline fun brush(value: Brush?, set: (Box, BrushFill?) -> Unit) {
			// A flat node has no view to load an image for.
			if (value is Brush.Image) keepView(node)
			val view = viewOrNull ?: this@GpuiView
			box { box -> set(box, value?.let { BrushFill(it, view, animatedImages, redraw = box) }) }
		}

		override fun clipShape(value: Wire.Outline?) = box { it.clipShape = value }

		override fun ripple(rgba: Int?) {
			if (rgba == null) rippleColors.delete(node) else rippleColors.put(node, rgba)
			showRipple()
		}

		override fun rippleUnbounded(value: Boolean) {
			unboundedRipples.put(node, value)
			if (rippleColors.indexOfKey(node) >= 0) showRipple()
		}

		// An opaque mask keeps a RippleDrawable to the view's outline and corners; one with none is drawn past them.
		private fun showRipple() {
			val target = view
			val at = rippleColors.indexOfKey(node)
			val ripple = if (at < 0) {
				null
			} else {
				markApplied(target, AppliedProps.FOREGROUND)
				val mask = if (unboundedRipples[node]) null else ColorDrawable(Color.WHITE)
				RippleDrawable(ColorStateList.valueOf(argb(rippleColors.valueAt(at))), null, mask)
			}
			withoutVisualLayout { target.foreground = ripple }
			if (target.isFocused) highlightFocus()
		}

		override fun borderTopWidth(value: Float) = setLayout { it.borderTopWidth(value) }

		override fun borderRightWidth(value: Float) = setLayout { it.borderRightWidth(value) }

		override fun borderBottomWidth(value: Float) = setLayout { it.borderBottomWidth(value) }

		override fun borderLeftWidth(value: Float) = setLayout { it.borderLeftWidth(value) }

		override fun borderColor(rgba: Int) = set { it.borderColor(rgba) }

		override fun topLeftRadius(value: Float) = set { it.topLeftRadius(value) }

		override fun topRightRadius(value: Float) = set { it.topRightRadius(value) }

		override fun bottomRightRadius(value: Float) = set { it.bottomRightRadius(value) }

		override fun bottomLeftRadius(value: Float) = set { it.bottomLeftRadius(value) }

		override fun safeAreaPadding(value: Int) = Unit

		override fun avoidKeyboard(value: Boolean) = Unit

		override fun scrollValues(value: IntArray) = drivenValues.link(node, value)

		override fun drag(value: Wire.Drag?) = drags.declare(node, value)

		override fun pressValues(value: IntArray) {
			val state = viewState(value.isNotEmpty()) ?: return
			if (state.isPressed) {
				// Pressing before releasing leaves a value that the node still presses where it is going.
				drivenValues.press(value, true)
				drivenValues.press(state.values, false)
			}
			state.values = value
			forgetUnused(state)
		}

		override fun translateX(tag: Int, value: Float) = set { it.translateX(tag, value) }

		override fun translateY(tag: Int, value: Float) = set { it.translateY(tag, value) }

		override fun translateXRelativeTo(value: Float?) = translateRelativeTo(x = true, value)

		override fun translateYRelativeTo(value: Float?) = translateRelativeTo(x = false, value)

		private fun translateRelativeTo(x: Boolean, value: Float?) {
			val translation = translations[node] ?: if (value == null) return else Translation().also { translations.put(node, it) }
			if (x) translation.xRelativeTo = value else translation.yRelativeTo = value
			if (viewOrNull == null) {
				val flat = flatOrCreate(node)
				translation.moveFlat(flat, resources.displayMetrics.density, rtl)
				invalidateFlat(node)
				if (flat.hasTransform && hasMaterializedDescendant(node)) keepView(node)
				return
			}
			transform {
				markApplied(it, AppliedProps.TRANSLATION)
				translation.moveBy(it, resources.displayMetrics.density, rtl)
			}
		}

		override fun scaleX(value: Float) = set { it.scaleX(value) }

		override fun scaleY(value: Float) = set { it.scaleY(value) }

		override fun rotation(value: Float) = set { it.rotation(value) }

		override fun elevation(value: Float) = set { it.elevation(value) }

		override fun blur(value: Float) = set { it.blur(value) }

		override fun blurTileMode(value: Int) {
			box { it.blurTileMode = value }
			showRenderEffect(view)
		}

		override fun maskBrush(value: Brush?) = layer { box ->
			box.mask = value?.let { BrushFill(it, view, animatedImages, redraw = box) }
		}

		override fun layer(value: Boolean) = layer { it.layer = value }

		override fun blendMode(value: Int) = layer { it.blendMode = blendMode(code = value) }

		override fun colorMatrix(value: FloatArray) = layer { box ->
			box.colorFilter = if (value.isEmpty()) null else ColorMatrixColorFilter(value)
		}

		private inline fun layer(change: (Box) -> Unit) {
			box(change)
			val target = view
			markApplied(target, AppliedProps.LAYER)
			showLayer(target)
			fadeShadows(target)
		}

		override fun renderEffect(value: String) {
			if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
			val target = view
			markApplied(target, AppliedProps.BLUR)
			hostRenderEffect(target, value)
		}

		// An emptied object stays on a view that had decorators, so that it is not pooled.
		override fun viewDecorators(value: String) = view.setTag(R.id.gpui_view_decorators, JSONObject(value.ifEmpty { "{}" }))

		fun decorate() {
			val target = viewOrNull ?: return
			val decorators = target.getTag(R.id.gpui_view_decorators) as JSONObject? ?: return
			for (name in decorators.keys()) GpuiHost.viewDecorator(name)(target, decorators.getJSONObject(name))
		}

		private fun translate(prop: Int, tag: Int, length: FloatArray) {
			val value = length[0]
			val translation = translations[node] ?: if (value == 0f) return else Translation().also { translations.put(node, it) }
			val change = translation.measureIn(prop == Wire.PropId.TRANSLATE_X, tag, value)
			if (change != UnitChange.KEEP) transitions.stop(node, prop)
			if (change == UnitChange.JUMP || !transitions.move(node, prop, length)) show(prop, length)
		}

		private inline fun transform(change: (View) -> Unit) {
			val view = view
			change(view)
			// Shadows are drawn by the parent, so invalidate it when the child transforms.
			if ((view.background as? Box)?.castsShadows == true) (view.parent as? View)?.invalidate()
		}

		override fun boxShadows(value: List<Wire.BoxShadow>) = box { it.shadows = shadows(value) }

		override fun insetShadows(value: List<Wire.BoxShadow>) = box { it.insetShadows = shadows(value) }

		private fun shadows(value: List<Wire.BoxShadow>) =
			value.map { Shadow(argb(it.color), pixels(it.offsetX), pixels(it.offsetY), pixels(it.blur), pixels(it.spread)) }

		override fun opacity(value: Float) = set { it.opacity(value) }

		private var givenTransitions: List<Wire.Transition>? = null

		override fun transitions(value: List<Wire.Transition>) {
			givenTransitions = value
		}

		fun imagePropsApplied() {
			((viewOrNull as? ImageNodeView)?.renderer ?: (flatOrNull as? FlatImage)?.renderer)?.propsApplied()
		}

		fun applyTransitions() {
			givenTransitions?.let { this@GpuiView.transitions.set(node, it) }
			givenTransitions = null
		}

		override fun pressed(value: Wire.AnimatedValues) = shownWhile(value) { state, shown -> state.pressed = shown }

		override fun focused(value: Wire.AnimatedValues) = shownWhile(value) { state, shown -> state.focused = shown }

		override fun hovered(value: Wire.AnimatedValues) = shownWhile(value) { state, shown -> state.hovered = shown }

		override fun reportsHover(value: Boolean) = hover.declare(node, value)

		private inline fun shownWhile(value: Wire.AnimatedValues, give: (ViewState, List<AnimatedValue>) -> Unit) {
			val shown = ArrayList<AnimatedValue>(value.size)
			value.forEach(reader) { shown.add(reader.value()) }
			val state = viewState(shown.isNotEmpty()) ?: return
			give(state, shown)
			showState(state)
			forgetUnused(state)
		}

		private fun viewState(needed: Boolean): ViewState? {
			viewStates[node]?.let { return it }
			if (!needed) return null
			val target = view
			val drawn = target.drawableState
			val state = ViewState(android.R.attr.state_pressed in drawn, android.R.attr.state_focused in drawn, node in hover)
			viewStates.put(node, state)
			box { box -> box.onState = { pressed, focused -> stateChanged((target as NodeView).node, pressed, focused) } }
			return state
		}

		private fun forgetUnused(state: ViewState) {
			if (!state.isUnused) return
			viewStates.remove(node)
			box { it.onState = null }
		}

		fun enter(from: Wire.AnimatedValues) {
			from.forEach(reader) {
				val prop = reader.prop
				val own = showing(prop)
				if (prop == Wire.PropId.TRANSLATE_X || prop == Wire.PropId.TRANSLATE_Y) {
					val translation = translations[node] ?: Translation().also { translations.put(node, it) }
					translation.measureIn(prop == Wire.PropId.TRANSLATE_X, reader.tag, reader.channels[0])
				}
				show(prop, reader.channels)
				moveTo(own)
			}
		}

		override fun exit(value: Wire.AnimatedValues) {
			if (value.size == 0 || view is NativeSlotView) {
				exits.remove(node)
			} else {
				val to = ArrayList<AnimatedValue>(value.size)
				value.forEach(reader) { to.add(reader.value()) }
				exits.put(node, to)
			}
		}

		fun leave(to: List<AnimatedValue>) {
			for (value in to) moveTo(value)
		}

		fun showState(state: ViewState) {
			val shown = state.shows(focusVisible = !this@GpuiView.isInTouchMode)
			val bases = state.bases.iterator()
			while (bases.hasNext()) {
				val base = bases.next()
				if (shown.any { it.prop == base.prop }) continue
				moveTo(base)
				bases.remove()
			}
			for (value in shown) {
				if (state.bases.none { it.prop == value.prop }) state.bases.add(showing(value.prop))
				if (state.shown.none { it.isSameAs(value) }) moveTo(value)
			}
			state.shown = shown
		}

		private val reader = ChannelReader()

		private inline fun set(read: (ChannelReader) -> Unit) {
			read(reader)
			setRead()
		}

		private fun setRead() {
			if (!setBase()) moveTo(reader.prop, reader.tag, reader.channels)
		}

		private fun setBase(): Boolean {
			val bases = viewStates[node]?.bases ?: return false
			val base = bases.indexOfFirst { it.prop == reader.prop }
			if (base == -1) return false
			bases[base] = reader.value()
			return true
		}

		private inline fun setLayout(read: (ChannelReader) -> Unit) {
			read(reader)
			val prop = reader.prop
			val length = reader.channels[0]
			val lengths = layoutLengths[node] ?: if (LayoutLengths.isDefault(prop, reader.tag, length)) return else lengths()
			lengths.laidOut(prop, reader.tag, length)
			setRead()
			if (laysOut(prop, viewOrNull, flatOrNull) && lengths.layOut(node, prop)) markNodeLayoutDirty(node)
		}

		private fun lengths(): LayoutLengths = layoutLengths[node] ?: LayoutLengths(attachmentId).also { layoutLengths.put(node, it) }

		fun follow(buffer: ByteBuffer): Boolean {
			val followed = buffer.getShort().toInt() and 0xFFFF
			when (followed) {
				// No transition moves these.
				Wire.PropId.TRANSLATE_X_RELATIVE_TO, Wire.PropId.TRANSLATE_Y_RELATIVE_TO, Wire.PropId.LIST_REFRESH_OFFSET -> {
					read(followed, buffer)
					return false
				}
			}
			reader.read(followed, buffer)
			if ((viewOrNull as? NodeView)?.placed == true && !shownAtOnce[node]) {
				setRead()
				return false
			}
			if (placing) shownAtOnce.put(node, true)
			if (setBase()) return false
			val prop = reader.prop
			val length = reader.channels[0]
			transitions.stop(node, prop)
			when {
				prop == Wire.PropId.TRANSLATE_X || prop == Wire.PropId.TRANSLATE_Y ->
					(translations[node] ?: Translation().also { translations.put(node, it) })
						.measureIn(prop == Wire.PropId.TRANSLATE_X, reader.tag, length)
				LayoutLengths.has(prop) -> lengths().measureIn(prop, reader.tag, length)
			}
			show(prop, reader.channels)
			return LayoutLengths.has(prop)
		}

		private fun moveLayout(prop: Int, tag: Int, length: FloatArray) {
			if (moveSize(prop, tag, length)) return
			val change = lengths().measureIn(prop, tag, length[0])
			if (change != UnitChange.KEEP) transitions.stop(node, prop)
			if (change == UnitChange.JUMP || !transitions.move(node, prop, length)) showLayout(prop, tag, length[0])
		}

		private fun moveSize(prop: Int, tag: Int, length: FloatArray): Boolean {
			if (prop != Wire.PropId.WIDTH && prop != Wire.PropId.HEIGHT || node < 0) return false
			if ((viewOrNull as? NodeView)?.placed != true || !transitions.moves(node, prop)) return false
			val lengths = lengths()
			val shown = lengths.tag(prop)
			when {
				shown == Wire.LengthTag.AUTO && (tag == Wire.LengthTag.DP || length[0] == 0f) -> {
					val size = frames.get(4 * node + 2 + prop - Wire.PropId.WIDTH) / resources.displayMetrics.density
					lengths.leaveAuto(prop, size, tag)
					transitions.move(node, prop, length)
				}
				tag == Wire.LengthTag.AUTO && shown != Wire.LengthTag.AUTO && (shown == Wire.LengthTag.DP || lengths.length(prop) == 0f) -> {
					lengths.measureAuto(prop)
					if (node !in measuringAuto) measuringAuto.add(node)
					showLayout(prop, Wire.LengthTag.DP, lengths.length(prop))
				}
				else -> return false
			}
			return true
		}

		fun moveToAuto(prop: Int, size: Float) {
			val lengths = lengths()
			lengths.measured(prop)
			if (transitions.move(node, prop, floatArrayOf(size))) {
				showLayout(prop, Wire.LengthTag.DP, lengths.length(prop))
			} else {
				showLayout(prop, Wire.LengthTag.AUTO, 0f)
			}
		}

		// Defer nativeShowLayout calls while applying a batch until all SetProps ops have updated layoutLengths.
		private fun showLayout(prop: Int, tag: Int, length: Float) {
			if (prop == Wire.PropId.WIDTH) {
				(viewOrNull as? ImageNodeView)?.styledWidth(tag, length)
					?: (flatOrNull as? FlatImage)?.renderer?.styledWidth(tag, length)
			} else if (prop == Wire.PropId.HEIGHT) {
				(viewOrNull as? ImageNodeView)?.styledHeight(tag, length)
					?: (flatOrNull as? FlatImage)?.renderer?.styledHeight(tag, length)
			}
			val lengths = lengths()
			lengths.show(prop, tag, length)
			if (!laysOut(prop, viewOrNull, flatOrNull)) return
			if (applying) {
				shownInBatch.put(node, true)
			} else if (lengths.layOut(node, prop)) {
				markNodeLayoutDirty(node)
				if (placing) shownWhilePlacing = true
			}
		}

		private fun moveTo(value: AnimatedValue) = moveTo(value.prop, value.tag, value.channels)

		private fun moveTo(prop: Int, tag: Int, channels: FloatArray) {
			when {
				prop == Wire.PropId.TRANSLATE_X || prop == Wire.PropId.TRANSLATE_Y -> translate(prop, tag, channels)
				LayoutLengths.has(prop) -> moveLayout(prop, tag, channels)
				!transitions.move(node, prop, channels) -> show(prop, channels)
			}
		}

		private fun showing(prop: Int): AnimatedValue {
			val channels = FloatArray(channelCount(prop))
			if (!transitions.target(node, prop, channels)) shown(prop, channels)
			val tag = when {
				prop == Wire.PropId.TRANSLATE_X -> translations[node]?.xTag ?: Wire.LengthTag.DP
				prop == Wire.PropId.TRANSLATE_Y -> translations[node]?.yTag ?: Wire.LengthTag.DP
				LayoutLengths.has(prop) -> layoutLengths[node]?.targetTag(prop) ?: LayoutLengths.defaultTag(prop)
				else -> 0
			}
			return AnimatedValue(prop, tag, channels)
		}

		fun shown(prop: Int, into: FloatArray) {
			val view = view
			val box = view.background as? Box
			when (prop) {
				Wire.PropId.OPACITY -> into[0] = view.alpha
				Wire.PropId.SCALE_X -> into[0] = view.scaleX
				Wire.PropId.SCALE_Y -> into[0] = view.scaleY
				Wire.PropId.ROTATION -> into[0] = view.rotation
				Wire.PropId.TRANSLATE_X -> into[0] = translations[node]?.x ?: 0f
				Wire.PropId.TRANSLATE_Y -> into[0] = translations[node]?.y ?: 0f
				Wire.PropId.BACKGROUND -> channels(box?.color ?: Color.TRANSPARENT, into)
				Wire.PropId.BORDER_COLOR -> channels(box?.borderColor ?: Color.TRANSPARENT, into)
				Wire.PropId.TEXT_COLOR -> channels(textColor(view), into)
				Wire.PropId.TOP_LEFT_RADIUS, Wire.PropId.TOP_RIGHT_RADIUS, Wire.PropId.BOTTOM_RIGHT_RADIUS, Wire.PropId.BOTTOM_LEFT_RADIUS ->
					into[0] = (box?.radius(corner(prop)) ?: 0f) / resources.displayMetrics.density
				Wire.PropId.ELEVATION -> into[0] = (box?.elevation ?: 0f) / resources.displayMetrics.density
				Wire.PropId.BLUR -> into[0] = (box?.blur ?: 0f) / resources.displayMetrics.density
				in BORDER_WIDTHS -> into[0] = (box?.borderWidth(edge(prop)) ?: 0f) / resources.displayMetrics.density
				Wire.PropId.BORDER_GAP_START -> into[0] = (box?.gapStart ?: 0f) / resources.displayMetrics.density
				Wire.PropId.BORDER_GAP_LENGTH -> into[0] = (box?.gapLength ?: 0f) / resources.displayMetrics.density
				Wire.PropId.DISPLAY_LIST -> (view as CanvasNodeView).shown.drawing.channels(into)
				Wire.PropId.CONTENT_DRAWING -> box?.around?.drawing?.channels(into)
				else -> into[0] = layoutLengths[node]?.length(prop) ?: 0f
			}
		}

		// Clamp channels against spring overshoot (opacity/colors to [0, 1], radii/elevation/blur/borders >= 0).
		fun show(prop: Int, value: FloatArray) {
			when (prop) {
				Wire.PropId.OPACITY -> {
					val alpha = value[0].coerceIn(0f, 1f)
					val target = viewOrNull
					if (target == null) {
						if (alpha < 1f && (children.getOrNull(node)?.isNotEmpty() == true || hasMaterializedDescendant(node))) {
							keepView(node)
						} else if (alpha != Wire.Defaults.OPACITY || flatOrNull != null) {
							val flat = flatOrCreate(node)
							if (flat.alpha != alpha) {
								flat.alpha = alpha
								invalidateFlat(node)
							}
							return
						} else {
							return
						}
					}
					if (alpha != view.alpha) {
						markApplied(view, AppliedProps.ALPHA)
						view.alpha = alpha
						fadeShadows(view)
					}
				}
				Wire.PropId.SCALE_X -> {
					if (viewOrNull == null) {
						val flat = flatOrCreate(node)
						if (flat.scaleX != value[0]) {
							flat.scaleX = value[0]
							(flat as? FlatImage)?.renderer?.setScale(flat.scaleX, flat.scaleY)
							invalidateFlat(node)
						}
						if (flat.hasTransform && hasMaterializedDescendant(node)) keepView(node)
						return
					}
					transform {
						markApplied(it, AppliedProps.SCALE)
						it.scaleX = value[0]
					}
				}
				Wire.PropId.SCALE_Y -> {
					if (viewOrNull == null) {
						val flat = flatOrCreate(node)
						if (flat.scaleY != value[0]) {
							flat.scaleY = value[0]
							(flat as? FlatImage)?.renderer?.setScale(flat.scaleX, flat.scaleY)
							invalidateFlat(node)
						}
						if (flat.hasTransform && hasMaterializedDescendant(node)) keepView(node)
						return
					}
					transform {
						markApplied(it, AppliedProps.SCALE)
						it.scaleY = value[0]
					}
				}
				Wire.PropId.ROTATION -> {
					if (viewOrNull == null) {
						val flat = flatOrCreate(node)
						if (flat.rotation != value[0]) {
							flat.rotation = value[0]
							invalidateFlat(node)
						}
						if (flat.hasTransform && hasMaterializedDescendant(node)) keepView(node)
						return
					}
					transform {
						markApplied(it, AppliedProps.ROTATION)
						it.rotation = value[0]
					}
				}
				Wire.PropId.TRANSLATE_X, Wire.PropId.TRANSLATE_Y -> {
					val translation = translations[node]!!
					if (prop == Wire.PropId.TRANSLATE_X) translation.x = value[0] else translation.y = value[0]
					if (viewOrNull == null) {
						val flat = flatOrCreate(node)
						translation.moveFlat(flat, resources.displayMetrics.density, rtl)
						invalidateFlat(node)
						if (flat.hasTransform && hasMaterializedDescendant(node)) keepView(node)
						return
					}
					transform {
						markApplied(it, AppliedProps.TRANSLATION)
						translation.moveBy(it, resources.displayMetrics.density, rtl)
					}
				}
				Wire.PropId.BACKGROUND -> box { it.color = color(value) }
				Wire.PropId.BORDER_COLOR -> box { it.borderColor = color(value) }
				Wire.PropId.TEXT_COLOR -> {
					when (val target = viewOrNull) {
						is TextNodeView -> target.color(color(value))
						is SvgNodeView -> target.color(color(value))
						is TextInputView -> target.color(color(value))
						null -> when (val flat = flatOrNull) {
							is FlatText -> flat.renderer.color(color(value))
							is FlatSvg -> flat.renderer.color(color(value))
							else -> Unit
						}
					}
				}
				Wire.PropId.TOP_LEFT_RADIUS, Wire.PropId.TOP_RIGHT_RADIUS, Wire.PropId.BOTTOM_RIGHT_RADIUS, Wire.PropId.BOTTOM_LEFT_RADIUS ->
					box { it.setRadius(corner(prop), pixels(max(value[0], 0f))) }
				Wire.PropId.ELEVATION -> box { it.elevation = pixels(max(value[0], 0f)) }
				Wire.PropId.BLUR -> {
					val blur = pixels(max(value[0], 0f))
					if (blur != ((view.background as? Box)?.blur ?: 0f)) {
						markApplied(view, AppliedProps.BLUR)
						box { it.blur = blur }
						showRenderEffect(view)
					}
				}
				in BORDER_WIDTHS -> {
					box { it.setBorderWidth(edge(prop), pixels(max(value[0], 0f))) }
					showLayout(prop, Wire.LengthTag.DP, value[0])
				}
				Wire.PropId.BORDER_GAP_START -> box { it.gapStart = pixels(max(value[0], 0f)) }
				Wire.PropId.BORDER_GAP_LENGTH -> box { it.gapLength = pixels(max(value[0], 0f)) }
				Wire.PropId.DISPLAY_LIST -> (view as CanvasNodeView).shown.show(value)
				Wire.PropId.CONTENT_DRAWING -> (view.background as? Box)?.around?.show(value)
				else -> {
					val lengths = lengths()
					if (lengths.targetTag(prop) == Wire.LengthTag.AUTO && !lengths.isMeasuring(prop) && !transitions.isMoving(node, prop)) {
						showLayout(prop, Wire.LengthTag.AUTO, 0f)
					} else {
						showLayout(prop, lengths.tag(prop), value[0])
					}
				}
			}
		}

		private fun textColor(view: View): Int = when (view) {
			is TextNodeView -> view.color
			is SvgNodeView -> view.color
			is TextInputView -> view.color
			else -> Color.TRANSPARENT
		}

		private fun edge(prop: Int): Int = when (prop) {
			Wire.PropId.BORDER_TOP_WIDTH -> Box.TOP
			Wire.PropId.BORDER_RIGHT_WIDTH -> edgeOf(Wire.Edge.RIGHT)
			Wire.PropId.BORDER_BOTTOM_WIDTH -> Box.BOTTOM
			Wire.PropId.BORDER_LEFT_WIDTH -> edgeOf(Wire.Edge.LEFT)
			else -> throw IllegalArgumentException("$prop is no border width")
		}

		private fun edgeOf(edge: Int): Int = when {
			rtl && edge == Wire.Edge.LEFT -> Box.RIGHT
			rtl && edge == Wire.Edge.RIGHT -> Box.LEFT
			else -> edge
		}

		private fun corner(prop: Int): Int = when (prop) {
			Wire.PropId.TOP_LEFT_RADIUS -> if (rtl) Box.TOP_RIGHT else Box.TOP_LEFT
			Wire.PropId.TOP_RIGHT_RADIUS -> if (rtl) Box.TOP_LEFT else Box.TOP_RIGHT
			Wire.PropId.BOTTOM_RIGHT_RADIUS -> if (rtl) Box.BOTTOM_LEFT else Box.BOTTOM_RIGHT
			Wire.PropId.BOTTOM_LEFT_RADIUS -> if (rtl) Box.BOTTOM_RIGHT else Box.BOTTOM_LEFT
			else -> throw IllegalArgumentException("no transition moves the prop $prop")
		}

		override fun hidden(value: Boolean) {
			hidden[node] = value
			val target = viewOrNull
			if (target == null) {
				if (value && hasMaterializedDescendant(node)) {
					keepView(node)
				} else {
					if (value || flatOrNull != null) {
						val flat = flatOrCreate(node)
						if (flat.hidden != value) {
							flat.hidden = value
							invalidateFlat(node)
							markFlatDirty(node)
						}
					}
					return
				}
			}
			val focused = value && view.hasFocus()
			if (value) markApplied(view, AppliedProps.VISIBILITY)
			if (view.visibility != GONE) view.visibility = if (value) INVISIBLE else VISIBLE
			// Hiding clears focus without hiding the IME; defer hide during batch because Android 10
			// can execute an earlier hideSoftInput after a later showSoftInput.
			if (focused) {
				if (applying) keyboardStale = true else keyboardFollowsFocus()
			}
		}

		private var spare = Box()

		// Attach Box only while non-empty so ViewGroups without backgrounds skip onDraw.
		private inline fun box(change: (Box) -> Unit) {
			val target = viewOrNull
			if (target == null) {
				val existing = flatOrNull
				val box = existing?.box ?: spare
				box.gapFromRight = rtl
				change(box)
				if (box.isEmpty) {
					if (box !== spare && existing != null) {
						existing.box = null
						spare = box
						invalidateFlat(node)
					}
				} else {
					val flat = existing ?: flatOrCreate(node)
					if (box === spare) {
						flat.box = box
						spare = Box()
					}
					invalidateFlat(node)
					if (flat.hasVisualClipOrEffect && hasMaterializedDescendant(node)) keepView(node)
				}
				return
			}
			val box = target.background as Box? ?: spare
			box.gapFromRight = rtl
			val hadShadows = box.castsShadows
			change(box)
			if (box.isEmpty) {
				if (box !== spare) {
					withoutVisualLayout { target.background = null }
					spare = box
				}
			} else if (box === spare) {
				markApplied(target, AppliedProps.BOX)
				withoutVisualLayout { target.background = box }
				spare = Box()
			}
			if (target.clipToOutline != box.roundsOutline) {
				markApplied(target, AppliedProps.BOX)
				target.clipToOutline = box.roundsOutline
			}
			target.invalidateOutline()
			if (hadShadows || box.castsShadows) (target.parent as? View)?.invalidate()
		}

		private fun pixels(dp: Float): Float = dp * resources.displayMetrics.density

		override fun text(value: String) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.text(value)
				null -> (flatOrNull as? FlatText)?.let { flat ->
					if (flat.renderer.text(value)) {
						flat.owner?.let {
							notifyAccessibilityChange(
								it,
								AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE or AccessibilityEvent.CONTENT_CHANGE_TYPE_TEXT,
								accessibilityManager,
							)
						}
					}
				}
			}
		}

		override fun textColor(rgba: Int) = set { it.textColor(rgba) }

		override fun textSize(value: Float) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.size(value)
				is TextInputView -> target.size(value)
				null -> (flatOrNull as? FlatText)?.renderer?.size(value)
			}
		}

		override fun fontWeight(value: Float) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.weight(value)
				is TextInputView -> target.weight(value)
				null -> (flatOrNull as? FlatText)?.renderer?.weight(value)
			}
		}

		override fun fontItalic(value: Boolean) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.italic(value)
				is TextInputView -> target.italic(value)
				null -> (flatOrNull as? FlatText)?.renderer?.italic(value)
			}
		}

		override fun fontFamily(value: String) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.family(value)
				is TextInputView -> target.family(value)
				null -> (flatOrNull as? FlatText)?.renderer?.family(value)
			}
		}

		override fun fontFeatureSettings(value: String) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.fontFeatures(value)
				is TextInputView -> target.fontFeatures(value)
				null -> (flatOrNull as? FlatText)?.renderer?.fontFeatures(value)
			}
		}

		override fun fontVariationSettings(value: String) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.fontVariations(value)
				is TextInputView -> target.fontVariations(value)
				null -> (flatOrNull as? FlatText)?.renderer?.fontVariations(value)
			}
		}

		override fun lineHeight(value: Float) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.lineHeight(value)
				is TextInputView -> target.lineHeight(value)
				null -> (flatOrNull as? FlatText)?.renderer?.lineHeight(value)
			}
		}

		override fun letterSpacing(value: Float) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.letterSpacing(value)
				is TextInputView -> target.letterSpacing = value
				null -> (flatOrNull as? FlatText)?.renderer?.letterSpacing(value)
			}
		}

		override fun textAlign(value: Int) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.align(value)
				is TextInputView -> target.align(value)
				null -> (flatOrNull as? FlatText)?.renderer?.align(value)
			}
			lettersMoved()
		}

		override fun textDirection(value: Int) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.direction(value)
				is TextInputView -> target.direction(value)
				null -> (flatOrNull as? FlatText)?.renderer?.direction(value)
			}
			lettersMoved()
		}

		// The place of a text's letters is all that changed, which no node is laid out again for but one that reports it, and
		// the elements among the letters.
		private fun lettersMoved() {
			val beside = childrenOf(parents[node]).getOrNull(1)
			val hasElements = beside != null && inlineAt.indexOfKey(beside) >= 0
			if (hasElements || reportedTexts.indexOfKey(node) >= 0) dirtyInBatch.put(node, true)
		}

		override fun textHyphens(value: Boolean) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.hyphens(value)
				is TextInputView -> target.hyphenationFrequency = hyphenationFrequency(value)
				null -> (flatOrNull as? FlatText)?.renderer?.hyphens(value)
			}
		}

		override fun textLineBreak(value: Int) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.lineBreak(value)
				is TextInputView -> target.breakStrategy = breakStrategy(value)
				null -> (flatOrNull as? FlatText)?.renderer?.lineBreak(value)
			}
		}

		override fun textWrap(value: Boolean) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.wrap(value)
				null -> (flatOrNull as? FlatText)?.renderer?.wrap(value)
			}
		}

		override fun textEllipsis(value: Boolean) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.ellipsis(value)
				null -> (flatOrNull as? FlatText)?.renderer?.ellipsis(value)
			}
		}

		override fun ellipsisPlace(value: Int) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.ellipsisPlace(value)
				null -> (flatOrNull as? FlatText)?.renderer?.ellipsisPlace(value)
			}
		}

		override fun ellipsisText(value: String) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.ellipsisText(value)
				null -> (flatOrNull as? FlatText)?.renderer?.ellipsisText(value)
			}
		}

		override fun lineClamp(value: Int?) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.lineClamp(value)
				is TextInputView -> target.lineClamp(value)
				null -> (flatOrNull as? FlatText)?.renderer?.lineClamp(value)
			}
		}

		override fun underline(value: Wire.TextDecoration?) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.underline(value)
				null -> (flatOrNull as? FlatText)?.renderer?.underline(value)
			}
		}

		override fun strikethrough(value: Wire.TextDecoration?) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.strikethrough(value)
				null -> (flatOrNull as? FlatText)?.renderer?.strikethrough(value)
			}
		}

		override fun textBackground(rgba: Int) {
			when (val target = viewOrNull) {
				is TextNodeView -> target.background(argb(rgba))
				null -> (flatOrNull as? FlatText)?.renderer?.background(argb(rgba))
			}
		}

		override fun textRuns(value: List<Wire.TextRun>) {
			if (viewOrNull == null && value.any { it.image != null || it.brush != null || it.shadows.isNotEmpty() }) {
				keepView(node)
			}
			when (val target = viewOrNull) {
				is TextNodeView -> target.runs(value)
				is TextInputView -> target.runs(value)
				null -> (flatOrNull as? FlatText)?.renderer?.runs(value)
			}
		}

		override fun textBrush(value: Brush?) {
			(view as? TextNodeView)?.brush(value)
		}

		override fun clickableRanges(value: List<Wire.TextRange>) {
			(view as? TextNodeView)?.clickableRanges(value)
		}

		override fun longPressRanges(value: List<Wire.TextRange>) {
			(view as? TextNodeView)?.longPressRanges(value)
		}

		override fun selectable(value: Boolean) {
			(view as? TextNodeView)?.selectable(value)
		}

		override fun selectionActions(value: String) {
			(view as? TextNodeView)?.selectionActions(value)
		}

		override fun clickable(value: Boolean) {
			if (value) {
				markApplied(view, AppliedProps.CLICKABLE)
				view.setOnClickListener(onNodeClick)
			} else if (view.isClickable) {
				taps.drop(node)
				view.setOnClickListener(null)
				// A touch focuses a text input only while it is clickable.
				view.isClickable = view is TextInputView
			}
			// A service's click is reported as one.
			described { it.clickable = value }
		}

		override fun longPressable(value: Int) {
			taps.declareLongPress(node, own = value == Wire.LongPress.OWN)
			if (value != Wire.LongPress.OFF) {
				markApplied(view, AppliedProps.LONG_PRESSABLE)
				view.setOnLongClickListener(onNodeLongClick)
			} else if (view.isLongClickable) {
				view.setOnLongClickListener(null)
				// A long press selects the text of a text input.
				view.isLongClickable = view is TextInputView
			}
		}

		override fun doubleTappable(value: Boolean) = taps.declare(node, value)

		override fun dragAcross(value: Wire.Drag?) = drags.declareAcross(node, value)

		override fun pinch(value: Wire.Pinch?) = pinches.declare(node, value)

		override fun accessibilityLabel(value: String) = when (val target = viewOrNull) {
			is TextNodeView -> target.label(value)
			null -> (flatOrNull as? FlatText)?.let { flat ->
				if (flat.renderer.label(value)) {
					flat.owner?.let {
						notifyAccessibilityChange(
							it,
							AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE or AccessibilityEvent.CONTENT_CHANGE_TYPE_CONTENT_DESCRIPTION,
							accessibilityManager,
						)
					}
				}
			} ?: Unit
			else -> described { it.label = value }
		}

		override fun accessibilityRole(value: Int?) = described { it.role = value }

		override fun checked(value: Int?) = described { it.checked = value }

		override fun selected(value: Boolean?) {
			val tab = (view as? InteractiveView)?.accessibility?.takeIf { it.role == Wire.Role.TAB }
			if (value == true && tab != null && tab.selected != true) {
				// Emit TYPE_VIEW_SELECTED directly for newly selected tabs (matching Compose Tab) instead of content change.
				tab.selected = true
				view.sendAccessibilityEvent(AccessibilityEvent.TYPE_VIEW_SELECTED)
				return
			}
			described { it.selected = value }
		}

		override fun expanded(value: Boolean?) = described { it.expanded = value }

		override fun disabled(value: Boolean) = described { it.disabled = value }

		override fun valueRange(value: Wire.ValueRange?) = described { it.range = value }

		override fun stateDescription(value: String) =
			described(AccessibilityEventCompat.CONTENT_CHANGE_TYPE_STATE_DESCRIPTION) { it.stateDescription = value }

		override fun adjustable(value: Boolean) = described { it.adjustable = value }

		override fun dismissable(value: Boolean) = described { it.dismissable = value }

		override fun selectableGroup(value: Boolean) = described { it.selectableGroup = value }

		override fun backHandler(value: Int?) {
			if (value == null) backHandlers.delete(node) else backHandlers.put(node, value)
		}

		override fun backValue(value: Int?) {
			if (value == null) backValues.delete(node) else backValues.put(node, value)
		}

		override fun reportsLayout(value: Boolean) {
			if (value) {
				reportedFrames.put(node, FloatArray(4) { Float.NaN })
				if (applying) dirtyInBatch.put(node, true) else markNodeLayoutDirty(node)
			} else {
				reportedFrames.remove(node)
			}
		}

		override fun reportsLayoutInWindow(value: Boolean) {
			if (value) {
				reportedPlaces.put(node, FloatArray(4) { Float.NaN })
				if (applying) needsInvalidateInBatch = true else invalidate()
			} else {
				reportedPlaces.remove(node)
			}
		}

		override fun reportsSelectionLayout(value: Boolean) {
			if (value) {
				reportedSelections.put(node, null)
				if (applying) needsInvalidateInBatch = true else invalidate()
			} else {
				reportedSelections.remove(node)
			}
		}

		override fun reportsTextLayout(value: Boolean) {
			if (value) {
				reportedTexts.put(node, TextReport())
				dirtyInBatch.put(node, true)
			} else {
				reportedTexts.remove(node)
			}
		}

		override fun reportsScrollLayout(value: Boolean) {
			(view as ScrollNode).layoutReport.reported = value
			if (value) dirtyInBatch.put(node, true)
		}

		override fun liveRegion(value: Int) {
			if (value != Wire.LiveRegion.OFF) markApplied(view, AppliedProps.LIVE_REGION)
			view.accessibilityLiveRegion = when (value) {
				Wire.LiveRegion.POLITE -> ACCESSIBILITY_LIVE_REGION_POLITE
				Wire.LiveRegion.ASSERTIVE -> ACCESSIBILITY_LIVE_REGION_ASSERTIVE
				else -> ACCESSIBILITY_LIVE_REGION_NONE
			}
		}

		override fun paneTitle(value: String) = described { it.paneTitle = value }

		override fun accessibilityError(value: String?) = described(ERROR_CHANGE) { it.error = value }

		override fun accessibilityHidden(value: Boolean) {
			if (viewOrNull == null) {
				if (value && hasMaterializedDescendant(node)) {
					keepView(node)
				} else {
					if (value || flatOrNull != null) {
						val flat = flatOrCreate(node)
						if (flat.accessibilityHidden != value) {
							flat.accessibilityHidden = value
							markFlatDirty(node)
						}
					}
					return
				}
			}
			described { it.hidden = value }
		}

		override fun testTag(value: String) {
			if (value.isNotEmpty()) markApplied(view, AppliedProps.TEST_TAG)
			view.tag = value.ifEmpty { null }
			described { it.testTag = value }
		}

		override fun clickLabel(value: String) = described { it.clickLabel = value }

		override fun longPressLabel(value: String) = described { it.longPressLabel = value }

		override fun customActions(value: String) =
			described { it.customActions = if (value.isEmpty()) emptyList() else value.split(Wire.CUSTOM_ACTION_SEPARATOR) }

		override fun roleDescription(value: String) = described { it.roleDescription = value }

		override fun mergeDescendants(value: Boolean) = described { it.mergeDescendants = value }

		override fun traversalBefore(value: String) = described { it.traversalBefore = value }

		override fun traversalAfter(value: String) = described { it.traversalAfter = value }

		override fun collectionInfo(value: Wire.CollectionInfo?) = described { it.collection = value }

		override fun collectionItemInfo(value: Wire.CollectionItemInfo?) = described { it.collectionItem = value }

		override fun debugName(value: String) {
			if (value.isEmpty()) debugNames.remove(node) else debugNames.put(node, value)
		}

		override fun scrollbarColor(rgba: Int?) {
			(view as? ScrollNode)?.scrollbarColor(rgba?.let { argb(it) })
		}

		private var spareAccessibility = NodeAccessibility(this@GpuiView)

		private inline fun described(
			changeType: Int = AccessibilityEvent.CONTENT_CHANGE_TYPE_UNDEFINED,
			change: (NodeAccessibility) -> Unit,
		) {
			val view = viewOrNull as? InteractiveView ?: return
			val accessibility = view.accessibility ?: spareAccessibility
			val ownState = accessibility.ownState
			change(accessibility)
			if (!accessibility.isUsed) {
				if (accessibility === spareAccessibility) return
				view.accessibility = null
				spareAccessibility = accessibility
			} else if (accessibility === spareAccessibility) {
				markApplied(view as View, AppliedProps.ACCESSIBILITY)
				view.accessibility = accessibility
				spareAccessibility = NodeAccessibility(this@GpuiView)
			}
			val stateChanged = accessibility.ownState != ownState
			accessibility.applyTo(view as View, if (stateChanged) AccessibilityEventCompat.CONTENT_CHANGE_TYPE_STATE_DESCRIPTION else changeType)
		}

		override fun pointerEvents(value: Int) {
			if (value != Wire.PointerEvents.NONE) markApplied(view, AppliedProps.POINTER_EVENTS)
			(view as? InteractiveView)?.pointerEvents = value
		}

		override fun touchTarget(value: Float) {
			val target = pixels(value)
			if (target > 0f) {
				markApplied(view, AppliedProps.TOUCH_TARGET)
				(view.parent as? ViewGroup)?.let(::delegateTouches)
			}
			(view as? InteractiveView)?.touchTarget = target
			touchReach = max(touchReach, target / 2)
		}

		override fun hitSlop(value: Wire.HitSlop) {
			val slop = value.takeIf { it != Wire.HitSlop(0f, 0f, 0f, 0f) }?.let {
				RectF(pixels(if (rtl) it.right else it.left), pixels(it.top), pixels(if (rtl) it.left else it.right), pixels(it.bottom))
			}
			if (slop != null) {
				markApplied(view, AppliedProps.TOUCH_TARGET)
				(view.parent as? ViewGroup)?.let(::delegateTouches)
				touchReach = maxOf(touchReach, slop.left, slop.top, slop.right, slop.bottom)
			}
			(view as? InteractiveView)?.hitSlop = slop
		}

		override fun rawPointer(value: Int) {
			rawPointers.declare(node, value)
			if (value == Wire.RawPointer.CLAIM) markApplied(view, AppliedProps.OCCLUDE)
			takeTouches()
		}

		override fun dragHandle(value: Boolean) {
			if (value) markApplied(view, AppliedProps.DRAG_HANDLE)
			view.setTag(R.id.gpui_drag_handle, if (value) true else null)
		}

		override fun overflowX(value: Int) {
			val target = viewOrNull
			if (target == null) {
				if (value != Wire.Overflow.VISIBLE || flatOrNull != null) {
					val flat = flatOrCreate(node)
					if (flat.overflowX != value) {
						val wasCuts = flat.overflowCuts
						flat.overflowX = value
						invalidateFlat(node)
						if (flat.overflowCuts && hasMaterializedDescendant(node)) {
							keepView(node)
						} else if (flat.overflowCuts != wasCuts) {
							markFlatDirty(node)
						}
					}
				}
				return
			}
			if (value != Wire.Overflow.VISIBLE) markApplied(target, AppliedProps.OVERFLOW)
			(target as? OverflowView)?.overflow?.x = value
		}

		override fun overflowY(value: Int) {
			val target = viewOrNull
			if (target == null) {
				if (value != Wire.Overflow.VISIBLE || flatOrNull != null) {
					val flat = flatOrCreate(node)
					if (flat.overflowY != value) {
						val wasCuts = flat.overflowCuts
						flat.overflowY = value
						invalidateFlat(node)
						if (flat.overflowCuts && hasMaterializedDescendant(node)) {
							keepView(node)
						} else if (flat.overflowCuts != wasCuts) {
							markFlatDirty(node)
						}
					}
				}
				return
			}
			if (value != Wire.Overflow.VISIBLE) markApplied(target, AppliedProps.OVERFLOW)
			(target as? OverflowView)?.overflow?.y = value
		}

		// Switching off borderOverlay makes borders affect layout again, so push animated widths back to layout.
		override fun borderOverlay(value: Boolean) {
			box { it.borderOverlay = value }
			if (value) return
			if (applying) shownInBatch.put(node, true) else if (layoutLengths[node]?.layOutAll(node) == true) markNodeLayoutDirty(node)
		}

		override fun borderDashed(value: Boolean) = box { it.borderDashed = value }

		override fun borderGapEdge(value: Int) = box { it.gapEdge = edgeOf(value) }

		override fun borderGapStart(value: Float) = set { it.borderGapStart(value) }

		override fun borderGapLength(value: Float) = set { it.borderGapLength(value) }

		override fun autoMirrored(value: Boolean) {
			when (val target = viewOrNull) {
				is DrawingView -> target.mirrored = value && rtl
				null -> when (val flat = flatOrNull) {
					is FlatSvg -> flat.renderer.mirrored = value && rtl
					is FlatImage -> flat.renderer.mirrored = value && rtl
					else -> Unit
				}
			}
		}

		override fun listAlignment(value: Int) {
			(view as? ListView)?.align(value)
		}

		override fun rowHeightEstimate(value: Float) {
			(view as? ListView)?.estimateRowHeight(value)
		}

		override fun listAxis(value: Int) {
			(view as? ListView)?.orient(value)
		}

		override fun listLanes(value: Int) {
			(view as? ListView)?.lanes(value)
		}

		override fun listLaneGap(value: Float) {
			(view as? ListView)?.laneGap(value)
		}

		override fun listContentPaddingStart(value: Float) {
			(view as? ListView)?.contentPaddingStart(value)
		}

		override fun listContentPaddingEnd(value: Float) {
			(view as? ListView)?.contentPaddingEnd(value)
		}

		override fun listContentPaddingAlongStart(value: Float) {
			(view as? ListView)?.contentPaddingAlongStart(value)
		}

		override fun listContentPaddingAlongEnd(value: Float) {
			(view as? ListView)?.contentPaddingAlongEnd(value)
		}

		override fun listItemGap(value: Float) {
			(view as? ListView)?.itemGap(value)
		}

		override fun listOverscroll(value: Boolean) {
			(view as? ListView)?.overscroll(value)
		}

		override fun listNestedScrolling(value: Boolean) {
			(view as? ListView)?.isNestedScrollingEnabled = value
		}

		override fun listSnap(value: Int) {
			(view as? ListView)?.snap(value)
		}

		override fun listStaggered(value: Boolean) {
			(view as? ListView)?.stagger(value)
		}

		override fun listRefreshable(value: Boolean) {
			(view as? ListView)?.refreshable(value)
		}

		override fun listRefreshing(value: Boolean) {
			(view as? ListView)?.refresh?.refreshing(value)
		}

		override fun listRefreshOffset(value: Float) {
			(view as? ListView)?.refresh?.offset(value)
		}

		override fun listRefreshColor(rgba: Int?) {
			(view as? ListView)?.refresh?.color(rgba?.let { argb(it) })
		}

		override fun listRefreshContainerColor(rgba: Int?) {
			(view as? ListView)?.refresh?.containerColor(rgba?.let { argb(it) })
		}

		override fun listRefreshLabel(value: String) {
			(view as? ListView)?.refresh?.label = value
		}

		override fun listRefreshValues(value: IntArray) {
			(view as? ListView)?.refresh?.values = value
		}

		override fun listRefreshIndicator(value: Boolean) {
			(view as? ListView)?.refresh?.drawn = value
		}

		override fun listScrollStateReported(value: Boolean) {
			(view as? ListView)?.reportsScrollState = value
		}

		override fun listFollowsEnd(value: Boolean) {
			(view as? ListView)?.follow(value)
		}

		override fun listStickyHeaders(value: IntArray) {
			(view as? ListView)?.stick(value)
		}

		override fun listFullSpanRows(value: IntArray) {
			(view as? ListView)?.spanLanes(value)
		}

		override fun listPaged(value: Boolean) {
			(view as? ListView)?.page(value)
		}

		override fun listAnimated(value: Boolean) {
			(view as? ListView)?.animate(value)
		}

		override fun listReorderable(value: Boolean) {
			(view as? ListView)?.reorder?.reorderable(value)
		}

		override fun listReorderableRows(value: IntArray) {
			(view as? ListView)?.reorderableRows(value)
		}

		override fun scrollSnapOffsets(value: FloatArray) {
			(view as? ScrollXView)?.snapOffsets = value
		}

		override fun imageRequest(value: String) {
			(viewOrNull as? ImageNodeView)?.request(value) ?: (flatOrNull as? FlatImage)?.renderer?.request(value)
		}

		override fun imageSource(value: String) {
			(viewOrNull as? ImageNodeView)?.source(value) ?: (flatOrNull as? FlatImage)?.renderer?.source(value)
		}

		override fun objectFit(value: Int) {
			(viewOrNull as? ImageNodeView)?.fit(value) ?: (flatOrNull as? FlatImage)?.renderer?.fit(value)
		}

		override fun grayscale(value: Boolean) {
			(viewOrNull as? ImageNodeView)?.grayscale(value) ?: (flatOrNull as? FlatImage)?.renderer?.grayscale(value)
		}

		override fun reportsImageLoad(value: Boolean) {
			(viewOrNull as? ImageNodeView)?.let { it.reportsLoad = value }
				?: (flatOrNull as? FlatImage)?.let { it.renderer.reportsLoad = value }
		}

		override fun imageCachePolicy(value: Int) {
			(viewOrNull as? ImageNodeView)?.let { it.cachePolicy = value }
				?: (flatOrNull as? FlatImage)?.let { it.renderer.cachePolicy = value }
		}

		override fun imageSourceRect(value: Wire.SourceRect?) {
			(viewOrNull as? ImageNodeView)?.sourceRect(value) ?: (flatOrNull as? FlatImage)?.renderer?.sourceRect(value)
		}

		override fun svgPreservesColors(value: Boolean) {
			(viewOrNull as? SvgNodeView)?.renderer?.preservesColors(value) ?: (flatOrNull as? FlatSvg)?.renderer?.preservesColors(value)
		}

		override fun svgObjectFit(value: Int?) {
			(viewOrNull as? SvgNodeView)?.renderer?.fit(value) ?: (flatOrNull as? FlatSvg)?.renderer?.fit(value)
		}

		override fun svgDocument(value: String) {
			(viewOrNull as? SvgNodeView)?.document(value) ?: (flatOrNull as? FlatSvg)?.renderer?.document(value)
		}

		override fun svgPath(value: Wire.SvgPath?) {
			(viewOrNull as? SvgNodeView)?.vectorPath(value) ?: (flatOrNull as? FlatSvg)?.renderer?.vectorPath(value)
		}

		override fun nativeViewName(value: String) {
			(view as? NativeSlotView)?.name = value
		}

		override fun nativeViewArguments(value: String) {
			(view as? NativeSlotView)?.arguments = value
		}

		override fun nativeViewKey(value: String) {
			(view as? NativeSlotView)?.key = value
		}

		override fun displayList(value: Wire.DisplayList) {
			val canvas = view as? CanvasNodeView ?: return
			move(Wire.PropId.DISPLAY_LIST, canvas.shown, value)
		}

		override fun contentDrawing(value: Wire.DisplayList?) = layer { box ->
			if (value == null) {
				transitions.stop(node, Wire.PropId.CONTENT_DRAWING)
				box.around = null
			} else {
				val around = box.around ?: NodeDrawing(view, this@GpuiView, node, redraw = box).also { box.around = it }
				move(Wire.PropId.CONTENT_DRAWING, around, value)
			}
		}

		private fun move(prop: Int, shown: NodeDrawing, value: Wire.DisplayList) {
			val drawing = Drawing(value)
			shown.images(drawing.images)
			if (!drawing.matches(shown.drawing)) {
				transitions.stop(node, prop)
			} else if (transitions.move(node, prop, drawing.channels())) {
				return
			}
			shown.show(drawing)
		}

		// Leave non-explicitly-focusable views on FOCUSABLE_AUTO (clickable views remain keyboard-focusable)
		// and keep scroll/list containers focusable so hardware keyboards can scroll them.
		override fun focusable(value: Boolean) {
			if (value) markApplied(view, AppliedProps.FOCUSABLE)
			view.focusable = if (value || view is ScrollNode || view is ListView) FOCUSABLE else FOCUSABLE_AUTO
		}

		override fun duplicatesParentState(value: Boolean) {
			if (value) markApplied(view, AppliedProps.DUPLICATES_PARENT_STATE)
			view.isDuplicateParentStateEnabled = value
			view.refreshDrawableState()
		}

		override fun defaultFocusHighlight(value: Boolean) {
			if (value) focusShownOtherwise.delete(node) else focusShownOtherwise.put(node, true)
			if (view.isFocused) highlightFocus()
		}

		override fun tabIndex(value: Int) = tabOrder.index(node, value)

		override fun tabGroup(value: Boolean) = tabOrder.group(node, value)

		override fun tabStop(value: Boolean) = tabOrder.stop(node, value)

		override fun occlude(value: Boolean) {
			val view = view as? InteractiveView ?: return
			if (view.occludes == value) return
			if (value) markApplied(this.view, AppliedProps.OCCLUDE)
			view.occludes = value
			this.view.setOnGenericMotionListener(if (value) Occlusion else null)
			takeTouches()
		}

		// A view that occludes, or that claims a touch for its raw pointers, takes every touch that starts on it, so that no
		// view around it handles one itself.
		private fun takeTouches() {
			val takes = (view as? InteractiveView)?.occludes == true || rawPointers.claims(node)
			view.setOnTouchListener(if (takes) Occlusion else null)
		}

		override fun hint(value: String) {
			(view as? TextInputView)?.hint(value)
		}

		override fun hintColor(rgba: Int?) {
			(view as? TextInputView)?.hintColor(rgba?.let { argb(it) })
		}

		override fun autofillHints(value: String) {
			(view as? TextInputView)?.autofillHints(value)
		}

		override fun inlineAt(value: Int?) {
			if (value == null) inlineAt.delete(node) else inlineAt.put(node, value)
		}

		override fun inputMask(value: String) {
			(view as? TextInputView)?.mask(value)
		}

		override fun keyboardFlags(value: Int) {
			(view as? TextInputView)?.keyboardFlags(value)
		}

		override fun androidInputTypeFlags(value: Int) {
			(view as? TextInputView)?.androidInputTypeFlags(value)
		}

		override fun androidImeFlags(value: Int) {
			(view as? TextInputView)?.androidImeFlags(value)
		}

		override fun maxLength(value: Int?) {
			(view as? TextInputView)?.maxLength(value)
		}

		override fun allowedCharacters(value: String) {
			(view as? TextInputView)?.allowedCharacters(value)
		}

		override fun receivedContentTypes(value: String) {
			(view as? TextInputView)?.receivedContentTypes(value)
		}

		override fun textInputCustomizers(value: String) {
			(view as? TextInputView)?.customizers(value)
		}

		override fun multiLine(value: Boolean) {
			(view as? TextInputView)?.multiLine(value)
		}

		override fun inputType(value: Int) {
			(view as? TextInputView)?.inputType(value)
		}

		override fun imeAction(value: Int) {
			(view as? TextInputView)?.imeAction(value)
		}

		override fun cursorColor(rgba: Int?) {
			(view as? TextInputView)?.cursorColor(rgba?.let { argb(it) })
		}

		override fun selectionColor(rgba: Int?) {
			(view as? TextInputView)?.selectionColor(rgba?.let { argb(it) })
		}

		override fun readOnly(value: Boolean) {
			val input = view as? TextInputView ?: return
			input.readOnly(value)
			// Android keeps the IME open when a focused view becomes read-only; defer hide to batch end.
			if (value && input.isFocused) keyboardStale = true
		}

		override fun inputDisabled(value: Boolean) {
			val input = view as? TextInputView ?: return
			if (value && input.isFocused) disabledOnceFocusMoves.add(input) else input.disabled(value)
		}

		override fun overlayModal(value: Boolean) {
			(view as? OverlayView)?.modal = value
		}

		override fun overlayTrapsFocus(value: Boolean) {
			(view as? OverlayView)?.trapsFocus = value
		}

		override fun anchorSide(value: Int?) {
			(view as? OverlayView)?.anchorSide = value
			markOverlayFollowDirty()
		}

		override fun anchorAlign(value: Int) {
			(view as? OverlayView)?.anchorAlign = value
			markOverlayFollowDirty()
		}

		override fun overlayOrder(value: Int) {
			(view as? OverlayView)?.let { overlays.order(it, value) }
			markOverlayFollowDirty()
		}

		override fun overlayZIndex(value: Int) {
			(view as? OverlayView)?.let { overlays.zIndex(it, value) }
			markOverlayFollowDirty()
		}

		override fun anchorOffsetAlong(value: Float) {
			(view as? OverlayView)?.anchorAlong = value
			markOverlayFollowDirty()
		}

		override fun anchorOffsetAway(value: Float) {
			(view as? OverlayView)?.anchorAway = value
			markOverlayFollowDirty()
		}

		override fun overlayEdgeMarginX(value: Float) {
			(view as? OverlayView)?.edgeMarginX = value
			markOverlayFollowDirty()
		}

		override fun overlayEdgeMarginY(value: Float) {
			(view as? OverlayView)?.edgeMarginY = value
			markOverlayFollowDirty()
		}

		private fun markOverlayFollowDirty() {
			if (applying) {
				overlaysFollowDirtyInBatch = true
			} else {
				overlays.follow()
				overlays.invalidate()
			}
		}
	}

	@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)
	class FlatInspection internal constructor(
		val nodeId: Int,
		val view: View?,
		val host: ViewGroup,
		val left: Int,
		val top: Int,
		val width: Int,
		val height: Int,
		val kind: Int,
		val text: String?,
		val label: String?,
		val alpha: Float,
		val rotation: Float,
		val isLaidOut: Boolean,
		private val hidden: Boolean,
		private val clipLeft: Int,
		private val clipTop: Int,
		private val clipRight: Int,
		private val clipBottom: Int,
		private val drawSelf: (Canvas) -> Unit,
		private val a11yInfo: () -> AccessibilityNodeInfo?,
		private val a11yAction: (Int) -> Boolean,
	) {
		val right: Int get() = left + width
		val bottom: Int get() = top + height
		val density: Float get() = host.resources.displayMetrics.density
		val isShown: Boolean get() = if (view != null) view.isShown else host.isShown && !hidden

		fun locationOnScreen(out: IntArray) {
			if (view != null) {
				view.getLocationOnScreen(out)
				return
			}
			host.getLocationOnScreen(out)
			out[0] += left - host.scrollX
			out[1] += top - host.scrollY
		}

		fun globalVisibleRect(out: Rect): Boolean {
			if (view != null) return view.getGlobalVisibleRect(out)
			if (!host.isAttachedToWindow) return false
			val visible = Rect()
			if (!host.inSight(host.getGlobalVisibleRect(visible), visible)) return false
			val cl = max(left, clipLeft)
			val ct = max(top, clipTop)
			val cr = kotlin.math.min(left + width, clipRight)
			val cb = kotlin.math.min(top + height, clipBottom)
			if (cl >= cr || ct >= cb) return false
			val win = IntArray(2)
			host.getLocationInWindow(win)
			out.set(win[0] + cl - host.scrollX, win[1] + ct - host.scrollY, win[0] + cr - host.scrollX, win[1] + cb - host.scrollY)
			return out.intersect(visible)
		}

		fun draw(canvas: Canvas) = drawSelf(canvas)

		fun accessibilityNodeInfo(): AccessibilityNodeInfo? = a11yInfo()

		fun performAccessibilityAction(action: Int): Boolean = a11yAction(action)

		companion object {
			const val KIND_ALL = 0
			const val KIND_CONTAINER = Wire.NodeKind.CONTAINER
			const val KIND_TEXT = Wire.NodeKind.TEXT
			const val KIND_IMAGE = Wire.NodeKind.IMAGE
			const val KIND_SVG = Wire.NodeKind.SVG
			const val KIND_TEXT_AND_INPUT = -1
		}
	}

	@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)
	fun inspectNodes(kind: Int = FlatInspection.KIND_ALL): List<FlatInspection> {
		val found = ArrayList<FlatInspection>()
		root?.let { collectInspections(it, kind, found) }
		for (index in 0 until overlays.childCount) {
			(overlays.getChildAt(index) as? NodeView)?.node?.let { collectInspections(it, kind, found) }
		}
		return found
	}

	@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)
	fun inspectText(label: String): FlatInspection? {
		val node = findTextNode(label) ?: return null
		return inspectionOfNode(node)
	}

	@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)
	fun inspectBoxForText(label: String): FlatInspection? {
		val textNode = findTextNode(label) ?: return null
		return inspectParent(textNode)
	}

	@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)
	fun inspectParent(node: Int): FlatInspection? {
		var cur = node
		while (parents.indexOfKey(cur) >= 0) {
			val parent = parents[cur]
			inspectionOfNode(parent)?.let { return it }
			cur = parent
		}
		return null
	}

	@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)
	fun inspectNeighborOfText(label: String, places: Int): FlatInspection? {
		val textNode = findTextNode(label) ?: return null
		var visualParent = textNode
		while (parents.indexOfKey(visualParent) >= 0) {
			val parent = parents[visualParent]
			if (nodes.getOrNull(parent) != null || flatNodes.getOrNull(parent) != null) {
				visualParent = parent
				break
			}
			visualParent = parent
		}
		if (visualParent == textNode) return null
		val siblings = ArrayList<Int>()
		collectVisualChildren(visualParent, siblings)
		val at = siblings.indexOf(textNode)
		if (at < 0) return null
		val target = siblings.getOrNull(at + places) ?: return null
		return inspectionOfNode(target)
	}

	private fun collectVisualChildren(parent: Int, out: ArrayList<Int>) {
		val listed = children.getOrNull(parent) ?: return
		for (child in listed) {
			val view = nodes.getOrNull(child)
			if (view is OverlayView) continue
			if (view != null || flatNodes.getOrNull(child) != null) {
				out.add(child)
			} else {
				collectVisualChildren(child, out)
			}
		}
	}

	private fun findTextNode(label: String): Int? {
		val all = inspectNodes(FlatInspection.KIND_TEXT)
		for (index in 0 until all.size) {
			if (all[index].text == label) return all[index].nodeId
		}
		return null
	}

	private fun collectInspections(node: Int, filterKind: Int, out: ArrayList<FlatInspection>) {
		val view = nodes.getOrNull(node)
		if (view is ListView) {
			for (index in 0 until view.childCount) {
				val slot = view.getChildAt(index) as? RowView ?: continue
				val row = slot.rowNode
				if (row >= 0) collectInspections(row, filterKind, out)
			}
			return
		}
		val kind = nodeKinds[node].toInt()
		val matches = when (filterKind) {
			FlatInspection.KIND_ALL -> true
			FlatInspection.KIND_TEXT_AND_INPUT -> kind == Wire.NodeKind.TEXT || kind == Wire.NodeKind.TEXT_INPUT
			else -> kind == filterKind
		}
		if (matches) {
			inspectionOfNode(node)?.let(out::add)
		}
		val listed = children.getOrNull(node) ?: return
		for (child in listed) {
			if (nodes.getOrNull(child) is OverlayView) continue
			collectInspections(child, filterKind, out)
		}
	}

	private fun inspectionOfNode(node: Int): FlatInspection? {
		val view = nodes.getOrNull(node)
		if (view != null) {
			val host = view.parent as? ViewGroup ?: return null
			val kind = nodeKinds[node].toInt()
			val text = when (view) {
				is TextNodeView -> view.renderer.text
				is TextInputView -> view.createAccessibilityNodeInfo().text?.toString()
				else -> null
			}
			val label = view.contentDescription?.toString()
			return FlatInspection(
				nodeId = node,
				view = view,
				host = host,
				left = view.left,
				top = view.top,
				width = view.width,
				height = view.height,
				kind = kind,
				text = text,
				label = label,
				alpha = view.alpha,
				rotation = view.rotation,
				isLaidOut = view.isLaidOut,
				hidden = view.visibility != VISIBLE,
				clipLeft = Int.MIN_VALUE,
				clipTop = Int.MIN_VALUE,
				clipRight = Int.MAX_VALUE,
				clipBottom = Int.MAX_VALUE,
				drawSelf = view::draw,
				a11yInfo = view::createAccessibilityNodeInfo,
				a11yAction = { action -> view.performAccessibilityAction(action, null) },
			)
		}
		val flat = flatNodes.getOrNull(node)?.takeIf { it.owner != null } ?: return null
		return inspectionOf(flat)
	}

	private fun inspectionOf(flat: FlatNode): FlatInspection {
		val host = flat.owner!!
		val kind = when (flat) {
			is FlatText -> FlatInspection.KIND_TEXT
			is FlatImage -> FlatInspection.KIND_IMAGE
			is FlatSvg -> FlatInspection.KIND_SVG
			is FlatContainer -> FlatInspection.KIND_CONTAINER
		}
		val text = (flat as? FlatText)?.renderer?.text
		val label = (flat as? FlatText)?.renderer?.let { it.label.ifEmpty { it.text }.ifEmpty { null } }
		return FlatInspection(
			nodeId = flat.node,
			view = null,
			host = host,
			left = flat.effectiveX,
			top = flat.effectiveY,
			width = flat.width,
			height = flat.height,
			kind = kind,
			text = text,
			label = label,
			alpha = flat.alpha,
			rotation = flat.rotation,
			isLaidOut = flat.placed && host.isLaidOut,
			hidden = flat.effectiveHidden,
			clipLeft = flat.clipLeft,
			clipTop = flat.clipTop,
			clipRight = flat.clipRight,
			clipBottom = flat.clipBottom,
			drawSelf = { canvas -> flat.drawSubtree(canvas, 0, 0, 1f, 1f, RectF()) },
			a11yInfo = { host.flatAccessibilityProvider()?.createAccessibilityNodeInfo(flat.node) },
			a11yAction = { action -> host.flatAccessibilityProvider()?.performAction(flat.node, action, null) == true },
		)
	}

	companion object {
		private const val NO_NODE = -1
		private val NONE_UNDER = IntArray(0)

		private const val INITIAL_NODE_KINDS = 64

		private const val FIRST_DRAW_HOLD = 1_000L

		private const val INITIAL_FRAMES_FLOATS = 256

		private const val INITIAL_RESULTS_BYTES = 4096

		private const val VIEW_POOL_CAPACITY = 64

		private const val ALL_TEXT_PROPS = AppliedProps.TEXT or AppliedProps.TEXT_COLOR or AppliedProps.TEXT_SIZE or
			AppliedProps.FONT or AppliedProps.LINE_HEIGHT or AppliedProps.LETTER_SPACING or AppliedProps.PARAGRAPH or
			AppliedProps.TEXT_WRAP or AppliedProps.TEXT_ELLIPSIS or AppliedProps.LINE_CLAMP or AppliedProps.UNDERLINE or
			AppliedProps.STRIKETHROUGH or AppliedProps.TEXT_BACKGROUND or AppliedProps.TEXT_RUNS or AppliedProps.TEXT_LABEL

		// A batch starts with the wire version.
		private const val ATTACHMENT_AT = Int.SIZE_BYTES

		private val BORDER_WIDTHS = Wire.PropId.BORDER_TOP_WIDTH..Wire.PropId.BORDER_LEFT_WIDTH

		// The keys that View presses and clicks with, which its KeyEvent.isConfirmKey keeps hidden.
		private val CONFIRM_KEYS = setOf(
			KeyEvent.KEYCODE_DPAD_CENTER,
			KeyEvent.KEYCODE_ENTER,
			KeyEvent.KEYCODE_SPACE,
			KeyEvent.KEYCODE_NUMPAD_ENTER,
		)

		// Props handled purely by layout (plus debugName) that do not require materializing a container View.
		private val LAYOUT_PROPS = BitSet().apply {
			set(Wire.PropId.DISPLAY, Wire.PropId.PADDING_LEFT + 1)
			set(Wire.PropId.FLEX_SHRINK)
			set(Wire.PropId.MARGIN_TOP, Wire.PropId.INSET_LEFT + 1)
			set(Wire.PropId.GRID_COLUMNS, Wire.PropId.GRID_ROW_END + 1)
			set(Wire.PropId.AVOID_KEYBOARD)
			set(Wire.PropId.SAFE_AREA_PADDING)
			set(Wire.PropId.TRACKED_FRAME)
			set(Wire.PropId.DEBUG_NAME)
		}

		// Visual-only props rendered directly by FlatNode without materializing an Android View.
		private val FLAT_VISUAL_PROPS = BitSet().apply {
			set(Wire.PropId.BACKGROUND)
			set(Wire.PropId.BACKGROUND_BRUSH, Wire.PropId.BORDER_BRUSH + 1)
			set(Wire.PropId.BORDER_TOP_WIDTH, Wire.PropId.BORDER_COLOR + 1)
			set(Wire.PropId.BORDER_OVERLAY)
			set(Wire.PropId.BORDER_DASHED)
			set(Wire.PropId.BORDER_GAP_EDGE, Wire.PropId.BORDER_GAP_LENGTH + 1)
			set(Wire.PropId.TOP_LEFT_RADIUS, Wire.PropId.BOTTOM_LEFT_RADIUS + 1)
			set(Wire.PropId.CLIP_SHAPE)
			set(Wire.PropId.BOX_SHADOWS)
			set(Wire.PropId.INSET_SHADOWS)
			set(Wire.PropId.ELEVATION)
			set(Wire.PropId.OPACITY)
			set(Wire.PropId.HIDDEN)
			set(Wire.PropId.OVERFLOW_X)
			set(Wire.PropId.OVERFLOW_Y)
			set(Wire.PropId.ACCESSIBILITY_HIDDEN)
			set(Wire.PropId.TRANSLATE_X, Wire.PropId.ROTATION + 1)
			set(Wire.PropId.TRANSLATE_X_RELATIVE_TO)
			set(Wire.PropId.TRANSLATE_Y_RELATIVE_TO)
			set(Wire.PropId.TEXT, Wire.PropId.TEXT_SIZE + 1)
			set(Wire.PropId.FONT_WEIGHT, Wire.PropId.TEXT_RUNS + 1)
			set(Wire.PropId.LETTER_SPACING)
			set(Wire.PropId.ELLIPSIS_TEXT)
			set(Wire.PropId.TEXT_DIRECTION)
			set(Wire.PropId.TEXT_HYPHENS)
			set(Wire.PropId.TEXT_LINE_BREAK)
			set(Wire.PropId.UNDERLINE)
			set(Wire.PropId.STRIKETHROUGH)
			set(Wire.PropId.REPORTS_TEXT_LAYOUT)
			set(Wire.PropId.SVG_DOCUMENT)
			set(Wire.PropId.SVG_PATH)
			set(Wire.PropId.SVG_PRESERVES_COLORS)
			set(Wire.PropId.SVG_OBJECT_FIT)
			set(Wire.PropId.AUTO_MIRRORED)
			set(Wire.PropId.IMAGE_SOURCE, Wire.PropId.GRAYSCALE + 1)
			set(Wire.PropId.IMAGE_CACHE_POLICY)
			set(Wire.PropId.IMAGE_REQUEST)
			set(Wire.PropId.IMAGE_SOURCE_RECT)
			set(Wire.PropId.REPORTS_IMAGE_LOAD)
		}

		// Props that affect Taffy layout, measured size, or host child placement.
		private val RELAYOUT_PROPS = BitSet().apply {
			set(Wire.PropId.DISPLAY, Wire.PropId.PADDING_LEFT + 1)
			set(Wire.PropId.TEXT)
			set(Wire.PropId.TEXT_SIZE)
			set(Wire.PropId.FLEX_SHRINK)
			set(Wire.PropId.FONT_WEIGHT, Wire.PropId.LINE_HEIGHT + 1)
			set(Wire.PropId.TEXT_WRAP, Wire.PropId.LINE_CLAMP + 1)
			set(Wire.PropId.TEXT_RUNS, Wire.PropId.IMAGE_SOURCE + 1)
			set(Wire.PropId.MARGIN_TOP, Wire.PropId.BORDER_LEFT_WIDTH + 1)
			set(Wire.PropId.HINT, Wire.PropId.INPUT_TYPE + 1)
			set(Wire.PropId.AVOID_KEYBOARD)
			set(Wire.PropId.GRID_COLUMNS, Wire.PropId.GRID_ROW_END + 1)
			set(Wire.PropId.SAFE_AREA_PADDING)
			set(Wire.PropId.OVERFLOW_X, Wire.PropId.BORDER_OVERLAY + 1)
			set(Wire.PropId.INLINE_AT)
			set(Wire.PropId.NATIVE_VIEW_NAME)
			set(Wire.PropId.NATIVE_VIEW_ARGUMENTS)
			set(Wire.PropId.LETTER_SPACING)
			set(Wire.PropId.ELLIPSIS_PLACE, Wire.PropId.FONT_VARIATION_SETTINGS + 1)
			set(Wire.PropId.ELLIPSIS_TEXT)
			set(Wire.PropId.TEXT_HYPHENS)
			set(Wire.PropId.TEXT_LINE_BREAK)
			set(Wire.PropId.TRACKED_FRAME, Wire.PropId.FRAME_LENGTHS + 1)
			set(Wire.PropId.NATIVE_VIEW_KEY)
		}

		// Non-public framework resource; 0 if absent on a device.
		private val PREF_DIALOG_WIDTH = Resources.getSystem().getIdentifier("config_prefDialogWidth", "dimen", "android")

		// Non-public framework resource; defaults to true if absent.
		private val USES_FOCUS_HIGHLIGHT = Resources.getSystem().run {
			val id = getIdentifier("config_useDefaultFocusHighlight", "bool", "android")
			id == 0 || getBoolean(id)
		}

		private fun laysOut(prop: Int, view: View?, flat: FlatNode? = null): Boolean =
			LayoutLengths.has(prop) || prop in BORDER_WIDTHS && ((view?.background as? Box) ?: flat?.box)?.borderOverlay != true

		private val mainThread = Handler(Looper.getMainLooper())

		// Ordered by most recently attached; main thread only.
		private val inWindows = ArrayList<GpuiView>()

		internal fun activityStarted(activity: Activity, started: Boolean) {
			for (view in inWindows) if (view.activity() === activity) view.activityStarted(started)
			handOff()
		}

		internal fun activityResumed(activity: Activity, resumed: Boolean) {
			for (view in inWindows) if (view.activity() === activity) view.activityResumed(resumed)
		}

		private fun hostOf(window: String?) = inWindows.find { it.attachment != null && it.windowName == window }

		// Attaching moves a view to the end before it gives the Activity the app's window controls.
		internal fun lastAttachedIn(activity: Activity) = inWindows.lastOrNull { it.activity() === activity }

		internal fun submit(slot: Int, batch: ByteBuffer, len: Int) {
			batch.clear()
			batch.limit(len)
			batch.order(ByteOrder.LITTLE_ENDIAN)
			val attachment = batch.getInt(ATTACHMENT_AT)
			val view = inWindows.find { it.attachment == attachment }
			if (view == null) Bridge.nativeReleaseBatch(slot) else view.submit(slot, batch, len)
		}

		internal fun fontsAdded(families: Set<String>) {
			for (view in inWindows) view.fontsAdded(families)
		}

		internal fun keyAnswered(key: Int, used: Boolean) {
			inWindows.find { it.keys.awaits(key) }?.keys?.answered(key, used)
		}

		private fun handOff() {
			for (view in inWindows.reversed()) view.reattach()
		}

		// Main thread only.
		private val nativeViews = HashMap<String, NativeViewFactory<*>>()

		/**
		 * Registers [factory] to build Android views for Rust `native_view(name)` elements, replacing any
		 * prior registration for [name]. Call on the main thread before showing a [GpuiView] (for
		 * example, in `Application.onCreate` or a [GpuiPlugin]).
		 *
		 * [NativeViewFactory.create] is called with the host Activity's `Context` whenever an instance is
		 * mounted (first render, new Activity, or recycled list row), and [NativeViewFactory.dispose] once
		 * the host removes the view for good. The host owns the returned view, so keep long-lived state
		 * such as media players outside the view itself.
		 */
		fun registerNativeView(name: String, factory: NativeViewFactory<*>) {
			nativeViews[name] = factory
		}

		/** Registers a [NativeViewFactory] for [name] that ignores element arguments. */
		fun registerNativeView(name: String, factory: (Context) -> View) = registerNativeView(
			name,
			object : NativeViewFactory<View> {
				override fun create(context: Context) = factory(context)

				override fun update(view: View, arguments: JSONObject) = Unit
			},
		)

		internal fun nativeViewFactory(name: String): NativeViewFactory<*> = checkNotNull(nativeViews[name]) {
			"the app shows a native view named \"$name\" and no factory is registered as \"$name\": register one " +
				"with GpuiView.registerNativeView before the app shows it"
		}

		private const val LIBRARY = "io.github.namecallfilter.gpui.library"
		private const val DEFAULT_FRAME_PERIOD_NANOS = 1_000_000_000L / 60L

		private var loaded = false

		/**
		 * Loads the Rust shared library (`lib<name>.so`) declared in the manifest's `<application>`
		 * meta-data, registers any declared [GpuiPlugin] implementations, and loads the app's
		 * WebAssembly module if `io.github.namecallfilter.gpui.wasm` meta-data names one:
		 *
		 * ```xml
		 * <meta-data android:name="io.github.namecallfilter.gpui.library" android:value="hello" />
		 * ```
		 *
		 * The Rust app starts on the first view creation/attachment or [GpuiHost.callApp] call. [GpuiActivity]
		 * invokes this automatically; custom Activities hosting a [GpuiView] must call it before showing
		 * the view, in `onCreate` for the app to get back its saved state when the view is made later, as
		 * in a Fragment.
		 */
		fun load(context: Context) {
			val application = context.packageManager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA)
			val metaData = application.metaData ?: Bundle.EMPTY
			val name = checkNotNull(metaData.getString(LIBRARY)) {
				"the manifest gives its application no `$LIBRARY` meta-data naming the app's library"
			}
			System.loadLibrary(name)
			checkWireVersion("lib$name.so", Bridge.nativeWireVersion())
			Plugins.register(context, metaData)
			WasmModules.start(context, metaData)
			GpuiHost.start(context)
			loaded = true
		}

		private fun windowNameIn(context: Context, attrs: AttributeSet?, defStyleAttr: Int): String? {
			val values = context.obtainStyledAttributes(attrs, R.styleable.GpuiView, defStyleAttr, 0)
			return try {
				values.getString(R.styleable.GpuiView_gpuiWindowName)
			} finally {
				values.recycle()
			}
		}

		internal fun <T> attachAllAgain(between: () -> T): T {
			val attached = inWindows.filter { it.attachment != null }
			attached.forEach(GpuiView::detach)
			return between().also { attached.forEach(GpuiView::attachAtLayout) }
		}
	}
}

private class ViewState(var isPressed: Boolean, var isFocused: Boolean, var isHovered: Boolean) {
	var pressed = emptyList<AnimatedValue>()
	var focused = emptyList<AnimatedValue>()
	var hovered = emptyList<AnimatedValue>()
	var values = IntArray(0)
	var shown = emptyList<AnimatedValue>()
	val bases = ArrayList<AnimatedValue>()

	val isUnused: Boolean get() = pressed.isEmpty() && focused.isEmpty() && hovered.isEmpty() && values.isEmpty()

	// Precedence: pressed > hovered > focused.
	fun shows(focusVisible: Boolean): List<AnimatedValue> {
		var shown = if (isFocused && focusVisible) focused else emptyList()
		if (isHovered) shown = hovered.over(shown)
		if (isPressed) shown = pressed.over(shown)
		return shown
	}

	private fun List<AnimatedValue>.over(others: List<AnimatedValue>) =
		this + others.filter { other -> none { it.prop == other.prop } }
}

private class Translation {
	var xTag = Wire.LengthTag.DP
	var x = 0f
	var yTag = Wire.LengthTag.DP
	var y = 0f

	// The lengths in dp that a fraction is of, where not the view's own width or height.
	var xRelativeTo: Float? = null
	var yRelativeTo: Float? = null

	fun measureIn(x: Boolean, tag: Int, target: Float): UnitChange {
		val change = if (x) unitChange(xTag, this.x, tag, target) else unitChange(yTag, y, tag, target)
		if (change != UnitChange.KEEP) if (x) xTag = tag else yTag = tag
		return change
	}

	fun moveBy(view: View, density: Float, rtl: Boolean) {
		val along = pixels(xTag, x, xRelativeTo, view.width, density)
		view.translationX = if (rtl) -along else along
		view.translationY = pixels(yTag, y, yRelativeTo, view.height, density)
	}

	fun moveFlat(flat: FlatNode, density: Float, rtl: Boolean) {
		val along = pixels(xTag, x, xRelativeTo, flat.width, density)
		flat.translationX = if (rtl) -along else along
		flat.translationY = pixels(yTag, y, yRelativeTo, flat.height, density)
	}

	private fun pixels(tag: Int, length: Float, relativeTo: Float?, size: Int, density: Float): Float = when {
		tag != Wire.LengthTag.FRACTION -> length * density
		relativeTo != null -> length * relativeTo * density
		else -> length * size
	}
}

// The edges hold the top, right, bottom and left of the safe area, then of the status bars, the navigation bars, the
// display cutout, the system gestures, the keyboard and the stable safe area, and the corner radii are from the top left
// round to the bottom left, all in px and with x from the start edge.
private class Environment(
	val width: Float,
	val height: Float,
	val density: Float,
	val fontScale: Float,
	val durationScale: Float,
	val interactiveTimeout: Int,
	val nonInteractiveTimeout: Int,
	val touchExploration: Boolean,
	val edges: FloatArray,
	val cornerRadii: FloatArray,
	val dialogWidth: Float,
	val dark: Boolean,
	val rtl: Boolean,
	val is24HourFormat: Boolean,
	val contrast: Float,
	val fontWeightAdjustment: Int,
	val palette: IntArray?,
	val locales: String,
	val packedStrings: ByteArray,
	val firstDayOfWeek: Int,
	val today: Long,
) {
	val top get() = edges[0]
	val right get() = edges[1]
	val bottom get() = edges[2]
	val left get() = edges[3]
	val keyboard get() = edges[IME_BOTTOM]

	// Little-endian, as Rust Screen::decode reads it.
	fun pack(withStrings: Boolean): ByteArray {
		val strings = if (withStrings) packedStrings else null
		val size = 4 * (WORDS + edges.size + cornerRadii.size) + BYTES + 8 + 4 + 4 * (palette?.size ?: 0) + 4 + (strings?.size ?: 0)
		val packed = ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN)
		packed.putFloat(width).putFloat(height).putFloat(density).putFloat(fontScale).putFloat(durationScale)
		packed.putInt(interactiveTimeout).putInt(nonInteractiveTimeout).put(touchExploration.toByte())
		for (inset in edges) packed.putFloat(inset)
		for (radius in cornerRadii) packed.putFloat(radius)
		packed.putFloat(dialogWidth).put(dark.toByte()).put(rtl.toByte()).put(is24HourFormat.toByte())
		packed.putFloat(contrast).putInt(fontWeightAdjustment).put(firstDayOfWeek.toByte()).putLong(today)
		packed.putInt(palette?.size ?: -1)
		palette?.forEach(packed::putInt)
		packed.putInt(strings?.size ?: -1)
		strings?.let(packed::put)
		return packed.array()
	}

	override fun equals(other: Any?): Boolean {
		if (this === other) return true
		if (other !is Environment) return false
		return width == other.width &&
			height == other.height &&
			density == other.density &&
			fontScale == other.fontScale &&
			durationScale == other.durationScale &&
			interactiveTimeout == other.interactiveTimeout &&
			nonInteractiveTimeout == other.nonInteractiveTimeout &&
			touchExploration == other.touchExploration &&
			edges.contentEquals(other.edges) &&
			cornerRadii.contentEquals(other.cornerRadii) &&
			dialogWidth == other.dialogWidth &&
			dark == other.dark &&
			rtl == other.rtl &&
			is24HourFormat == other.is24HourFormat &&
			contrast == other.contrast &&
			fontWeightAdjustment == other.fontWeightAdjustment &&
			palette.contentEquals(other.palette) &&
			locales == other.locales &&
			firstDayOfWeek == other.firstDayOfWeek &&
			today == other.today
	}

	override fun hashCode(): Int {
		var result = width.hashCode()
		result = 31 * result + height.hashCode()
		result = 31 * result + density.hashCode()
		result = 31 * result + fontScale.hashCode()
		result = 31 * result + durationScale.hashCode()
		result = 31 * result + interactiveTimeout
		result = 31 * result + nonInteractiveTimeout
		result = 31 * result + touchExploration.hashCode()
		result = 31 * result + edges.contentHashCode()
		result = 31 * result + cornerRadii.contentHashCode()
		result = 31 * result + dialogWidth.hashCode()
		result = 31 * result + dark.hashCode()
		result = 31 * result + rtl.hashCode()
		result = 31 * result + is24HourFormat.hashCode()
		result = 31 * result + contrast.hashCode()
		result = 31 * result + fontWeightAdjustment
		result = 31 * result + palette.contentHashCode()
		result = 31 * result + locales.hashCode()
		result = 31 * result + firstDayOfWeek
		result = 31 * result + today.hashCode()
		return result
	}

	companion object {
		// The safe area and six kinds of insets, four edges each.
		const val EDGES = 7 * 4
		private const val IME_BOTTOM = 5 * 4 + 2
		// The 4-byte width, height, density, fontScale, durationScale, interactiveTimeout, nonInteractiveTimeout,
		// dialogWidth, contrast and fontWeightAdjustment.
		private const val WORDS = 10
		// touchExploration, dark, rtl, is24HourFormat and firstDayOfWeek.
		private const val BYTES = 5
	}
}

private fun Boolean.toByte(): Byte = if (this) 1 else 0

// Convert between wire 0xRRGGBBAA and Android 0xAARRGGBB.
internal fun argb(rgba: Int): Int = (rgba ushr 8) or (rgba shl 24)

internal fun rgba(argb: Int): Int = (argb shl 8) or (argb ushr 24)

internal fun checkWireVersion(library: String, version: Int) {
	check(version == Wire.VERSION) {
		"$library speaks version $version of the wire format and this host speaks version ${Wire.VERSION}: " +
			"build both from the same release of gpui-android"
	}
}
