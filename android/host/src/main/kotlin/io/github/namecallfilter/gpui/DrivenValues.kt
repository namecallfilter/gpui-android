package io.github.namecallfilter.gpui

import android.util.SparseArray
import android.view.Choreographer
import android.view.animation.AnimationUtils
import android.view.animation.PathInterpolator
import java.nio.ByteBuffer

internal class DrivenValues(private val host: Host) : Choreographer.FrameCallback {
	interface Host {
		fun show(node: Int, prop: Int, value: FloatArray)

		fun draw(node: Int, drawing: Drawing, value: FloatArray?)

		fun images(node: Int, images: Set<CanvasImage>)

		fun hide(node: Int, hidden: Boolean)

		fun measureIn(node: Int, prop: Int, tag: Int)

		fun isShown(node: Int): Boolean

		fun isInShown(node: Int): Boolean

		fun scrollOffset(node: Int, axis: Int): Float

		fun report(value: Int, number: Float)

		fun settled(value: Int, token: Int, completed: Boolean, number: Float)

		fun dragStarted(value: Int)

		fun dragReleased(value: Int, snap: Int, target: Float, velocity: Float, cancelled: Boolean)

		fun dragEnded(value: Int, cancelled: Boolean, snap: Int, number: Float)
	}

	fun interface Holder {
		fun lost()
	}

	var started = true
		set(started) {
			field = started
			// SurfaceFlinger's no_vsyncs_on_screen_off (Android 15 QPR2+) stops frame callbacks until
			// screen-on, so pause loop clocks immediately when stopped.
			if (!started) for (index in 0 until values.size()) values.valueAt(index).loop?.stand()
			wake()
		}

	private var posted = false
	private val values = SparseArray<Value>()
	private val bound = SparseArray<ArrayList<Binding>>()
	private val linked = SparseArray<Array<Value>>()

	fun create(value: Int, buffer: ByteBuffer) {
		val told = buffer.getFloat()
		var loop: Loop? = null
		var scroll: Scroll? = null
		var press: Press? = null
		var back: Back? = null
		when (buffer.get().toInt()) {
			Wire.ValueSourceKind.LOOPING -> loop = Loop(buffer.getFloat(), buffer.get().toInt())
			Wire.ValueSourceKind.SCROLL_OFFSET -> scroll = Scroll(buffer.get().toInt(), null)
			Wire.ValueSourceKind.SCROLL_MOVEMENT -> {
				val axis = buffer.get().toInt()
				scroll = Scroll(axis, buffer.getFloat()..buffer.getFloat())
			}
			// The layout tree resolves the frame, and ranges() takes its length.
			Wire.ValueSourceKind.SCROLL_MOVEMENT_TO_FRAME -> {
				val axis = buffer.get().toInt()
				buffer.position(buffer.position() + FRAME_LENGTH_BYTES)
				scroll = Scroll(axis, movementRangeTo(0f))
			}
			Wire.ValueSourceKind.PRESSED -> press = Press(Wire.readTiming(buffer), Wire.readTiming(buffer))
			Wire.ValueSourceKind.BACK -> back = Back(Wire.readTiming(buffer))
		}
		// Loops park at 1 when animator duration scale is 0.
		val number = when {
			loop == null && press == null -> told
			loop != null && DurationScale.current() == 0f -> 1f
			else -> 0f
		}
		values.put(value, Value(number, told, loop, scroll, press, back))
	}

	fun delete(value: Int) {
		val holder = values[value]?.holder
		values.remove(value)
		holder?.lost()
	}

	fun set(value: Int, number: Float) {
		val moved = values[value]!!
		takeOver(value, moved, AnimationUtils.currentAnimationTimeMillis())
		moved.told = number
		move(moved, number)
	}

	fun animate(value: Int, token: Int, target: Float, timing: Wire.Timing) = run(value, values[value]!!, token, target, timing)

