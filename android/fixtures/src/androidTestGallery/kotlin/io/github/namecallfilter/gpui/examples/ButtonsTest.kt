package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class ButtonsTest {
	@Test
	fun aTapOnEachButtonClicksItAndOneOnADisabledButtonDoesNot() {
		show { scenario ->
			val enabled = KINDS.flatMap { listOf(it, "$it with icon") }
			enabled.forEachIndexed { index, label ->
				tap(text(scenario, label))
				clicked(scenario, index + 1, label)
			}
			for (kind in KINDS) tap(text(scenario, "$kind disabled"))
			tap(text(scenario, "Filled"))
			clicked(scenario, enabled.size + 1, "Filled")
		}
	}

	@Test
	fun aTouchInTheBox48DpTallAroundAButtonClicksIt() {
		show { scenario ->
			val container = onActivity(scenario) { activity ->
				Rect().also { container(activity, "Tonal").getGlobalVisibleRect(it) }
			}
			val density = onActivity(scenario) { it.resources.displayMetrics.density }
			val down = SystemClock.uptimeMillis()
			for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
				val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, container.exactCenterX(), container.top - 2 * density, 0)
				event.source = InputDevice.SOURCE_TOUCHSCREEN
				inject(event)
				event.recycle()
			}
			clicked(scenario, 1, "Tonal")
		}
	}

	@Test
	fun aButtonsCornersSquareWhileItIsPressedAndRoundAgainOnceItIsLetGo() {
		inBaseline(::show) { scenario ->
			awaitShown(scenario, SURFACE, CORNER, CORNER, tolerance = 2) { container(it, "Filled") }
			val down = SystemClock.uptimeMillis()
			val filled = text(scenario, "Filled")
			touch(filled, MotionEvent.ACTION_DOWN, down)
			try {
				awaitShown(scenario, PRIMARY, CORNER, CORNER, tolerance = 24) { container(it, "Filled") }
			} finally {
				touch(filled, MotionEvent.ACTION_UP, down)
			}
			awaitShown(scenario, SURFACE, CORNER, CORNER, tolerance = 2) { container(it, "Filled") }
		}
	}

	@Test
	fun anElevatedButtonCastsAShadowUnderItsContainerUnlessItIsDisabled() {
		inBaseline(::show) { scenario ->
			awaitShown(scenario, SURFACE, ACROSS, UNDER, tolerance = 2) { container(it, "Elevated disabled") }
			awaitScreen(scenario, ACROSS, UNDER, "a shadow on the surface", { container(it, "Elevated") }) { shown ->
				(0 until 24 step 8).all { (shown shr it and 0xff) <= (SURFACE shr it and 0xff) - SHADED }
			}
		}
	}

	@Test
	fun accessibilityServicesAreToldEachButtonIsOneInItsBoxAndWhichAreDisabled() {
		show { scenario ->
			for (kind in KINDS) {
				val (enabled, disabled) = onActivity(scenario) { activity ->
					listOf(kind, "$kind disabled").map { container(activity, it).createAccessibilityNodeInfo() }
				}
				for (info in listOf(enabled, disabled)) {
					assertEquals("android.widget.Button", info.className)
					val bounds = Rect().also { info.getBoundsInScreen(it) }
					val density = onActivity(scenario) { it.resources.displayMetrics.density }
					assertTrue("$kind's bounds are 48 dp tall: $bounds", abs(bounds.height() - 48 * density) <= 1)
				}
				assertTrue(enabled.isEnabled && enabled.isClickable)
				assertFalse(disabled.isEnabled || disabled.isClickable)
			}
		}
	}

	@Test
	fun anOutlinedButtonIs40DpTallWithItsLabel16DpInAsAFilledOneIs() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				for (kind in listOf("Filled", "Outlined")) {
					val container = onScreen(container(activity, kind))
					val label = onScreen(textNode(activity, kind))
					val sides = listOf(label.left - container.left, container.right - label.right)
					assertTrue("$kind's container is 40 dp tall: $container", abs(container.height() - 40 * density) < density / 2)
					assertTrue("$kind's label is 16 dp in from each side: $label in $container", sides.all { abs(it - 16 * density) < density / 2 })
				}
			}
		}
	}

	@Test
	fun aButtonsLabelWrapsInAParentNarrowerThanItsLine() {
		show { scenario ->
			val label = text(scenario, WRAPPED).bounds
			val container = onActivity(scenario) { activity -> Rect().also { container(activity, WRAPPED).getGlobalVisibleRect(it) } }
			val density = onActivity(scenario) { it.resources.displayMetrics.density }
			assertTrue("the container is its parent's 160 dp wide: $container", abs(container.width() - 160 * density) <= 1)
			assertTrue("the label is two lines or more: $label", label.height() >= 2 * LINE * density - 1)
			val inset = { dp: Int -> dp * density - 1 }
			assertTrue("the label is 16 dp in from the container's start and end: $label in $container", label.left - container.left >= inset(16) && container.right - label.right >= inset(16))
			assertTrue("the container holds the label's lines 10 dp in: $label in $container", label.top - container.top >= inset(10) && container.bottom - label.bottom >= inset(10))
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Buttons")
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
			check(scenario)
		}
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label }

	private fun container(activity: GpuiActivity, label: String): View = element(activity, label)

	private fun clicked(scenario: ActivityScenario<GpuiActivity>, clicks: Int, label: String) {
		texts(scenario) { texts -> texts.any { it.text == "Clicks: $clicks, the last on $label" } }
	}

	private companion object {
		val KINDS = listOf("Elevated", "Filled", "Tonal", "Outlined", "Text")

		const val WRAPPED = "Filled with a label that wraps"

		const val LINE = 20

		const val SURFACE = 0xfffef7ff.toInt()

		const val PRIMARY = 0xff6750a4.toInt()

		const val CORNER = 3

		const val ACROSS = 29

		const val UNDER = 40

		const val SHADED = 4
	}
}
