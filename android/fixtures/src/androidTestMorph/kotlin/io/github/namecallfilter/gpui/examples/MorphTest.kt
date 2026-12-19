package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class MorphTest {
	@Test
	fun theRingSweepsAndTheShapeMorphsThroughItsThreeShapesWhileTheAppThreadIsBlocked() {
		show { frames ->
			last("Star")
			// The ring's image is loaded on the host from its drawings while the app keeps it in memory.
			awaitFrame(frames) { it.dot == GOLD }
			val woken = now(::woken)
			val clicked = SystemClock.uptimeMillis()
			now { click(it, "Block") }
			await("the app woken once more") { now(::woken) == woken + 1 }

			val blocked = now { frames.filter { it.woken == woken && it.time > clicked + 200 } }
			assertTrue(
				"the ring is drawn swept to three or more of its stages while the app is blocked: $blocked",
				blocked.map { it.swept }.toSet().size >= 3,
			)
			// The ring covers that point for over a quarter of each loop, and would for a fiftieth if it were not whole
			// past its last stop.
			assertTrue(
				"the ring is drawn whole past its last stop, in a tenth of the frames or more, while the app is blocked: $blocked",
				blocked.isNotEmpty() && blocked.count { it.closed } * 10 >= blocked.size,
			)
			// The ring covers none of its points for over a quarter of each loop, and would for a thirtieth if it were
			// not empty before its first stop.
			assertTrue(
				"the ring is drawn empty before its first stop, in a tenth of the frames or more, while the app is blocked: $blocked",
				blocked.count { it.swept == 0 } * 10 >= blocked.size,
			)
			val steps = blocked.zipWithNext { before, after -> after.swept - before.swept }
			assertTrue(
				"the ring is drawn swept further than the frame before more often than less: $blocked",
				steps.count { it > 0 } > steps.count { it < 0 },
			)
			assertTrue(
				"the shape is drawn on its way from the circle to the square while the app is blocked: $blocked",
				blocked.any { it.center.isColorBetween(RED, GREEN) },
			)
			assertTrue(
				"the shape is drawn on its way from the square to the triangle while the app is blocked: $blocked",
				blocked.any { it.center.isColorBetween(GREEN, BLUE) },
			)
			assertTrue(
				"the shape reaches the square's corner while the app is blocked: $blocked",
				blocked.any { it.corner != Color.TRANSPARENT },
			)
			assertTrue("the image stays in the ring's middle at each of its stages: $blocked", blocked.all { it.dot == GOLD })
		}
	}

	@Test
	fun aCanvasBoundToTwoValuesFollowsTheSecondWhileTheFirstStandsStill() {
		show { frames ->
			last("Star")
			val blocked = block(frames)
			assertTrue("the canvas is as red as the shade in each frame, which stands still: $blocked", blocked.map { it.mixed.red }.toSet().size == 1)
			assertTrue(
				"the canvas is drawn as blue as three or more numbers of the shape's value while the app is blocked: $blocked",
				blocked.map { it.mixed.blue }.toSet().size >= 3,
			)
			assertFollowsTheShape(blocked)
		}
	}

	@Test
	fun aCanvasBoundToTwoValuesFollowsBothAsTheyMoveWhileTheAppThreadIsBlocked() {
		show { frames ->
			last("Star")
			val shaded = awaitFrame(frames) { true }.mixed.red == 0xff
			now { click(it, "Shade") }
			val blocked = block(frames)
			val reds = blocked.map { it.mixed.red }
			assertTrue(
				"the canvas is drawn as red as three or more numbers of the shade on its way while the app is blocked: $blocked",
				reds.toSet().size >= 3,
			)
			assertTrue(
				"the canvas is drawn ${if (shaded) "less" else "more"} red in each frame as the shade moves: $blocked",
				reds.zipWithNext().all { (before, after) -> if (shaded) after <= before else after >= before },
			)
			assertTrue(
				"the canvas is drawn as blue as three or more numbers of the shape's value while the app is blocked: $blocked",
				blocked.map { it.mixed.blue }.toSet().size >= 3,
			)
			assertFollowsTheShape(blocked)
		}
	}

	private fun block(frames: List<Shown>): List<Shown> {
		val woken = now(::woken)
		val clicked = SystemClock.uptimeMillis()
		now { click(it, "Block") }
		await("the app woken once more") { now(::woken) == woken + 1 }
		return now { frames.filter { it.woken == woken && it.time > clicked + 200 } }
	}

	private fun assertFollowsTheShape(frames: List<Shown>) {
		// The shape goes from the circle to the square in the first half of its way, along a line, so its red goes from
		// all to none as twice the value does.
		val circleToSquare = frames.filter { it.center.isColorBetween(RED, GREEN) }
		assertTrue(
			"the canvas is as blue as the shape is far from the circle: $circleToSquare",
			circleToSquare.isNotEmpty() && circleToSquare.all { abs(it.mixed.blue - (255 - it.center.red) / 2) <= 25 },
		)
		assertTrue(
			"the dot is as far right as the canvas is red and as far down as it is blue: $frames",
			frames.all { frame ->
				val (x, y) = frame.mixedDot ?: return@all false
				abs(x - (10 + 80 * frame.mixed.red / 255f)) <= 3 && abs(y - (10 + 80 * frame.mixed.blue / 255f)) <= 3
			},
		)
	}

	@Test
	fun aShapeThatDoesNotMatchTheSquareReplacesItWhereTheEasingBetweenThemIsHalfway() {
		show { frames ->
			last("Triangle")
			val starred = awaitFrame(frames) { it.center == GOLD }.time
			// The shape goes there and back a whole number of times in this long, wherever it starts, so it is as long
			// at each part of the way as at any other.
			SystemClock.sleep(LOOPS * CYCLE)

			val shown = now { frames.filter { it.time >= starred && it.time < starred + LOOPS * CYCLE } }
			assertTrue(
				"no frame shows a color between the square's and the star's: $shown",
				shown.none { it.center.isColorBetween(GREEN, GOLD) },
			)
			// An ease-in is halfway about two thirds of the way along, so the square shows for about twice as long. A
			// frame is on the screen until the next one.
			val held = shown.zipWithNext { frame, next -> frame to next.time - frame.time }
			val squares = held.filter { (frame) -> frame.center == GREEN && frame.corner == GREEN }.sumOf { it.second }
			val stars = held.filter { (frame) -> frame.center == GOLD && frame.corner == Color.TRANSPARENT }.sumOf { it.second }
			assertTrue(
				"the square is drawn for the first two thirds or so of the way between it and the star: $squares ms of the square, $stars ms of the star in $shown",
				stars > 0 && squares >= stars * 1.4 && squares <= stars * 3,
			)
			assertTrue(
				"the shape still moves from the circle to the square: $shown",
				shown.any { it.center.isColorBetween(RED, GREEN) },
			)
		}
	}

	@Test
	fun theRingIsDrawnAgainOnlyInAFrameThatChangesIt() {
		// The ring is empty for the first quarter of each loop and whole for the last, which at half speed is long enough
		// for an emulator that draws a frame each 300 ms to draw it as it was twice or more.
		show(durationScale = 2) { frames ->
			SystemClock.sleep(RING_LOOPS * RING_LOOP * 2)

			val shown = now { frames.toList() }
			val kept = shown.filter { it.ringKept == true }
			val changed = shown.filter { it.ringKept == false }
			assertTrue("the ring stays as it was in two frames or more: $shown", kept.size >= 2)
			assertTrue(
				"each frame that changes the ring draws it again: $shown",
				changed.isNotEmpty() && changed.all { it.ringRedrawn },
			)
			assertTrue(
				"half or fewer of the frames that leave the ring as it was draw it again: $kept",
				kept.count { it.ringRedrawn } * 2 <= kept.size,
			)
		}
	}

	private data class Shown(
		val time: Long,
		val ringRedrawn: Boolean,
		val ringKept: Boolean?,
		val swept: Int,
		val closed: Boolean,
		val dot: Int,
		val center: Int,
		val corner: Int,
		val mixed: Int,
		val mixedDot: Pair<Float, Float>?,
		val woken: Int,
	)

	private fun show(durationScale: Int = 1, check: (MutableList<Shown>) -> Unit) = ActivityScenario.launch(GpuiActivity::class.java).use {
		withAnimators(it, durationScale) {
			await("the app's buttons") { now { activity -> activity.hasWindowFocus() && elementOrNull(activity, "Block") != null } }
			val frames = ArrayList<Shown>()
			now { activity ->
				val (ring, shape, mixed) = canvases(activity)
				var ringBefore: Drawn? = null
				shape.viewTreeObserver.addOnPreDrawListener {
					// Drawing the ring into a bitmap clears its dirty flag, so the flag is read first.
					val ringRedrawn = ring.isDirty
					val ringDrawn = Drawn(ring)
					val shapeDrawn = Drawn(shape)
					val mixedDrawn = Drawn(mixed)
					val ringKept = ringBefore?.sameAs(ringDrawn)
					ringBefore = ringDrawn
					frames.add(
						Shown(
							time = SystemClock.uptimeMillis(),
							ringRedrawn = ringRedrawn,
							ringKept = ringKept,
							swept = ringDrawn.at(65 to 13, 90 to 50, 50 to 90, 10 to 50).count { it != Color.TRANSPARENT },
							closed = ringDrawn.at(40, 11) != Color.TRANSPARENT,
							dot = ringDrawn.at(50, 50),
							center = shapeDrawn.at(50, 50),
							corner = shapeDrawn.at(8, 8),
							mixed = mixedDrawn.at(2, 2),
							mixedDot = whiteMiddle(mixedDrawn),
							woken = woken(activity),
						),
					)
					true
				}
			}
			check(frames)
		}
	}

	private fun last(button: String) {
		if (now { elementOrNull(it, button) } == null) {
			now { click(it, if (button == "Star") "Triangle" else "Star") }
			await("the button $button") { now { elementOrNull(it, button) } != null }
		}
	}

	private fun woken(activity: GpuiActivity): Int =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT)
			.first { it.text?.startsWith("Woken: ") == true }.text!!.removePrefix("Woken: ").toInt()

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private fun View.text(): String? = createAccessibilityNodeInfo().text?.toString()

	private fun awaitFrame(frames: List<Shown>, shows: (Shown) -> Boolean): Shown {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			now { frames.lastOrNull()?.takeIf(shows) }?.let { return it }
			check(SystemClock.uptimeMillis() < deadline) { "no frame showed it: ${now { frames.takeLast(5) }}" }
			SystemClock.sleep(16)
		}
	}

	private fun whiteMiddle(drawn: Drawn): Pair<Float, Float>? {
		var count = 0
		var x = 0
		var y = 0
		for (across in 0 until SIDE step 2) {
			for (down in 0 until SIDE step 2) {
				if (drawn.at(across, down) != Color.WHITE) continue
				count++
				x += across
				y += down
			}
		}
		return if (count == 0) null else x / count.toFloat() + 0.5f to y / count.toFloat() + 0.5f
	}

	private fun Int.channel(shift: Int): Int = (this shr shift) and 0xff

	private val Int.red get() = channel(16)

	private val Int.blue get() = channel(0)

	private fun Int.isColorBetween(a: Int, b: Int): Boolean = Color.alpha(this) == 0xff &&
		CHANNELS.all {
			val (low, high) = minOf(a.channel(it), b.channel(it)) to maxOf(a.channel(it), b.channel(it))
			if (low == high) channel(it) == low else channel(it) in (low + 1) until high
		}

	private companion object {
		const val CYCLE = 2000L

		const val LOOPS = 4

		const val RING_LOOP = 1500L

		const val RING_LOOPS = 3

		const val SIDE = 100

		val CHANNELS = listOf(16, 8, 0)

		val RED = 0xffff0000.toInt()
		val GREEN = 0xff00aa00.toInt()
		val BLUE = 0xff0000ff.toInt()
		val GOLD = 0xffffcc00.toInt()
	}
}
