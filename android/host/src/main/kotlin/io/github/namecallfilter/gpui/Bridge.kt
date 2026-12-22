package io.github.namecallfilter.gpui

import android.os.Handler
import android.os.Looper
import android.util.Log
import java.nio.ByteBuffer
import java.nio.ByteOrder

internal object Bridge {
	// Async handler bypasses Choreographer's Looper sync barrier so submitted batches and added fonts
	// are not delayed by an extra frame when a view invalidates between frames.
	private val mainThread = Handler.createAsync(Looper.getMainLooper())

	private val requests by lazy {
		HostRequests(object : HostRequests.Answers {
			override fun reply(request: Long, value: String) = nativeReply(request, value)

			override fun replyBytes(request: Long, value: ByteArray) = nativeReplyBytes(request, value)

			override fun streamItem(request: Long, value: String) = nativeStreamItem(request, value)

			override fun streamItemBytes(request: Long, value: ByteArray) = nativeStreamItemBytes(request, value)

			override fun streamEnded(request: Long) = nativeStreamEnded(request)

			override fun notRegistered(request: Long, name: String) = nativeNotRegistered(request, name)

			override fun coded(request: Long, exception: HostCallException) =
				nativeRequestCoded(request, exception.code, exception.message, exception.details?.toString())

			override fun failed(request: Long, exception: Exception) {
				if (exception is NoActivityException) return nativeNoActivity(request)
				// Rust receives only exception.toString(); log full stack trace locally.
				Log.w("gpui", "a method or a stream of the app's Android code failed", exception)
				nativeRequestFailed(request, exception.toString())
			}
		})
	}

	// Main thread only.
	val appCalls = AppCalls(::nativeCallApp, ::nativeCancelAppCall)

	@JvmStatic
	external fun nativeWireVersion(): Int

	@JvmStatic
	external fun nativeStart(framePeriodNanos: Long)

	// Returns the attachment id, which every function about that view takes first; environment is as nativeEnvironment's.
	@JvmStatic
	external fun nativeAttach(window: String?, environment: ByteArray, framePeriodNanos: Long): Int

	@JvmStatic
	external fun nativeDetach(attachment: Int)

	@JvmStatic
	external fun nativeSetFramesBuffer(attachment: Int, buffer: ByteBuffer)

	@JvmStatic
	external fun nativeSetResultsBuffer(attachment: Int, buffer: ByteBuffer)

	// Validates the checked-out direct batch in `slot` for the attachment and extracts layout props.
	// Returns whether pending frame-following props or value ranges need draining.
	@JvmStatic
	external fun nativeApply(attachment: Int, slot: Int, len: Int): Boolean

	@JvmStatic
	external fun nativeApplied(attachment: Int, seq: Int, slot: Int)

	@JvmStatic
	external fun nativeReleaseBatch(slot: Int)

	// (x, y) are in host dp, meta is Android's meta state, and count says which click in a row this is there.
	@JvmStatic
	external fun nativeClick(attachment: Int, seq: Int, node: Int, source: Int, x: Float, y: Float, meta: Int, count: Int)

	// (x, y) are in host dp when source is a touch or a mouse.
	@JvmStatic
	external fun nativeLongPress(attachment: Int, seq: Int, node: Int, source: Int, x: Float, y: Float)

	// (x, y) are in host dp.
	@JvmStatic
	external fun nativeDoubleTap(attachment: Int, seq: Int, node: Int, x: Float, y: Float)

	@JvmStatic
	external fun nativeTextClick(attachment: Int, seq: Int, node: Int, range: Int)

	@JvmStatic
	external fun nativeTextLongPress(attachment: Int, seq: Int, node: Int, range: Int)

	@JvmStatic
	external fun nativeReceiveContent(attachment: Int, seq: Int, node: Int, uri: String, mimeType: String)

	@JvmStatic
	external fun nativeSelectionAction(attachment: Int, seq: Int, node: Int, action: Int, start: Int, end: Int)

	@JvmStatic
	external fun nativeListRefresh(attachment: Int, seq: Int, node: Int)

	@JvmStatic
	external fun nativeListScrollState(attachment: Int, seq: Int, node: Int, state: Int)

