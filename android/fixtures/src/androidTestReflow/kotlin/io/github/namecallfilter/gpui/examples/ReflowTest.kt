package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ReflowTest {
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
	fun aWidthTurnedBackOnItsWayGoesBackFromWhereItIsAndTheBoxAfterItStaysNextToIt() {
		show(animations = true) { _, activity, frames ->
			narrow(activity, frames)
			val start = onMain { frames.size }
			onMain { click(activity, "Wide") }
			awaitFrame(frames) { it.width > SIZE + (WIDE - SIZE) * 0.1f }
			onMain { click(activity, "Narrow") }
			awaitFrame(frames) { it.width.isNear(SIZE) }

			val shown = onMain { frames.drop(start) }
			val turn = shown.indices.maxBy { shown[it].width }
			val out = shown.take(turn + 1)
			val back = shown.drop(turn)
			val turned = shown[turn].width
			assertTrue("no frame lays the box out as wide as it was going: $shown", turned < WIDE - 0.5f)
			assertTrue("the box widens a frame at a time: $out", out.zipWithNext().all { (a, b) -> b.width >= a.width && b.width - a.width < STEP })
			assertTrue("the box is laid out on its way out: $out", out.count { it.width.isBetween(SIZE, turned) } >= 5)
			assertTrue("the box narrows a frame at a time from where it was turned: $back", back.zipWithNext().all { (a, b) -> b.width <= a.width && a.width - b.width < STEP })
			assertTrue("the box is laid out on its way back: $back", back.count { it.width.isBetween(SIZE, turned) } >= 5)
			val margin = shown.first().margin
			assertTrue("the box after it is laid out next to it in each frame: $shown", shown.all { abs(it.margin - margin) < 1f })
		}
	}

	@Test
	fun aWidthOfAnotherUnitOrToAutoFromAFractionIsLaidOutAtOnce() {
		show(animations = true) { _, activity, frames ->
			narrow(activity, frames)
			val start = onMain { frames.size }
			onMain { click(activity, "Half") }
			awaitFrame(frames) { it.width.isNear(STAGE / 2) }
			onMain { click(activity, "Auto") }
			awaitFrame(frames) { !it.width.isNear(STAGE / 2) }
			val auto = onMain { frames.last().width }

			val shown = onMain { frames.drop(start) }
			assertTrue("the label is narrower than half the row and wider than the box: $auto", auto.isBetween(SIZE, STAGE / 2))
			assertTrue(
				"each frame lays the box out at one of the widths it is given: $shown",
				shown.all { frame -> listOf(SIZE, STAGE / 2, auto).any { frame.width.isNear(it) } },
			)
		}
	}

	@Test
	fun aWidthMovesFromAutoAndBackFromTheWidthItIsLaidOutAt() {
		show(animations = true) { _, activity, frames ->
			narrow(activity, frames)
			onMain { click(activity, "Half") }
			awaitFrame(frames) { it.width.isNear(STAGE / 2) }
			onMain { click(activity, "Auto") }
			awaitFrame(frames) { !it.width.isNear(STAGE / 2) }
			val auto = onMain { frames.last().width }
			val start = onMain { frames.size }
			onMain { click(activity, "Wide") }
			awaitFrame(frames) { it.width.isNear(WIDE) }
			val clicked = onMain { frames.size }
			val placed = ArrayList<Float>()
			onMain {
				val density = activity.resources.displayMetrics.density
				element(activity, "Widened").addOnLayoutChangeListener { view, _, _, _, _, _, _, _, _ -> placed.add(view.width / density) }
				click(activity, "Auto")
			}
			awaitFrame(frames) { it.width.isNear(auto) }

			val widening = onMain { frames.subList(start, clicked).toList() }
			val narrowing = onMain { frames.drop(clicked) }
			val placedNarrowing = onMain { placed.toList() }
			assertTrue("the box is placed narrower each time on its way to its label's width: $placedNarrowing", placedNarrowing.zipWithNext().all { (a, b) -> b <= a })
			assertTrue("the box widens a frame at a time from its label's width: $widening", widening.zipWithNext().all { (a, b) -> b.width >= a.width && b.width - a.width < STEP })
			assertTrue("the box is laid out on its way from its label's width: $widening", widening.count { it.width.isBetween(auto, WIDE) } >= 5)
			assertTrue("the box narrows a frame at a time to its label's width: $narrowing", narrowing.zipWithNext().all { (a, b) -> b.width <= a.width && a.width - b.width < STEP })
			assertTrue("the box is laid out on its way to its label's width: $narrowing", narrowing.count { it.width.isBetween(auto, WIDE) } >= 5)
			assertTrue("no frame lays the box out narrower than its label: $narrowing", narrowing.all { it.width > auto - 0.5f })
		}
	}

	@Test
	fun aBoxFoldsToNoHeightAndUnfoldsToTheHeightOfWhatIsInIt() {
		show(animations = true) { _, activity, frames ->
			unfold(activity, frames)
			val start = onMain { frames.size }
			onMain { click(activity, "Fold") }
			awaitFrame(frames) { it.folded == 0f }
			val clicked = onMain { frames.size }
			onMain { click(activity, "Fold") }
			awaitFrame(frames) { it.folded.isNear(UNFOLDED) }

			val folding = onMain { frames.subList(start, clicked).toList() }
			val unfolding = onMain { frames.drop(clicked) }
			assertTrue("the box folds a frame at a time: $folding", folding.zipWithNext().all { (a, b) -> b.folded <= a.folded && a.folded - b.folded < STEP })
			assertTrue("the box is laid out on its way to no height: $folding", folding.count { it.folded.isBetween(0f, UNFOLDED) } >= 5)
			assertTrue("the box unfolds a frame at a time from no height: $unfolding", unfolding.zipWithNext().all { (a, b) -> b.folded >= a.folded && b.folded - a.folded < STEP })
			assertTrue("the box is laid out on its way to the height of what is in it: $unfolding", unfolding.count { it.folded.isBetween(0f, UNFOLDED) } >= 5)
		}
	}

	@Test
	fun anUnfoldedBoxIsAsTallAsWhatIsInItAgain() {
		show(animations = true) { _, activity, frames ->
			fold(activity, frames)
			onMain { click(activity, "Fold") }
			awaitFrame(frames) { it.folded.isNear(UNFOLDED) }
			val start = onMain { frames.size }
			onMain { click(activity, "More") }
			try {
				awaitFrame(frames) { it.folded.isNear(UNFOLDED + SIZE) }
			} finally {
				onMain { click(activity, "More") }
			}
			awaitFrame(frames) { it.folded.isNear(UNFOLDED) }

			val shown = onMain { frames.drop(start) }
			assertTrue("each frame lays the box out as tall as what is in it: $shown", shown.all { it.folded.isNear(UNFOLDED) || it.folded.isNear(UNFOLDED + SIZE) })
		}
	}

	@Test
	fun aBoxFoldedAsItUnfoldsGoesBackFromWhereItIs() {
		show(animations = true) { _, activity, frames ->
			fold(activity, frames)
			val start = onMain { frames.size }
			onMain { click(activity, "Fold") }
			awaitFrame(frames) { it.folded > UNFOLDED * 0.1f }
			onMain { click(activity, "Fold") }
			awaitFrame(frames) { it.folded == 0f }

			val shown = onMain { frames.drop(start) }
			val turn = shown.indices.maxBy { shown[it].folded }
			val turned = shown[turn].folded
			assertTrue("no frame lays the box out as tall as it was going: $shown", turned < UNFOLDED - 0.5f)
			assertTrue("the box unfolds from no height: ${shown.take(turn + 1)}", shown.take(turn + 1).zipWithNext().all { (a, b) -> b.folded >= a.folded })
			val back = shown.drop(turn)
			assertTrue("the box folds a frame at a time from where it was turned: $back", back.zipWithNext().all { (a, b) -> b.folded <= a.folded && a.folded - b.folded < STEP })
			assertTrue("the box is laid out on its way back: $back", back.count { it.folded.isBetween(0f, turned) } >= 5)
		}
	}

	@Test
	fun aPaddingTakenAwayOnItsWayMovesBackFromWhereItIs() {
		show(animations = true) { _, activity, frames ->
			unpad(activity, frames)
			val start = onMain { frames.size }
			onMain { click(activity, "Pad") }
			awaitFrame(frames) { it.padding > PADDING * 0.1f }
			val clicked = onMain { frames.size }
			onMain { click(activity, "Pad") }
			awaitFrame(frames) { it.padding == 0f }

			val padding = onMain { frames.subList(start, clicked).toList() }
			assertTrue("the padding grows from 0: $padding", padding.all { it.padding < PADDING / 2 })
			val unpadding = onMain { frames.drop(clicked) }
			val peak = unpadding.maxOf { it.padding }
			assertTrue("the padding goes back from where it was: $unpadding", peak < PADDING / 2)
			val back = unpadding.dropWhile { it.padding < peak }
			assertTrue(
				"the padding goes back to 0 on each frame from where it was: $back",
				back.zipWithNext().all { (a, b) -> b.padding <= a.padding } && back.count { it.padding.isBetween(0f, peak) } >= 5,
			)
		}
	}

	@Test
	fun withAnimationsTurnedOffAWidthIsLaidOutAtOnceAndTheAppIsToldOfIt() {
		show(animations = false) { scenario, activity, frames ->
			narrow(activity, frames)
			val start = onMain { frames.size }
			onMain { click(activity, "Wide") }
			awaitFrame(frames) { it.width.isNear(WIDE) }
			texts(scenario) { texts -> texts.any { it.text == "Width: ${WIDE.toInt()}.0" } }

			val shown = onMain { frames.drop(start) }
			assertTrue("each frame lays the box out as wide as it was or as it is now: $shown", shown.all { it.width.isNear(SIZE) || it.width.isNear(WIDE) })
		}
	}

	@Test
	fun aPressedBoxMovesItsPaddingToHowItIsPressedAndBack() {
		show(animations = true) { scenario, activity, frames ->
			unpad(activity, frames)
			val box = texts(scenario) { true }.first { it.text == "Padded" }
			val start = onMain { frames.size }
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitFrame(frames) { it.padding.isNear(PRESSED_PADDING) && it.top.isNear(PRESSED_TOP) }
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}
			awaitFrame(frames) { it.padding == 0f && it.top == 0f }

			val shown = onMain { frames.drop(start) }
			val pressed = shown.indexOfFirst { it.padding.isNear(PRESSED_PADDING) }
			assertTrue("the box is padded more on each frame while it is pressed: ${shown.take(pressed + 1)}", shown.take(pressed + 1).count { it.padding.isBetween(0f, PRESSED_PADDING) } >= 5)
			assertTrue("the box is padded less on each frame once it is let go: ${shown.drop(pressed)}", shown.drop(pressed).count { it.padding.isBetween(0f, PRESSED_PADDING) } >= 5)
			assertTrue("the box's top is padded more on each frame while it is pressed: ${shown.take(pressed + 1)}", shown.take(pressed + 1).count { it.top.isBetween(0f, PRESSED_TOP) } >= 5)
			assertTrue("the box's top is padded less on each frame once it is let go: ${shown.drop(pressed)}", shown.drop(pressed).count { it.top.isBetween(0f, PRESSED_TOP) } >= 5)
		}
	}

	@Test
	fun aBoxInAListsRowAndOneInAnOverlayAreLaidOutOnTheirWay() {
		show(animations = true) { _, activity, frames ->
			val grown = onMain { frames.last().rowBox.isNear(WIDE) }
			val (from, to) = if (grown) WIDE to SIZE else SIZE to WIDE
			val start = onMain { frames.size }
			onMain { click(activity, "Grow") }
			awaitFrame(frames) { it.rowBox.isNear(to) && it.overlayBox.isNear(to) }

			val shown = onMain { frames.drop(start) }
			assertTrue("the row's box is laid out on its way: $shown", shown.count { it.rowBox.isBetween(from, to) } >= 5)
			assertTrue("the overlay's box is laid out on its way: $shown", shown.count { it.overlayBox.isBetween(from, to) } >= 5)
		}
	}

	@Test
	fun aSpringMovesAMarginPast0AndAGapNoFurtherThan0() {
		show(animations = true) { _, activity, frames ->
			if (onMain { !frames.last().margin.isNear(MARGIN) }) {
				onMain { click(activity, "Shift") }
				awaitFrame(frames) { abs(it.margin - MARGIN) < 0.1f && abs(it.gap - MARGIN) < 0.1f }
			}
			val start = onMain { frames.size }
			onMain { click(activity, "Shift") }
			awaitFrame(frames) { it.margin < -0.5f }
			awaitFrame(frames) { abs(it.margin) < 0.1f && abs(it.gap) < 0.1f }

			val shown = onMain { frames.drop(start) }
			assertTrue("the box after the first one overlaps it on the way: $shown", shown.any { it.margin < -0.5f })
			assertTrue(
				"the gap, on the same spring, moves to 0 and no further: $shown",
				shown.count { it.gap.isBetween(0f, MARGIN) } >= 5 && shown.all { it.gap > -0.5f },
			)
		}
	}

	@Test
	fun aHeldBoxThatNoLongerLooksPressedMovesFromHowItDidToItsOwnPadding() {
		show(animations = true) { scenario, activity, frames ->
			unpad(activity, frames)
			val box = texts(scenario) { true }.first { it.text == "Padded" }
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitFrame(frames) { it.padding.isNear(PRESSED_PADDING) }
				val start = onMain { frames.size }
				onMain { click(activity, "Pad") }
				awaitFrame(frames) { it.padding.isNear(PADDING) }

				val shown = onMain { frames.drop(start) }
				assertTrue(
					"the padding moves from the pressed one to the box's own: $shown",
					shown.all { it.padding > PRESSED_PADDING - 0.5f } && shown.count { it.padding.isBetween(PRESSED_PADDING, PADDING) } >= 5,
				)
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}
		}
	}

	@Test
	fun withAnimationsTurnedOffAHeldBoxThatNoLongerLooksPressedIsLaidOutWithItsOwnPaddingAtOnce() {
		show(animations = false) { scenario, activity, frames ->
			unpad(activity, frames)
			val box = texts(scenario) { true }.first { it.text == "Padded" }
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitFrame(frames) { it.padding.isNear(PRESSED_PADDING) && it.top.isNear(PRESSED_TOP) }
				val start = onMain { frames.size }
				onMain { click(activity, "Pad") }
				awaitFrame(frames) { it.padding.isNear(PADDING) && it.top == 0f }

				val shown = onMain { frames.drop(start) }
				assertTrue(
					"each frame lays the box out with the pressed padding or its own: $shown",
					shown.all { it.padding.isNear(PRESSED_PADDING) || it.padding.isNear(PADDING) },
				)
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}
		}
	}

	private data class Shown(
		val width: Float,
		val margin: Float,
		val padding: Float,
		val top: Float,
		val gap: Float,
		val rowBox: Float,
		val folded: Float,
		val overlayBox: Float,
	)

	private fun show(animations: Boolean, check: (ActivityScenario<GpuiActivity>, GpuiActivity, MutableList<Shown>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> LABELS.all { label -> texts.any { it.text == label } } }
			animations(scenario, animations)
			val frames = ArrayList<Shown>()
			val activity = onActivity(scenario) { it }
			onMain {
				val content = activity.findViewById<View>(android.R.id.content)
				val density = content.resources.displayMetrics.density
				content.viewTreeObserver.addOnPreDrawListener {
					val widened = element(activity, "Widened")
					val after = element(activity, "After")
					val padded = element(activity, "Padded")
					val label = textNode(activity, "Padded")
					frames.add(
						Shown(
							width = widened.width / density,
							margin = (after.left - widened.right) / density,
							padding = label.left / density,
							top = label.top / density,
							gap = (box(activity, "Gap end").left - padded.right) / density,
							rowBox = (elementOrNull(activity, "Row box")?.height ?: 0) / density,
							folded = parentBox(activity, box(activity, "Fold row")).height / density,
							overlayBox = (elementOrNull(activity, "Overlay box")?.width ?: 0) / density,
						),
					)
					true
				}
				content.invalidate()
			}
			awaitFrame(frames) { true }
			check(scenario, activity, frames)
		}
	}

	private fun narrow(activity: GpuiActivity, frames: List<Shown>) {
		if (onMain { frames.last().width.isNear(SIZE) }) return
		onMain { click(activity, "Narrow") }
		awaitFrame(frames) { it.width.isNear(SIZE) }
	}

	private fun unpad(activity: GpuiActivity, frames: List<Shown>) {
		if (onMain { frames.last().padding == 0f }) return
		onMain { click(activity, "Pad") }
		awaitFrame(frames) { it.padding == 0f }
	}

	private fun unfold(activity: GpuiActivity, frames: List<Shown>) {
		if (onMain { frames.last().folded.isNear(UNFOLDED) }) return
		onMain { click(activity, "Fold") }
		awaitFrame(frames) { it.folded.isNear(UNFOLDED) }
	}

	private fun fold(activity: GpuiActivity, frames: List<Shown>) {
		if (onMain { frames.last().folded == 0f }) return
		onMain { click(activity, "Fold") }
		awaitFrame(frames) { it.folded == 0f }
	}

	private fun awaitFrame(frames: List<Shown>, shows: (Shown) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!onMain { frames.lastOrNull()?.let(shows) == true }) {
			check(SystemClock.uptimeMillis() < deadline) { "no frame showed it: ${onMain { frames.takeLast(5) }}" }
			SystemClock.sleep(16)
		}
	}

	// Skips onActivity()'s idle wait while layout transitions run every frame.
	private fun <T> onMain(read: () -> T): T {
		var result: T? = null
		InstrumentationRegistry.getInstrumentation().runOnMainSync { result = read() }
		@Suppress("UNCHECKED_CAST")
		return result as T
	}

	private fun Float.isNear(other: Float): Boolean = abs(this - other) < 0.5f

	private fun Float.isBetween(a: Float, b: Float): Boolean = this > minOf(a, b) + 0.5f && this < maxOf(a, b) - 0.5f

	private companion object {
		val LABELS = listOf("Widened", "After", "Padded", "Gap end", "Row box", "Overlay box", "Narrow", "Fold", "More", "Many")

		const val SIZE = 40f
		const val WIDE = 200f

		const val STAGE = 300f

		const val UNFOLDED = 3 * SIZE

		const val MARGIN = 40f

		const val PADDING = STAGE / 10
		const val PRESSED_PADDING = STAGE / 20

		const val PRESSED_TOP = 12f

		const val STEP = 50f
	}
}
