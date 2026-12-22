package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.core.widget.NestedScrollView
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class ViewportTest {
	@Test
	fun theStateHasWhereTheListAndARowAreInTheWindowAndWhetherTheListIsAtItsEnd() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = atTop(scenario)
			assertEquals("End Some(false)", start[END].text)
			assertEquals("First above Some(false)", start[FIRST_ABOVE].text)
			assertEquals("Last below Some(true)", start[LAST_BELOW].text)
			assertSame(onActivity(scenario) { frameOf(it, list(it)) }, start.frame(VIEWPORT))
			assertSame(onActivity(scenario) { frameOf(it, row(it, TRACKED)) }, start.frame(TRACKED_ROW))

			scenario.onActivity { (list(it) as RecyclerView).scrollBy(0, 3_000_000) }
			val end = shown(scenario) { it[END].text == "End Some(true)" }
			assertEquals("First above Some(true)", end[FIRST_ABOVE].text)
			assertEquals("Last below Some(false)", end[LAST_BELOW].text)
			assertEquals("the tracked row is out of sight", "Row $TRACKED none", end[TRACKED_ROW].text)
		}
	}

	@Test
	fun scrollByScrollsTheListThatFarFromWhereItIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = atTop(scenario)
			val top = start.frame(TRACKED_ROW)[1]

			tap(start[DOWN])
			val down = shown(scenario) { it.frame(TRACKED_ROW)[1] != top }
			assertSame(listOf(top - 100f), listOf(down.frame(TRACKED_ROW)[1]))
			assertSame(onActivity(scenario) { frameOf(it, row(it, TRACKED)) }, down.frame(TRACKED_ROW))

			val downTop = down.frame(TRACKED_ROW)[1]
			tap(start[UP])
			val up = shown(scenario) { it.frame(TRACKED_ROW)[1] != downTop }
			assertSame(listOf(top), listOf(up.frame(TRACKED_ROW)[1]))

			scenario.onActivity { (list(it) as RecyclerView).scrollBy(0, 3_000_000) }
			shown(scenario) { it[END].text == "End Some(true)" }
			val before = onActivity(scenario) { row(it, LINES - 2).top }
			tap(start[UP])
			shown(scenario) { it[END].text == "End Some(false)" }
			val moved = onActivity(scenario) { row(it, LINES - 2).top } - before
			assertTrue("the rows moved 100 dp toward the end of the list, not $moved px", abs(moved - dp(scenario, 100f)) <= 1f)
		}
	}

	@Test
	fun theAppIsToldOfRowsThatAnAnimationMovesAsTheyStartToMoveAndOnceTheyAreAtRest() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			atTop(scenario)
			val frames = frames({ activity -> row(activity, TRACKED).top to toldOfTracked(activity) }) { click(it, "Grow") }
			val tops = frames.map { it.first }.distinct()
			val told = frames.map { it.second }.distinct()
			assertTrue("the rows move through $tops", tops.size > 5)
			// Where the row was, as it starts to move, as the row at the end of the list goes out of sight, and at rest.
			assertTrue("the app is told $told", told.size <= 4)
			assertSame(onActivity(scenario) { frameOf(it, row(it, TRACKED)) }, shown(scenario) { true }.frame(TRACKED_ROW))
			frames({ row(it, TRACKED).top }) { click(it, "Grow") }
		}
	}

	@Test
	fun theAppIsToldWhereRowsThatSlideForAnInsertedOneEndUp() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val top = atTop(scenario).frame(TRACKED_ROW)[1]
			val slid = frames({ row(it, TRACKED + 1).translationY }) { click(it, "Insert") }
			assertTrue("the rows slide through $slid", slid.distinct().size > 5)
			assertSame(listOf(top), listOf(shown(scenario) { true }.frame(TRACKED_ROW)[1]))
			assertSame(onActivity(scenario) { frameOf(it, row(it, TRACKED)) }, shown(scenario) { true }.frame(TRACKED_ROW))
			frames({ row(it, 0).top }) { click(it, "Insert") }
		}
	}

	@Test
	fun theAppIsToldWhereTheListIsWhileItScrollsTheListInEachFrame() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			atTop(scenario)
			scenario.onActivity { click(it, "Run") }
			val end = shown(scenario) { it[END].text == "End Some(true)" }
			assertEquals("First above Some(true)", end[FIRST_ABOVE].text)
			assertFalse(onActivity(scenario) { list(it).canScrollVertically(1) })
		}
	}

	@Test
	fun aListWithoutRowsHasNoEndToScrollTo() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			atTop(scenario)
			scenario.onActivity { click(it, "Clear") }
			texts(scenario) { it.size == ROWS && it[END].text == "End None" }
			scenario.onActivity { click(it, "Clear") }
			shown(scenario) { it[END].text == "End Some(false)" }
		}
	}

	@Test
	fun theAppIsToldWhereAListIsThatWhatComesAboveItMoves() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val top = atTop(scenario).frame(VIEWPORT)[1]
			scenario.onActivity { click(it, "Banner") }
			val moved = shown(scenario) { it.frame(VIEWPORT)[1] != top }
			assertSame(onActivity(scenario) { frameOf(it, list(it)) }, moved.frame(VIEWPORT))
			assertSame(onActivity(scenario) { frameOf(it, row(it, TRACKED)) }, moved.frame(TRACKED_ROW))
			// The page moves, and the list of tiles stays where it is in it.
			assertSame(onActivity(scenario) { frameOf(it, tiles(it)) }, moved.frame(TILES))
			scenario.onActivity { click(it, "Banner") }
			shown(scenario) { it.frame(VIEWPORT)[1] == top }
		}
	}

	@Test
	fun aStaggeredListIsAtItsEndOnceEachOfItsLanesIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			assertEquals("Tiles end Some(false)", atTop(scenario)[TILES_END].text)
			scenario.onActivity { tiles(it).scrollBy(0, 3_000_000) }
			shown(scenario) { it[TILES_END].text == "Tiles end Some(true)" }
			scenario.onActivity { tiles(it).scrollBy(0, -3_000_000) }
			shown(scenario) { it[TILES_END].text == "Tiles end Some(false)" }
		}
	}

	@Test
	fun aListThatIsScrolledByADistanceAsItGlidesStopsThatFarFromWhereItIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			atTop(scenario)
			scenario.onActivity { click(it, "Glide") }
			shown(scenario) { it[FIRST_ABOVE].text == "First above Some(true)" }
			val top = onActivity(scenario) { (list(it) as RecyclerView).findViewHolderForAdapterPosition(GLIDED_TO)?.itemView?.top }
			assertNotEquals("the list does not glide on to row $GLIDED_TO", 0, top)
		}
	}

	@Test
	fun whatIsLeftOfADistanceAtTheEndOfAListUnderAFingerDoesNotScrollThePageItIsOn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			atTop(scenario)
			scenario.onActivity { tiles(it).scrollBy(0, -3_000_000) }
			shown(scenario) { it[TILES_END].text == "Tiles end Some(false)" }
			val finger = onActivity(scenario) { Text("", Rect().also(tiles(it)::getGlobalVisibleRect)) }
			val down = SystemClock.uptimeMillis()
			touch(finger, MotionEvent.ACTION_DOWN, down)
			scenario.onActivity { click(it, "Tiles down") }
			shown(scenario) { it[TILES_END].text == "Tiles end Some(true)" }
			assertEquals(0, onActivity(scenario) { page(it).scrollY })
			touch(finger, MotionEvent.ACTION_UP, down)
		}
	}

	private fun page(activity: GpuiActivity): NestedScrollView {
		val root = list(activity).parent as ViewGroup
		return (0 until root.childCount).firstNotNullOf { root.getChildAt(it) as? NestedScrollView }
	}

	private fun tiles(activity: GpuiActivity): RecyclerView = (page(activity).getChildAt(0) as ViewGroup).getChildAt(0) as RecyclerView

	private fun toldOfTracked(activity: GpuiActivity): String =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT_AND_INPUT).firstNotNullOf { node ->
			node.text?.takeIf { it.startsWith("Row $TRACKED ") }
		}

	// The app keeps its window, and the list in it, from one test to the next.
	private fun atTop(scenario: ActivityScenario<GpuiActivity>): List<Text> {
		// The app scrolls the list of a new Activity to where the last one had it.
		shown(scenario) { true }
		scenario.onActivity { (list(it) as RecyclerView).scrollBy(0, -3_000_000) }
		return shown(scenario) { it[TRACKED_ROW].text != "Row $TRACKED none" && it[FIRST_ABOVE].text == "First above Some(false)" }
	}

	private fun shown(scenario: ActivityScenario<GpuiActivity>, ready: (List<Text>) -> Boolean): List<Text> =
		texts(scenario, { rowsShown(it) && atRest(it) }) { it.size > ROWS && ready(it) }

	private fun List<Text>.frame(index: Int): List<Float> = this[index].text.split(' ').takeLast(4).map(String::toFloat)

	private fun row(activity: GpuiActivity, row: Int): View =
		checkNotNull((list(activity) as RecyclerView).findViewHolderForAdapterPosition(row)) { "row $row is not laid out" }.itemView

	// Where `view` is in the app's window, in dp, as the app is told.
	private fun frameOf(activity: GpuiActivity, view: View): List<Float> {
		val at = IntArray(2).also(view::getLocationInWindow)
		val host = IntArray(2).also(gpuiView(activity)::getLocationInWindow)
		val density = view.resources.displayMetrics.density
		return listOf(at[0] - host[0], at[1] - host[1], view.width, view.height).map { it / density }
	}

	private fun dp(scenario: ActivityScenario<GpuiActivity>, dp: Float): Float = onActivity(scenario) { dp * it.resources.displayMetrics.density }

	private fun assertSame(expected: List<Float>, told: List<Float>) =
		assertTrue("the app is told $told, within a dp of $expected", expected.zip(told).all { (a, b) -> abs(a - b) <= 1f })

	private companion object {
		const val END = 0
		const val VIEWPORT = 1
		const val TRACKED_ROW = 2
		const val FIRST_ABOVE = 3
		const val LAST_BELOW = 4
		const val TILES_END = 5
		const val TILES = 6
		const val DOWN = 7
		const val UP = 8

		// The texts above the list's rows.
		const val ROWS = 16

		// The viewport fixture's ROWS, TRACKED and GLIDED_TO.
		const val LINES = 60
		const val TRACKED = 3
		const val GLIDED_TO = 40
	}
}
