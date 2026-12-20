package io.github.namecallfilter.gpui

import android.animation.TimeInterpolator
import android.view.animation.PathInterpolator
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.min
import kotlin.math.sign
import kotlin.math.sin
import kotlin.math.sqrt

internal class Motion(
	channels: Int,
	private val precision: Float,
	private val durationScale: () -> Float = DurationScale::current,
	private val easingOf: (Wire.Timing) -> TimeInterpolator = ::pathEasing,
) {
	val value = FloatArray(channels)
	val velocity = FloatArray(channels)
	private val from = FloatArray(channels)
	private val fromVelocity = FloatArray(channels)
	val target = FloatArray(channels)
	private var time = 0L
	private var elapsed = 0.0
	private var delay = 0.0
	private lateinit var timing: Wire.Timing
	private var easing: TimeInterpolator? = null
	private var decay: Float? = null

	var done = false
		private set

	fun start(timing: Wire.Timing, target: FloatArray, now: Long) {
		if (timing.delay > 0f) velocity.fill(0f)
		value.copyInto(from)
		velocity.copyInto(fromVelocity)
		target.copyInto(this.target)
		time = now
		elapsed = 0.0
		delay = timing.delay.toDouble()
		this.timing = timing
		easing = if (timing.kind == Wire.TimingKind.TWEEN) easingOf(timing) else null
		decay = null
		done = false
	}

	fun coast(friction: Float, min: Float, max: Float, now: Long) {
		value.copyInto(from)
		velocity.copyInto(fromVelocity)
		val decay = friction * FLING_FRICTION
		for (channel in value.indices) target[channel] = (from[channel] - fromVelocity[channel] / decay).coerceIn(min, max)
		time = now
		elapsed = 0.0
		delay = 0.0
		easing = null
		this.decay = decay
		done = false
	}

	fun advance(now: Long) {
		val scale = durationScale()
		if (scale == 0f) return finish()
		if (now > time) {
			elapsed += (now - time) / scale.toDouble()
			time = now
		}
		if (elapsed < delay) return
		val seconds = ((elapsed - delay) / 1000).toFloat()
		val easing = easing
		val decay = decay
		when {
			decay != null -> coast(decay, seconds)
			easing != null -> tween(easing, seconds)
			else -> spring(seconds)
		}
	}

	fun finish() {
		target.copyInto(value)
		velocity.fill(0f)
		done = true
	}

	private fun tween(easing: TimeInterpolator, seconds: Float) {
		val duration = timing.duration / 1000f
		if (seconds >= duration) return finish()
		val fraction = seconds / duration
		val eased = easing.getInterpolation(fraction)
		val ahead = min(fraction + SLOPE_STEP, 1f)
		val slope = (easing.getInterpolation(ahead) - eased) / (ahead - fraction) / duration
		for (channel in value.indices) {
			val distance = target[channel] - from[channel]
			value[channel] = from[channel] + distance * eased
			velocity[channel] = distance * slope
		}
	}

	private fun coast(decay: Float, seconds: Float) {
		val falloff = exp(decay * seconds)
		var resting = true
		for (channel in value.indices) {
			val start = fromVelocity[channel]
			val x = from[channel] + start / decay * (falloff - 1)
			if ((target[channel] - x) * sign(start) < precision) {
				value[channel] = target[channel]
				velocity[channel] = 0f
			} else {
				value[channel] = x
				velocity[channel] = start * falloff
				resting = false
			}
		}
		if (resting) finish()
	}

	private fun spring(seconds: Float) {
		val t = seconds.toDouble()
		val omega = sqrt(timing.stiffness.toDouble())
		val zeta = timing.dampingRatio.toDouble()
		var resting = true
		for (channel in value.indices) {
			val x0 = (from[channel] - target[channel]).toDouble()
			val v0 = fromVelocity[channel].toDouble()
			val x: Double
			val v: Double
			when {
				abs(zeta - 1) < CRITICAL -> {
					val decay = exp(-omega * t)
					val rate = v0 + omega * x0
					x = decay * (x0 + rate * t)
					v = decay * (v0 - omega * rate * t)
				}
				zeta < 1 -> {
					val decayRate = zeta * omega
					val damped = omega * sqrt(1 - zeta * zeta)
					val decay = exp(-decayRate * t)
					val b = (v0 + decayRate * x0) / damped
					val cos = cos(damped * t)
					val sin = sin(damped * t)
					x = decay * (x0 * cos + b * sin)
					v = decay * ((b * damped - decayRate * x0) * cos - (x0 * damped + decayRate * b) * sin)
				}
				else -> {
					val root = sqrt(zeta * zeta - 1)
					val r1 = -omega * (zeta - root)
					val r2 = -omega * (zeta + root)
					val c2 = (v0 - r1 * x0) / (r2 - r1)
					val c1 = x0 - c2
					val e1 = exp(r1 * t)
					val e2 = exp(r2 * t)
					x = c1 * e1 + c2 * e2
					v = c1 * r1 * e1 + c2 * r2 * e2
				}
			}
			value[channel] = target[channel] + x.toFloat()
			velocity[channel] = v.toFloat()
			if (abs(x) >= precision || abs(v) >= precision * 10) resting = false
		}
		if (resting) finish()
	}

	companion object {
		// Matches Android FlingAnimation / Compose exponentialDecay friction multiplier.
		private const val FLING_FRICTION = -4.2f
		private const val SLOPE_STEP = 0.001f

		// Band around zeta = 1 where under/overdamped closed forms divide by ~0.
		private const val CRITICAL = 0.001

		fun moves(timing: Wire.Timing, durationScale: () -> Float = DurationScale::current): Boolean =
			!(timing.kind == Wire.TimingKind.TWEEN && timing.duration <= 0f && timing.delay <= 0f) && durationScale() != 0f
	}
}

private fun pathEasing(timing: Wire.Timing): TimeInterpolator =
	PathInterpolator(timing.x1, timing.y1, timing.x2, timing.y2)