	@JvmStatic
	external fun nativeListReorder(attachment: Int, seq: Int, node: Int, version: Int, from: Int, to: Int)

	// (x, y) are in host dp, and meta is Android's meta state.
	@JvmStatic
	external fun nativeOutsideClick(attachment: Int, seq: Int, node: Int, source: Int, x: Float, y: Float, meta: Int)

	@JvmStatic
	external fun nativeBack(attachment: Int, seq: Int, node: Int, gesture: Boolean, settled: Boolean)

	// value is only read for set-value actions.
	@JvmStatic
	external fun nativeAccessibilityAction(attachment: Int, seq: Int, node: Int, action: Int, value: Float)

	@JvmStatic
	external fun nativeCustomAction(attachment: Int, seq: Int, node: Int, index: Int, label: String)

	// Coordinates and size are in dp, relative to parent's top-left before parent scroll.
	@JvmStatic
	external fun nativeLaidOut(attachment: Int, seq: Int, node: Int, x: Float, y: Float, width: Float, height: Float)

	// Coordinates and size are in dp as drawn in the host's view, x from its start edge.
	@JvmStatic
	external fun nativeLaidOutInWindow(attachment: Int, seq: Int, node: Int, x: Float, y: Float, width: Float, height: Float)

	@JvmStatic
	external fun nativeTextLaidOut(
		attachment: Int,
		seq: Int,
		node: Int,
		width: Float,
		height: Float,
		lines: Int,
		visibleEnd: Int,
		truncated: Boolean,
		nodeWidth: Int,
		imageWidths: IntArray,
	)

	// boxes holds the place and the size of each in dp, x from the input's start edge, the cursor's first if hasCursor.
	@JvmStatic
	external fun nativeSelectionLaidOut(attachment: Int, seq: Int, node: Int, hasCursor: Boolean, boxes: FloatArray)

	// Invoked on the app's thread, with a Wire.TextLayoutRequest and the props of its text.
	@JvmStatic
	fun layOutText(request: ByteArray): ByteArray = TextLayouts.layOut(SystemServices.context, request)

	// (x, y) in host dp; node is -1 when no target owns the event. A pointer that goes down has under it the nodes whose
	// bounds it is in.
	@JvmStatic
	external fun nativePointer(attachment: Int, seq: Int, node: Int, phase: Int, under: IntArray, x: Float, y: Float)

	// For each pointer, ids holds its id and MotionEvent tool type, and values its (x, y) in host dp, pressure, tilt and
	// orientation. After those, values holds the same of every pointer at each time of history, the oldest first. Times are
	// in nanoseconds, on the clock of System.nanoTime.
	@JvmStatic
	external fun nativeRawPointer(
		attachment: Int,
		seq: Int,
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
	)

	@JvmStatic
	external fun nativeHover(attachment: Int, seq: Int, node: Int, hovered: Boolean)

	// (x, y) scroll offsets in dp.
	@JvmStatic
	external fun nativeScroll(attachment: Int, node: Int, x: Float, y: Float)

	// numbers holds the left, top, width and height in dp of the view in the window, how far it scrolls left and up, and
	// then the left, top, width and height of each child while the view is at its start, NaN for an overlay.
	@JvmStatic
	external fun nativeScrollLayout(attachment: Int, node: Int, numbers: FloatArray)

	// Dimensions in dp.
	@JvmStatic
	external fun nativeCanvasSize(attachment: Int, node: Int, width: Float, height: Float)

	@JvmStatic
	external fun nativeImageLoad(attachment: Int, node: Int, source: String, load: Int, width: Int, height: Int, error: String)

	@JvmStatic
	external fun nativeListRange(attachment: Int, node: Int, version: Int, start: Int, end: Int)

	// offset is in dp above the list start for row `first`. frames holds the left, top, width and height in dp of the list in
	// the window and then of each row from `first` up to `end`, NaN for one not laid out.
	@JvmStatic
	external fun nativeListScroll(
		attachment: Int,
		node: Int,
		version: Int,
		first: Int,
		end: Int,
		offset: Float,
		atStart: Boolean,
		scrollable: Boolean,
		atEnd: Boolean,
		following: Boolean,
		frames: FloatArray,
	)

