package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.max

@RunWith(AndroidJUnit4::class)
class FabsTest {
	@Test
	fun aTapOnEachFabOrExtendedFabClicksIt() {
		show { scenario ->
			val containers = SIZES.keys.map { label -> label to { activity: GpuiActivity -> described(activity, label) } } +
				(EXTENDED.keys + WRAPPED).map { text -> text to { activity: GpuiActivity -> extended(activity, text) } }
			containers.forEachIndexed { index, (label, container) ->
				tap(onScreen(scenario, container))
				clicked(scenario, index + 1, label)
			}
		}
	}

	@Test
	fun aTouchInTheBox48DpSquareAroundASmallFabClicksIt() {
		show { scenario ->
			val container = onScreen(scenario) { described(it, "Small FAB") }.bounds
			val outside = onActivity(scenario) { (2 * it.resources.displayMetrics.density).toInt() }
			tap(container.left - outside, container.centerY())
			clicked(scenario, 1, "Small FAB")
			tap(container.centerX(), container.top - outside)
			clicked(scenario, 2, "Small FAB")
		}
	}

	@Test
	fun eachFabAndExtendedFabCastsAShadowUnderItsContainer() {
		inBaseline(::show) { scenario ->
			awaitShown(scenario, SURFACE, 20, -20, tolerance = 2) { described(it, "Small FAB") }
			val containers = SIZES.map { (label, size) -> Triple(label, size, { activity: GpuiActivity -> described(activity, label) }) } +
				EXTENDED.map { (text, height) -> Triple(text, height, { activity: GpuiActivity -> extended(activity, text) }) }
			for ((label, height, container) in containers) {
				awaitScreen(scenario, height / 2, height, "a shadow on the surface under $label", container) { shown ->
					(0 until 24 step 8).all { (shown shr it and 0xff) <= (SURFACE shr it and 0xff) - SHADED }
				}
			}
		}
	}

	@Test
	fun accessibilityServicesAreToldEachFabIsAButtonWithItsLabelInItsBox() {
		show { scenario ->
			val density = onActivity(scenario) { it.resources.displayMetrics.density }
			for ((label, size) in SIZES) {
				val info = onActivity(scenario) { described(it, label).createAccessibilityNodeInfo() }
				assertEquals("android.widget.Button", info.className)
				assertEquals(label, info.contentDescription?.toString())
				assertTrue(info.isEnabled && info.isClickable)
				val bounds = Rect().also { info.getBoundsInScreen(it) }
				val box = max(size, 48) * density
				assertTrue("$label's bounds are ${max(size, 48)} dp square: $bounds", listOf(bounds.width(), bounds.height()).all { abs(it - box) <= 1 })
			}
		}
	}

	@Test
	fun accessibilityServicesAreToldEachExtendedFabIsAButtonThatReadsItsText() {
		show { scenario ->
			for ((text, height) in EXTENDED) {
				val (info, size, read) = onActivity(scenario) { activity ->
					val container = extended(activity, text)
					val label = textView(activity, text)
					Triple(container.createAccessibilityNodeInfo(), Size(container), label.isImportantForAccessibility)
				}
				assertEquals("android.widget.Button", info.className)
				assertEquals("$text is read as its text", text, info.contentDescription?.toString())
				assertFalse("$text's text is not read again", read)
				assertTrue(info.isEnabled && info.isClickable)
				val bounds = Rect().also { info.getBoundsInScreen(it) }
				assertTrue("$text's container is $height dp tall: $size", abs(size.height - height * size.density) <= 1)
				assertEquals("$text's bounds are its container's", size.width to size.height, bounds.width() to bounds.height())
			}
		}
	}

