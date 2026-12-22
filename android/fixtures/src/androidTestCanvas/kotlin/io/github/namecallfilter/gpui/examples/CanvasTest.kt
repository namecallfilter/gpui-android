package io.github.namecallfilter.gpui.examples

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.RectF
import android.os.SystemClock
import android.view.View
import android.view.ViewTreeObserver
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.runner.lifecycle.ActivityLifecycleCallback
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import java.util.concurrent.atomic.AtomicReference
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class CanvasTest {
	@Test
	fun aCanvasWithAnAbsoluteSizeShowsItsDrawingInItsFirstFrame() {
		val firstFrame = AtomicReference<Drawn?>()
		// The registry holds its callbacks weakly, so this one is kept here until the test ends.
		val callback = ActivityLifecycleCallback { activity, stage ->
			if (stage == Stage.CREATED) firstFrame(activity) { firstFrame.set(it) }
		}
		ActivityLifecycleMonitorRegistry.getInstance().addLifecycleCallback(callback)
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use {
				val drawn = waitFor("the canvas's first frame") { firstFrame.get() }
				assertTrue("the canvas is ${drawn.width} by ${drawn.height} px", drawn.isDp(120f, 80f))
				assertEquals("left half", RED, drawn.at(30f, 40f))
				assertEquals("right half", BLUE, drawn.at(90f, 40f))
			}
		} finally {
			ActivityLifecycleMonitorRegistry.getInstance().removeLifecycleCallback(callback)
		}
	}

	@Test
	fun aCanvasSizedByLayoutShowsItsDrawingAtItsNewSizeAfterAResize() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			resize(scenario, "Narrow", 100f)
			resize(scenario, "Wide", 200f)
		}
	}

	@Test
	fun aQuadIsDrawnAsANodesBoxIsAtTheWidthItsCanvasIsHeldTo() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			assertQuad(scenario)
			// Each layout styles the quad's canvas at a width of its own, wider than the one it is held to. The app
			// keeps the layout an earlier test chose, so this goes through the layouts until the style has changed
			// twice: the second change is drawn at the width the canvas is held to only if the canvas tells the app
			// that width again.
			for ((button, width) in listOf("Narrow" to 100f, "Wide" to 200f, "Narrow" to 100f)) {
				resize(scenario, button, width)
				assertQuad(scenario)
			}
		}
	}

	private fun assertQuad(scenario: ActivityScenario<GpuiActivity>) {
		val drawn = waitFor("the quad drawn at the width of its canvas") {
			onActivity(scenario) { activity -> canvases(activity).getOrNull(3)?.takeIf { it.width > 0 }?.let(::Drawn) }
				// A quad drawn for the wider canvas that the style asks for, and scaled to this one, reaches past 110 dp.
				?.takeIf { it.at(111f, 30f) == Color.TRANSPARENT }
		}
		// The quad is 10 dp inside the canvas, round only at its top left, and its border is 8 dp
		// wide on the left and 2 dp on the other sides.
		assertEquals("outside the quad", Color.TRANSPARENT, drawn.at(5f, 30f))
		assertEquals("fill", GREEN, drawn.at(60f, 30f))
		assertEquals("left border", BLACK, drawn.at(16f, 30f))
		assertEquals("past the round top left corner", Color.TRANSPARENT, drawn.at(11f, 11f))
		assertEquals("in the square top right corner", BLACK, drawn.at(109f, 11f))
	}

	private fun resize(scenario: ActivityScenario<GpuiActivity>, button: String, width: Float) {
		tap(texts(scenario) { texts -> texts.any { it.text == button } }.first { it.text == button })
		waitFor("the canvas drawn $width dp wide") {
			val drawn = onActivity(scenario) { Drawn(canvases(it)[1]) }
			// A drawing made for another width and scaled to this one has a square of another width in the corner.
			drawn.takeIf {
				it.isDp(width, 60f) &&
					it.at(width - SQUARE / 2, SQUARE / 2) == RED &&
					it.at(width - SQUARE * 3 / 2, SQUARE / 2) == GRAY
			}
		}
		val corner = (width - SQUARE * 3 / 2).toInt()
		awaitShown(scenario, GRAY, corner, (SQUARE / 2).toInt(), tolerance = 8) { canvases(it)[1] }
	}

	@Test
	fun theShowcaseCutsTurnsScalesDashesAndTrimsWhatItDrawsAndFillsByBothRules() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val drawn = waitFor("the showcase laid out") {
				onActivity(scenario) { activity -> canvases(activity).getOrNull(2)?.takeIf { it.width > 0 }?.let(::Drawn) }
			}
			// Each point is worked out from what the example draws in its 160 by 100 dp.
			assertEquals("in the disc, above the band it is cut to", Color.TRANSPARENT, drawn.at(80f, 13f))
			assertEquals("in the hole that the even-odd rule leaves", Color.TRANSPARENT, drawn.at(80f, 50f))
			assertTrue("at the gradient's orange start", drawn.at(44f, 50f).let { Color.red(it) > Color.blue(it) })
			assertTrue("at the gradient's purple end", drawn.at(116f, 50f).let { Color.blue(it) > Color.red(it) })
			assertTrue("on the first dash of the square", isDark(drawn.at(74.1f, 17.7f)))
			assertFalse("in the second gap of the square", isDark(drawn.at(90.3f, 27.1f)))
			assertEquals("past the end of the trimmed ring", Color.TRANSPARENT, drawn.at(148.5f, 11.5f))
			val cap = drawn.at(152f, 18.5f)
			assertTrue("on the round cap at the ring's start", Color.alpha(cap) > 0x80 && Color.green(cap) > Color.red(cap))
			val second = drawn.at(131.5f, 11.5f)
			assertTrue(
				"on the ring's second half, which the trim reaches into",
				Color.alpha(second) > 0x80 && Color.green(second) > Color.red(second),
			)
			assertEquals("in the middle of the star, which the non-zero rule fills", GOLD, drawn.at(140f, 75f))
			assertTrue("in the miter of the outline at the star's first tip", isDark(drawn.at(140f, 55f)))
			// The disc's edge crosses pixels in part, and an antialiased fill covers each as far as it does.
			val edge = (0 until 10).flatMap { x -> (0 until 8).map { y -> drawn.at(41.5f + x * 0.2f, 62f + y * 0.4f) } }
			assertTrue("on the disc's edge", edge.any { Color.alpha(it) in 0x20..0xe0 })
		}
	}

	@Test
	fun imagesAreDrawnInTheirBoundsWithTheirCornersFitsAndGrayscale() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val drawn = labelled(scenario)
			// Each image is of a red pixel and a blue one, in a square 40 dp wide: the first stretched to it with a
			// round top left corner, the second in grayscale, and the third fitted inside it.
			assertEquals("past the round corner", Color.TRANSPARENT, drawn.at(1f, 1f))
			assertEquals("in the square bottom left corner", RED, drawn.at(1f, 39f))
			assertEquals("the stretched red pixel", RED, drawn.at(5f, 20f))
			assertEquals("the stretched blue pixel", BLUE, drawn.at(35f, 20f))
			assertGray("the red pixel in grayscale", 0x36, drawn.at(49f, 20f))
			assertGray("the blue pixel in grayscale", 0x12, drawn.at(79f, 20f))
			assertEquals("above the fitted image", Color.TRANSPARENT, drawn.at(93f, 5f))
			assertEquals("the fitted red pixel", RED, drawn.at(93f, 20f))
			assertEquals("below the fitted image", Color.TRANSPARENT, drawn.at(93f, 35f))
		}
	}

	@Test
	fun aLineOfTextIsDrawnInTheMiddleOfItsBoundsAgainstTheSideItIsAlignedTo() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val drawn = labelled(scenario)
			// The labels are in the 20 dp below the images, "Label" in the middle and "End" at the right end, and their
			// letters reach a little less far than the room they take.
			val label = drawn.ink(0f, 120f, 40f, 60f)
			val end = drawn.ink(120f, 160f, 40f, 60f)
			assertEquals("the middle of the centered label", 80f, (label.left + label.right) / 2, 2f)
			assertEquals("the end of the label at the right", 159f, end.right, 3f)
			for ((name, ink) in listOf("Label" to label, "End" to end)) {
				assertTrue("$name is $ink, in its line", ink.top > 40f && ink.bottom < 60f && ink.top < 50f && ink.bottom > 50f)
			}
		}
	}

	@Test
	fun theEffectsClipToAPathDrawALayerFilteredAndTurnAboutAnOrigin() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val drawn = waitFor("the effects laid out") {
				onActivity(scenario) { activity -> canvases(activity).getOrNull(5)?.takeIf { it.width > 0 }?.let(::Drawn) }
			}
			// Each point is worked out from what the example draws in its 200 by 60 dp.
			assertEquals("outside the disc that the gradient is cut to", Color.TRANSPARENT, drawn.at(3f, 3f))
			assertTrue("at the gradient's red start", drawn.at(4f, 30f).let { Color.red(it) > Color.green(it) && Color.red(it) > Color.blue(it) })
			assertTrue("at its green middle, as its blue stop is no earlier than its green one", drawn.at(30f, 30f).let { Color.green(it) > Color.red(it) && Color.green(it) > Color.blue(it) })
			assertTrue("at its blue end", drawn.at(56f, 30f).let { Color.blue(it) > Color.red(it) && Color.blue(it) > Color.green(it) })
			// How much blue a half-transparent pixel reads as is left out: DroidSim reads this one as 0x80000080.
			val layer = drawn.at(100f, 30f)
			assertTrue(
				"the red square, tinted blue on a layer at half opacity, is ${Integer.toHexString(layer)}",
				Color.alpha(layer) in 0x70..0x90 && Color.red(layer) == 0 && Color.green(layer) == 0 && Color.blue(layer) > 0x60,
			)
			assertTrue("at the top tip of the square turned about its middle", isDark(drawn.at(160f, 18f)))
			assertEquals("where the square's corner was before it turned", Color.TRANSPARENT, drawn.at(151f, 21f))
			assertEquals("in the gap that the dashes start with", Color.TRANSPARENT, drawn.at(145f, 55f))
			assertTrue("on the first dash", isDark(drawn.at(155f, 55f)))
		}
	}

	@Test
	fun blendModesCombineWhatIsDrawnWithWhatIsUnderItInItsLayer() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val drawn = waitFor("the blended canvas's image loaded") {
				onActivity(scenario) { activity -> canvases(activity).getOrNull(8)?.takeIf { it.width > 0 }?.let(::Drawn) }
					?.takeIf { Color.red(it.at(90f, 20f)) > 0xc0 }
			}
			assertEquals("around the hole", BLUE, drawn.at(5f, 20f))
			assertEquals("in the hole", Color.TRANSPARENT, drawn.at(20f, 20f))
			assertEquals("the cyan quad on yellow", Color.GREEN, drawn.at(60f, 20f))
			val added = listOf(drawn.at(90f, 20f), drawn.at(110f, 20f))
			assertTrue("the swatch's red on green is ${Integer.toHexString(added[0])}", Color.green(added[0]) == 0xff && Color.blue(added[0]) < 0x40)
			assertTrue("the swatch's blue on green is ${Integer.toHexString(added[1])}", Color.green(added[1]) == 0xff && Color.blue(added[1]) > 0xc0)
			assertEquals("under the layer's square", RED, drawn.at(130f, 20f))
			assertEquals("where the layer draws nothing", Color.TRANSPARENT, drawn.at(150f, 20f))
		}
	}

	@Test
	fun aQuadIsFilledToItsRoundCornersWithAGradientOrAPatternAndHasADashedBorderAndShadows() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val drawn = waitFor("the filled quads laid out") {
				onActivity(scenario) { activity -> canvases(activity).getOrNull(9)?.takeIf { it.width > 0 }?.let(::Drawn) }
			}
			assertEquals("past the gradient's round corner", Color.TRANSPARENT, drawn.at(1f, 1f))
			assertEquals("on its border", BLACK, drawn.at(2f, 20f))
			assertTrue("near its red start", drawn.at(6f, 20f).let { Color.red(it) > 3 * Color.blue(it) })
			assertTrue("near its blue end", drawn.at(34f, 20f).let { Color.blue(it) > 3 * Color.red(it) })
			assertEquals("in the first square", Color.TRANSPARENT, drawn.at(55f, 5f))
			assertEquals("right of it", RED, drawn.at(65f, 5f))
			assertEquals("below it", RED, drawn.at(55f, 15f))
			assertEquals("in the middle of a stripe", BLUE, drawn.at(116f, 16f))
			assertEquals("between two stripes", Color.TRANSPARENT, drawn.at(112f, 12f))
			assertEquals("on the first dash", BLACK, drawn.at(152f, 2f))
			assertEquals("in the first gap", Color.WHITE, drawn.at(162f, 2f))
			assertEquals("on the dash in the middle", BLACK, drawn.at(170f, 2f))
			assertEquals("on a dash of a quad narrower than its border", BLACK, drawn.at(196f, 2f))
			assertEquals("left of that quad", Color.TRANSPARENT, drawn.at(194f, 2f))
			assertEquals("right of it", Color.TRANSPARENT, drawn.at(198f, 2f))
			assertEquals("the shadow under a clear square", GREEN, drawn.at(65f, 15f))
			assertEquals("the shadow inside the border", RED, drawn.at(157f, 20f))
			assertEquals("in the middle of that shadow", Color.WHITE, drawn.at(170f, 20f))
			assertEquals("the shadow inside the top edge", BLACK, drawn.at(210f, 2f))
			assertEquals("across from it, at an edge half way down a pixel", Color.TRANSPARENT, drawn.at(210f, 20f))
		}
	}

	@Test
	fun pathsAreFilledWithAnImageTiledEachWayAndWithAGradientAcrossABoxOfItsOwn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val drawn = waitFor("the brushed canvas's image loaded") {
				onActivity(scenario) { activity -> canvases(activity).getOrNull(6)?.takeIf { it.width > 0 }?.let(::Drawn) }
					?.takeIf { isRed(it.at(5f, 10f)) }
			}
			// The swatch, a red pixel and a blue one, is stretched over 20 dp squares, so each pixel's middle is 5 dp in
			// from its square's side.
			val repeated = listOf(5f to true, 15f to false, 25f to true, 35f to false, 45f to true, 55f to false)
			val mirrored = listOf(5f to true, 15f to false, 25f to false, 35f to true, 45f to true, 55f to false)
			for ((row, y, tiles) in listOf(Triple("repeated", 10f, repeated), Triple("mirrored", 30f, mirrored))) {
				for ((x, red) in tiles) {
					val color = drawn.at(x, y)
					assertTrue("the $row swatch at $x dp is ${Integer.toHexString(color)}", if (red) isRed(color) else isBlue(color))
				}
			}
			assertEquals("left of the one square of the decal", Color.TRANSPARENT, drawn.at(10f, 50f))
			assertEquals("right of it", Color.TRANSPARENT, drawn.at(50f, 50f))
			for ((x, red) in listOf(25f to true, 35f to false)) {
				val color = drawn.at(x, 50f)
				assertTrue(
					"the decal at half opacity at $x dp is ${Integer.toHexString(color)}",
					Color.alpha(color) in 0x70..0x90 && if (red) Color.red(color) > Color.blue(color) else Color.blue(color) > Color.red(color),
				)
			}
			// The clamped square is left of the canvas, so the strip is all the blue of its right edge.
			for (x in listOf(1f, 30f, 59f)) assertTrue("the clamped swatch at $x dp", isBlue(drawn.at(x, 70f)))
			// A pixel of the swatch at its own size is a dp, which is no whole number of px, but its repeats leave no gap.
			for (x in kotlin.math.ceil(64 * drawn.density).toInt() until (94 * drawn.density).toInt()) {
				val color = drawn.bitmap.getPixel(x, (30 * drawn.density).toInt())
				assertEquals("the swatch's repeats at $x px are ${Integer.toHexString(color)}", 0xff, Color.alpha(color))
			}
			assertTrue("its red pixel", drawn.at(64.5f, 30f).let { Color.red(it) > Color.blue(it) })
			assertTrue("its blue pixel", drawn.at(65.5f, 30f).let { Color.blue(it) > Color.red(it) })
			// The gradient goes from red at 100 dp to blue at 150 dp, and back to red at 200 dp.
			assertTrue("near its red start", drawn.at(105f, 30f).let { Color.red(it) > 2 * Color.blue(it) })
			assertEquals("in the gap between the bars", Color.TRANSPARENT, drawn.at(150f, 30f))
			assertTrue("mirrored back toward blue", drawn.at(165f, 30f).let { Color.blue(it) > Color.red(it) })
			assertTrue("mirrored back to red", drawn.at(195f, 30f).let { Color.red(it) > 2 * Color.blue(it) })
		}
	}

	@Test
	fun sweepsTurnClockwiseFromTheirStartAngleAndAGradientBetweenTwoPointsRunsFromOneToTheOther() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val drawn = waitFor("the kinds of gradient laid out") {
				onActivity(scenario) { activity -> canvases(activity).getOrNull(7)?.takeIf { it.width > 0 }?.let(::Drawn) }
			}
			// The left sweep starts at 3 o'clock, so its red half turn is the bottom of its square.
			assertTrue("below the left sweep's middle", isRed(drawn.at(30f, 50f)))
			assertTrue("above it", isBlue(drawn.at(30f, 10f)))
			// The middle one starts at 12 o'clock and is red, then blue, every eighth of a turn, 20 dp from its middle at
			// (100, 30) dp.
			val eighths = listOf(22.5f to true, 67.5f to false, 112.5f to true, 337.5f to false)
			for ((degrees, red) in eighths) {
				val angle = Math.toRadians(degrees.toDouble())
				val color = drawn.at(100f + 20f * kotlin.math.sin(angle).toFloat(), 30f - 20f * kotlin.math.cos(angle).toFloat())
				assertTrue("the middle sweep at $degrees° is ${Integer.toHexString(color)}", if (red) isRed(color) else isBlue(color))
			}
			// The gradient runs from red at 150 dp to blue at 190 dp, and holds its ends past them.
			assertTrue("before its start", isRed(drawn.at(145f, 30f)))
			assertTrue("halfway", drawn.at(170f, 30f).let { Color.red(it) in 0x60..0xa0 && Color.blue(it) in 0x60..0xa0 })
			assertTrue("past its end", isBlue(drawn.at(195f, 30f)))
		}
	}

	private fun labelled(scenario: ActivityScenario<GpuiActivity>): Drawn = waitFor("the images loaded") {
		onActivity(scenario) { activity -> canvases(activity).getOrNull(4)?.takeIf { it.width > 0 }?.let(::Drawn) }
			?.takeIf { it.at(5f, 20f) == RED && it.at(93f, 20f) == RED && Color.alpha(it.at(49f, 20f)) == 0xff }
	}

	private class Drawn(val bitmap: Bitmap, val density: Float) {
		constructor(view: View) : this(snapshot(view), view.resources.displayMetrics.density)

		val width get() = bitmap.width
		val height get() = bitmap.height

		fun isDp(width: Float, height: Float): Boolean =
			kotlin.math.abs(this.width - width * density) <= 1 && kotlin.math.abs(this.height - height * density) <= 1

		fun at(x: Float, y: Float): Int = bitmap.getPixel((x * density).toInt(), (y * density).toInt())

		fun ink(left: Float, right: Float, top: Float, bottom: Float): RectF {
			val ink = RectF()
			for (y in (top * density).toInt() until (bottom * density).toInt()) {
				for (x in (left * density).toInt() until (right * density).toInt()) {
					if (Color.alpha(bitmap.getPixel(x, y)) > 0x80) ink.union(x / density, y / density, (x + 1) / density, (y + 1) / density)
				}
			}
			check(!ink.isEmpty) { "nothing is drawn from $left to $right and $top to $bottom dp" }
			return ink
		}
	}

	private companion object {
		const val RED = 0xffff0000.toInt()
		const val BLUE = 0xff0000ff.toInt()
		const val GRAY = 0xffdddddd.toInt()
		const val GREEN = 0xff00aa00.toInt()
		const val BLACK = 0xff000000.toInt()
		const val GOLD = 0xffffcc00.toInt()
		const val SQUARE = 20f

		fun firstFrame(activity: Activity, drawn: (Drawn) -> Unit) {
			val observer = activity.window.decorView.viewTreeObserver
			observer.addOnPreDrawListener(
				object : ViewTreeObserver.OnPreDrawListener {
					override fun onPreDraw(): Boolean {
						val canvas = canvases(activity).firstOrNull()?.takeIf { it.isLaidOut && it.width > 0 } ?: return true
						drawn(Drawn(canvas))
						activity.window.decorView.viewTreeObserver.removeOnPreDrawListener(this)
						return true
					}
				},
			)
		}

		fun assertGray(what: String, level: Int, color: Int) {
			assertEquals("$what is opaque", 0xff, Color.alpha(color))
			for (channel in listOf(Color.red(color), Color.green(color), Color.blue(color))) assertEquals(what, level.toFloat(), channel.toFloat(), 2f)
		}

		fun isRed(color: Int): Boolean = Color.alpha(color) == 0xff && Color.red(color) > 0xc0 && Color.blue(color) < 0x40

		fun isBlue(color: Int): Boolean = Color.alpha(color) == 0xff && Color.blue(color) > 0xc0 && Color.red(color) < 0x40

		fun isDark(color: Int): Boolean =
			Color.alpha(color) > 0xc0 && Color.red(color) < 0x60 && Color.green(color) < 0x60 && Color.blue(color) < 0x60

		fun snapshot(view: View): Bitmap {
			val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
			view.draw(Canvas(bitmap))
			return bitmap
		}

		fun <T : Any> waitFor(what: String, read: () -> T?): T {
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (true) {
				read()?.let { return it }
				check(SystemClock.uptimeMillis() < deadline) { "never saw $what" }
				SystemClock.sleep(16)
			}
		}
	}
}
