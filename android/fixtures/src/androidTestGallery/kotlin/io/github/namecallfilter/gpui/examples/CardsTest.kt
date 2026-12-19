package io.github.namecallfilter.gpui.examples

import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.ceil

@RunWith(AndroidJUnit4::class)
class CardsTest {
	@Test
	fun eachCardIsInItsContainerColorAndAnOutlinedOneHasAnOutline() {
		inBaseline(::show) { scenario ->
			awaitShownNode(scenario, SURFACE_CONTAINER_HIGHEST, INSIDE, INSIDE) { container(it, "Filled") }
			awaitShownNode(scenario, SURFACE_CONTAINER_LOW, INSIDE, INSIDE) { container(it, "Elevated") }
			awaitShownNode(scenario, SURFACE, INSIDE, INSIDE) { container(it, "Outlined") }
			awaitShownNode(scenario, OUTLINE_VARIANT, 0, EDGE) { container(it, "Outlined") }
			awaitShownNode(scenario, DISABLED_FILLED, INSIDE, INSIDE) { container(it, "Disabled filled") }
			awaitShownNode(scenario, SURFACE, INSIDE, INSIDE) { container(it, "Disabled elevated") }
			awaitShownNode(scenario, DISABLED_OUTLINE, 0, EDGE) { container(it, "Disabled outlined") }
		}
	}

	@Test
	fun anElevatedCardCastsAShadowUnderItsContainerEvenDisabledAndAFilledOneDoesNot() {
		inBaseline(::show) { scenario ->
			awaitShownNode(scenario, SURFACE, ACROSS, under(scenario, "Filled"), tolerance = 2) { container(it, "Filled") }
			for (card in listOf("Elevated", "Disabled elevated")) {
				val wanted = "a shadow on $card's surface"
				awaitScreenNode(scenario, ACROSS, under(scenario, card), wanted, { container(it, card) }) { shown ->
					(0 until 24 step 8).all { (shown shr it and 0xff) <= (SURFACE shr it and 0xff) - SHADED }
				}
			}
		}
	}

	@Test
	fun anOutlinedCardsContentStartsAtItsEdgesUnderItsOutlineAsAFilledCardsDoes() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				for (card in listOf("Filled", "Outlined")) {
					val container = onScreen(container(activity, card))
					val title = onScreen(textNode(activity, card))
					// The content, which starts with the title, has 16 dp of padding.
					val offset = listOf(title.left - container.left, title.top - container.top).map { it - 16 * density }
					assertTrue("$card's content is at its container's top left: its title is $title in $container", offset.all { abs(it) <= 1 })
				}
			}
		}
	}

	@Test
	fun aCardCutsWhatIsInItToItsCorners() {
		inBaseline(::show) { scenario ->
			awaitShownNode(scenario, PRIMARY_CONTAINER, INSIDE, INSIDE) { container(it, "Sized") }
			awaitShownNode(scenario, SURFACE, 0, 0) { container(it, "Sized") }
		}
	}

	@Test
	fun theSizeTheAppGivesACardIsItsContainers() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				val container = container(activity, "Sized")
				// Each view's bounds are whole pixels, so a length is to within a pixel of its dp.
				assertEquals(180 * density, container.width.toFloat(), 1f)
				assertEquals(100 * density, container.height.toFloat(), 1f)
			}
		}
	}

	@Test
	fun aTapOnACardClicksItIfItIsClickedAndNotDisabled() {
		show { scenario ->
			tap(text(scenario, "Filled"))
			tap(text(scenario, "Elevated"))
			tap(text(scenario, "Disabled filled"))
			tap(text(scenario, "Disabled elevated"))
			tap(text(scenario, "Disabled outlined"))
			tap(text(scenario, "Clickable outlined"))
			tap(text(scenario, "Clickable elevated"))
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 2, the last on Clickable elevated" } }
		}
	}

	@Test
	fun accessibilityServicesAreToldACardIsClickedOrDisabled() {
		show { scenario ->
			val (filled, clickable, disabled) = onActivity(scenario) { activity ->
				listOf("Filled", "Clickable filled", "Disabled filled").map {
					(container(activity, it).view ?: element(activity, it)).createAccessibilityNodeInfo()
				}
			}
			assertFalse("a card with no listener is not clicked", filled.isClickable)
			assertTrue("a card with a listener is", clickable.isClickable && clickable.isEnabled)
			assertFalse("a disabled card is neither", disabled.isClickable || disabled.isEnabled)
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Cards")
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
			check(scenario)
		}
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label }

	private fun container(activity: GpuiActivity, card: String): GpuiView.FlatInspection = box(activity, card)

	private fun under(scenario: ActivityScenario<GpuiActivity>, card: String): Int = onActivity(scenario) { activity ->
		ceil(container(activity, card).height / activity.resources.displayMetrics.density - 0.5f).toInt()
	}

	private companion object {
		const val SURFACE_CONTAINER_HIGHEST = 0xffe6e0e9.toInt()

		const val SURFACE_CONTAINER_LOW = 0xfff7f2fa.toInt()

		const val SURFACE = 0xfffef7ff.toInt()

		const val OUTLINE_VARIANT = 0xffcac4d0.toInt()

		const val DISABLED_FILLED = 0xffe6e0ea.toInt()

		const val PRIMARY_CONTAINER = 0xffeaddff.toInt()

		const val DISABLED_OUTLINE = 0xffe8e3eb.toInt()

		const val INSIDE = 8

		const val EDGE = 24

		const val ACROSS = 24

		const val SHADED = 4
	}
}
