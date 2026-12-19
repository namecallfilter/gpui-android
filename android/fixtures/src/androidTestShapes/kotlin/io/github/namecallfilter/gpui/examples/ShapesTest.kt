package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import kotlin.math.roundToInt
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ShapesTest {
	private lateinit var scale: String

	@Before
	fun rememberAnimations() {
		scale = shell("settings get global animator_duration_scale").trim()
	}

	@After
	fun restoreAnimations() {
		shell(if (scale == "null") "settings delete global animator_duration_scale" else "settings put global animator_duration_scale $scale")
	}

	@Test
	fun aTurnThereAndBackMovesTheBarsEndsCutsAndColorOnFramesWhileTheAppThreadIsBlocked() {
		show { scenario, frames ->
			val from = barColor(scenario, frames)
			val to = if (from == RED) BLUE else RED
			val woken = woken(scenario)
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) {
				click(it, "Turn")
				click(it, "Block")
			}
			texts(scenario) { texts -> texts.any { it.text == "Woken: ${woken + 1}" } }

			val blocked = onActivity(scenario) { frames.filter { it.woken == woken && it.time > clicked + 200 } }
			assertTrue(
				"the bar is drawn in colors between red and blue while the app is blocked: $blocked",
				blocked.count { it.center.isColorBetween(from, to) } >= 5,
			)
			val arrived = awaitFrame(scenario, frames) { it.center == to }
			assertTrue("the bar gets there as it is drawn at rest: $arrived", arrived.isBarAtRest(to))
			onActivity(scenario) { click(it, "Turn") }
			val back = awaitFrame(scenario, frames) { it.center == from }
			assertTrue("the bar gets back as it is drawn at rest: $back", back.isBarAtRest(from))

			val turned = onActivity(scenario) { frames.filter { it.time > clicked } }
			assertTrue(
				"the bar covers what it covers only on its way between lying and standing: $turned",
				turned.any { Color.alpha(it.aside) > 0x80 },
			)
		}
	}

	@Test
	fun aTurnMovesByTheTransitionTheCanvasHadBeforeTheRenderThatTurnsIt() {
		show { scenario, frames ->
			if (texts(scenario) { true }.any { it.text == "Glide" }) {
				onActivity(scenario) { click(it, "Glide") }
				texts(scenario) { texts -> texts.any { it.text == "Snap" } }
			}
			val from = barColor(scenario, frames)
			val to = if (from == RED) BLUE else RED
			val snapped = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Snap") }
			awaitFrame(scenario, frames) { it.center == to }
			val glided = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Glide") }
			awaitFrame(scenario, frames) { it.center == from }
			// A turn that moved would be on its way for this long.
			SystemClock.sleep(MOVE)

			val snapping = onActivity(scenario) { frames.filter { it.time in snapped until glided } }
			assertTrue(
				"the bar moves by the transition its canvas had when the render that turns it takes that away: $snapping",
				snapping.any { it.center.isColorBetween(from, to) },
			)
			val gliding = onActivity(scenario) { frames.filter { it.time > glided } }
			assertTrue(
				"the bar turns back at once in the render that gives its canvas the transition back: $gliding",
				gliding.all { it.center == to || it.center == from },
			)
		}
	}

	@Test
	fun aShapeThatDoesNotMatchTheOneShownReplacesItAtOnce() {
		show { scenario, frames ->
			val from = barColor(scenario, frames)
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Star") }
			awaitFrame(scenario, frames) { it.center == GOLD }

			val changed = onActivity(scenario) { frames.filter { it.time > clicked } }
			assertTrue(
				"each frame shows the bar or the star: $changed",
				changed.all { it.center == from && it.aside == Color.TRANSPARENT || it.center == GOLD && it.aside == GOLD },
			)
		}
	}

	@Test
	fun aShapeThatDoesNotMatchTheOneMovingStopsItAndReplacesItAtOnce() {
		show { scenario, frames ->
			val from = barColor(scenario, frames)
			val to = if (from == RED) BLUE else RED
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) {
				click(it, "Turn")
				click(it, "Block")
			}
			// The app reads this click once the block ends, about halfway through the turn.
			SystemClock.sleep(300)
			now { click(it, "Star") }
			awaitFrame(scenario, frames) { it.center == GOLD }
			// A turn that went on moving would be on its way for no longer than this.
			SystemClock.sleep(MOVE)

			val shown = onActivity(scenario) { frames.filter { it.time > clicked } }
			val starred = shown.indexOfFirst { it.center == GOLD }
			assertTrue(
				"the bar is on its way when the star replaces it: $shown",
				starred > 0 && shown[starred - 1].center.isColorBetween(from, to),
			)
			val after = shown.drop(starred)
			assertTrue(
				"each frame from the star's first shows the star: $after",
				after.all { it.center == GOLD && it.aside == GOLD },
			)
		}
	}

	@Test
	fun aDrawingMadeAtAnotherSizeReplacesTheOneShownAtOnce() {
		show { scenario, frames ->
			val narrow = awaitFrame(scenario, frames) { it.boxLeft == GREEN }.boxWidth < 150
			val width = if (narrow) 200 else 100
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Stretch") }
			awaitFrame(scenario, frames) { it.boxWidth == width && it.boxLeft == GREEN }
			// A drawing moved from the one made at the old width would be on its way for this long.
			SystemClock.sleep(MOVE + 200)

			val stretched = onActivity(scenario) { frames.filter { it.time > clicked && it.boxWidth == width } }
			assertTrue(
				"each frame at the new width shows the box's left half filled and its right half not: $stretched",
				stretched.all { it.boxLeft == GREEN && it.boxRight == Color.TRANSPARENT },
			)
		}
	}

	@Test
	fun aDrawingMadeAtAnotherHeightReplacesTheOneShownAtOnce() {
		show { scenario, frames ->
			val short = awaitFrame(scenario, frames) { it.boxLeft == GREEN }.boxHeight < 60
			val height = if (short) 80 else 40
			// The canvas fills its left half for its top 40 dp, which is all of the short box and half of the tall one.
			val low = if (short) Color.TRANSPARENT else GREEN
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Grow") }
			// Until the drawing made at the new height comes, the one made at the old height is drawn scaled to it.
			val grown = awaitFrame(scenario, frames) { it.boxHeight == height && it.boxLeft == GREEN && it.boxLow == low }
			assertTrue(
				"the drawing made at the new height is drawn sooner than one moved from the old would be: ${grown.time - clicked} ms",
				grown.time - clicked < MOVE,
			)
		}
	}

	@Test
	fun aDrawingThatChangesItsClipMoveGradientDashesAndQuadStillMoves() {
		show { scenario, frames ->
			val from = awaitFrame(scenario, frames) { it.tile == RED || it.tile == BLUE }.tile
			val to = if (from == RED) BLUE else RED
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Shift") }
			awaitFrame(scenario, frames) { it.tile == to }

			// A drawing that did not match the one shown, as it would if any of those were taken for its structure,
			// would replace it at once.
			val shifted = onActivity(scenario) { frames.filter { it.time > clicked } }
			assertTrue(
				"the tile's quad is drawn in colors between red and blue on its way: $shifted",
				shifted.count { it.tile.isColorBetween(from, to) } >= 5,
			)
		}
	}

	@Test
	fun aNodeAddedWithNoPropsTakesNoTransitionAwayFromTheBar() {
		show { scenario, frames ->
			val from = barColor(scenario, frames)
			val to = if (from == RED) BLUE else RED
			// The box has no view, and the batch that adds it has the host lay out again.
			var laidOut = false
			onActivity(scenario) { activity ->
				activity.window.decorView.viewTreeObserver.addOnGlobalLayoutListener { laidOut = true }
				click(activity, "Space")
			}
			await("the empty box to be added") { onActivity(scenario) { laidOut } }

			// The bar's canvas is the first node whose props change after the empty box is added.
			val turned = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Turn") }
			awaitFrame(scenario, frames) { it.center == to }
			val back = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Turn") }
			awaitFrame(scenario, frames) { it.center == from }

			val there = onActivity(scenario) { frames.filter { it.time in turned until back } }
			assertTrue("the bar moves on its way there: $there", there.count { it.center.isColorBetween(from, to) } >= 5)
			val again = onActivity(scenario) { frames.filter { it.time > back } }
			assertTrue("the bar moves on its way back: $again", again.count { it.center.isColorBetween(from, to) } >= 5)
		}
	}

	@Test
	fun aSpringThatTakesAWidthALengthOrASizePastNothingHasItHeldAtNothing() {
		show { scenario, frames ->
			if (texts(scenario) { true }.any { it.text == "Swell" }) {
				onActivity(scenario) { click(it, "Swell") }
				SystemClock.sleep(SPRING)
			}
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Shrink") }
			SystemClock.sleep(SPRING)

			val shrunk = onActivity(scenario) { frames.filter { it.time > clicked } }
			assertTrue(
				"the blue line is not drawn on the frames where the spring takes its width below nothing: ${shrunk.map { Integer.toHexString(it.line) }}",
				shrunk.count { it.line == Color.TRANSPARENT } >= 3,
			)
			val past = shrunk.filter { listOf(it.pastDash, it.beforeQuad, it.besideBox, it.beforeClip).any { color -> color != Color.TRANSPARENT } }
			assertTrue(
				"nothing is drawn past where the dash reaches, before the corner the quad shrinks to, beside the box or before the clip: $past",
				past.isEmpty(),
			)
			assertTrue(
				"the line whose dashes and gaps the spring takes below nothing together is drawn solid, as GPUI draws a line whose dashes are all of no length: ${shrunk.map { it.zeroDash.map(Integer::toHexString) }}",
				shrunk.any { frame -> frame.zeroDash.all { it == RED } },
			)
			assertEquals("the blue line is drawn 1 dp wide once the spring is at rest", BLUE, shrunk.last().line)
		}
	}

	private data class Shown(
		val time: Long,
		val center: Int,
		val aside: Int,
		val tip: Int,
		val far: Int,
		val top: Int,
		val boxWidth: Int,
		val boxHeight: Int,
		val boxLeft: Int,
		val boxRight: Int,
		val boxLow: Int,
		val tile: Int,
		val line: Int,
		val pastDash: Int,
		val zeroDash: List<Int>,
		val beforeQuad: Int,
		val besideBox: Int,
		val beforeClip: Int,
		val woken: Int,
	)

	private fun show(check: (ActivityScenario<GpuiActivity>, MutableList<Shown>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Stretch" } }
			animations(scenario, on = true)
			val frames = ArrayList<Shown>()
			onActivity(scenario) { activity ->
				val (shape, spring, box, tile) = canvases(activity)
				val gpui = gpuiView(activity)
				fun wokenCount() = gpui.inspectNodes(GpuiView.FlatInspection.KIND_TEXT).first { it.text?.startsWith("Woken: ") == true }.text!!.removePrefix("Woken: ").toInt()
				val density = box.resources.displayMetrics.density
				shape.viewTreeObserver.addOnPreDrawListener {
					val boxWidth = (box.width / density).roundToInt()
					val boxHeight = (box.height / density).roundToInt()
					val boxDrawn = Drawn(box)
					val shapeDrawn = Drawn(shape)
					val springDrawn = Drawn(spring)
					frames.add(
						Shown(
							time = SystemClock.uptimeMillis(),
							center = shapeDrawn.at(50, 50),
							aside = shapeDrawn.at(20, 40),
							tip = shapeDrawn.at(50, 90),
							far = shapeDrawn.at(80, 50),
							top = shapeDrawn.at(50, 5),
							boxWidth = boxWidth,
							boxHeight = boxHeight,
							boxLeft = boxDrawn.at(boxWidth / 4, 20),
							boxRight = boxDrawn.at(boxWidth * 3 / 4, 20),
							boxLow = boxDrawn.at(boxWidth / 4, boxHeight * 3 / 4),
							tile = Drawn(tile).at(70, 17),
							line = springDrawn.at(50, 5),
							pastDash = springDrawn.at(80, 17),
							zeroDash = springDrawn.at(12 to 27, 30 to 27, 55 to 27, 80 to 27),
							beforeQuad = springDrawn.at(22, 40),
							besideBox = springDrawn.at(73, 50),
							beforeClip = springDrawn.at(47, 67),
							woken = wokenCount(),
						),
					)
					true
				}
				// The screen is drawn again only once something on it changes.
				shape.invalidate()
			}
			check(scenario, frames)
		}
	}

	private fun barColor(scenario: ActivityScenario<GpuiActivity>, frames: List<Shown>): Int {
		val shown = awaitFrame(scenario, frames) { it.center == RED || it.center == BLUE || it.center == GOLD }
		if (shown.center != GOLD) return shown.center
		onActivity(scenario) { click(it, "Star") }
		return awaitFrame(scenario, frames) { it.center == RED }.center
	}

	private fun Shown.isBarAtRest(color: Int): Boolean = center == color && aside == Color.TRANSPARENT &&
		far == Color.TRANSPARENT && tip == (if (color == BLUE) BLUE else Color.TRANSPARENT) &&
		top == Color.TRANSPARENT

	private fun woken(scenario: ActivityScenario<GpuiActivity>): Int =
		texts(scenario) { true }.first { it.text.startsWith("Woken: ") }.text.removePrefix("Woken: ").toInt()

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private fun View.text(): String? = createAccessibilityNodeInfo().text?.toString()

	private fun awaitFrame(scenario: ActivityScenario<GpuiActivity>, frames: List<Shown>, shows: (Shown) -> Boolean): Shown {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			onActivity(scenario) { frames.lastOrNull()?.takeIf(shows) }?.let { return it }
			check(SystemClock.uptimeMillis() < deadline) { "no frame showed it: ${onActivity(scenario) { frames.takeLast(5) }}" }
			SystemClock.sleep(16)
		}
	}

	private fun Int.channel(shift: Int): Int = (this shr shift) and 0xff

	private fun Int.isColorBetween(a: Int, b: Int): Boolean = Color.alpha(this) == 0xff &&
		CHANNELS.all {
			val (low, high) = minOf(a.channel(it), b.channel(it)) to maxOf(a.channel(it), b.channel(it))
			if (low == high) channel(it) == low else channel(it) in (low + 1) until high
		}

	private companion object {
		const val MOVE = 2000L

		const val SPRING = 4500L

		val CHANNELS = listOf(16, 8, 0)

		val RED = 0xffff0000.toInt()
		val BLUE = 0xff0000ff.toInt()
		val GOLD = 0xffffcc00.toInt()
		val GREEN = 0xff00aa00.toInt()
	}
}
