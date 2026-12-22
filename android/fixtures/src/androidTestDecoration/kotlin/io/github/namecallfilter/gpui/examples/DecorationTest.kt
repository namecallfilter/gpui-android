package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.graphics.Rect
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.roundToInt

@RunWith(AndroidJUnit4::class)
class DecorationTest {
	@Test
	fun theScreensShadowIsDrawnInTheWindowBesideIt() {
		show { scenario ->
			// The screen is as wide as what is in it, which can reach past the right of a narrow window.
			val height = onActivity(scenario) { activity ->
				val screen = screen(activity)
				(screen.height / screen.resources.displayMetrics.density).toInt()
			}
			awaitShown(scenario, BLUE, -3, height / 2, view = ::screen)
		}
	}

	@Test
	fun aBorderIsDrawnInsideTheRoundedCornersOfItsBox() {
		show { scenario ->
			awaitShownNode(scenario, WHITE, 0, 0) { box(it, "Border") }
			awaitShownNode(scenario, BLUE, 50, 1) { box(it, "Border") }
			awaitShownNode(scenario, BLUE, 98, 30) { box(it, "Border") }
			awaitShownNode(scenario, BLUE, 50, 58) { box(it, "Border") }
			awaitShownNode(scenario, BLUE, 1, 30) { box(it, "Border") }
			awaitShownNode(scenario, GRAY, 50, 50) { box(it, "Border") }
			// Inside the border, a corner is rounded by its radius less the border's width.
			awaitShownNode(scenario, GRAY, 88, 48) { box(it, "Border") }
		}
	}

	@Test
	fun aBorderIsDrawnOverWhatReachesUnderIt() {
		show { scenario ->
			awaitShownNode(scenario, RED, 2, 30) { box(it, "Over") }
			awaitShownNode(scenario, RED, 50, 38) { box(it, "Over") }
			awaitShownNode(scenario, GREEN, 50, 30) { box(it, "Over") }
		}
	}

	@Test
	fun aBorderAroundAViewComesAndGoesWithTheRenderThatSetsIt() {
		show { scenario ->
			fun click() = onActivity(scenario) { click(it, "Outline") }
			val outline = { activity: GpuiActivity -> parentBox(activity, box(activity, "Outline")) }
			awaitShownNode(scenario, WHITE, 20, 1, node = outline)

			click()
			awaitShownNode(scenario, BLUE, 20, 1, node = outline)

			click()
			awaitShownNode(scenario, WHITE, 20, 1, node = outline)
		}
	}

	@Test
	fun aPatternRepeatsItsStripesOrSquaresFromTheTopLeftOfItsBox() {
		show { scenario ->
			// The stripes are 8 dp wide along the box and 8 dp apart, with their middles where x + y is a multiple of 16.
			awaitShownNode(scenario, BLUE, 15, 16) { box(it, "Slash") }
			awaitShownNode(scenario, BLUE, 27, 4) { box(it, "Slash") }
			awaitShownNode(scenario, WHITE, 11, 12) { box(it, "Slash") }
			awaitShownNode(scenario, WHITE, 19, 20) { box(it, "Slash") }
			awaitShownNode(scenario, WHITE, 5, 5) { box(it, "Checker") }
			awaitShownNode(scenario, RED, 15, 5) { box(it, "Checker") }
			awaitShownNode(scenario, RED, 5, 15) { box(it, "Checker") }
			awaitShownNode(scenario, WHITE, 15, 15) { box(it, "Checker") }
			// The bottom left corner is round, in a square with a color.
			awaitShownNode(scenario, RED, 3, 33) { box(it, "Checker") }
			awaitShownNode(scenario, WHITE, 0, 39) { box(it, "Checker") }
		}
	}

	@Test
	fun aDashedBorderHasDashesTwiceAsLongAsItIsWideAlongEachEdgeOrAroundRoundCorners() {
		show { scenario ->
			// Three dashes of 8 dp fit along each edge of 40 dp, with gaps of 8 dp, for a border 4 dp wide.
			for (along in listOf(1, 19, 38)) {
				awaitShownNode(scenario, BLUE, along, 1) { box(it, "Dashed") }
				awaitShownNode(scenario, BLUE, 38, along) { box(it, "Dashed") }
				awaitShownNode(scenario, BLUE, along, 38) { box(it, "Dashed") }
				awaitShownNode(scenario, BLUE, 1, along) { box(it, "Dashed") }
			}
			for (along in listOf(12, 27)) {
				awaitShownNode(scenario, WHITE, along, 1) { box(it, "Dashed") }
				awaitShownNode(scenario, WHITE, 38, along) { box(it, "Dashed") }
			}
			// Ten dashes, each of 23° with a gap of 13° after it, go clockwise round the circle from its top.
			awaitShownNode(scenario, BLUE, 23, 2) { box(it, "Dashed round") }
			awaitShownNode(scenario, WHITE, 28, 4) { box(it, "Dashed round") }
			awaitShownNode(scenario, BLUE, 37, 19) { box(it, "Dashed round") }
			awaitShownNode(scenario, BLUE, 11, 4) { box(it, "Dashed round") }
			awaitShownNode(scenario, WHITE, 7, 6) { box(it, "Dashed round") }
		}
	}

