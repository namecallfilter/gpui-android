package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class ChipsTest {
	@Test
	fun eachChipsContainerIs32DpTallInTheMiddleOfABox48DpTall() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				val chips = listOf("Assist", "Bus", "Input", "Elevated suggestion")
				val tops = chips.map { chip ->
					val container = container(activity, chip)
					val screen = onScreen(container)
					val box = Rect().also { container.createAccessibilityNodeInfo().getBoundsInScreen(it) }
					// Each view's bounds are whole pixels, so a length is to within a pixel of its dp.
					assertEquals("$chip's container", 32 * density, container.height.toFloat(), 1f)
					assertEquals("$chip's box", 48 * density, box.height().toFloat(), 1f)
					assertEquals("$chip's container's top in its box", 8 * density, (screen.top - box.top).toFloat(), 1f)
					screen.top
				}
				for ((first, next) in tops.zipWithNext()) {
					assertEquals("rows are 48 dp apart", 48 * density, (next - first).toFloat(), 1f)
				}
			}
		}
	}

	@Test
	fun aTapSelectsAFilterChipInTheSecondaryContainerColorAndOpensRoomForItsIcon() {
		inBaseline(::show) { scenario ->
			awaitShown(scenario, SURFACE, LEFT, MIDDLE) { container(it, "Train") }
			val (width, density) = onActivity(scenario) { container(it, "Train").width to it.resources.displayMetrics.density }
			tap(text(scenario, "Train"))
			awaitShown(scenario, SECONDARY_CONTAINER, LEFT, MIDDLE) { container(it, "Train") }
			// The icon is 18 dp wide, and the label is 4 dp nearer it than to the container's start.
			awaitWidth(scenario, "Train", width + 14 * density)
			tap(text(scenario, "Train"))
			awaitShown(scenario, SURFACE, LEFT, MIDDLE) { container(it, "Train") }
			awaitWidth(scenario, "Train", width.toFloat())
		}
	}

	@Test
	fun anElevatedChipCastsAShadowUnderItsContainerAndAFlatOneDoesNot() {
		inBaseline(::show) { scenario ->
			awaitShown(scenario, SURFACE, ACROSS, UNDER, tolerance = 2) { container(it, "Assist") }
			awaitScreen(scenario, ACROSS, UNDER, "a shadow on the surface", { container(it, "Elevated assist") }) { shown ->
				(0 until 24 step 8).all { (shown shr it and 0xff) <= (SURFACE shr it and 0xff) - SHADED }
			}
		}
	}

	@Test
	fun aTapOnAChipClicksItUnlessItIsDisabled() {
		show { scenario ->
			tap(text(scenario, "Assist disabled"))
			tap(text(scenario, "Suggestion disabled"))
			tap(text(scenario, "Elevated suggestion"))
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 1, the last on Elevated suggestion" } }
		}
	}

	@Test
	fun accessibilityServicesAreToldAnAssistChipIsAButtonAndAFilterOrInputChipACheckbox() {
		show { scenario ->
			val (assist, bus, train, input, disabled) = onActivity(scenario) { activity ->
				listOf("Assist", "Bus", "Train", "Input", "Input disabled").map {
					container(activity, it).createAccessibilityNodeInfo()
				}
			}
			assertEquals("android.widget.Button", assist.className)
			for (info in listOf(bus, train, input, disabled)) assertEquals("android.widget.CheckBox", info.className)
			// The chips are in no selectable group, though the page that scrolls them tells services that it scrolls.
			for (info in listOf(bus, train, input, disabled)) assertNull("a chip is told a place in a group", info.collectionItemInfo)
			assertTrue("the selected filter chip is checked", bus.isCheckable && bus.isChecked)
			assertTrue("the other is not", train.isCheckable && !train.isChecked)
			assertFalse(disabled.isEnabled || disabled.isClickable)
			tap(text(scenario, "Input"))
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (!onActivity(scenario) { container(it, "Input").createAccessibilityNodeInfo().isChecked }) {
				check(SystemClock.uptimeMillis() < deadline) { "the input chip is not told checked once it is tapped" }
				SystemClock.sleep(50)
			}
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Chips")
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
			check(scenario)
		}
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label }

	private fun container(activity: GpuiActivity, chip: String): View = element(activity, chip)

	private fun awaitWidth(scenario: ActivityScenario<GpuiActivity>, chip: String, width: Float) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (abs(onActivity(scenario) { container(it, chip).width } - width) > 1) {
			check(SystemClock.uptimeMillis() < deadline) { "$chip's container is not $width pixels wide" }
			SystemClock.sleep(50)
		}
	}

	private companion object {
		const val SURFACE = 0xfffef7ff.toInt()

		const val SECONDARY_CONTAINER = 0xffe8def8.toInt()

		const val LEFT = 4

		const val MIDDLE = 16

		const val ACROSS = 20

		const val UNDER = 32

		const val SHADED = 4
	}
}
