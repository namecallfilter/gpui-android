// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/LoadingIndicator.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MaterialShapes.kt`.
//
// Copyright 2024 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

package io.github.namecallfilter.gpui

import android.animation.TimeInterpolator
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import androidx.graphics.shapes.CornerRounding
import androidx.graphics.shapes.Morph
import androidx.graphics.shapes.RoundedPolygon
import androidx.graphics.shapes.circle
import androidx.graphics.shapes.star
import androidx.graphics.shapes.toPath
import androidx.graphics.shapes.transformed
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

// Material's loading indicator as the components crate's `LoadingIndicator` draws it, in a square of `side`.
internal class LoadingIndicator(private val side: Float) {
	private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
	private val path = Path()
	private val matrix = Matrix()

	// Morphed from a circle into a soft burst and turned half a turn back as `fraction` goes to 1, and turned on past it,
	// as Compose's pull to refresh turns it.
	fun drawPulled(canvas: Canvas, x: Float, y: Float, color: Int, alpha: Float, fraction: Float) =
		fill(canvas, x, y, color, alpha, Shapes.pulled, Shapes.pulledScale, min(fraction, 1f), TURNED_BACK * fraction)

	fun drawSpinning(canvas: Canvas, x: Float, y: Float, color: Int, alpha: Float, spin: Spin) =
		fill(canvas, x, y, color, alpha, Shapes.spinning[spin.shape], Shapes.spinningScale, spin.progress, spin.degrees)

	private fun fill(
		canvas: Canvas,
		x: Float,
		y: Float,
		color: Int,
		alpha: Float,
		morph: Morph,
		scale: Float,
		progress: Float,
		degrees: Float,
	) {
		val drawn = side * scale
		morph.toPath(progress, path)
		matrix.setScale(drawn, drawn)
		matrix.postTranslate(x - drawn / 2, y - drawn / 2)
		path.transform(matrix)
		paint.color = color
		paint.alpha = (paint.alpha * alpha).roundToInt()
		val saved = canvas.save()
		canvas.rotate(degrees, x, y)
		canvas.drawPath(path, paint)
		canvas.restoreToCount(saved)
	}
}

// Where a spinning indicator is `ms` into its spin, which starts where a pull of `pulled` leaves it: in each step it
// morphs into its next shape and turns a quarter turn on a spring, and it turns steadily all the while.
internal class Spin(ms: Float, pulled: Float) {
	val shape: Int
	val progress: Float
	val degrees: Float

	init {
		val step = floor(ms / STEP).toInt()
		val seconds = (ms - step * STEP) / 1000
		progress = if (seconds < Spring.end) Spring.at(seconds) else 1f
		shape = step % Shapes.SPINNING
		// Compose starts a quarter turn on; from where the pull left it, the soft burst lines up with the pulled one that it
		// crossfades from.
		degrees = TURNED_BACK * pulled + 90 * (step % 4 + progress) + 360 * (ms % TURN) / TURN
	}

	private companion object {
		const val STEP = 650f
		const val TURN = 4666f
	}
}

private const val TURNED_BACK = -180f

// Compose crossfades from the pulled indicator to the spinning one on its default effects spring, of a stiffness of 1600
// and a damping ratio of 1, and ends it 0.01 from its end, 166 ms in.
internal const val CROSSFADE_MS = 166L
internal val crossfade = TimeInterpolator { 1 - (1 + 6.64f * it) * exp(-6.64f * it) }

// Compose's spring of a stiffness of 200 and a damping ratio of 0.6, which overshoots, from rest at 0 to 1.
private object Spring {
	private const val DAMPING_RATIO = 0.6f
	private const val STIFFNESS = 200f

	// How near 1 Compose has the spring come before it ends it: its visibility threshold.
	private const val THRESHOLD = 0.1f
	private val decay = DAMPING_RATIO * sqrt(STIFFNESS)
	private val swing = sqrt(STIFFNESS) * sqrt(1 - DAMPING_RATIO * DAMPING_RATIO)

	// In seconds: when the bound of its swings falls within its threshold, as Compose reckons it for a spring from rest.
	val end = ln(hypot(decay / swing, 1f) / THRESHOLD) / decay

	fun at(seconds: Float) = 1 - exp(-decay * seconds) * (cos(swing * seconds) + decay / swing * sin(swing * seconds))
}