	@Test
	fun anInsetShadowIsAroundItsBoxInTheElementAndIsCutToTheCornersOfTheElement() {
		show { scenario ->
			// The shadow's box is 8 dp lower, so the shadow is what is above it.
			awaitShownNode(scenario, Color.BLACK, 20, 4) { box(it, "Inset") }
			awaitShownNode(scenario, Color.WHITE, 20, 11) { box(it, "Inset") }
			awaitShownNode(scenario, Color.WHITE, 1, 20) { box(it, "Inset") }
			awaitShownNode(scenario, Color.WHITE, 20, 42) { box(it, "Inset") }
			// The shadow's box is 4 dp smaller on each side, and as much less round.
			awaitShownNode(scenario, Color.BLACK, 1, 20) { box(it, "Inset round") }
			awaitShownNode(scenario, Color.BLACK, 20, 37) { box(it, "Inset round") }
			awaitShownNode(scenario, Color.WHITE, 6, 20) { box(it, "Inset round") }
			awaitShownNode(scenario, Color.BLACK, 5, 5) { box(it, "Inset round") }
			awaitShownNode(scenario, Color.WHITE, 1, 1) { box(it, "Inset round") }
			// A blurred shadow is about half as dark at the edge, and fades from there.
			awaitGray(scenario, 145..185, 1, 20) { box(it, "Inset blurred") }
			awaitShownNode(scenario, Color.WHITE, 20, 20, tolerance = 2) { box(it, "Inset blurred") }
		}
	}

	@Test
	fun aGapInABorderTakesItsEdgeAndTheArcOfACornerItReachesButNotTheOtherEdge() {
		show { scenario ->
			awaitShownNode(scenario, WHITE, 38, 16) { box(it, "Right gap") }
			awaitShownNode(scenario, BLUE, 38, 28) { box(it, "Right gap") }
			awaitShownNode(scenario, BLUE, 1, 16) { box(it, "Right gap") }
			awaitShownNode(scenario, WHITE, 28, 46) { box(it, "Bottom gap") }
			awaitShownNode(scenario, WHITE, 38, 41) { box(it, "Bottom gap") }
			awaitShownNode(scenario, BLUE, 38, 39) { box(it, "Bottom gap") }
			awaitShownNode(scenario, BLUE, 10, 46) { box(it, "Bottom gap") }
			awaitShownNode(scenario, WHITE, 1, 14) { box(it, "Left gap") }
			awaitShownNode(scenario, WHITE, 1, 6) { box(it, "Left gap") }
			awaitShownNode(scenario, BLUE, 8, 1) { box(it, "Left gap") }
			awaitShownNode(scenario, BLUE, 1, 24) { box(it, "Left gap") }
		}
	}

	@Test
	fun aGapThatSlidesAlongItsEdgeIsDrawnWhereItNowIs() {
		show { scenario ->
			// The app keeps the gap where the last activity left it. The box alone draws nothing in a gap.
			onActivity(scenario) {
				if (Drawn(box(it, "Right gap")).at(38, 28) == Color.TRANSPARENT) click(it, "Right gap")
			}
			awaitShownNode(scenario, BLUE, 38, 28) { box(it, "Right gap") }

			onActivity(scenario) { click(it, "Right gap") }
			awaitShownNode(scenario, WHITE, 38, 28) { box(it, "Right gap") }
			awaitShownNode(scenario, BLUE, 38, 12) { box(it, "Right gap") }

			onActivity(scenario) { click(it, "Right gap") }
			awaitShownNode(scenario, WHITE, 38, 12) { box(it, "Right gap") }
			awaitShownNode(scenario, BLUE, 38, 28) { box(it, "Right gap") }
		}
	}

	@Test
	fun roundedCornersCutWhatIsInTheirBox() {
		show { scenario ->
			awaitShownNode(scenario, WHITE, 2, 2) { box(it, "Round") }
			awaitShownNode(scenario, WHITE, 77, 2) { box(it, "Round") }
			awaitShownNode(scenario, WHITE, 77, 77) { box(it, "Round") }
			awaitShownNode(scenario, WHITE, 2, 77) { box(it, "Round") }
			awaitShownNode(scenario, GREEN, 40, 60) { box(it, "Round") }
			awaitShownNode(scenario, WHITE, 3, 3) { box(it, "Corner") }
			// A corner is rounded by no more than half of the shorter side of its box.
			awaitShownNode(scenario, GREEN, 14, 14) { box(it, "Corner") }
			awaitShownNode(scenario, GREEN, 77, 3) { box(it, "Corner") }
			awaitShownNode(scenario, GREEN, 3, 77) { box(it, "Corner") }
		}
	}