	// node is -1 when focus leaves all host views.
	@JvmStatic
	external fun nativeFocusChanged(attachment: Int, seq: Int, node: Int, elsewhere: Boolean)

	// plain: Unicode char with only shift/numlock; typed: with all active modifiers (0 if none).
	// Returns the request id echoed by keyAnswered, or 0 if Rust ignores the key.
	@JvmStatic
	external fun nativeKeyDown(attachment: Int, code: Int, meta: Int, plain: Int, typed: Int, held: Boolean, waits: Boolean): Int

	@JvmStatic
	external fun nativeKeyUp(attachment: Int, code: Int, meta: Int, plain: Int, typed: Int)

	@JvmStatic
	external fun nativeValueChanged(attachment: Int, seq: Int, value: Int, number: Float)

	@JvmStatic
	external fun nativeValueSettled(attachment: Int, value: Int, token: Int, completed: Boolean, number: Float)

	@JvmStatic
	external fun nativeDragStarted(attachment: Int, value: Int)

	// snap is NO_SNAP if the value does not settle on a snap point. velocity is in the value's numbers a second.
	@JvmStatic
	external fun nativeDragReleased(attachment: Int, value: Int, snap: Int, target: Float, velocity: Float, cancelled: Boolean)

	// snap is NO_SNAP if the drag did not settle on a snap point.
	@JvmStatic
	external fun nativeDragEnded(attachment: Int, seq: Int, value: Int, cancelled: Boolean, snap: Int, number: Float)

	// environment is Environment.pack's, with the locale strings left out when the locales did not change since attach.
	// Returns whether any node's padding changed and requires relayout.
	@JvmStatic
	external fun nativeEnvironment(attachment: Int, environment: ByteArray, framePeriodNanos: Long): Boolean

	// Per-frame IME overlap in px (distinct from nativeEnvironment's target keyboard height during IME animations).
	// Returns whether any node's padding changed and requires relayout.
	@JvmStatic
	external fun nativeKeyboard(attachment: Int, keyboard: Float): Boolean

	@JvmStatic
	external fun nativeActivityResumed(attachment: Int, resumed: Boolean)

	@JvmStatic
	external fun nativeActivityStarted(attachment: Int, started: Boolean)

	@JvmStatic
	external fun nativeWindowActive(attachment: Int, active: Boolean)

	// Returns [turnCount, totalNs, maxNs] since the last call.
	@JvmStatic
	external fun nativeTurnTimes(): LongArray

	@JvmStatic
	external fun nativeFrame(attachment: Int, time: Long)

	@JvmStatic
	external fun nativeDrawn(attachment: Int)

	// UTF-16 code unit offsets for [start, end); also marks node for re-measure.
	@JvmStatic
	external fun nativeTextChanged(attachment: Int, seq: Int, node: Int, revision: Int, text: String, start: Int, end: Int)

	// UTF-16 code unit offsets for [start, end).
	@JvmStatic
	external fun nativeSelectionChanged(attachment: Int, seq: Int, node: Int, revision: Int, start: Int, end: Int)

	@JvmStatic
	external fun nativeSubmit(attachment: Int, seq: Int, node: Int, revision: Int, text: String)

	@JvmStatic
	external fun nativeRowReleased(attachment: Int, node: Int, row: Int)

	// Returns whether the intrinsic image size changed layout and requires relayout.
	@JvmStatic
	external fun nativeImageSize(attachment: Int, node: Int, width: Float, height: Float): Boolean

	@JvmStatic
	external fun nativeMeasureAgain(attachment: Int, node: Int)

	// Temporarily overrides a layout prop until a batch resets or replaces it; requires relayout.
	@JvmStatic
	external fun nativeShowLayout(attachment: Int, node: Int, prop: Int, tag: Int, value: Float)

	// Drains pending value ranges and frame-following prop changes into the shared direct results buffer.
	@JvmStatic
	external fun nativeDrainFollowed(attachment: Int)

	// Thread-safe.
	@JvmStatic
	external fun nativeImageBytes(uri: String): ByteArray?

	// Thread-safe. Returns [width, height, durationMs, argbPixels...] row-major, or null.
	@JvmStatic
	external fun nativeImageFrame(uri: String, index: Int): IntArray?

