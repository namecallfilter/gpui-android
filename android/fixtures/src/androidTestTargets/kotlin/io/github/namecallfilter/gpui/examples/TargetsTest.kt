package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class TargetsTest {
	@Test
	fun aTouchInTheBoxAroundASmallBoxPressesAndClicksItWhereWhatIsInItIsTold() {
		show { scenario ->
			val small = bounds(scenario, "Small")
			val before = count(scenario, "Small")
			val down = SystemClock.uptimeMillis()
			// Further out than Android's touch slop, which a touch that moves out of a view's own bounds stays pressed in.
			touchAt(small.centerX(), small.top - dp(scenario, 10), MotionEvent.ACTION_DOWN, down)
			touchAt(small.centerX(), small.top - dp(scenario, 11), MotionEvent.ACTION_MOVE, down)
			assertTrue("the box is pressed, and shows its ripple", onActivity(scenario) { box(it, "Small").isPressed })
			touchAt(small.centerX(), small.top - dp(scenario, 11), MotionEvent.ACTION_UP, down)
			texts(scenario) { texts -> texts.any { it.text == "Small: ${before + 1}" } }
			// The element in the box is told of the pointer, at the nearest point of the box's bounds.
			texts(scenario) { texts -> texts.any { it.text == "Pressed: Inside" } }
		}
	}

	@Test
	fun aTouchPastTheBoxIsNotTheSmallBoxs() {
		show { scenario ->
			val small = bounds(scenario, "Small")
			// Past the box above, and past it to the left, by 2 dp.
			only(scenario, "Small", 1) {
				tapAt(small.centerX(), small.top - dp(scenario, 14))
				tapAt(small.left - dp(scenario, 14), small.centerY())
				tapAt(small.centerX(), small.top - dp(scenario, 6))
			}
		}
	}

	@Test
	fun aTouchPastTheBoxOfABoxWithRoomAroundItIsNotTheBoxs() {
		show { scenario ->
			// Small's parent ends where its box does, so only a box in a wider parent shows where the box ends.
			val right = bounds(scenario, "Right")
			only(scenario, "Right", 1) {
				tapAt(right.right + dp(scenario, 14), right.centerY())
				tapAt(right.right + dp(scenario, 10), right.centerY())
			}
		}
	}

	@Test
	fun aTouchThatStraysPastTheBoxUnpressesTheBoxAndClicksNothing() {
		show { scenario ->
			val right = bounds(scenario, "Right")
			val before = BOXES.associateWith { count(scenario, it) }
			val down = SystemClock.uptimeMillis()
			touchAt(right.right + dp(scenario, 6), right.centerY(), MotionEvent.ACTION_DOWN, down)
			touchAt(right.right + dp(scenario, 7), right.centerY(), MotionEvent.ACTION_MOVE, down)
			assertTrue("the touch in the box presses it", onActivity(scenario) { box(it, "Right").isPressed })
			touchAt(right.right + dp(scenario, 40), right.centerY(), MotionEvent.ACTION_MOVE, down)
			assertFalse("the touch past the box and the slop unpresses it", onActivity(scenario) { box(it, "Right").isPressed })
			touchAt(right.right + dp(scenario, 40), right.centerY(), MotionEvent.ACTION_UP, down)
			// What the touch clicked has been told of by then.
			SystemClock.sleep(500)
			assertEquals(before, BOXES.associateWith { count(scenario, it) })
		}
	}

	@Test
	fun aBoxWithAHitSlopTakesTouchesAsFarPastEachSideAsItReaches() {
		show { scenario ->
			val slop = bounds(scenario, "Slop")
			// The slop reaches 32 dp past the box's right side, and not past the others.
			only(scenario, "Slop", 1) {
				tapAt(slop.right + dp(scenario, 28), slop.centerY())
				tapAt(slop.right + dp(scenario, 36), slop.centerY())
				tapAt(slop.left - dp(scenario, 4), slop.centerY())
				tapAt(slop.centerX(), slop.bottom + dp(scenario, 4))
			}
		}
	}

	@Test
	fun aBoxThatGainsItsBoxTakesTouchesInIt() {
		show { scenario ->
			val late = bounds(scenario, "Late")
			only(scenario, "Late", 1) {
				tapAt(late.right + dp(scenario, 10), late.centerY())
				tapAt(late.centerX(), late.centerY())
			}
			onActivity(scenario) { click(it, "Give Late a box") }
			texts(scenario) { texts -> texts.any { it.text == "Late has a box" } }
			only(scenario, "Late", 1) { tapAt(late.right + dp(scenario, 10), late.centerY()) }
		}
	}

	@Test
	fun whereTheBoxesOfTwoBoxesOverlapTheNearerBoxTakesTheTouch() {
		show { scenario ->
			val left = bounds(scenario, "Left")
			val right = bounds(scenario, "Right")
			only(scenario, "Left", 1) { tapAt(left.right + dp(scenario, 2), left.centerY()) }
			only(scenario, "Right", 1) { tapAt(right.left - dp(scenario, 2), right.centerY()) }
		}
	}

	@Test
	fun aSiblingOverTheBoxKeepsTheTouchesOnItThoughItOnlyPlacesAnother() {
		show { scenario ->
			val covered = bounds(scenario, "Covered")
			// The bar, with its gray square at its left, covers the top 8 of the 12 dp of the box above the box.
			only(scenario, "Covered", 1) {
				tapAt(covered.centerX(), covered.top - dp(scenario, 8))
				tapAt(covered.centerX(), covered.top - dp(scenario, 2))
			}
		}
	}

	@Test
	fun aSiblingThatOccludesTheBoxTakesTheTouchesOnItWhereItIsOverTheBoxToo() {
		show { scenario ->
			val under = bounds(scenario, "Under")
			// The dark bar covers the top half of the box.
			only(scenario, "Under", 1) {
				tapAt(under.centerX(), under.top + dp(scenario, 4))
				tapAt(under.centerX(), under.bottom - dp(scenario, 4))
			}
		}
	}

	@Test
	fun theElementAroundASiblingThatOccludesTheBoxIsNotToldOfAPointerOnIt() {
		show { scenario ->
			val under = bounds(scenario, "Under")
			val before = count(scenario, "Around")
			tapAt(under.centerX(), under.top + dp(scenario, 4))
			tapAt(under.centerX(), under.bottom - dp(scenario, 4))
			texts(scenario) { texts -> texts.any { it.text == "Around: ${before + 1}" } }
			// What the taps told the app has been shown by then.
			SystemClock.sleep(500)
			assertEquals("only the pointer on the box is on the row around it", before + 1, count(scenario, "Around"))
		}
	}

	@Test
	fun aSiblingThatOccludesTheBoxTakesTheHoverOfAMouseOverIt() {
		show { scenario ->
			val under = bounds(scenario, "Under")
			hover(scenario, MotionEvent.ACTION_HOVER_ENTER, under.centerX(), under.top + dp(scenario, 4))
			assertFalse("the box is not hovered under the bar", onActivity(scenario) { box(it, "Under").isHovered })
			hover(scenario, MotionEvent.ACTION_HOVER_MOVE, under.centerX(), under.bottom - dp(scenario, 4))
			assertTrue("the box is hovered where the bar is not over it", onActivity(scenario) { box(it, "Under").isHovered })
			hover(scenario, MotionEvent.ACTION_HOVER_EXIT, under.centerX(), under.bottom - dp(scenario, 4))
		}
	}

	@Test
	fun theBoxIsCutWhereAParentThatClipsEndsForTouchesAndForAccessibilityServices() {
		show { scenario ->
			val cut = bounds(scenario, "Cut")
			only(scenario, "Cut", 1) {
				tapAt(cut.right + dp(scenario, 6), cut.centerY())
				tapAt(cut.centerX(), cut.bottom - dp(scenario, 2))
			}
			assertEquals("a box cut to its parent, its own", cut, onActivity(scenario) { described(box(it, "Cut")) })
		}
	}

	@Test
	fun aTouchPastATightRowInTheBoxOfABoxInItPressesAndClicksTheBox() {
		show { scenario ->
			val back = bounds(scenario, "Back")
			only(scenario, "Back", 2) {
				val down = SystemClock.uptimeMillis()
				touchAt(back.centerX(), back.top - dp(scenario, 8), MotionEvent.ACTION_DOWN, down)
				touchAt(back.centerX(), back.top - dp(scenario, 9), MotionEvent.ACTION_MOVE, down)
				assertTrue("the box is pressed, and shows its ripple", onActivity(scenario) { box(it, "Back").isPressed })
				touchAt(back.centerX(), back.top - dp(scenario, 9), MotionEvent.ACTION_UP, down)
				tapAt(back.centerX(), back.bottom + dp(scenario, 8))
			}
		}
	}

	@Test
	fun whereTheBoxesOfTwoBoxesInATightRowOverlapTheNearerBoxTakesTheTouchInTheRowAndPastIt() {
		show { scenario ->
			val back = bounds(scenario, "Back")
			val menu = bounds(scenario, "Menu")
			only(scenario, "Back", 2) {
				tapAt(back.right + dp(scenario, 2), back.centerY())
				tapAt(back.right + dp(scenario, 2), back.top - dp(scenario, 8))
			}
			only(scenario, "Menu", 2) {
				tapAt(menu.left - dp(scenario, 2), menu.centerY())
				tapAt(menu.left - dp(scenario, 2), menu.bottom + dp(scenario, 8))
			}
		}
	}

	@Test
	fun accessibilityServicesAreToldTheWholeBoxOfABoxInATightRow() {
		show { scenario ->
			val back = bounds(scenario, "Back")
			val half = onActivity(scenario) { 24 * it.resources.displayMetrics.density }
			val described = onActivity(scenario) { described(box(it, "Back")) }
			val edges = listOf(
				described.left to back.exactCenterX() - half,
				described.top to back.exactCenterY() - half,
				described.right to back.exactCenterX() + half,
				described.bottom to back.exactCenterY() + half,
			)
			assertTrue("$described is 48 dp square around $back", edges.all { (edge, at) -> abs(edge - at) <= 1 })
		}
	}

	@Test
	fun accessibilityServicesAreToldTheBoxAsTheSmallBoxsBounds() {
		show { scenario ->
			val small = bounds(scenario, "Small")
			val half = onActivity(scenario) { 24 * it.resources.displayMetrics.density }
			val described = onActivity(scenario) { described(box(it, "Small")) }
			// The box is whole pixels, from the view's center.
			val edges = listOf(
				described.left to small.exactCenterX() - half,
				described.top to small.exactCenterY() - half,
				described.right to small.exactCenterX() + half,
				described.bottom to small.exactCenterY() + half,
			)
			assertTrue("$described is 48 dp square around $small", edges.all { (edge, at) -> abs(edge - at) <= 1 })
		}
	}

	@Test
	fun accessibilityServicesAreToldTheBoxOfABoxWhereItIsInItsParent() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val right = box(activity, "Right")
				val row = right.parent as View
				// Right's box reaches 12 dp past each of its sides, cut to the row.
				val growth = 12 * activity.resources.displayMetrics.density
				val edges = listOf(
					max(right.left - growth, 0f),
					max(right.top - growth, 0f),
					min(right.right + growth, row.width.toFloat()),
					min(right.bottom + growth, row.height.toFloat()),
				)
				val info = checkNotNull(row.createAccessibilityNodeInfo().touchDelegateInfo) { "the row passes on no touch" }
				val regions = (0 until info.regionCount).map { info.getRegionAt(it).bounds }
				assertTrue("$regions holds Right's box at $edges", regions.any { region ->
					listOf(region.left, region.top, region.right, region.bottom).zip(edges).all { (edge, at) -> abs(edge - at) <= 1 }
				})
			}
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text.startsWith("Pressed: ") } }
			check(scenario)
		}
	}

	private fun only(scenario: ActivityScenario<GpuiActivity>, label: String, times: Int, taps: () -> Unit) {
		val before = BOXES.associateWith { count(scenario, it) }
		taps()
		texts(scenario) { texts -> texts.any { it.text == "$label: ${before.getValue(label) + times}" } }
		// What the taps clicked has been told of by then.
		SystemClock.sleep(500)
		val after = BOXES.associateWith { count(scenario, it) }
		assertEquals(before.mapValues { (box, clicks) -> if (box == label) clicks + times else clicks }, after)
	}

	private fun count(scenario: ActivityScenario<GpuiActivity>, label: String): Int =
		texts(scenario) { true }.first { it.text.startsWith("$label: ") }.text.removePrefix("$label: ").toInt()

	private fun dp(scenario: ActivityScenario<GpuiActivity>, dp: Int): Int =
		onActivity(scenario) { (dp * it.resources.displayMetrics.density).roundToInt() }

	private fun bounds(scenario: ActivityScenario<GpuiActivity>, label: String): Rect = onActivity(scenario) {
		val view = box(it, label)
		val at = IntArray(2)
		view.getLocationOnScreen(at)
		Rect(at[0], at[1], at[0] + view.width, at[1] + view.height)
	}

	private fun described(view: View): Rect = Rect().also { view.createAccessibilityNodeInfo().getBoundsInScreen(it) }

	private fun box(activity: GpuiActivity, label: String): View =
		checkNotNull(find(activity.findViewById(android.R.id.content)) { it.contentDescription == label }) {
			"nothing is labelled $label"
		}

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private fun tapAt(x: Int, y: Int) {
		val down = SystemClock.uptimeMillis()
		touchAt(x, y, MotionEvent.ACTION_DOWN, down)
		touchAt(x, y, MotionEvent.ACTION_UP, down)
	}

	private fun touchAt(x: Int, y: Int, action: Int, downTime: Long) = touch(Text("", Rect(x, y, x, y)), action, downTime)

	private companion object {
		val BOXES = listOf("Small", "Left", "Right", "Covered", "Under", "Cut", "Late", "Back", "Menu", "Slop")
	}
}