	@Test
	fun anExtendedFabsTextWrapsInAParentNarrowerThanItsLine() {
		show { scenario ->
			val text = texts(scenario) { texts -> texts.any { it.text == WRAPPED } }.first { it.text == WRAPPED }.bounds
			val container = onScreen(scenario) { extended(it, WRAPPED) }.bounds
			val density = onActivity(scenario) { it.resources.displayMetrics.density }
			assertTrue("the container is its parent's 160 dp wide: $container", abs(container.width() - 160 * density) <= 1)
			assertTrue("the text is two lines or more: $text", text.height() >= 2 * LINE * density - 1)
			assertTrue("the text ends 20 dp in from the container's end: $text in $container", text.right <= container.right - 20 * density + 1)
			assertTrue("the container holds the text's lines: $text in $container", text.top >= container.top && text.bottom <= container.bottom)
		}
	}

	@Test
	fun anExtendedFabCollapsesToItsIconAndExpandsAgainThroughTheWidthsBetween() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val expanded = now { collapsible(it).width }
			val collapsing = widths(::collapsible) { toggle(it, "Collapse") }
			val collapsed = now { activity ->
				val container = collapsible(activity)
				val density = activity.resources.displayMetrics.density
				assertTrue("the collapsed container is 56 dp square: ${Size(container)}", Size(container).isDp(56, 56))
				val gap = onScreen(element(activity, "Expand")).left - onScreen(container).right
				assertEquals("its box is as wide as it", 16 * density, gap.toFloat(), 1f)
				assertEquals("its text is hidden", View.INVISIBLE, element(activity, COLLAPSIBLE).visibility)
				assertEquals("a service reads its text", COLLAPSIBLE, container.createAccessibilityNodeInfo().contentDescription?.toString())
				container.width
			}
			assertTrue("the expanded container, $expanded px, is wider than the collapsed one, $collapsed px", expanded > collapsed)
			assertTrue("the container narrows through widths between its ends: $collapsing", collapsing.any { it in collapsed + 1 until expanded })
			assertEquals("the container's last frame as it moves is as wide as at rest", collapsed, collapsing.last())

			val expanding = widths(::collapsible) { toggle(it, "Expand") }
			assertEquals("the container is as wide as it was expanded", expanded, now { collapsible(it).width })
			assertTrue("the container widens through widths between its ends: $expanding", expanding.any { it in collapsed + 1 until expanded })
			assertEquals("the container's last frame as it moves is as wide as at rest", expanded, expanding.last())
			assertEquals("its text is shown", View.VISIBLE, now { element(it, COLLAPSIBLE).visibility })
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("FABs")
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
			check(scenario)
		}
	}

	private fun onScreen(scenario: ActivityScenario<GpuiActivity>, view: (GpuiActivity) -> View): Text =
		onActivity(scenario) { activity -> Text("", Rect().also { view(activity).getGlobalVisibleRect(it) }) }

	private fun extended(activity: GpuiActivity, text: String): View = element(activity, text).parent as View

	private fun collapsible(activity: GpuiActivity): View = described(activity, COLLAPSIBLE)

	private fun toggle(activity: GpuiActivity, text: String) {
		val button = element(activity, text)
		check(button.performAccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, null)) { "$text cannot be clicked" }
	}

	private fun clicked(scenario: ActivityScenario<GpuiActivity>, clicks: Int, label: String) {
		texts(scenario) { texts -> texts.any { it.text == "Clicks: $clicks, the last on $label" } }
	}

	private companion object {
		val SIZES = linkedMapOf("FAB" to 56, "Small FAB" to 40, "Medium FAB" to 80, "Large FAB" to 96)

		val EXTENDED = linkedMapOf("Extended" to 56, "Small extended" to 56, "Medium extended" to 80, "Large extended" to 96)

		const val WRAPPED = "Extended with a text that wraps"

		const val COLLAPSIBLE = "Collapsible"

		// Scale duration so slow emulator frames (100–300 ms apart) still observe mid-animation state.
		const val SLOW = 10

		const val LINE = 20

		const val SURFACE = 0xfffef7ff.toInt()

		const val SHADED = 4
	}
}
