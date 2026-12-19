package io.github.namecallfilter.gpui.examples

import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class OverflowTest {
	@Test
	fun aRaisedBoxCastsItsShadowPastItsParentAndItsGrandparentUnlessItsParentCutsItOff() {
		show { scenario ->
			awaitScreenNode(scenario, 32, BELOW, "a shadow under Up", { box(it, "Up") }) { shaded(it, WHITE) }
			awaitShownNode(scenario, WHITE, 32, BELOW, tolerance = 2) { box(it, "Up cut") }
		}
	}

	@Test
	fun aMovedBoxIsDrawnPastItsParentAndItsGrandparentUnlessItsParentCutsItOff() {
		show { scenario ->
			// 36 dp into the box, which is moved 40 dp right, is 12 dp past its parent and the gray area.
			awaitShownNode(scenario, BLUE, 36, 4, tolerance = 2) { box(it, "Moved") }
			awaitShownNode(scenario, WHITE, 36, 4, tolerance = 2) { box(it, "Moved cut") }
		}
	}

	@Test
	fun aFadedParentDrawsWhatIsInItAndItsShadowPastItselfFaded() {
		show { scenario ->
			awaitShownNode(scenario, FADED_BLUE, 36, 4, tolerance = 2) { box(it, "Moved faded") }
			var full = WHITE
			awaitScreenNode(scenario, 32, BELOW, "a shadow under Up", { box(it, "Up") }) { shown ->
				full = shown
				shaded(shown, WHITE)
			}
			awaitScreenNode(scenario, 32, BELOW, "a fainter shadow under Up faded than under Up", { box(it, "Up faded") }) {
				shaded(it, WHITE, FAINT) && shaded(full, it, FAINT)
			}
		}
	}

	@Test
	fun aParentThatStopsHidingWhatOverflowsItDrawsItPastItselfAndCutsItOffAgainOnceItHidesItAgain() {
		show { scenario ->
			val toggle = texts(scenario) { texts -> texts.any { it.text == "Toggle cut" } }.first { it.text == "Toggle cut" }
			awaitShownNode(scenario, WHITE, 36, 4, tolerance = 2) { box(it, "Moved cut") }
			tap(toggle)
			awaitShownNode(scenario, BLUE, 36, 4, tolerance = 2) { box(it, "Moved cut") }
			tap(toggle)
			awaitShownNode(scenario, WHITE, 36, 4, tolerance = 2) { box(it, "Moved cut") }
		}
	}

	@Test
	fun accessibilityServicesAreShownABoxThatItsParentCutsOffInPartAndNotOneItCutsOffWhole() {
		show { scenario ->
			onActivity(scenario) { activity ->
				assertTrue("Moved cut is shown", textNode(activity, "Moved cut").accessibilityNodeInfo()!!.isVisibleToUser)
				assertFalse("Out cut is not shown", textNode(activity, "Out cut").accessibilityNodeInfo()!!.isVisibleToUser)
			}
		}
	}

	@Test
	fun accessibilityServicesAreNotShownABoxOutOfTheWindowThoughNothingCutsItOff() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val info = textNode(activity, "Off screen").accessibilityNodeInfo()!!
				assertFalse("Off screen is not shown", info.isVisibleToUser)
			}
		}
	}

	@Test
	fun aParentThatHidesWhatOverflowsItCutsItOffBothWaysToGpuisContentMask() {
		show { scenario ->
			// The red child is 8 dp past its parent's edges, 72 dp wide, and the border is 4 dp wide.
			for ((label, sides, top) in listOf(
				Triple("Visible", true, true),
				Triple("Both", false, false),
				Triple("Across", true, false),
				Triple("Down", false, true),
				Triple("Clear", true, true),
			)) {
				val outside = if (label == "Visible") ::red else ::white
				awaitScreenNode(scenario, 4, 28, "past $label's left", { box(it, label) }, outside)
				awaitScreenNode(scenario, 68, 28, "past $label's right", { box(it, label) }, outside)
				awaitScreenNode(scenario, 36, 4, "past $label's top", { box(it, label) }, outside)
				awaitScreenNode(scenario, 10, 28, "in $label's left border", { box(it, label) }, if (sides) ::red else ::gray)
				awaitScreenNode(scenario, 62, 28, "in $label's right border", { box(it, label) }, if (sides) ::red else ::gray)
				awaitScreenNode(scenario, 36, 10, "in $label's top border", { box(it, label) }, if (top) ::red else ::gray)
			}
			// An overlay takes no room from the child, which is 12 dp past its parent's edges, and does not inset the cut.
			awaitScreenNode(scenario, 8, 28, "past Overlay's left", { box(it, "Overlay") }, ::white)
			awaitScreenNode(scenario, 40, 8, "past Overlay's top", { box(it, "Overlay") }, ::white)
			awaitScreenNode(scenario, 14, 28, "in Overlay's left border", { box(it, "Overlay") }, ::red)
			awaitScreenNode(scenario, 40, 14, "in Overlay's top border", { box(it, "Overlay") }, ::red)
		}
	}

	@Test
	fun aRowScrolledHalfOutIsCutOffWhereTheElementThatScrollsItBeginsAndCastsItsShadowOnTheNextRow() =
		checkRowsUnder("Scroll band", "Scrolled 1")

	@Test
	fun aListRowScrolledHalfOutIsCutOffWhereTheListBeginsAndCastsItsShadowOnTheNextRow() = checkRowsUnder("List band", "Row 1")

	@Test
	fun theShadowsOfRowsAreFadedWhileTheElementThatScrollsThemAndTheListAre() {
		show { scenario ->
			awaitScrolled(scenario, "Scroll band")
			awaitScrolled(scenario, "List band")
			val boxes = listOf("Scrolled 1", "Row 1")
			val full = boxes.map { box ->
				var shown = GRAY
				awaitScreenNode(scenario, 40, BELOW, "a shadow under $box", { box(it, box) }) {
					shown = it
					shaded(it, GRAY)
				}
				darkness(shown, GRAY)
			}
			val toggle = texts(scenario) { texts -> texts.any { it.text == "Toggle fade" } }.first { it.text == "Toggle fade" }
			tap(toggle)
			for ((box, dark) in boxes.zip(full)) {
				awaitScreenNode(scenario, 40, BELOW, "a shadow under $box fainter than $dark darker", { box(it, box) }) {
					darkness(it, FADED_GRAY) in FAINT..dark - FAINT
				}
			}
			tap(toggle)
			for ((box, dark) in boxes.zip(full)) {
				awaitScreenNode(scenario, 40, BELOW, "a shadow under $box $dark darker again", { box(it, box) }) {
					darkness(it, GRAY) >= dark - FAINT
				}
			}
		}
	}

	private fun checkRowsUnder(band: String, second: String) {
		show { scenario ->
			awaitScrolled(scenario, band)
			awaitScreenNode(scenario, 40, BELOW, "a shadow under $second", { box(it, second) }) { shaded(it, GRAY) }
		}
	}

	private fun awaitScrolled(scenario: ActivityScenario<GpuiActivity>, band: String) {
		val width = onActivity(scenario) { activity ->
			val shown = box(activity, band)
			(shown.width / shown.density).toInt()
		}
		// The second row's box, on the right, is 20 dp down only once the rows are scrolled.
		awaitShownNode(scenario, WHITE, width - 4, 40 + 30, tolerance = 2) { box(it, band) }
		awaitShownNode(scenario, BLUE, 4, 30, tolerance = 2) { box(it, band) }
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Row 1" } }
			check(scenario)
		}
	}

	private fun shaded(color: Int, than: Int, by: Int = SHADED): Boolean =
		(0 until 24 step 8).all { (color shr it and 0xff) <= (than shr it and 0xff) - by }

	private fun darkness(color: Int, than: Int): Int = (than and 0xff) - (color and 0xff)

	private fun red(color: Int): Boolean = (color shr 16 and 0xff) - (color shr 8 and 0xff) >= 0x40

	private fun gray(color: Int): Boolean {
		val (r, g, b) = listOf(16, 8, 0).map { color shr it and 0xff }
		return abs(r - g) <= 8 && abs(g - b) <= 8 && r < 0xc0
	}

	private fun white(color: Int): Boolean = (0 until 24 step 8).all { (color shr it and 0xff) >= 0xfd }

	private companion object {
		const val WHITE = 0xffffffff.toInt()
		const val GRAY = 0xffdddddd.toInt()

		const val FADED_GRAY = 0xffeeeeee.toInt()
		const val BLUE = 0xff3b6ea5.toInt()

		const val FADED_BLUE = 0xff9db7d2.toInt()

		const val BELOW = 41

		const val SHADED = 6

		const val FAINT = 2
	}
}
