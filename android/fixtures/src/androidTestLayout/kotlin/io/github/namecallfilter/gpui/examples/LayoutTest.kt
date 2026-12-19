package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.view.View
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class LayoutTest {
	@Test
	fun aRowThatWrapsPutsWhatDoesNotFitOnTheNextLineAGapBelow() {
		assertFrames("A1" to listOf(0, 0, 60, 60), "A2" to listOf(70, 0, 60, 60), "A3" to listOf(0, 80, 60, 60))
	}

	@Test
	fun boxesAreSpreadAlongTheirRowAndInTheMiddleAcrossIt() {
		assertFrames("B1" to listOf(0, 20, 20, 20), "B2" to listOf(180, 20, 20, 20))
	}

	@Test
	fun autoMarginsPutABoxInTheMiddleOfItsRow() {
		assertFrames("C" to listOf(80, 10, 40, 40))
	}

	@Test
	fun aBoxIsKeptToItsLargestWidthAndItsSmallestHeight() {
		assertFrames("D" to listOf(0, 0, 120, 30))
	}

	@Test
	fun anAspectRatioMakesABoxHalfAsHighAsItIsWide() {
		assertFrames("E" to listOf(8, 330, 80, 40), inRoot = true)
	}

	@Test
	fun anAbsoluteBoxIsAtItsInsetsFromItsParentsCornerAndTakesNoRoom() {
		assertFrames("F1" to listOf(0, 0, 20, 20), "F2" to listOf(170, 35, 20, 20))
	}

	@Test
	fun aGridSharesItsWidthBetweenItsColumnsAndPlacesEachBoxInItsCells() {
		assertFrames("I1" to listOf(0, 0, 130, 20), "I2" to listOf(140, 0, 60, 20), "I3" to listOf(0, 30, 60, 20), "I4" to listOf(140, 30, 60, 20))
	}

	@Test
	fun aBoxThatOnlyPlacesAnotherHasNoViewAndTheOtherIsInTheViewAroundItAtItsMarginAndPadding() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::laidOut) { it.size == BOXES }
			onActivity(scenario) { activity ->
				val g = box(activity, "G")
				val area = parentBox(activity, g)
				val frame = Frame(g.left - area.left, g.top - area.top, g.width, g.height, g.density)
				assertTrue("G's frame is $frame", frame.isDp(15, 15, 20, 20))
				assertEquals(GRAY, Drawn(area).at(0, 0))
			}
		}
	}

	@Test
	fun aBoxThatComesToDrawGetsAViewThatHoldsWhatIsInItAndKeepsItWhenItStops() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::laidOut) { it.size == BOXES }
			for (color in listOf(BROWN, Color.TRANSPARENT)) {
				onActivity(scenario) { click(it, "G") }
				await("G to be in a box of its own") {
					onActivity(scenario) { activity ->
						val g = box(activity, "G")
						val outer = parentBox(activity, g)
						val area = parentBox(activity, outer)
						val gFrame = Frame(g.left - outer.left, g.top - outer.top, g.width, g.height, g.density)
						val outerFrame = Frame(outer.left - area.left, outer.top - area.top, outer.width, outer.height, outer.density)
						laidOut(activity) && gFrame.isDp(5, 5, 20, 20) && outerFrame.isDp(10, 10, 180, 30) && Drawn(outer).at(0, 0) == color
					}
				}
			}
		}
	}

	@Test
	fun aBoxThatIsNotDisplayedHidesWhatIsInItThoughItOnlyPlacesIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::laidOut) { it.size == BOXES }
			assertEquals(View.GONE, onActivity(scenario) { element(it, "H").visibility })
		}
	}

	private fun assertFrames(vararg expected: Pair<String, List<Int>>, inRoot: Boolean = false) {
		val frames = frames(inRoot, *expected.map { it.first }.toTypedArray())
		for ((frame, pair) in frames.zip(expected)) {
			val (label, dp) = pair
			val (x, y, width, height) = dp
			assertTrue("${label}'s frame is $frame", frame.isDp(x, y, width, height))
		}
	}

	private fun frames(inRoot: Boolean, vararg labels: String): List<Frame> =
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::laidOut) { it.size == BOXES }
			onActivity(scenario) { activity ->
				val safeArea = if (inRoot) insets(activity.window.decorView, WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()).top else 0
				labels.map {
					val node = box(activity, it)
					val frame = if (inRoot) {
						Frame(node)
					} else {
						val parent = parentBox(activity, node)
						Frame(node.left - parent.left, node.top - parent.top, node.width, node.height, node.density)
					}
					frame.copy(y = frame.y - safeArea)
				}
			}
		}

	private fun laidOut(activity: GpuiActivity): Boolean = !activity.findViewById<View>(android.R.id.content).isLayoutRequested

	private companion object {
		const val BOXES = 15
		const val GRAY = 0xffdddddd.toInt()
		const val BROWN = 0xffa56e3b.toInt()
	}
}