	// A drag that outlives its element may let go of values that the app has deleted, as a list that animates out may.
	fun press(ids: IntArray, pressed: Boolean) {
		for (id in ids) {
			val value = values[id] ?: continue
			val press = value.press!!
			press.pressing += if (pressed) 1 else -1
			if (pressed && press.pressing == 1) run(id, value, null, 1f, press.press)
			if (!pressed && press.pressing == 0) run(id, value, null, 0f, press.release)
		}
		wake()
	}

	// A list that animates out keeps settling its pull after the app has deleted the values it named.
	fun pull(ids: IntArray, number: Float) {
		for (id in ids) values[id]?.let { moveTo(it, number) }
		wake()
	}

	fun hold(value: Int, holder: Holder): Float {
		val held = values[value]!!
		takeOver(value, held, AnimationUtils.currentAnimationTimeMillis())
		held.holder = holder
		host.dragStarted(value)
		return held.number
	}

	fun number(value: Int): Float = values[value]!!.number

	fun startBack(value: Int): Boolean {
		val moved = values[value]!!
		if (moved.number != 0f) return false
		takeOver(value, moved, AnimationUtils.currentAnimationTimeMillis())
		moved.back!!.held = true
		return true
	}

	fun backTo(value: Int, number: Float) {
		val moved = values[value] ?: return
		if (!moved.back!!.held) return
		moveTo(moved, number)
		wake()
	}

	fun endBack(value: Int, target: Float, settled: (() -> Unit)?): Boolean {
		val moved = values[value] ?: return false
		val back = moved.back!!
		if (!back.held) return false
		back.held = false
		run(value, moved, null, target, back.settle, settled = settled)
		return true
	}

	fun cancelBack(value: Int) {
		val moved = values[value] ?: return
		val back = moved.back!!
		if (!back.held && moved.animation?.settled == null) return
		back.held = false
		run(value, moved, null, 0f, back.settle)
	}

	fun drag(value: Int, number: Float) {
		moveTo(values[value]!!, number)
		wake()
	}

	fun release(value: Int, snap: Int, target: Float, velocity: Float, cancelled: Boolean, timing: Wire.Timing) {
		if (snap == NO_SNAP) return leave(value, velocity, cancelled)
		val released = values[value]!!
		released.holder = null
		host.dragReleased(value, snap, target, velocity, cancelled)
		run(value, released, null, target, timing, snap, velocity)
	}

	fun coast(value: Int, velocity: Float, friction: Float, min: Float, max: Float, cancelled: Boolean) {
		val coasting = values[value]!!
		coasting.holder = null
		val motion = Motion(1, PRECISION)
		motion.value[0] = coasting.number
		motion.velocity[0] = velocity
		motion.coast(friction, min, max, AnimationUtils.currentAnimationTimeMillis())
		host.dragReleased(value, NO_SNAP, motion.target[0], velocity, cancelled)
		coasting.animation = Animation(null, motion, NO_SNAP, null)
		if (!posted) post()
	}

	fun leave(value: Int, velocity: Float, cancelled: Boolean) {
		val left = values[value]!!
		left.holder = null
		left.told = left.number
		host.dragReleased(value, NO_SNAP, left.number, velocity, cancelled)
		host.dragEnded(value, false, NO_SNAP, left.number)
	}

	// Settle active animations and flush observed values before host detach so Rust recreates values in sync.
	fun finish() {
		for (index in 0 until values.size()) {
			val id = values.keyAt(index)
			val value = values.valueAt(index)
			if (value.back?.held == true) {
				value.back.held = false
				move(value, 0f)
			}
			value.animation?.let { animation ->
				animation.motion.finish()
				move(value, animation.motion.value[0])
				arrive(id, value, animation)
			}
			if (value.untold()) {
				value.told = value.number
				host.report(id, value.number)
			}
		}
	}

	fun observe(value: Int, observed: Boolean) {
		values[value]!!.observed = observed
	}