	// NaN width/height means unbounded. Writes [x, y, w, h] px into the shared direct frames buffer at
	// 4 * nodeId and packs scrollContent/insets into the shared direct results buffer. Returns whether
	// pending frame-following props or value ranges need draining.
	@JvmStatic
	external fun nativeLayout(attachment: Int, width: Float, height: Float, host: GpuiView): Boolean

	// Lays out a single list row constrained to `across` px, updating only the row's frames in the
	// shared direct frames buffer and packing scrollContent/insets/valueRanges/frameLengths into the
	// shared direct results buffer; returns main-axis length including margins in px.
	@JvmStatic
	external fun nativeLayoutRow(attachment: Int, row: Int, across: Float, host: GpuiView): Float

	@JvmStatic
	external fun nativeReply(request: Long, value: String)

	@JvmStatic
	external fun nativeReplyBytes(request: Long, value: ByteArray)

	@JvmStatic
	external fun nativeStreamItem(request: Long, value: String)

	@JvmStatic
	external fun nativeStreamItemBytes(request: Long, value: ByteArray)

	@JvmStatic
	external fun nativeStreamEnded(request: Long)

	@JvmStatic
	external fun nativeNotRegistered(request: Long, name: String)

	@JvmStatic
	external fun nativeNoActivity(request: Long)

	@JvmStatic
	external fun nativeRequestFailed(request: Long, exception: String)

	@JvmStatic
	external fun nativeRequestCoded(request: Long, code: String, message: String, details: String?)

	// Starts the Rust app if not yet running; Rust responds via replyToCall or failCall.
	@JvmStatic
	external fun nativeCallApp(call: Long, name: String, arguments: String)

	@JvmStatic
	external fun nativeCancelAppCall(call: Long)

	@JvmStatic
	fun replyToCall(call: Long, value: String) {
		mainThread.post { appCalls.reply(call, value) }
	}

	@JvmStatic
	fun failCall(call: Long, error: String) {
		mainThread.post { appCalls.fail(call, error) }
	}

	@JvmStatic
	fun call(request: Long, name: String, arguments: String) = requests.call(request, name, arguments)

	@JvmStatic
	fun openStream(request: Long, name: String, arguments: String) = requests.openStream(request, name, arguments)

	@JvmStatic
	fun cancel(request: Long) = requests.cancel(request)

	// Invoked on the panicking Rust thread; the process aborts once this returns.
	@JvmStatic
	fun panicked(message: String, frames: String) = GpuiHost.onPanic(RustPanic(message, frames))

	@JvmStatic
	fun readClipboard(): Array<String?>? = SystemServices.readClipboard()

	@JvmStatic
	fun writeClipboard(text: String, metadata: String?, sensitive: Boolean) = SystemServices.writeClipboard(text, metadata, sensitive)

	@JvmStatic
	fun clipboardMimeTypes(): Array<String> = SystemServices.clipboardMimeTypes()

	// Invoked on Rust's background executor thread.
	@JvmStatic
	fun openContent(uri: String, mode: String): Int = SystemServices.openContent(uri, mode)

	// Adds the fonts on the caller's thread, so that errors return at once and the texts that the app measures next are
	// in them, and then has the main thread lay out again those that it shows.
	@JvmStatic
	fun addFonts(files: Array<ByteArray>): String? {
		val fonts = try {
			Fonts.build(files)
		} catch (e: UnreadableFont) {
			return e.message
		}
		Fonts.add(fonts)
		mainThread.post { GpuiView.fontsAdded(fonts.mapTo(HashSet()) { it.first.family }) }
		return null
	}

	@JvmStatic
	fun keyAnswered(key: Int, used: Boolean) {
		mainThread.post { GpuiView.keyAnswered(key, used) }
	}

	@JvmStatic
	fun allocateBatchBuffer(capacity: Int): ByteBuffer =
		ByteBuffer.allocateDirect(capacity).order(ByteOrder.LITTLE_ENDIAN)

	@JvmStatic
	fun submit(slot: Int, batch: ByteBuffer, len: Int) {
		mainThread.post { GpuiView.submit(slot, batch, len) }
	}
}
