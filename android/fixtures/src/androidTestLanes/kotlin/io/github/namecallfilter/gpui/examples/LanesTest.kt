package io.github.namecallfilter.gpui.examples

import android.os.Build
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.roundToInt

private const val CARD = 128f

private const val STRIP = 96f

private const val TILE_MARGIN = 4f

private val TILE_HEIGHTS = floatArrayOf(40f, 60f, 80f, 100f)

private const val LANES = 3

// The lanes fixture's BANNER.
private const val BANNER = 100

@RunWith(AndroidJUnit4::class)
class LanesTest {
	@Test
	fun theStripLaysItsCardsOutSideBySideAndScrollsSideways() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val card = dp(scenario, CARD)
			val start = atStart(scenario, ::strip)
			assertEquals((0 until start.size).toList(), start.map { it.index })
			for (slot in start) {
				assertEquals("Card ${slot.index}", slot.label)
				assertEquals("the left of card ${slot.index}", slot.index * card, slot.left)
				assertEquals("card ${slot.index} is as wide as it is", card, slot.right - slot.left)
				assertEquals("card ${slot.index} takes the strip's height", dp(scenario, STRIP), slot.bottom - slot.top)
			}
			val views = onActivity(scenario) { strip(it).childCount }
			assertTrue("the strip has $views views for its thousand cards", views < 30)

			scenario.onActivity { strip(it).scrollBy(20_000, 0) }

