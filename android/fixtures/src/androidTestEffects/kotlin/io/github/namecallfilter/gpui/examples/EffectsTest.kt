package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.Build
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class EffectsTest {
	@Test
	fun aLinearGradientGoesBetweenItsStopsInsideTheCornersOfItsBox() {
		show { scenario ->
			awaitShownNode(scenario, Color.WHITE, 1, 1) { box(it, "Across") }
			awaitShownNode(scenario, Color.RED, 20, 30) { box(it, "Across") }
			awaitMix(scenario, (60.5f / 120 - 0.25f) / 0.5f, 60, 30, "Across")
			awaitMix(scenario, (75.5f / 120 - 0.25f) / 0.5f, 75, 5, "Across")
			awaitShownNode(scenario, Color.BLUE, 100, 30) { box(it, "Across") }
		}
	}

	@Test
	fun aLinearGradientIsTurnedAsItsBoxIsStretched() {
		show { scenario ->
			awaitMix(scenario, 0f, 1, 58, "Corner")
			awaitMix(scenario, 0.174f, 2, 2, "Corner")
			awaitMix(scenario, 0.5f, 60, 30, "Corner")
			awaitMix(scenario, 0.826f, 117, 57, "Corner")
			awaitMix(scenario, 1f, 118, 1, "Corner")
		}
	}

	@Test
	fun aRadialGradientGoesOutFromItsCenterAsFarInEachDirection() {
		show { scenario ->
			awaitMix(scenario, 0.024f, 30, 30, "Radial")
			awaitMix(scenario, 15.5f / 30, 45, 30, "Radial")
			awaitMix(scenario, 15.5f / 30, 30, 45, "Radial")
			awaitMix(scenario, 14.5f / 30, 15, 30, "Radial")
			awaitShownNode(scenario, Color.BLUE, 62, 30) { box(it, "Radial") }
			awaitShownNode(scenario, Color.BLUE, 118, 1) { box(it, "Radial") }
		}
	}

	@Test
	fun aPressedColorCoversTheGradientUntilTheFingerGoesUp() {
		show { scenario ->
			val text = texts(scenario) { true }.single { it.text == "Pressed" }
			val down = SystemClock.uptimeMillis()
			touch(text, MotionEvent.ACTION_DOWN, down)
			try {
				awaitShownNode(scenario, GREEN, 60, 30) { box(it, "Pressed") }
			} finally {
				touch(text, MotionEvent.ACTION_UP, down)
			}
			awaitMix(scenario, 60.5f / 120, 60, 30, "Pressed")
		}
	}

	@Test
	fun aBrushFillsABorderOverTheWholeBoxAndAPressedColorCoversIt() {
		show { scenario ->
			awaitMix(scenario, 3.5f / 120, 3, 30, "Bordered")
			awaitMix(scenario, 60.5f / 120, 60, 3, "Bordered")
			awaitMix(scenario, 117.5f / 120, 117, 30, "Bordered")
			awaitShownNode(scenario, Color.WHITE, 60, 30) { box(it, "Bordered") }

			val text = texts(scenario) { true }.single { it.text == "Bordered" }
			val down = SystemClock.uptimeMillis()
			touch(text, MotionEvent.ACTION_DOWN, down)
			try {
				awaitShownNode(scenario, GREEN, 60, 3) { box(it, "Bordered") }
			} finally {
				touch(text, MotionEvent.ACTION_UP, down)
			}
			awaitMix(scenario, 60.5f / 120, 60, 3, "Bordered")
		}
	}

	@Test
	fun aSweepAndAnImageFillABoxAndAnImageItsBorderUntilTheBorderGoes() {
		show { scenario ->
			awaitShownNode(scenario, Color.RED, 45, 30) { box(it, "Swept") }
			awaitShownNode(scenario, Color.BLUE, 15, 30) { box(it, "Swept") }

			val halfRed = Color.rgb(255, 128, 128)
			val halfBlue = Color.rgb(128, 128, 255)
			awaitShownNode(scenario, Color.RED, 3, 30) { box(it, "Pictured") }
			awaitShownNode(scenario, halfRed, 20, 30, tolerance = 2) { box(it, "Pictured") }
			awaitShownNode(scenario, halfBlue, 100, 30, tolerance = 2) { box(it, "Pictured") }
			awaitShownNode(scenario, Color.BLUE, 117, 30) { box(it, "Pictured") }

			swap(scenario, "Shaped", "Whole")
			awaitShownNode(scenario, halfRed, 3, 30, tolerance = 2) { box(it, "Pictured") }
			awaitShownNode(scenario, halfBlue, 117, 30, tolerance = 2) { box(it, "Pictured") }

			swap(scenario, "Whole", "Shaped")
			awaitShownNode(scenario, Color.RED, 3, 30) { box(it, "Pictured") }
		}
	}

	@Test
	fun aTextOnAStillScreenIsFilledWithAnImageOnceItIsLoaded() {
		show { scenario ->
			swap(scenario, "Shaped", "Whole")
			awaitShownNode(scenario, GREEN, 20, 10, tolerance = 2) { box(it, "Pictured") }
		}
	}

	@Test
	fun aShapeStretchedToABoxCutsItsBorderAndWhatIsInIt() {
		show { scenario ->
			awaitShownNode(scenario, Color.WHITE, 20, 10) { box(it, "Cut") }
			awaitShownNode(scenario, Color.WHITE, 100, 50) { box(it, "Cut") }
			awaitShownNode(scenario, BLUE, 60, 3) { box(it, "Cut") }
			awaitShownNode(scenario, GREEN, 40, 15) { box(it, "Cut") }
			awaitShownNode(scenario, GREEN, 60, 20) { box(it, "Cut") }
			awaitShownNode(scenario, Color.WHITE, 60, 30) { box(it, "Cut") }
			awaitShownNode(scenario, Color.WHITE, 50, 26) { box(it, "Cut") }
		}
	}

	@Test
	fun aShapeCutsATextInputAndItsBorder() {
		show { scenario ->
			awaitShown(scenario, Color.WHITE, 20, 10, view = ::input)
			awaitShown(scenario, BLUE, 60, 3, view = ::input)
			awaitShown(scenario, GREEN, 80, 15, view = ::input)
		}
	}

	@Test
	fun aBoxThatLosesItsShapeAndItsGradientIsDrawnWholeAndGetsThemBack() {
		show { scenario ->
			awaitShownNode(scenario, Color.RED, 20, 30) { box(it, "Across") }
			awaitShownNode(scenario, Color.WHITE, 2, 2) { box(it, "Shaped") }
			awaitMix(scenario, 40.5f / 120, 40, 20, "Shaped")

			swap(scenario, "Shaped", "Whole")
			awaitShownNode(scenario, Color.BLUE, 20, 30) { box(it, "Across") }
			awaitShownNode(scenario, GREEN, 2, 2) { box(it, "Whole") }
			awaitShownNode(scenario, GREEN, 60, 30) { box(it, "Whole") }

			swap(scenario, "Whole", "Shaped")
			awaitShownNode(scenario, Color.WHITE, 2, 2) { box(it, "Shaped") }
			awaitMix(scenario, 40.5f / 120, 40, 20, "Shaped")
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.S)
	fun aBlurSpreadsPastItsBox() {
		show { scenario ->
			awaitGray(scenario, 0, 60, 30, "Blurred")
			awaitGray(scenario, 136, -1, 30, "Blurred")
			awaitGray(scenario, 209, -6, 30, "Blurred")
			awaitGray(scenario, 248, -12, 30, "Blurred")
			awaitGray(scenario, 209, 60, 65, "Blurred")
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.S)
	fun aBlurOfARoundBoxSpreadsPastItsCornersAndComesAndGoes() {
		show { scenario ->
			awaitSharp(scenario, "Round")

			swap(scenario, "Shaped", "Whole")
			awaitGray(scenario, 209, 60, -6, "Round")
			awaitGray(scenario, 136, 60, -1, "Round")
			awaitGray(scenario, 248, 1, 1, "Round")

			swap(scenario, "Whole", "Shaped")
			awaitSharp(scenario, "Round")
		}
	}

	@Test
	@SdkSuppress(maxSdkVersion = Build.VERSION_CODES.R)
	fun aBoxWithABlurIsDrawnSharpBeforeAndroid12() {
		show { scenario ->
			awaitSharp(scenario, "Blurred")
			awaitSharp(scenario, "Round")
			awaitShownNode(scenario, Color.WHITE, 1, 1) { box(it, "Round") }

			swap(scenario, "Shaped", "Whole")
			awaitSharp(scenario, "Round")
			awaitShownNode(scenario, Color.WHITE, 1, 1) { box(it, "Round") }
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.S)
	fun aBlurThatClampsReadsTheEdgesOfItsBoxPastThemSoTheyStayAsDarkAsItsMiddle() {
		show { scenario ->
			awaitGray(scenario, 0, 60, 30, "Clamped")
			awaitGray(scenario, 0, 60, 1, "Clamped")
			awaitGray(scenario, 0, 1, 1, "Clamped")
			awaitGray(scenario, 104, 60, 1, "Blurred")
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.S)
	fun aRenderEffectThatTheHostRegisteredDrawsTheViewAfterItsBlur() {
		show { scenario ->
			awaitShownNode(scenario, BLUE, 60, 30, tolerance = 6) { box(it, "Hazy") }
			awaitShownNode(scenario, Color.rgb(209, 209, 255), 60, -6, tolerance = 6) { box(it, "Hazy") }
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.S)
	fun aRenderEffectIsMadeAgainForTheSizeOfItsView() {
		show { scenario ->
			awaitShownNode(scenario, Color.WHITE, 30, 30) { box(it, "Shifted") }
			awaitShownNode(scenario, Color.BLACK, 90, 30) { box(it, "Shifted") }
		}
	}

	@Test
	@SdkSuppress(maxSdkVersion = Build.VERSION_CODES.R)
	fun aViewIsDrawnWithoutItsRenderEffectBeforeAndroid12() {
		show { scenario ->
			awaitShownNode(scenario, Color.BLACK, 30, 30) { box(it, "Shifted") }
			awaitSharp(scenario, "Hazy")
		}
	}

	@Test
	fun aDecoratorThatTheHostRegisteredSetsTheOutlineThatItsViewIsCutTo() {
		show { scenario ->
			// The decorator cuts the box to the circle 30 dp inside its sides.
			awaitShownNode(scenario, GREEN, 60, 30) { box(it, "Oval") }
			awaitShownNode(scenario, GREEN, 60, 3) { box(it, "Oval") }
			awaitShownNode(scenario, Color.WHITE, 25, 30) { box(it, "Oval") }
			awaitShownNode(scenario, Color.WHITE, 36, 6) { box(it, "Oval") }
		}
	}

	@Test
	fun aCanvasCommandThatTheHostRegisteredDrawsInItsBoundsWithItsNumbers() {
		show { scenario ->
			// The command draws a disc of the radius of its number, 20 dp, in the middle of the canvas.
			awaitShownNode(scenario, BLUE, 60, 30) { box(it, "Disc") }
			awaitShownNode(scenario, BLUE, 60, 47) { box(it, "Disc") }
			awaitShownNode(scenario, Color.WHITE, 60, 54) { box(it, "Disc") }
			awaitShownNode(scenario, Color.WHITE, 85, 30) { box(it, "Disc") }
		}
	}

	private fun awaitSharp(scenario: ActivityScenario<GpuiActivity>, label: String) {
		awaitShownNode(scenario, Color.WHITE, 60, -2) { box(it, label) }
		awaitShownNode(scenario, Color.BLACK, 60, 1) { box(it, label) }
	}

	private fun awaitGray(scenario: ActivityScenario<GpuiActivity>, level: Int, x: Int, y: Int, label: String) =
		awaitShownNode(scenario, Color.rgb(level, level, level), x, y, tolerance = 6) { box(it, label) }

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			// The app keeps the box that an earlier activity left.
			if (texts(scenario) { it.size == TEXTS }.any { it.text == "Whole" }) swap(scenario, "Whole", "Shaped")
			check(scenario)
		}
	}

	private fun input(activity: GpuiActivity): View =
		box(activity, "Across").host.let { it.getChildAt(it.childCount - 1) }

	private fun swap(scenario: ActivityScenario<GpuiActivity>, label: String, other: String) {
		onActivity(scenario) { click(it, label) }
		texts(scenario) { texts -> texts.any { it.text == other } }
	}

	private fun awaitMix(scenario: ActivityScenario<GpuiActivity>, blue: Float, x: Int, y: Int, label: String) {
		val color = Color.rgb(1 - blue, 0f, blue)
		// A pixel's middle can be half a dp off, which is 4 levels where a gradient goes from red to blue in 30 dp.
		awaitShownNode(scenario, color, x, y, tolerance = 6) { box(it, label) }
	}

	private companion object {
		const val TEXTS = 17
		val BLUE = Color.BLUE
		val GREEN = 0xff30a050.toInt()
	}
}