	fun bind(node: Int, prop: Int, buffer: ByteBuffer) {
		unbind(node, prop)
		val value = values[buffer.getInt()]!!
		val binding = when (prop) {
			Wire.PropId.HIDDEN -> HiddenAt(node, value, buffer.getFloat())
			Wire.PropId.DISPLAY_LIST -> if (buffer.get() == 0.toByte()) {
				readDrawings(node, value, buffer)
			} else {
				readGrid(node, value, values[buffer.getInt()]!!, buffer)
			}
			else -> readStops(node, prop, value, buffer)
		}
		value.bindings.add(binding)
		binding.across?.bindings?.add(binding)
		val bindings = bound[node] ?: ArrayList<Binding>(1).also { bound.put(node, it) }
		bindings.add(binding)
		binding.show(value.number)
	}

	fun unbind(node: Int, prop: Int) {
		val bindings = bound[node] ?: return
		val index = bindings.indexOfFirst { it.prop == prop }
		if (index < 0) return
		val binding = bindings.removeAt(index)
		binding.value.bindings.remove(binding)
		binding.across?.bindings?.remove(binding)
		if (bindings.isEmpty()) bound.remove(node)
	}

	fun link(node: Int, ids: IntArray) {
		if (ids.isEmpty()) {
			linked.remove(node)
			return
		}
		val moved = Array(ids.size) { values[ids[it]]!! }
		linked.put(node, moved)
		for (value in moved) {
			val scroll = value.scroll!!
			if (scroll.range == null) moveTo(value, host.scrollOffset(node, scroll.axis))
		}
	}

	fun scrolled(node: Int, dx: Float, dy: Float) {
		val moved = linked[node] ?: return
		for (value in moved) {
			val scroll = value.scroll!!
			val range = scroll.range
			val offset = host.scrollOffset(node, scroll.axis)
			if (range == null) {
				moveTo(value, offset)
			} else {
				val distance = if (scroll.axis == Wire.Axis.HORIZONTAL) dx else dy
				moveTo(value, movedNumber(value.number, distance, offset, range))
			}
		}
		wake()
	}

	// Reads `count` little-endian (value id, scrolled node id, range length) entries from the layout results buffer.
	fun ranges(buffer: ByteBuffer, count: Int) {
		repeat(count) {
			val value = values[buffer.getInt()]!!
			val node = buffer.getInt()
			val scroll = value.scroll!!
			val range = movementRangeTo(buffer.getFloat())
			scroll.range = range
			moveTo(value, movedNumber(value.number, 0f, host.scrollOffset(node, scroll.axis), range))
		}
		wake()
	}

	fun forget(node: Int) {
		linked.remove(node)
		val bindings = bound[node] ?: return
		for (binding in bindings) {
			binding.value.bindings.remove(binding)
			binding.across?.bindings?.remove(binding)
		}
		bound.remove(node)
	}

	fun clear() {
		values.clear()
		bound.clear()
		linked.clear()
		Choreographer.getInstance().removeFrameCallback(this)
		posted = false
	}

	fun wake() {
		if (posted) return
		val scale = DurationScale.current()
		for (index in 0 until values.size()) {
			val value = values.valueAt(index)
			val loops = value.loop != null && if (scale == 0f) value.number != 1f else runs(value)
			if (loops || value.animation != null || value.untold()) {
				post()
				return
			}
		}
	}

	override fun doFrame(frameTimeNanos: Long) {
		posted = false
		val now = AnimationUtils.currentAnimationTimeMillis()
		val scale = DurationScale.current()
		var running = false
		for (index in 0 until values.size()) {
			val value = values.valueAt(index)
			val loop = value.loop
			if (loop != null) {
				if (scale != 0f && runs(value)) {
					move(value, loop.run(now, scale))
					running = true
				} else {
					loop.stand()
					if (scale == 0f) moveTo(value, 1f)
				}
			}
			val animation = value.animation
			if (animation != null) {
				animation.motion.advance(now)
				move(value, animation.motion.value[0])
				if (animation.motion.done) arrive(values.keyAt(index), value, animation) else running = true
			}
			if (value.untold()) {
				value.told = value.number
				host.report(values.keyAt(index), value.number)
			}
		}
		if (running) post()
	}