	@Test
	fun aShadowIsTheBoxMovedAndGrownUnderIt() {
		show { scenario ->
			awaitShownNode(scenario, Color.BLACK, 20, 45) { box(it, "Sharp") }
			awaitShownNode(scenario, GRAY, 20, 50) { box(it, "Sharp") }
			awaitShownNode(scenario, GRAY, 45, 20) { box(it, "Sharp") }
			awaitShownNode(scenario, Color.BLACK, -2, 20) { box(it, "Spread") }
			awaitShownNode(scenario, Color.BLACK, 20, 42) { box(it, "Spread") }
			awaitShownNode(scenario, GRAY, -6, 20) { box(it, "Spread") }
		}
	}

	/**
	 * The middles of the second and the sixth dp past the left edge of a shadow blurred with a standard deviation of
	 * 4 dp may be any gray, out of [GRAY]'s 221, from what API 29 draws there to what API 37 draws, and a few levels
	 * past them. API 37 blurs the edge by a Gaussian, and API 29 draws the same blur about half a pixel further out.
	 * At density 2.625 the pixels read are a little off the middles. Wrong standard deviations fall outside the
	 * ranges: the narrowest at both dp, and the others at the sixth.
	 *
	 * | Blur                                                          | Density 1 | Density 2.625 |
	 * |---------------------------------------------------------------|-----------|---------------|
	 * | API 37                                                        | 143, 202  | 140, 203      |
	 * | API 29                                                        | 130, 195  | not measured  |
	 * | Taken as Android's radius: 2.81 dp at density 1, 2.5 at 2.625 | 156, 215  | 156, 218      |
	 * | 3.5 dp                                                        | 147, 208  | 143, 208      |
	 * | 5 dp                                                          | 137, 191  | 134, 191      |
	 */
	@Test
	fun aBlurredShadowFadesOverThreeOfItsStandardDeviations() {
		show { scenario ->
			awaitGray(scenario, 127..146, -2, 20) { box(it, "Blurred") }
			awaitGray(scenario, 193..206, -6, 20) { box(it, "Blurred") }
			awaitShownNode(scenario, GRAY, -14, 20, tolerance = 2) { box(it, "Blurred") }
		}
	}

	@Test
	fun aShadowIsDrawnUnderABoxWithNothingElse() {
		show { scenario ->
			awaitShownNode(scenario, Color.BLACK, 20, 45) { box(it, "Bare") }
		}
	}

	@Test
	fun aShadowThatTheAppTakesAwayAndGivesBackGoesAndComesBack() {
		show { scenario ->
			// The button is outside the gray area: a new label in the area would lay it out, which
			// draws it again whether or not the shadow's change does.
			if (texts(scenario) { true }.any { it.text == "Raise" }) toggle(scenario, "Raise", "Lower")
			awaitShownNode(scenario, Color.BLACK, 20, 45) { box(it, "Raised") }

			toggle(scenario, "Lower", "Raise")
			awaitShownNode(scenario, GRAY, 20, 45) { box(it, "Raised") }

			toggle(scenario, "Raise", "Lower")
			awaitShownNode(scenario, Color.BLACK, 20, 45) { box(it, "Raised") }
		}
	}

	@Test
	fun aShadowIsDrawnPastWhereItsBoxsParentEnds() {
		show { scenario ->
			// The box is 30 dp tall, and its parent ends 40 dp below its top and the shadow 50 dp below it.
			awaitShownNode(scenario, Color.BLACK, 20, 35) { box(it, "Past") }
			awaitShownNode(scenario, Color.BLACK, 20, 45) { box(it, "Past") }
			awaitShownNode(scenario, WHITE, 20, 53) { box(it, "Past") }
		}
	}

	@Test
	fun aShadowPastTheEndOfWhatScrollsItIsCutWhereItsScrollingBoxEnds() {
		show { scenario ->
			awaitShownNode(scenario, Color.BLACK, 20, 45) { box(it, "Scrolled") }
			awaitShownNode(scenario, GRAY, 20, 50) { box(it, "Scrolled") }
		}
	}

