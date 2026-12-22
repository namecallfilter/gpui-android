package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class LayersTest {
	@Test
	fun anElementThatCutsAHoleInAnOverlayShowsWhatIsUnderTheOverlay() {
		show { scenario ->
			awaitShownNode(scenario, FOG, 10, 30, tolerance = 2) { box(it, "Overlay") }
			awaitShownNode(scenario, Color.RED, 60, 30) { box(it, "Overlay") }
			awaitShownNode(scenario, FOG, 43, 13, tolerance = 2) { box(it, "Overlay") }
		}
	}

	@Test
	fun anOverlayInAFadedElementIsFadedAsOneWithTheHoleInIt() {
		show { scenario ->
			awaitShownNode(scenario, THIN_FOG, 10, 30, tolerance = 2) { box(it, "Fading") }
			awaitShownNode(scenario, Color.RED, 60, 30) { box(it, "Fading") }
			awaitShownNode(scenario, THIN_FOG, 10, 30, tolerance = 2) { box(it, "Fogged") }
			awaitShownNode(scenario, Color.RED, 60, 30) { box(it, "Fogged") }
		}
	}

	@Test
	fun aPictureIsKeptOnlyWhereARoundedElementInItIs() {
		show { scenario ->
			awaitShownNode(scenario, GREEN, 60, 30) { box(it, "Kept") }
			awaitShownNode(scenario, GREEN, 60, 1) { box(it, "Kept") }
			awaitShownNode(scenario, Color.WHITE, 2, 2) { box(it, "Kept") }
			awaitShownNode(scenario, Color.WHITE, 117, 57) { box(it, "Kept") }
		}
	}

	@Test
	fun colorsAreFilteredBeforeTheyAreFaded() {
		show { scenario ->
			awaitShownNode(scenario, HALF_BLUE, 60, 30, tolerance = 2) { box(it, "Filtered") }
			awaitShownNode(scenario, HALF_BLUE, 60, 30, tolerance = 2) { box(it, "Faded") }
		}
	}

	@Test
	fun aBlendModeInACanvasStopsAtTheEdgesOfTheCanvas() {
		show { scenario ->
			awaitShownNode(scenario, GREEN, 15, 30) { box(it, "Half") }
			awaitShownNode(scenario, Color.WHITE, 45, 30) { box(it, "Half") }
			awaitShownNode(scenario, GREEN, 90, 30) { box(it, "Half") }
		}
	}

	@Test
	fun aLayerLargerThanATextureIsStillOnePicture() {
		show { scenario ->
			awaitShownNode(scenario, FOG, 10, 30, tolerance = 2) { box(it, "Long") }
			awaitShownNode(scenario, Color.RED, 60, 30) { box(it, "Long") }
		}
	}

	@Test
	fun anElementThatIsNoLongerALayerIsDrawnAsItIsAndBecomesOneAgain() {
		show { scenario ->
			toggle(scenario, "Filtered", "Plain")
			awaitShownNode(scenario, Color.rgb(255, 128, 128), 60, 30, tolerance = 2) { box(it, "Plain") }
			awaitShownNode(scenario, Color.BLACK, 60, 30) { box(it, "Overlay") }

			toggle(scenario, "Plain", "Filtered")
			awaitShownNode(scenario, HALF_BLUE, 60, 30, tolerance = 2) { box(it, "Filtered") }
			awaitShownNode(scenario, Color.RED, 60, 30) { box(it, "Overlay") }
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			// The app keeps the elements that an earlier activity left.
			if (texts(scenario) { it.size == TEXTS }.any { it.text == "Plain" }) toggle(scenario, "Plain", "Filtered")
			check(scenario)
		}
	}

	private fun toggle(scenario: ActivityScenario<GpuiActivity>, label: String, other: String) {
		onActivity(scenario) { click(it, label) }
		texts(scenario) { texts -> texts.any { it.text == other } }
	}

	private companion object {
		const val TEXTS = 8
		val FOG = Color.rgb(102, 0, 0)
		val THIN_FOG = Color.rgb(179, 0, 0)
		val GREEN = 0xff30a050.toInt()
		val HALF_BLUE = Color.rgb(128, 128, 255)
	}
}
