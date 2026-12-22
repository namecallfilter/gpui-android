package io.github.namecallfilter.gpui

import android.animation.ValueAnimator
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.os.Build
import android.view.Choreographer
import android.view.MotionEvent
import android.view.View
import android.view.animation.AnimationUtils
import android.widget.EdgeEffect
import androidx.recyclerview.widget.RecyclerView
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

internal class Refresh {
	var refreshable = false
	var refreshing = false
	private var unanswered = false
	private var told = false

	val shown get() = refreshing || unanswered

	val pullable get() = refreshable && !shown

	fun letGo(far: Boolean): Boolean {
		if (!far || !pullable) return false
		unanswered = true
		return true
	}

	fun answered() {
		unanswered = false
	}

	// Whether the list has started to show that it refreshes since this was last asked.
	fun started(): Boolean {
		val starts = shown && !told
		told = shown
		return starts
	}
}

internal class ListRefresh(
	private val list: RecyclerView,
	private val report: () -> Unit,
	private val move: (values: IntArray, number: Float) -> Unit,
	private val press: (values: IntArray, pressed: Boolean) -> Unit,
) : Choreographer.FrameCallback {
	val state = Refresh()

	private val density = list.resources.displayMetrics.density
	private val rest = 64 * density
	private val side = 48 * density
	private var offset = 0f
	private var givenColor: Int? = null
	private var givenContainerColor: Int? = null
	private val carried = Carried(list)

	// How far the finger pulls the list, in px, which goes on past what `limit` stops `number` at.
	private var pulled = 0f
	val pulling get() = pulled > 0f
	private var number = 0f
		set(number) {
			field = number
			if (values.isNotEmpty()) carried.along { move(values, number) }
			if (drawn) list.invalidate()
		}
	private val motion = Motion(1, PRECISION)
	private var settling = false
	private var pressing = false
	private var spinning: Spinning? = null
	private var crossfading: ValueAnimator? = null
	private val indicator = LoadingIndicator(side)
	private val container = Paint(Paint.ANTI_ALIAS_FLAG)

	var label = ""

	var values = IntArray(0)
		set(values) {
			move(field.filter { it !in values }.toIntArray(), 0f)
			field = values
			move(values, number)
		}

	var presses = IntArray(0)
		set(presses) {
			if (pressing) {
				// Pressing before releasing leaves a value that the list still presses where it is going.
				press(presses, true)
				press(field, false)
			}
			field = presses
		}

	private var distance = Wire.Defaults.LIST_REFRESH_DISTANCE * density

	var limit = Wire.Defaults.LIST_REFRESH_LIMIT

	// The host sets a list's timing after whether it refreshes, which has it settle.
	var timing: Wire.Timing? = null
		set(timing) {
			field = timing
			if (settling) start(motion.target[0])
		}

	var drawn = true
		set(drawn) {
			field = drawn
			list.invalidate()
		}

	val edge: EdgeEffect = object : EdgeEffect(list.context) {
		override fun onPull(deltaDistance: Float) {
			pull(deltaDistance)
		}

		override fun onPull(deltaDistance: Float, displacement: Float) {
			pull(deltaDistance)
		}

		override fun onPullDistance(deltaDistance: Float, displacement: Float) = pull(deltaDistance)

		override fun getDistance() = if (list.height > 0) pulled / list.height else 0f

		override fun onRelease() = letGo()

		override fun onAbsorb(velocity: Int) {}

		override fun isFinished() = pulled == 0f

		override fun draw(canvas: Canvas) = false
	}

	init {
		list.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
			override fun onViewAttachedToWindow(view: View) {}

			override fun onViewDetachedFromWindow(view: View) {
				if (settling) {
					stopSettling()
					number = motion.target[0]
				}
				crossfading?.end()
			}
		})
	}

	private fun pull(delta: Float): Float {
		if (!state.pullable || list.height == 0) return 0f
		// A pull that starts while the last one settles goes on from where that is.
		val before = if (pulling) pulled else number * distance
		pulled = max(before + delta * list.height, 0f)
		stopSettling()
		spinning = null
		number = min(pulled / distance, limit)
		return (pulled - before) / list.height
	}

	// How much of a scroll of `dy` px toward the list's end goes to moving a pulled list back up.
	fun pullBack(dy: Int): Int = if (pulling && dy > 0) -(pull(-dy.toFloat() / list.height) * list.height).roundToInt() else 0

	// RecyclerView also calls onRelease() when scrolling back away from the top while still dragging;
	// require scrollState != DRAGGING so only an actual release triggers refresh.
	private fun letGo() {
		if (pulled == 0f) return
		val far = list.scrollState != RecyclerView.SCROLL_STATE_DRAGGING && number >= 1f
		pulled = 0f
		if (state.letGo(far)) report()
		show()
	}

	fun touched(event: MotionEvent, handle: () -> Boolean) = carried.touched(event, handle)

	fun distance(dp: Float) {
		distance = dp * density
	}

	fun refreshing(refreshing: Boolean) {
		state.refreshing = refreshing
		show()
	}

	fun refreshed() {
		state.answered()
		show()
	}

	fun offset(dp: Float) {
		offset = dp * density
		list.invalidate()
	}

	fun color(argb: Int?) {
		givenColor = argb
		list.invalidate()
	}

	fun containerColor(argb: Int?) {
		givenContainerColor = argb
		list.invalidate()
	}

	private fun show() {
		if (state.shown) {
			if (spinning == null || number == 0f) spin()
			settle(1f)
		} else if (pulled == 0f) {
			settle(0f)
		}
		if (state.shown != pressing) {
			pressing = state.shown
			press(presses, pressing)
		}
		announce()
	}

	// Services hear once that the list starts to refresh, wherever their focus is. Posted, as a list that is not attached
	// yet announces nothing, and the host sets a list's label after whether it refreshes.
	private fun announce() {
		if (!state.started()) return
		list.post {
			@Suppress("DEPRECATION") // Its replacements describe a view, which services speak of only while their focus is on it.
			list.announceForAccessibility(label.ifEmpty { list.resources.getString(R.string.gpui_in_progress) })
		}
	}

	private fun spin() {
		spinning = Spinning(number, AnimationUtils.currentAnimationTimeMillis())
		crossfading?.cancel()
		crossfading = ValueAnimator.ofFloat(0f, 1f).apply {
			duration = CROSSFADE_MS
			interpolator = crossfade
			addUpdateListener { list.invalidate() }
			start()
		}
	}

	private fun settle(to: Float) {
		if (to != if (settling) motion.target[0] else number) start(to)
	}

	private fun start(to: Float) {
		val timing = timing ?: SETTLE
		if (!Motion.moves(timing)) {
			stopSettling()
			number = to
			return
		}
		val now = AnimationUtils.currentAnimationTimeMillis()
		if (settling) {
			motion.advance(now)
		} else {
			motion.value[0] = number
			motion.velocity[0] = 0f
			settling = true
			Choreographer.getInstance().postFrameCallback(this)
		}
		motion.start(timing, floatArrayOf(to), now)
	}

	private fun stopSettling() {
		if (!settling) return
		settling = false
		Choreographer.getInstance().removeFrameCallback(this)
	}

	override fun doFrame(frameTimeNanos: Long) {
		motion.advance(AnimationUtils.currentAnimationTimeMillis())
		number = motion.value[0]
		if (motion.done) settling = false else Choreographer.getInstance().postFrameCallback(this)
	}

	fun draw(canvas: Canvas) {
		if (!drawn || number <= 0f) return
		// GpuiActivity handles uiMode changes itself, so the theme can turn dark under a list that stays.
		val dark = list.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
		container.color = givenContainerColor ?: defaultContainerColor(dark)
		val color = givenColor ?: defaultColor(dark)
		val radius = side / 2
		val x = list.width / 2f
		val y = offset + number * rest - radius
		val saved = canvas.save()
		canvas.clipRect(0f, offset, list.width.toFloat(), list.height.toFloat())
		canvas.drawCircle(x, y, radius, container)
		val spinning = spinning
		if (spinning == null) {
			indicator.drawPulled(canvas, x, y, color, 1f, number)
		} else {
			val crossfading = crossfading
			val shown = if (crossfading?.isRunning == true) crossfading.animatedValue as Float else 1f
			if (shown < 1f) indicator.drawPulled(canvas, x, y, color, 1 - shown, spinning.pulled)
			indicator.drawSpinning(canvas, x, y, color, shown, Spin(spinning.advance(), spinning.pulled))
			if (DurationScale.current() != 0f) list.postInvalidateOnAnimation()
		}
		canvas.restoreToCount(saved)
	}

	// The roles of the components crate's default theme: of the system's palette, or of Material's baseline without one.
	private fun defaultContainerColor(dark: Boolean) = when {
		Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
			list.context.getColor(if (dark) android.R.color.system_accent1_700 else android.R.color.system_accent1_100)
		dark -> PRIMARY_30
		else -> PRIMARY_90
	}

	private fun defaultColor(dark: Boolean) = when {
		Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
			list.context.getColor(if (dark) android.R.color.system_accent1_100 else android.R.color.system_accent1_900)
		dark -> PRIMARY_90
		else -> PRIMARY_30
	}

	// How far the indicator is into its spin, from where a pull of `pulled` left it.
	private class Spinning(val pulled: Float, private var at: Long) {
		private var ms = 0f

		// Spins on to the frame's time at the animator duration scale, and stands still while animators are off.
		fun advance(): Float {
			val now = AnimationUtils.currentAnimationTimeMillis()
			val scale = DurationScale.current()
			if (scale != 0f) ms += (now - at) / scale
			at = now
			return ms
		}
	}

	private companion object {
		const val PRECISION = 0.001f

		val SETTLE = Wire.Timing(Wire.TimingKind.TWEEN, 200f, 0.37f, 0f, 0.63f, 1f, 0f, 0f, 0f)

		// Material's baseline primary palette, in tones 90 and 30.
		const val PRIMARY_90 = 0xFFEADDFF.toInt()
		const val PRIMARY_30 = 0xFF4F378B.toInt()
	}
}

