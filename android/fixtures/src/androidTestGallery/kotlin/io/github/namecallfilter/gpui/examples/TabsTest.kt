package io.github.namecallfilter.gpui.examples

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import android.os.SystemClock
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.widget.HorizontalScrollView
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
import kotlin.math.max

@RunWith(AndroidJUnit4::class)
class TabsTest {
	@Test
	fun aTapOnATabSelectsItAndClicksItAndOneOnADisabledTabDoesNot() {
		show { scenario ->
			tap(text(scenario, "Disabled"))
			for ((index, label) in listOf("Trips", "More", "Reviews", "Expand", "Month").withIndex()) {
				tap(text(scenario, label))
				clicked(scenario, index + 1, label)
				assertTrue("$label is selected", onActivity(scenario) { tab(it, label).createAccessibilityNodeInfo().isSelected })
			}
			val disabled = onActivity(scenario) { tab(it, "Disabled").createAccessibilityNodeInfo() }
			assertFalse("the disabled tab is not selected", disabled.isSelected)
			assertFalse("the disabled tab is told it is disabled", disabled.isEnabled)
		}
	}

	@Test
	fun aServiceReadsEachTabsPlaceInItsRowWhichFollowsATabAddedAndTakenAway() = asAScreenReader {
		show { scenario ->
			awaitPlaces(listOf("Day", "Week", "Month"))
			tap(text(scenario, "Add Year"))
			awaitPlaces(listOf("Day", "Week", "Month", "Year"))
			tap(text(scenario, "Remove Year"))
			awaitPlaces(listOf("Day", "Week", "Month"))
		}
	}

	@Test
	fun eachIndicatorIsUnderItsRowsSelectedTabAsWideAsItsContentOrTheTab() {
		show { scenario ->
			val least = MIN_INDICATOR * density(scenario)
			for (label in PRIMARY_FIRSTS) {
				awaitIndicator(scenario, label) { tab, content -> under(tab, max(content.width().toFloat(), least)) }
			}
			for (label in SECONDARY_FIRSTS) {
				awaitIndicator(scenario, label) { tab, _ -> tab.left.toFloat() to tab.right.toFloat() }
			}
		}
	}

