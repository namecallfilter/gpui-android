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
	fun aMaskAndTheOpacityAroundItEachFadeAnElementOnce() {
		show { scenario ->
			awaitShownNode(scenario, Color.rgb(191, 0, 0), 60, 30, tolerance = 2) { box(it, "Masked") }
		}
	}

	@Test
	fun anImageMasksAnElementOnceItIsLoaded() {
		show { scenario ->
			awaitShownNode(scenario, GREEN, 10, 30) { box(it, "Pictured") }
			awaitShownNode(scenario, Color.WHITE, 110, 30) { box(it, "Pictured") }
		}
	}

	@Test
	fun theEdgesOfAListFadeOverThePictureBehindItWhereverItIsScrolled() {
		show { scenario ->
			awaitFadedEdges(scenario)
			onActivity(scenario) { activity -> list(activity).run { getChildAt(childCount - 1) }.scrollBy(0, 100) }
			awaitFadedEdges(scenario)
		}
	}

	@Test
	fun aDrawingBehindAnElementReachesPastItsRoundedCornersAndItsBounds() {
		show { scenario ->
			awaitShownNode(scenario, GREEN, 60, 30) { box(it, "Behind") }
			awaitShownNode(scenario, Color.RED, 41, 21) { box(it, "Behind") }
			awaitShownNode(scenario, Color.RED, 34, 30) { box(it, "Behind") }
			awaitShownNode(scenario, Color.WHITE, 28, 30) { box(it, "Behind") }
		}
	}

	@Test
	fun aDrawingOverAnElementHasTheSizeThatTheHostLaidTheElementOutAt() {
		show { scenario ->
			awaitShownNode(scenario, GREEN, 50, 30) { box(it, "Over") }
			awaitShownNode(scenario, Color.RED, 70, 30) { box(it, "Over") }
		}
	}

	@Test
	fun contentIsDrawnWhereverADrawingPaintsIt() {
		show { scenario ->
			awaitShownNode(scenario, GREEN, 60, 10) { box(it, "Twice") }
			awaitShownNode(scenario, Color.WHITE, 60, 30) { box(it, "Twice") }
			awaitShownNode(scenario, HALF_GREEN, 60, 50, tolerance = 2) { box(it, "Twice") }
		}
	}

	@Test
	fun contentIsCombinedAsOnePictureWithWhatIsDrawnUnderIt() {
		show { scenario ->
			awaitShownNode(scenario, GREEN, 60, 30) { box(it, "Circle") }
			awaitShownNode(scenario, Color.WHITE, 30, 30) { box(it, "Circle") }
		}
	}

	@Test
	fun drawingsAroundAListAndAnElementAfterItThatAreShownAlreadyAreDrawnAndAreGoneOnceTheyAreTakenAway() {
		show { scenario ->
			awaitShownNode(scenario, GREEN, 10, 60) { box(it, "List") }
			onActivity(scenario) { click(it, "List") }
			awaitShownNode(scenario, Color.BLUE, 10, 60) { box(it, "List") }
			awaitShownNode(scenario, GREEN, 60, 60) { box(it, "List") }
			awaitShownNode(scenario, Color.RED, 98, 60) { box(it, "List") }
			onActivity(scenario) { click(it, "List") }
			awaitShownNode(scenario, GREEN, 10, 60) { box(it, "List") }
			awaitShownNode(scenario, GREEN, 98, 60) { box(it, "List") }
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

	private fun awaitFadedEdges(scenario: ActivityScenario<GpuiActivity>) {
		val half = Color.rgb(0x18, 0x50, 0xa8)
		awaitShownNode(scenario, Color.BLUE, 60, 0, tolerance = 8) { box(it, "List") }
		awaitShownNode(scenario, half, 60, 12, tolerance = 8) { box(it, "List") }
		awaitShownNode(scenario, GREEN, 60, 26) { box(it, "List") }
		awaitShownNode(scenario, GREEN, 60, 60) { box(it, "List") }
		awaitShownNode(scenario, GREEN, 60, 93) { box(it, "List") }
		awaitShownNode(scenario, half, 60, 107, tolerance = 8) { box(it, "List") }
		awaitShownNode(scenario, Color.BLUE, 60, 119, tolerance = 8) { box(it, "List") }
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
		const val TEXTS = 15
		val FOG = Color.rgb(102, 0, 0)
		val THIN_FOG = Color.rgb(179, 0, 0)
		val GREEN = 0xff30a050.toInt()
		val HALF_BLUE = Color.rgb(128, 128, 255)
		val HALF_GREEN = Color.rgb(151, 207, 167)
	}
}