// How far a pull has moved the list under the finger, in the list's own px. The finger's touches are in those too, so the
// list would take its own movement for the finger's.
private class Carried(private val list: View) {
	private var by = 0f
	private var finger: MotionEvent? = null

	// Takes the screen to the list where it was last located, from the first time that it is moved in a gesture on.
	private var toLocal: Matrix? = null

	fun touched(event: MotionEvent, handle: () -> Boolean): Boolean {
		if (event.actionMasked == MotionEvent.ACTION_DOWN) {
			toLocal = null
			by = 0f
		}
		finger = event
		// A length that is bound to the pull moves the list in a layout, which comes between two touches.
		follow()
		val by = by
		event.offsetLocation(0f, by)
		val handled = handle()
		event.offsetLocation(0f, -by)
		finger = null
		// RecyclerView makes up for where nested scrolls took the list while it handled the touch.
		if (toLocal != null) toLocal = locate()
		return handled
	}

	fun along(move: () -> Unit) {
		if (finger != null || toLocal == null) toLocal = locate()
		move()
		follow()
	}

	private fun follow() {
		val finger = finger ?: return
		val before = toLocal ?: return
		val now = locate()
		by += finger.y(before) - finger.y(now)
		toLocal = now
	}

	private fun locate() = Matrix().also(list::transformMatrixToLocal)

	private fun MotionEvent.y(toLocal: Matrix) = floatArrayOf(rawX, rawY).also(toLocal::mapPoints)[1]
}