	@Test
	fun aPrimaryIndicatorSlidesToTheTabThatBecomesSelectedAndTakesItsContentsWidth() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val least = MIN_INDICATOR * density(scenario)
			val expected = { tab: Rect, content: Rect -> under(tab, max(content.width().toFloat(), least)) }
			val from = awaitIndicator(scenario, "Flights", expected)
			tap(text(scenario, "Explore"))
			val to = now { activity -> expected(onScreen(tab(activity, "Explore")), content(activity, "Explore")) }
			val centers = ArrayList<Float>()
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (true) {
				val sides = now { activity -> sides(onScreen(bar(activity, "Flights"))) }
				centers += (sides.first + sides.second) / 2
				if (near(sides, to)) break
				check(SystemClock.uptimeMillis() < deadline) { "the indicator went through $centers and is not at $to" }
				SystemClock.sleep(16)
			}
			val start = (from.first + from.second) / 2
			val end = (to.first + to.second) / 2
			val between = centers.filter { abs(it - start) > TOLERANCE && abs(it - end) > TOLERANCE }
			assertTrue("the indicator slides from $start to $end through $centers", between.isNotEmpty())
		}
	}

	@Test
	fun aScrollableRowGlidesToHaveTheTabThatBecomesSelectedInItsMiddle() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val lefts = everyFrame({ tab(it, "Books") }, ::screenLeft) { click(tab(it, "Books"), "Books") }

			val (tab, row) = onActivity(scenario) { onScreen(tab(it, "Books")) to onScreen(scroller(it, "Books")) }
			assertEquals("Books is in the middle of its row", row.exactCenterX(), tab.exactCenterX(), TOLERANCE)
			assertTrue("Books glides there, through $lefts", glided(lefts))
			val least = MIN_INDICATOR * density(scenario)
			awaitIndicator(scenario, "Books") { at, content -> under(at, max(content.width().toFloat(), least)) }
		}
	}

	@Test
	fun aScrollableRowGlidesNoFurtherThanItsEnd() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val lefts = everyFrame({ tab(it, "August") }, ::screenLeft) { click(tab(it, "August"), "August") }

			val (tab, row) = onActivity(scenario) { onScreen(tab(it, "August")) to onScreen(scroller(it, "August")) }
			val edge = EDGE_PADDING * density(scenario)
			assertEquals("the last tab ends 52 dp before the row does", row.right - edge, tab.right.toFloat(), TOLERANCE)
			assertTrue("August glides there, through $lefts", glided(lefts))
			awaitIndicator(scenario, "August") { at, _ -> sides(at) }
		}
	}

	@Test
	fun aTabWithAnIconHasItsTextsBaselineAndItsIconWhereUpstreamsBaselinesPutThem() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val metrics = activity.resources.displayMetrics
				val iconDistance = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, ICON_DISTANCE_FROM_BASELINE, metrics)
				for (label in ICON_TABS) {
					val tab = onScreen(tab(activity, label))
					val icon = onScreen(neighborNode(activity, label, -1))
					val text = textNode(activity, label)
					val baseline = onScreen(text).top + inkBottom(text)
					val tolerance = BASELINE_TOLERANCE * metrics.density
					val above = (tab.bottom - baseline).toFloat()
					assertEquals("$label's baseline is 17 dp above its bottom", TEXT_BASELINE * metrics.density, above, tolerance)
					assertEquals("$label's icon is 20 sp above its baseline", iconDistance, (baseline - icon.bottom).toFloat(), tolerance)
				}
			}
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Tabs")
			texts(scenario) { texts -> texts.any { it.text == "Clicks: 0" } }
			check(scenario)
		}
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label }

	private fun tab(activity: GpuiActivity, label: String): View = element(activity, label)

	private fun content(activity: GpuiActivity, label: String): Rect {
		val tab = tab(activity, label) as ViewGroup
		val flat = gpuiView(activity).inspectNodes().filter { it.host === tab && (it.kind == GpuiView.FlatInspection.KIND_TEXT || it.kind == GpuiView.FlatInspection.KIND_SVG) }
		val parts = (0 until tab.childCount).map { onScreen(tab.getChildAt(it)) } + flat.map(::onScreen)
		return parts.reduce { all, next -> all.apply { union(next) } }
	}

	private fun screenLeft(view: View): Int = IntArray(2).also(view::getLocationOnScreen)[0]

	private fun glided(lefts: List<Int>): Boolean {
		val (from, to) = lefts.first() to lefts.last()
		return lefts.count { it > minOf(from, to) && it < maxOf(from, to) } >= 3
	}

	private fun scroller(activity: GpuiActivity, label: String): View =
		generateSequence(tab(activity, label).parent) { it.parent }.filterIsInstance<HorizontalScrollView>().first()

	private fun bar(activity: GpuiActivity, label: String): View {
		val row = tab(activity, label).parent as ViewGroup
		val indicator = row.getChildAt(row.childCount - 1)
		return if (indicator is ViewGroup && indicator.childCount > 0) indicator.getChildAt(0) else indicator
	}

	private fun density(scenario: ActivityScenario<GpuiActivity>): Float = onActivity(scenario) { it.resources.displayMetrics.density }

	private fun under(tab: Rect, width: Float): Pair<Float, Float> = (tab.exactCenterX() - width / 2) to (tab.exactCenterX() + width / 2)

	private fun sides(rect: Rect): Pair<Float, Float> = rect.left.toFloat() to rect.right.toFloat()

	private fun near(sides: Pair<Float, Float>, expected: Pair<Float, Float>): Boolean =
		abs(sides.first - expected.first) <= TOLERANCE && abs(sides.second - expected.second) <= TOLERANCE

	private fun awaitIndicator(
		scenario: ActivityScenario<GpuiActivity>,
		label: String,
		expected: (Rect, Rect) -> Pair<Float, Float>,
	): Pair<Float, Float> {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val (bar, tab, want) = onActivity(scenario) { activity ->
				val tab = onScreen(tab(activity, label))
				Triple(onScreen(bar(activity, label)), tab, expected(tab, content(activity, label)))
			}
			val height = INDICATOR_HEIGHT * density(scenario)
			if (near(sides(bar), want) && abs(bar.height() - height) <= 1 && abs(bar.bottom - tab.bottom) <= 1) return want
			check(SystemClock.uptimeMillis() < deadline) { "$label's indicator is at $bar, not at $want and 3 dp tall at the bottom of $tab" }
			SystemClock.sleep(50)
		}
	}

	private fun awaitPlaces(labels: List<String>) =
		awaitItems(labels, labels.indices.map { place(0, it, it == 0, 1, labels.size) }, ::place)

	private fun clicked(scenario: ActivityScenario<GpuiActivity>, clicks: Int, label: String) {
		texts(scenario) { texts -> texts.any { it.text == "Clicks: $clicks, the last on $label" } }
	}

	private fun inkBottom(text: GpuiView.FlatInspection): Int {
		val bitmap = Bitmap.createBitmap(text.width, text.height, Bitmap.Config.ARGB_8888)
		text.draw(Canvas(bitmap))
		val inked = (0 until bitmap.height).last { y -> (0 until bitmap.width).any { x -> Color.alpha(bitmap.getPixel(x, y)) >= 0x80 } }
		return inked + 1
	}

	private companion object {
		val PRIMARY_FIRSTS = listOf("Flights", "New", "Add", "Home")

		val SECONDARY_FIRSTS = listOf("Overview", "Day", "January")

		const val EDGE_PADDING = 52

		val ICON_TABS = listOf("New", "More", "Close")

		const val MIN_INDICATOR = 24

		const val INDICATOR_HEIGHT = 3

		const val TEXT_BASELINE = 17f

		const val ICON_DISTANCE_FROM_BASELINE = 20f

		const val BASELINE_TOLERANCE = 1f

		const val TOLERANCE = 2f

		// Scale duration so slow emulator frames (100–300 ms apart) still observe mid-animation state.
		const val SLOW = 10
	}
}