private object Shapes {
	const val SPINNING = 7
	val pulled: Morph
	val pulledScale: Float
	val spinning: List<Morph>
	val spinningScale: Float

	init {
		// Turned a twentieth of a turn, as the soft burst is, so that one morphs smoothly into the other.
		val circle = RoundedPolygon.circle(10).transformed(Matrix().apply { setRotate(18f) }).normalized()
		val softBurst = custom(10, mirrored = false, Vertex(0.193f, 0.277f, 0.053f), Vertex(0.176f, 0.055f, 0.053f))
		val cookie9Sided = RoundedPolygon.star(9, innerRadius = 0.8f, rounding = CornerRounding(0.5f))
			.transformed(Matrix().apply { setRotate(-90f) })
			.normalized()
		val pentagon = custom(
			1,
			mirrored = true,
			Vertex(0.5f, -0.009f, 0.172f),
			Vertex(1.03f, 0.365f, 0.164f),
			Vertex(0.828f, 0.97f, 0.169f),
		)
		val pill = custom(2, mirrored = true, Vertex(0.961f, 0.039f, 0.426f), Vertex(1.001f, 0.428f, 0f), Vertex(1f, 0.609f, 1f))
		val sunny = RoundedPolygon.star(8, innerRadius = 0.8f, rounding = CornerRounding(0.15f)).normalized()
		val cookie4Sided = custom(4, mirrored = false, Vertex(1.237f, 1.236f, 0.258f), Vertex(0.5f, 0.918f, 0.233f))
		val oval = RoundedPolygon.circle(8)
			.transformed(Matrix().apply { setScale(1f, 0.64f); postRotate(-45f) })
			.normalized()
		pulled = Morph(circle, softBurst)
		pulledScale = scale(listOf(circle, softBurst))
		val shapes = listOf(softBurst, cookie9Sided, pentagon, pill, sunny, cookie4Sided, oval)
		spinning = List(SPINNING) { Morph(shapes[it], shapes[(it + 1) % SPINNING]) }
		spinningScale = scale(shapes)
	}

	// How much of the indicator's side its shapes are drawn on: as much as keeps each of `polygons` in it as it turns, and
	// 38 of the 48 dp of a contained indicator of that.
	private fun scale(polygons: List<RoundedPolygon>): Float {
		val fits = polygons.minOf { polygon ->
			val bounds = polygon.calculateBounds()
			val turning = polygon.calculateMaxBounds()
			// The larger keeps a shape much wider than tall, such as a pill, from shrinking them all.
			max((bounds[2] - bounds[0]) / (turning[2] - turning[0]), (bounds[3] - bounds[1]) / (turning[3] - turning[1]))
		}
		return min(fits, 1f) * 38 / 48
	}
}

private class Vertex(val x: Float, val y: Float, val rounding: Float)

// The polygon of `vertices` repeated `repetitions` times around (0.5, 0.5), or, `mirrored`, twice that with every other
// repetition mirrored, in reverse order and without its first vertex.
private fun custom(repetitions: Int, mirrored: Boolean, vararg vertices: Vertex): RoundedPolygon {
	val angles = vertices.map { atan2(it.y - 0.5f, it.x - 0.5f) }
	val distances = vertices.map { hypot(it.x - 0.5f, it.y - 0.5f) }
	val sections = if (mirrored) repetitions * 2 else repetitions
	val section = 2 * PI.toFloat() / sections
	val repeated = ArrayList<Vertex>()
	for (it in 0 until sections) {
		val mirror = mirrored && it % 2 == 1
		for (index in vertices.indices) {
			val i = if (mirror) vertices.lastIndex - index else index
			if (mirror && i == 0) continue
			val angle = section * it + if (mirror) section - angles[i] + 2 * angles[0] else angles[i]
			repeated += Vertex(cos(angle) * distances[i] + 0.5f, sin(angle) * distances[i] + 0.5f, vertices[i].rounding)
		}
	}
	return RoundedPolygon(
		FloatArray(repeated.size * 2) { if (it % 2 == 0) repeated[it / 2].x else repeated[it / 2].y },
		perVertexRounding = repeated.map { CornerRounding(it.rounding) },
		centerX = 0.5f,
		centerY = 0.5f,
	).normalized()
}
