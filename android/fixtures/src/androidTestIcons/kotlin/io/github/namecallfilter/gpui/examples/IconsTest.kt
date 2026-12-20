package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.graphics.Rect
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class IconsTest {
	@Test
	fun anIconIsAsWideAsItsElementInTheMiddleOfItInItsColor() {
		val (inASquare, wide) = read { icons -> Drawn(icons[IN_A_SQUARE]) to Drawn(icons[WIDE]) }
		assertEquals(
			"the icon is 40 by 20 dp, in the middle of the square, and its left half is covered",
			listOf(CLEAR, Color.RED, CLEAR, CLEAR),
			inASquare.at(5 to 5, 5 to 20, 30 to 20, 5 to 35),
		)
		assertEquals(
			"the icon is as large as its element",
			listOf(Color.RED, Color.RED, CLEAR),
			wide.at(5 to 2, 35 to 37, 45 to 20),
		)
	}

	@Test
	fun anIconTallerThanItsElementIsDrawnPastItUnlessItsElementHidesWhatOverflowsIt() {
		val (past, cut) = read { icons -> listOf(TALL, CUT).map { drawnAround(icons[it], 4) } }
		assertEquals(
			"the element is in 4 dp of room, which the icon is drawn over",
			listOf(Color.RED, Color.RED, Color.RED),
			past.at(24 to 2, 24 to 24, 24 to 46),
		)
		assertEquals(
			"the element hides what overflows it, so the screen shows in the room around it",
			listOf(Color.WHITE, Color.RED, Color.WHITE),
			cut.at(24 to 2, 24 to 24, 24 to 46),
		)
	}

	@Test
	fun aMaterialSymbolIsDrawnFromItsViewBoxAboveTheOrigin() {
		val add = read { icons -> Drawn(icons[SYMBOL]) }
		assertEquals(
			"the plus fills its middle across 560 of the symbol's 960 units, which start 960 above the origin",
			listOf(Color.RED, Color.RED, Color.RED, CLEAR, CLEAR),
			add.at(20 to 20, 20 to 10, 10 to 20, 5 to 5, 12 to 12),
		)
	}

	@Test
	fun anIconInItsOwnColorsShowsThemWithNoColorOfItsElement() {
		val (asWide, filled) = read { icons -> Drawn(icons[OWN_COLORS]) to Drawn(icons[OWN_COLORS_FILLED]) }
		assertEquals(
			"the icon is 40 by 20 dp in the middle of the square, red on its left and blue on its right",
			listOf(CLEAR, Color.RED, Color.BLUE, CLEAR),
			asWide.at(5 to 5, 5 to 20, 30 to 20, 30 to 35),
		)
		assertEquals("the icon is stretched to the square", listOf(Color.RED, Color.RED, Color.BLUE, Color.BLUE), filled.at(5 to 5, 5 to 35, 30 to 5, 30 to 35))
	}

	@Test
	fun anIconThatCoversItsElementIsCutToIt() {
		val covers = read { icons -> drawnAround(icons[COVERS], 4) }
		// The icon is 80 by 40 dp, and its left quarter is covered, which reaches 20 dp left of the element.
		assertEquals(
			"the covered half of the icon is in the left half of the element, and the room around it shows the screen",
			listOf(Color.WHITE, Color.RED, Color.RED, Color.WHITE),
			covers.at(1 to 24, 10 to 24, 19 to 9, 40 to 24),
		)
	}

	@Test
	fun anIconWithNoColorOfItsOwnNoAssetOrAnAssetThatIsNotAnSvgShowsNothing() {
		val drawn = read { icons -> listOf(NO_COLOR, MISSING, NOT_AN_SVG).map { Drawn(icons[it]).at(5 to 20, 30 to 20) } }
		assertEquals(List(3) { listOf(CLEAR, CLEAR) }, drawn)
	}

	@Test
	fun anIconThatAClickGivesAnotherColorAndWidthIsDrawnAgainInThem() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			// The app keeps its state from the activities of earlier tests.
			val before = texts(scenario, ::laidOut) { true }.single().text.removePrefix("Clicked ").toInt()

			tap(icon(scenario, CLICKED))
			assertShowsClicks(scenario, before + 1)

			tap(icon(scenario, CLICKED))
			assertShowsClicks(scenario, before + 2)
		}
	}

	@Test
	fun anIconThatAClickGivesAnotherAssetOrColorShowsItInPlace() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = texts(scenario, ::laidOut) { true }.single().text.removePrefix("Clicked ").toInt()
			for (clicks in before + 1..before + 2) {
				tap(icon(scenario, CLICKED))
				texts(scenario, ::laidOut) { it.single().text == "Clicked $clicks" }
				val swapped = onActivity(scenario) { activity -> Drawn(icons(activity)[SWAPPED]).at(5 to 5, 5 to 20, 30 to 20) }
				if (clicks % 2 == 0) {
					assertEquals("the icon shows the half covered asset", listOf(CLEAR, Color.RED, CLEAR), swapped)
				} else {
					assertEquals("the icon shows the tall asset, which covers it", listOf(Color.RED, Color.RED, Color.RED), swapped)
				}
				awaitShownNode(scenario, if (clicks % 2 == 0) Color.RED else Color.BLUE, 5, 20) { icons(it)[RECOLORED] }
			}
		}
	}

	private fun assertShowsClicks(scenario: ActivityScenario<GpuiActivity>, clicks: Int) {
		texts(scenario, ::laidOut) { it.single().text == "Clicked $clicks" }
		val (size, drawn) = onActivity(scenario) { activity -> icons(activity)[CLICKED].let { Size(it) to Drawn(it) } }
		if (clicks % 2 == 0) {
			assertTrue("the icon is ${size.width} by ${size.height} pixels", size.isDp(40, 40))
			assertEquals(listOf(CLEAR, Color.RED, CLEAR), drawn.at(5 to 5, 5 to 20, 30 to 20))
		} else {
			assertTrue("the icon is ${size.width} by ${size.height} pixels", size.isDp(80, 40))
			assertEquals(listOf(Color.BLUE, Color.BLUE, CLEAR), drawn.at(5 to 2, 35 to 37, 45 to 20))
		}
	}

	private fun <T> read(read: (List<GpuiView.FlatInspection>) -> T): T =
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::laidOut) { true }
			onActivity(scenario) { read(icons(it)) }
		}

	private fun icon(scenario: ActivityScenario<GpuiActivity>, index: Int): Text =
		onActivity(scenario) { activity -> Text("", Rect().also { icons(activity)[index].globalVisibleRect(it) }) }

	private fun laidOut(activity: GpuiActivity): Boolean =
		icons(activity).size == ICONS && !activity.findViewById<View>(android.R.id.content).isLayoutRequested

	private fun icons(activity: GpuiActivity): List<GpuiView.FlatInspection> =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_SVG)

	private companion object {
		// The icons of the app, left to right and top to bottom.
		const val IN_A_SQUARE = 0
		const val WIDE = 1
		const val TALL = 2
		const val NO_COLOR = 3
		const val MISSING = 4
		const val NOT_AN_SVG = 5
		const val SWAPPED = 6
		const val RECOLORED = 7
		const val CLICKED = 8
		const val CUT = 9
		const val SYMBOL = 10
		const val OWN_COLORS = 11
		const val OWN_COLORS_FILLED = 12
		const val COVERS = 13
		const val ICONS = 14

		const val CLEAR = 0
	}
}