	@Test
	fun aViewInABoxThatScrollsButHasNothingToScrollKeepsATouchThatMovesUpAndDown() {
		show { scenario ->
			val actions = mutableListOf<Int>()
			// The box takes the touch, as a view that a finger presses or drags does.
			scenario.onActivity { activity -> element(activity, "Scrolled").setOnTouchListener { _, event -> actions += event.actionMasked; true } }
			val text = texts(scenario) { true }.single { it.text == "Scrolled" }
			val slop = onActivity(scenario) { ViewConfiguration.get(it).scaledTouchSlop }
			val moved = text.copy(bounds = Rect(text.bounds).apply { offset(0, 2 * slop) })
			val down = SystemClock.uptimeMillis()
			touch(text, MotionEvent.ACTION_DOWN, down)
			touch(moved, MotionEvent.ACTION_MOVE, down)
			touch(moved, MotionEvent.ACTION_UP, down)
			assertEquals(
				listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_MOVE, MotionEvent.ACTION_UP),
				onActivity(scenario) { actions.toList() },
			)
		}
	}

	@Test
	fun aBorderStaysOnItsBoxWhileTheBoxScrollsWhatIsInIt() {
		show { scenario ->
			val scrolled = onActivity(scenario) { activity ->
				val scrolling = bordered(activity)
				scrolling.scrollTo(0, (20 * activity.resources.displayMetrics.density).roundToInt())
				scrolling.scrollY
			}
			assertTrue("the box scrolled $scrolled pixels", scrolled > 0)
			// The green band at the top of what the box scrolls leaves this dp once the scroll is shown.
			awaitShown(scenario, GRAY, 150, 10, view = ::bordered)
			awaitShown(scenario, BLUE, 150, 1, view = ::bordered)
			awaitShown(scenario, BLUE, 150, 58, view = ::bordered)
		}
	}

	@Test
	fun aListRowTakesUpItsMarginAndCastsItsShadowIntoIt() {
		show { scenario ->
			val next = onActivity(scenario) { Frame(box(it, "Next row").host) }
			assertTrue("the next row's frame in the list is $next", next.isDp(0, 52, 300, 52))
			awaitShownNode(scenario, Color.BLACK, 20, 45) { box(it, "Top row") }
			awaitShownNode(scenario, GRAY, 20, 50) { box(it, "Top row") }
		}
	}

	@Test
	fun aListsRowsTurnBlueWhileAKeyboardFocusesTheList() {
		show { scenario ->
			leaveTouchMode(scenario)
			try {
				scenario.onActivity { activity ->
					val list = box(activity, "Top row").host.parent as View
					assertTrue("the list takes focus", list.requestFocus())
				}
				awaitShownNode(scenario, BLUE, 290, 20) { box(it, "Top row") }
			} finally {
				// Out of touch mode, the next test's window would focus its first view that takes focus and draw
				// Android's highlight over it.
				InstrumentationRegistry.getInstrumentation().setInTouchMode(true)
			}
		}
	}

	@Test
	fun aFadedBoxIsDrawnWithItsShadowAtHalfAndAClickShowsThemWhole() {
		show { scenario ->
			val faded = texts(scenario) { true }.any { it.text == "Faded" }
			if (!faded) toggle(scenario, "Solid", "Faded")
			awaitShownNode(scenario, HALF, 20, 30, ANTIALIASED) { box(it, "Faded") }
			awaitShownNode(scenario, HALF, 20, 64, ANTIALIASED) { box(it, "Faded") }

			toggle(scenario, "Faded", "Solid")
			awaitShownNode(scenario, Color.BLACK, 20, 30) { box(it, "Solid") }
			awaitShownNode(scenario, Color.BLACK, 20, 64) { box(it, "Solid") }

			if (faded) toggle(scenario, "Solid", "Faded")
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { it.size == BOXES }
			check(scenario)
		}
	}

	private fun toggle(scenario: ActivityScenario<GpuiActivity>, label: String, other: String) {
		onActivity(scenario) { click(it, label) }
		texts(scenario) { texts -> texts.any { it.text == other } }
	}

	private fun screen(activity: GpuiActivity): View = box(activity, "Border").host

	private fun bordered(activity: GpuiActivity): View = element(activity, "Bordered").parent as View

	private fun awaitGray(scenario: ActivityScenario<GpuiActivity>, levels: IntRange, x: Int, y: Int, node: (GpuiActivity) -> GpuiView.FlatInspection) =
		awaitScreenNode(scenario, x, y, "a gray of $levels, #${levels.first.toString(16)} to #${levels.last.toString(16)},", node) { shown ->
			(0 until 24 step 8).all { (shown shr it and 0xff) in levels }
		}

	private companion object {
		const val BOXES = 27

		const val ANTIALIASED = 2

		val WHITE = Color.WHITE
		val GRAY = 0xffdddddd.toInt()
		val BLUE = 0xff3b6ea5.toInt()
		val RED = 0xffc03030.toInt()
		val GREEN = 0xff30a050.toInt()

		val HALF = 0xff6e6e6e.toInt()
	}
}