	private fun post() {
		posted = true
		Choreographer.getInstance().postFrameCallback(this)
	}

	private fun runs(value: Value) = value.loop != null && started && value.bindings.any { it.isShown() }

	private fun run(
		id: Int,
		value: Value,
		token: Int?,
		target: Float,
		timing: Wire.Timing,
		snap: Int? = null,
		velocity: Float? = null,
		settled: (() -> Unit)? = null,
	) {
		val now = AnimationUtils.currentAnimationTimeMillis()
		val running = takeOver(id, value, now)
		val motion = running ?: Motion(1, PRECISION).also { it.value[0] = value.number }
		val animation = Animation(token, motion, snap, settled)
		if (!Motion.moves(timing)) {
			move(value, target)
			arrive(id, value, animation)
			return
		}
		if (velocity != null) animation.motion.velocity[0] = velocity
		animation.motion.start(timing, floatArrayOf(target), now)
		value.animation = animation
		if (!posted) post()
	}

	private fun takeOver(id: Int, value: Value, now: Long): Motion? {
		value.back?.held = false
		value.holder?.let { holder ->
			value.holder = null
			holder.lost()
			host.dragEnded(id, true, NO_SNAP, value.number)
		}
		val animation = value.animation ?: return null
		value.animation = null
		animation.motion.advance(now)
		move(value, animation.motion.value[0])
		val done = animation.motion.done
		animation.token?.let { host.settled(id, it, done, value.number) }
		animation.snap?.let { host.dragEnded(id, !done, if (done) it else NO_SNAP, value.number) }
		// Rust updates its stored value from dragEnded only when settled (not cancelled), so only mark told then.
		if (animation.token != null || (animation.snap != null && done)) value.told = value.number
		return animation.motion
	}

	private fun arrive(id: Int, value: Value, animation: Animation) {
		value.animation = null
		animation.settled?.let { settled ->
			// Report the settled back-value position to Rust before invoking the back callback.
			value.told = value.number
			host.report(id, value.number)
			settled()
		}
		if (animation.token == null && animation.snap == null) return
		value.told = value.number
		animation.token?.let { host.settled(id, it, true, value.number) }
		animation.snap?.let { host.dragEnded(id, false, it, value.number) }
	}

	private fun move(value: Value, number: Float) {
		value.number = number
		for (binding in value.bindings) binding.show(number)
	}

	private fun moveTo(value: Value, number: Float) {
		if (number != value.number) move(value, number)
	}

	private class Value(
		var number: Float,
		var told: Float,
		val loop: Loop?,
		val scroll: Scroll?,
		val press: Press?,
		val back: Back?,
	) {
		val bindings = ArrayList<Binding>(1)
		var observed = false
		var animation: Animation? = null
		var holder: Holder? = null

		fun untold() = observed && number != told
	}

	private class Animation(val token: Int?, val motion: Motion, val snap: Int?, val settled: (() -> Unit)?)

	private class Back(val settle: Wire.Timing) {
		var held = false
	}

	private class Press(val press: Wire.Timing, val release: Wire.Timing) {
		var pressing = 0
	}

	private class Scroll(val axis: Int, var range: ClosedFloatingPointRange<Float>?)

	private class Loop(private val period: Float, private val repeat: Int) {
		private var elapsed = 0.0
		private var ranAt: Long? = null

		fun run(now: Long, scale: Float): Float {
			ranAt?.let { elapsed += (now - it) / scale.toDouble() }
			ranAt = now
			val periods = elapsed / period
			val number = if (repeat == Wire.Repeat.REVERSE) {
				val turn = periods % 2.0
				if (turn <= 1.0) turn else 2.0 - turn
			} else {
				periods % 1.0
			}
			return number.toFloat()
		}

		fun stand() {
			ranAt = null
		}
	}

	private abstract inner class Binding(val node: Int, val prop: Int, val value: Value) {
		open val across: Value? = null

		abstract fun show(number: Float)

		open fun isShown() = host.isShown(node)
	}