			val moved = shown(scenario, ::strip) { it.first().index > 0 }
			sideBySide(moved, card)
		}
	}

	@Test
	fun theGridFillsItsLanesALineAtATimeAndEachLineIsAsTallAsItsTallestTile() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = atStart(scenario, ::grid)
			val width = onActivity(scenario) { grid(it).width }
			lines(scenario, start, width, fromLeft = true)

			scenario.onActivity { grid(it).scrollBy(0, 20_000) }

			val moved = shown(scenario, ::grid) { it.first().index > 0 }
			lines(scenario, moved, width, fromLeft = true)
		}
	}

	@Test
	fun theStaggeredGridPutsEachNoteInTheLaneThatEndsNearestTheTop() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val width = onActivity(scenario) { masonry(it).width }
			staggered(scenario, atStart(scenario, ::masonry), width, fromLeft = true)

			scenario.onActivity { masonry(it).scrollBy(0, 20_000) }

			val moved = shown(scenario, ::masonry) { it.first().index > 0 }
			stacked(scenario, moved, width, fromLeft = true)
			val views = onActivity(scenario) { masonry(it).childCount }
			assertTrue("the staggered grid has $views views for its thousand notes", views < 40)
		}
	}

	@Test
	fun theBannerTakesALineOfTheGridToItselfAndTheTilesAfterItFillTheLanesFromTheFirst() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val width = onActivity(scenario) { grid(it).width }
			// The second time, the grid shows the tiles in slots that it showed others in on the way.
			repeat(2) {
				atStart(scenario, ::grid)
				val slots = toBanner(scenario, ::grid)
				val banner = slots.single { it.index == BANNER }
				assertEquals("Tile $BANNER", banner.label)
				assertEquals("the banner spans the grid", 0 to width, banner.left to banner.right)
				assertEquals("the banner is under the line before it", slots.single { it.index == BANNER - 1 }.bottom, banner.top)
				for (slot in slots.filter { it.index in BANNER + 1..BANNER + LANES }) {
					assertNear("where tile ${slot.index} starts", width * laneOf(slot.index) / LANES, slot.left)
					assertEquals("tile ${slot.index} is in the line under the banner", banner.bottom, slot.top)
				}
			}
		}
	}

	@Test
	fun theBannerTakesALineOfTheStaggeredGridToItselfAfterItsLongestLaneAndTheLanesStartInLineAfterIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val width = onActivity(scenario) { masonry(it).width }
			repeat(2) {
				atStart(scenario, ::masonry)
				val slots = toBanner(scenario, ::masonry)
				val banner = slots.single { it.index == BANNER }
				assertEquals("Note $BANNER", banner.label)
				assertEquals("the banner spans the staggered grid", 0 to width, banner.left to banner.right)
				assertEquals("the banner comes after the longest lane", slots.filter { it.index < BANNER }.maxOf { it.bottom }, banner.top)
				val after = slots.filter { it.index in BANNER + 1..BANNER + LANES }
				assertEquals("the lanes start in line after the banner", List(LANES) { banner.bottom }, after.map { it.top })
				for ((lane, start) in after.map { it.left }.sorted().withIndex()) assertNear("where lane $lane starts", width * lane / LANES, start)
			}
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	fun theListsStartAtTheRightInAnAppShownFromRightToLeft() = inArabic {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val card = dp(scenario, CARD)
			val strip = atStart(scenario, ::strip)
			val stripWidth = onActivity(scenario) { strip(it).width }
			for (slot in strip) {
				assertEquals("the right of card ${slot.index}", stripWidth - slot.index * card, slot.right)
			}
			val width = onActivity(scenario) { grid(it).width }
			lines(scenario, atStart(scenario, ::grid), width, fromLeft = false)
			staggered(scenario, atStart(scenario, ::masonry), width, fromLeft = false)
		}
	}

	private data class Slot(
		val index: Int,
		val label: String?,
		val left: Int,
		val top: Int,
		val right: Int,
		val bottom: Int,
		val itemTop: Int,
		val itemHeight: Int,
	)

	private fun strip(activity: GpuiActivity): RecyclerView = (masonry(activity).parent as ViewGroup).getChildAt(0) as RecyclerView

	private fun grid(activity: GpuiActivity): RecyclerView = (masonry(activity).parent as ViewGroup).getChildAt(1) as RecyclerView

	private fun masonry(activity: GpuiActivity): RecyclerView = list(activity) as RecyclerView

	private fun atStart(scenario: ActivityScenario<GpuiActivity>, which: (GpuiActivity) -> RecyclerView): List<Slot> {
		shown(scenario, which)
		scenario.onActivity {
			val list = which(it)
			list.scrollBy(if (list.layoutDirection == View.LAYOUT_DIRECTION_RTL) 3_000_000 else -3_000_000, -3_000_000)
		}
		return shown(scenario, which) { it.first().index == 0 }
	}

	private fun shown(
		scenario: ActivityScenario<GpuiActivity>,
		which: (GpuiActivity) -> RecyclerView,
		ready: (List<Slot>) -> Boolean = { true },
	): List<Slot> {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val slots = onActivity(scenario) { activity ->
				if (!given(activity) || which(activity).isLayoutRequested) emptyList() else slotsOf(which(activity))
			}
			if (slots.isNotEmpty() && slots.all { it.label != null } && ready(slots)) return slots
			check(SystemClock.uptimeMillis() < deadline) { "the list showed $slots" }
			SystemClock.sleep(16)
		}
	}

	// Scrolls `which` down until the banner is in sight, with the item before it and the one after it in each lane.
	private fun toBanner(scenario: ActivityScenario<GpuiActivity>, which: (GpuiActivity) -> RecyclerView): List<Slot> {
		while (true) {
			val slots = shown(scenario, which)
			if (slots.any { it.index == BANNER - 1 } && slots.any { it.index == BANNER + LANES }) return slots
			check(slots.first().index < BANNER) { "the list went past the banner to $slots" }
			scenario.onActivity { which(it).scrollBy(0, which(it).height / 3) }
		}
	}

	private fun slotsOf(list: RecyclerView): List<Slot> {
		val slots = (0 until list.childCount).map { list.getChildAt(it) as ViewGroup }
		val inSight = slots.filter { it.right > 0 && it.left < list.width && it.bottom > 0 && it.top < list.height }
		return inSight.map { slot ->
			val item = slot.getChildAt(0)
			Slot(
				list.getChildAdapterPosition(slot),
				item?.let(::label),
				slot.left,
				slot.top,
				slot.right,
				slot.bottom,
				item?.top ?: 0,
				item?.height ?: 0,
			)
		}.sortedBy { it.index }
	}

	private fun label(view: View): String? = if (view is ViewGroup) {
		(0 until view.childCount).firstNotNullOfOrNull { label(view.getChildAt(it)) }
	} else {
		view.createAccessibilityNodeInfo().text?.toString()
	}

	private fun sideBySide(slots: List<Slot>, card: Int) {
		assertEquals((slots.first().index..slots.last().index).toList(), slots.map { it.index })
		for (slot in slots) assertEquals("Card ${slot.index}", slot.label)
		slots.zipWithNext { before, after ->
			assertEquals("card ${after.index} follows card ${before.index}", before.right, after.left)
			assertEquals(card, after.right - after.left)
		}
	}

	private fun lines(scenario: ActivityScenario<GpuiActivity>, slots: List<Slot>, width: Int, fromLeft: Boolean) {
		val margin = dp(scenario, TILE_MARGIN)
		assertEquals((slots.first().index..slots.last().index).toList(), slots.map { it.index })
		val lines = slots.groupBy { it.index - laneOf(it.index) }.values.filter { it.size == LANES }
		assertTrue("the grid shows ${lines.size} whole lines", lines.size >= 2)
		for (line in lines) {
			val tallest = line.maxOf { TILE_HEIGHTS[it.index % TILE_HEIGHTS.size] }
			for (slot in line) {
				val lane = laneOf(slot.index)
				val start = if (fromLeft) slot.left else width - slot.right
				assertEquals("Tile ${slot.index}", slot.label)
				assertNear("where tile ${slot.index} starts in lane $lane", width * lane / LANES, start)
				assertNear("the width of tile ${slot.index}'s lane", width / LANES, slot.right - slot.left)
				assertEquals("tile ${slot.index} is in line with the first of its line", line[0].top, slot.top)
				assertNear("the height of tile ${slot.index}'s line", dp(scenario, tallest + 2 * TILE_MARGIN), slot.bottom - slot.top)
				assertNear("the top of tile ${slot.index} in its slot", margin, slot.itemTop)
				assertNear("the height of tile ${slot.index}", dp(scenario, TILE_HEIGHTS[slot.index % TILE_HEIGHTS.size]), slot.itemHeight)
			}
		}
		lines.zipWithNext { above, below -> assertEquals("a line is under the one before", above[0].bottom, below[0].top) }
	}

	// The tiles after the banner fill the lanes from the first again.
	private fun laneOf(tile: Int) = (if (tile > BANNER) tile - BANNER - 1 else tile) % LANES

	private fun staggered(scenario: ActivityScenario<GpuiActivity>, slots: List<Slot>, width: Int, fromLeft: Boolean) {
		stacked(scenario, slots, width, fromLeft)
		val lane = width / LANES
		val ends = IntArray(LANES)
		val first = slots.withIndex().takeWhile { (index, slot) -> slot.index == index }.map { it.value }
		assertTrue("the staggered grid shows ${first.size} notes from its first", first.size >= 2 * LANES)
		for (slot in first) {
			val nearest = ends.indices.minBy { ends[it] }
			val start = if (fromLeft) slot.left else width - slot.right
			assertNear("where note ${slot.index} starts in lane $nearest", nearest * lane, start)
			assertEquals("the top of note ${slot.index}", ends[nearest], slot.top)
			ends[nearest] = slot.bottom
		}
	}

	private fun stacked(scenario: ActivityScenario<GpuiActivity>, slots: List<Slot>, width: Int, fromLeft: Boolean) {
		val margin = dp(scenario, TILE_MARGIN)
		val lane = width / LANES
		for (slot in slots) {
			val height = TILE_HEIGHTS[slot.index % TILE_HEIGHTS.size]
			val start = if (fromLeft) slot.left else width - slot.right
			assertEquals("Note ${slot.index}", slot.label)
			assertNear("where note ${slot.index} starts in its lane", (start + lane / 2) / lane * lane, start)
			assertNear("the width of note ${slot.index}'s lane", lane, slot.right - slot.left)
			assertNear("the height of note ${slot.index}'s slot", dp(scenario, height + 2 * TILE_MARGIN), slot.bottom - slot.top)
			assertNear("the top of note ${slot.index} in its slot", margin, slot.itemTop)
			assertNear("the height of note ${slot.index}", dp(scenario, height), slot.itemHeight)
		}
		for (inLane in slots.groupBy { it.left }.values) {
			inLane.zipWithNext { above, below ->
				assertEquals("note ${below.index} follows note ${above.index} in its lane", above.bottom, below.top)
			}
		}
	}

	private fun assertNear(message: String, expected: Int, actual: Int) =
		assertTrue("$message is $actual, not $expected", abs(expected - actual) <= 1)

	private fun dp(scenario: ActivityScenario<GpuiActivity>, dp: Float): Int =
		onActivity(scenario) { (dp * it.resources.displayMetrics.density).roundToInt() }
}
