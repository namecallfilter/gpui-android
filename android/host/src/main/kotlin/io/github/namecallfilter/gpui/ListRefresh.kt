package io.github.namecallfilter.gpui

import android.animation.ValueAnimator
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.drawable.Drawable
import android.os.SystemClock
import android.view.View
import android.widget.EdgeEffect
import androidx.recyclerview.widget.RecyclerView
import androidx.swiperefreshlayout.widget.CircularProgressDrawable
import kotlin.math.max
import kotlin.math.min

internal class Refresh {
	var refreshable = false
	var refreshing = false
	private var unanswered = false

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
}

internal class ListRefresh(private val list: RecyclerView, private val report: () -> Unit) {
	val state = Refresh()

	private val density = list.resources.displayMetrics.density
	private val rest = 64 * density
	private val diameter = 40 * density
	private var offset = 0f
	private var givenColor: Int? = null
	private var givenContainerColor: Int? = null
	private var pulled = 0f
	private var travel = 0f
	private var settling: ValueAnimator? = null

	// Drawable holds its Callback weakly, so keep a strong reference on ListRefresh.
	private val redraw = object : Drawable.Callback {
		override fun invalidateDrawable(who: Drawable) = list.invalidate()

		override fun scheduleDrawable(who: Drawable, what: Runnable, `when`: Long) {
			list.postDelayed(what, `when` - SystemClock.uptimeMillis())
		}

		override fun unscheduleDrawable(who: Drawable, what: Runnable) {
			list.removeCallbacks(what)
		}
	}

	private val spinner = CircularProgressDrawable(list.context).apply {
		setStyle(CircularProgressDrawable.DEFAULT)
		callback = redraw
	}

	private val circle = Paint(Paint.ANTI_ALIAS_FLAG).apply {
		setShadowLayer(3.5f * density, 0f, 1.75f * density, 0x1E000000)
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
			override fun onViewAttachedToWindow(view: View) {
				if (state.shown) spinner.start()
			}

			override fun onViewDetachedFromWindow(view: View) {
				spinner.stop()
				settling?.end()
			}
		})
	}

	private fun pull(delta: Float): Float {
		if (!state.pullable || list.height == 0) return 0f
		val before = pulled
		pulled = max(pulled + delta * list.height, 0f)
		settling?.cancel()
		// Match SwipeRefreshLayout's 0.5x drag rate.
		travel = min(pulled / 2, rest * 1.5f)
		val far = min(travel / rest, 1f)
		spinner.arrowEnabled = true
		spinner.setArrowScale(far)
		spinner.setStartEndTrim(0f, 0.8f * far)
		spinner.progressRotation = 0.5f * far
		list.invalidate()
		return (pulled - before) / list.height
	}

	// RecyclerView also calls onRelease() when scrolling back away from the top while still dragging;
	// require scrollState != DRAGGING so only an actual release triggers refresh.
	private fun letGo() {
		if (pulled == 0f) return
		val far = list.scrollState != RecyclerView.SCROLL_STATE_DRAGGING && travel >= rest
		pulled = 0f
		if (state.letGo(far)) report()
		show()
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
			if (!spinner.isRunning) {
				spinner.arrowEnabled = false
				spinner.start()
			}
			settle(rest)
		} else if (pulled == 0f) {
			spinner.stop()
			settle(0f)
		}
	}

	private fun settle(to: Float) {
		settling?.cancel()
		if (travel == to) return
		settling = ValueAnimator.ofFloat(travel, to).apply {
			duration = 200
			addUpdateListener {
				travel = it.animatedValue as Float
				list.invalidate()
			}
			start()
		}
	}

	fun draw(canvas: Canvas) {
		if (travel <= 0f) return
		// GpuiActivity handles uiMode changes itself, so the theme can turn dark under a list that stays.
		val dark = list.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
		circle.color = givenContainerColor ?: if (dark) DARK_CONTAINER else LIGHT_CONTAINER
		val color = givenColor ?: if (dark) DARK_COLOR else LIGHT_COLOR
		if (spinner.colorSchemeColors.singleOrNull() != color) {
			spinner.setColorSchemeColors(color)
			// CircularProgressDrawable paints its colors at its own alpha, not theirs.
			spinner.alpha = Color.alpha(color)
		}
		val radius = diameter / 2
		val x = list.width / 2f
		val y = offset + travel - radius
		val saved = canvas.save()
		canvas.clipRect(0f, offset, list.width.toFloat(), list.height.toFloat())
		canvas.drawCircle(x, y, radius, circle)
		spinner.setBounds((x - radius).toInt(), (y - radius).toInt(), (x + radius).toInt(), (y + radius).toInt())
		spinner.draw(canvas)
		canvas.restoreToCount(saved)
	}

	private companion object {
		// SwipeRefreshLayout's circle and CircularProgressDrawable's arrow and spinner.
		const val LIGHT_CONTAINER = 0xFFFAFAFA.toInt()
		const val LIGHT_COLOR = 0xFF000000.toInt()
		const val DARK_CONTAINER = 0xFF2D2D2D.toInt()
		const val DARK_COLOR = 0xFFFAFAFA.toInt()
	}
}