	private inner class HiddenAt(node: Int, value: Value, private val at: Float) :
		Binding(node, Wire.PropId.HIDDEN, value) {
		override fun show(number: Float) = host.hide(node, number == at)

		// Check parent visibility instead of self so a loop that hides this node doesn't stall while hidden.
		override fun isShown() = host.isInShown(node)
	}

	private inner class Stops(
		node: Int,
		prop: Int,
		value: Value,
		private val inputs: FloatArray,
		private val outputs: FloatArray,
	) : Binding(node, prop, value) {
		private val shown = FloatArray(outputs.size / inputs.size)

		override fun show(number: Float) {
			val channels = shown.size
			val after = inputs.indexOfFirst { it > number }
			when (after) {
				0 -> outputs.copyInto(shown, 0, 0, channels)
				-1 -> outputs.copyInto(shown, 0, outputs.size - channels, outputs.size)
				else -> {
					val before = after - 1
					val fraction = (number - inputs[before]) / (inputs[after] - inputs[before])
					for (channel in 0 until channels) {
						val from = outputs[before * channels + channel]
						val to = outputs[after * channels + channel]
						shown[channel] = from + (to - from) * fraction
					}
				}
			}
			host.show(node, prop, shown)
		}
	}

	private inner class Drawings(
		node: Int,
		value: Value,
		private val inputs: FloatArray,
		private val intervals: Array<Interval>,
	) : Binding(node, Wire.PropId.DISPLAY_LIST, value) {
		override fun show(number: Float) {
			val after = inputs.indexOfFirst { it > number }
			when (after) {
				0 -> intervals.first().show(node, 0f)
				-1 -> intervals.last().show(node, 1f)
				else -> {
					val before = after - 1
					val fraction = (number - inputs[before]) / (inputs[after] - inputs[before])
					intervals[before].show(node, fraction)
				}
			}
		}
	}

	private inner class Interval(
		private val easing: PathInterpolator,
		private val from: Drawing,
		private val to: Drawing,
	) {
		// Snapshot channels up front before Drawing.show() updates `from`'s values in place.
		private val ends = if (from.matches(to)) Pair(from.channels(), to.channels()) else null
		private val shown = FloatArray(ends?.first?.size ?: 0)

		fun show(node: Int, fraction: Float) {
			val eased = easing.getInterpolation(fraction)
			if (ends == null) return host.draw(node, if (eased < 0.5f) from else to, null)
			val (start, end) = ends
			for (channel in shown.indices) shown[channel] = start[channel] + (end[channel] - start[channel]) * eased
			host.draw(node, from, shown)
		}
	}

	private inner class Grid(
		node: Int,
		value: Value,
		override val across: Value,
		private val along: GridStops,
		private val acrossStops: GridStops,
		private val cells: Array<Cell>,
	) : Binding(node, Wire.PropId.DISPLAY_LIST, value) {
		override fun show(number: Float) {
			val alongInterval = along.interval(value.number)
			val acrossInterval = acrossStops.interval(across.number)
			val cell = cells[alongInterval * acrossStops.intervals + acrossInterval]
			cell.show(node, along.eased(alongInterval, value.number), acrossStops.eased(acrossInterval, across.number))
		}
	}

	private class GridStops(private val inputs: FloatArray, private val easings: Array<PathInterpolator>) {
		val intervals get() = easings.size

		fun interval(number: Float): Int {
			val after = inputs.indexOfFirst { it > number }
			return if (after < 0) easings.size - 1 else maxOf(after - 1, 0)
		}

		fun eased(interval: Int, number: Float): Float {
			val fraction = (number - inputs[interval]) / (inputs[interval + 1] - inputs[interval])
			return easings[interval].getInterpolation(fraction.coerceIn(0f, 1f))
		}
	}

	// Corner order: [0]=(along0, across0), [1]=(along1, across0), [2]=(along0, across1), [3]=(along1, across1).
	private inner class Cell(private val corners: Array<Drawing>) {
		private val ends = if (corners.all { corners[0].matches(it) }) corners.map(Drawing::channels) else null
		private val shown = FloatArray(ends?.first()?.size ?: 0)

		fun show(node: Int, along: Float, across: Float) {
			if (ends == null) {
				return host.draw(node, corners[(if (along < 0.5f) 0 else 1) + (if (across < 0.5f) 0 else 2)], null)
			}
			val (start, alongEnd, acrossEnd, end) = ends
			for (channel in shown.indices) {
				val first = start[channel] + (alongEnd[channel] - start[channel]) * along
				val second = acrossEnd[channel] + (end[channel] - acrossEnd[channel]) * along
				shown[channel] = first + (second - first) * across
			}
			host.draw(node, corners[0], shown)
		}
	}

	private val stop = ChannelReader()

	private companion object {
		const val PRECISION = 0.001f

		// A frame id, a frame quantity, a scale and an offset.
		const val FRAME_LENGTH_BYTES = 4 + 1 + 4 + 4
	}

	private fun readDrawings(node: Int, value: Value, buffer: ByteBuffer): Drawings {
		val inputs = FloatArray(buffer.getInt())
		inputs[0] = buffer.getFloat()
		val images = HashSet<CanvasImage>()
		val intervals = Array(inputs.size - 1) { index ->
			val easing = Wire.readEasing(buffer)
			val from = Drawing(Wire.readDisplayList(buffer))
			val to = Drawing(Wire.readDisplayList(buffer))
			inputs[index + 1] = buffer.getFloat()
			images += from.images
			images += to.images
			Interval(PathInterpolator(easing.x1, easing.y1, easing.x2, easing.y2), from, to)
		}
		host.images(node, images)
		return Drawings(node, value, inputs, intervals)
	}

	private fun readGrid(node: Int, value: Value, across: Value, buffer: ByteBuffer): Grid {
		val along = readGridStops(buffer)
		val acrossStops = readGridStops(buffer)
		val images = HashSet<CanvasImage>()
		val cells = Array(along.intervals * acrossStops.intervals) {
			val corners = Array(4) { Drawing(Wire.readDisplayList(buffer)) }
			for (corner in corners) images += corner.images
			Cell(corners)
		}
		host.images(node, images)
		return Grid(node, value, across, along, acrossStops, cells)
	}

	private fun readGridStops(buffer: ByteBuffer): GridStops {
		val inputs = FloatArray(buffer.getInt()) { buffer.getFloat() }
		val easings = Array(inputs.size - 1) {
			val easing = Wire.readEasing(buffer)
			PathInterpolator(easing.x1, easing.y1, easing.x2, easing.y2)
		}
		return GridStops(inputs, easings)
	}

	private fun readStops(node: Int, prop: Int, value: Value, buffer: ByteBuffer): Stops {
		val count = buffer.getInt()
		val channels = channelCount(prop)
		val inputs = FloatArray(count)
		val outputs = FloatArray(count * channels)
		// Non-zero stops determine the unit; zero is unit-agnostic.
		var tag = Wire.LengthTag.DP
		for (index in 0 until count) {
			inputs[index] = buffer.getFloat()
			stop.read(prop, buffer)
			stop.channels.copyInto(outputs, index * channels)
			if (stop.channels[0] != 0f) tag = stop.tag
		}
		if (prop == Wire.PropId.TRANSLATE_X || prop == Wire.PropId.TRANSLATE_Y || LayoutLengths.has(prop)) {
			host.measureIn(node, prop, tag)
		}
		return Stops(node, prop, value, inputs, outputs)
	}
}

// A jump, or content that shrinks, reports no distance. Held only to its range, a value that hides a header would still
// hide it with the content at its start, where no scroll is left to bring it back.
internal fun movedNumber(number: Float, distance: Float, offset: Float, range: ClosedFloatingPointRange<Float>): Float =
	minOf(number + distance, range.start + offset).coerceIn(range)

// A range that follows a frame runs from 0 to the frame's length, which can be below 0.
internal fun movementRangeTo(length: Float): ClosedFloatingPointRange<Float> = minOf(0f, length)..maxOf(0f, length)
