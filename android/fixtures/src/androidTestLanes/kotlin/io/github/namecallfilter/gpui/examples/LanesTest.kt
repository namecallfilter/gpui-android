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
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.roundToInt

private const val CARD = 128f

private const val STRIP = 96f

private const val TILE_MARGIN = 4f

private const val LANE_GAP = 10f

private const val PADDING_START = 16f

private const val PADDING_END = 12f

private val TILE_HEIGHTS = floatArrayOf(40f, 60f, 80f, 100f)

private const val LANES = 3

// The lanes fixture's BANNER.
private const val BANNER = 100

private const val HEADER_HEIGHT = 306f

private const val HEADER_TILE_HEIGHT = 215f

private const val ALONG_START = 24f

private const val ALONG_END = 40f

private const val ITEM_GAP = 6f

private const val TILES = 1_000

// The lanes fixture's PAGE and PAGES.
private const val PAGE = 30

private const val PAGES = 12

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

			repeat(4) {
				scenario.onActivity { masonry(it).scrollBy(0, -masonry(it).height) }
				stacked(scenario, shown(scenario, ::masonry), width, fromLeft = true)
			}
			staggered(scenario, atStart(scenario, ::masonry), width, fromLeft = true)
		}
	}

	@Test
	fun theBannerTakesALineOfTheGridToItselfAndTheTilesAfterItFillTheLanesFromTheFirst() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val width = onActivity(scenario) { grid(it).width }
			val padStart = dp(scenario, PADDING_START)
			val padEnd = dp(scenario, PADDING_END)
			val gap = dp(scenario, LANE_GAP)
			// The second time, the grid shows the tiles in slots that it showed others in on the way.
			repeat(2) {
				atStart(scenario, ::grid)
				val slots = toBanner(scenario, ::grid)
				val banner = slots.single { it.index == BANNER }
				assertEquals("Tile $BANNER", banner.label)
				assertEquals("the banner aligns to outer content padding", padStart to width - padEnd, banner.left to banner.right)
				assertEquals("the banner is under the line before it", slots.single { it.index == BANNER - 1 }.bottom, banner.top)
				val after = slots.filter { it.index in BANNER + 1..BANNER + LANES }.sortedBy { laneOf(it.index) }
				assertEquals("all lanes appear after the banner", LANES, after.size)
				assertEquals("first lane aligns with banner start", banner.left, after.first().left)
				assertEquals("last lane aligns with banner end", banner.right, after.last().right)
				for (slot in after) {
					assertEquals("tile ${slot.index} is in the line under the banner", banner.bottom, slot.top)
				}
				after.zipWithNext { left, right -> assertEquals("consistent gutter after banner", gap, right.left - left.right) }
				val widths = after.map { it.right - it.left }
				assertTrue("equal tile widths after banner: $widths", widths.max() - widths.min() <= 1)
			}
		}
	}

	@Test
	fun theBannerTakesALineOfTheStaggeredGridToItselfAfterItsLongestLaneAndTheLanesStartInLineAfterIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val width = onActivity(scenario) { masonry(it).width }
			val padStart = dp(scenario, PADDING_START)
			val padEnd = dp(scenario, PADDING_END)
			val gap = dp(scenario, LANE_GAP)
			repeat(2) {
				atStart(scenario, ::masonry)
				val slots = toBanner(scenario, ::masonry)
				val banner = slots.single { it.index == BANNER }
				assertEquals("Note $BANNER", banner.label)
				assertEquals("the banner aligns to outer content padding", padStart to width - padEnd, banner.left to banner.right)
				assertEquals("the banner comes after the longest lane", slots.filter { it.index < BANNER }.maxOf { it.bottom }, banner.top)
				val after = slots.filter { it.index in BANNER + 1..BANNER + LANES }.sortedBy { it.left }
				assertEquals("the lanes start in line after the banner", List(LANES) { banner.bottom }, after.map { it.top })
				assertEquals("first lane aligns with banner start", banner.left, after.first().left)
				assertNear("last lane aligns with banner end", banner.right, after.last().right)
				after.zipWithNext { left, right -> assertEquals("consistent staggered gutter after banner", gap, right.left - left.right) }
				val widths = after.map { it.right - it.left }
				assertTrue("equal staggered widths after banner: $widths", widths.max() - widths.min() <= 1)
			}
		}
	}

	@Test
	fun theGridsMirrorLaneGapAndAsymmetricContentPaddingInRightToLeft() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			atStart(scenario, ::grid)
			onActivity(scenario) { it.findViewById<View>(android.R.id.content).layoutDirection = View.LAYOUT_DIRECTION_RTL }
			await("the lists re-attach in RTL") {
				onActivity(scenario) {
					given(it) && grid(it).layoutDirection == View.LAYOUT_DIRECTION_RTL && masonry(it).layoutDirection == View.LAYOUT_DIRECTION_RTL
				}
			}
			val gridWidth = onActivity(scenario) { grid(it).width }
			val masonryWidth = onActivity(scenario) { masonry(it).width }
			val padStart = dp(scenario, PADDING_START)
			val padEnd = dp(scenario, PADDING_END)
			lines(scenario, atStart(scenario, ::grid), gridWidth, fromLeft = false)
			staggered(scenario, atStart(scenario, ::masonry), masonryWidth, fromLeft = false)

			val bannerSlots = toBanner(scenario, ::grid)
			val banner = bannerSlots.single { it.index == BANNER }
			assertEquals("RTL banner mirrors start and end outer padding", padEnd to gridWidth - padStart, banner.left to banner.right)
			val after = bannerSlots.filter { it.index in BANNER + 1..BANNER + LANES }.sortedBy { laneOf(it.index) }
			assertEquals("RTL lane 0 aligns with banner right edge", banner.right, after.first().right)
			assertEquals("RTL last lane aligns with banner left edge", banner.left, after.last().left)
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

	@Test
	fun theFirstGridLineBelowATallFullSpanHeaderMatchesItsTileHeightWithoutScrolling() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val headerHeight = dp(scenario, HEADER_HEIGHT)
			val tileHeight = dp(scenario, HEADER_TILE_HEIGHT)
			tap(texts(scenario) { it.any { text -> text.text == "Header grid" } }.first { it.text == "Header grid" })
			try {
				shown(scenario, ::masonry) { slots -> slots.any { it.label == "Header" } && slots.any { it.label == "Footer" } }

				tap(texts(scenario) { it.any { text -> text.text == "Populate" } }.first { it.text == "Populate" })
				val populated = shown(scenario, ::masonry) { slots ->
					slots.any { it.index == 0 && it.label == "Header" } && (1..6).all { i -> slots.any { it.index == i && it.label == "Item $i" } }
				}
				val header = populated.single { it.index == 0 }
				assertNear("the full-span header height", headerHeight, header.bottom - header.top)
				val firstLine = populated.filter { it.index in 1..LANES }
				assertEquals("all lanes appear in the first line", LANES, firstLine.size)
				for (slot in firstLine) {
					assertEquals("tile ${slot.index} sits directly below the header", header.bottom, slot.top)
					assertNear("the first grid line height for tile ${slot.index}", tileHeight, slot.bottom - slot.top)
					assertNear("the item height of tile ${slot.index}", tileHeight, slot.itemHeight)
				}
				val secondLine = populated.filter { it.index in (LANES + 1)..(2 * LANES) }
				assertEquals("all lanes appear in the second line", LANES, secondLine.size)
				for (slot in secondLine) {
					assertEquals("tile ${slot.index} sits directly below the first line", firstLine.first().bottom, slot.top)
					assertNear("the second grid line height for tile ${slot.index}", tileHeight, slot.bottom - slot.top)
				}

				val resizeButton = texts(scenario) { it.any { text -> text.text == "Resize tile" } }.first { it.text == "Resize tile" }
				tap(resizeButton)
				val expanded = shown(scenario, ::masonry) { slots ->
					val tile3 = slots.firstOrNull { it.index == 3 }
					tile3 != null && abs(tile3.itemHeight - headerHeight) <= 1
				}
				for (slot in expanded.filter { it.index in 1..LANES }) {
					assertNear("expanded first line height for tile ${slot.index}", headerHeight, slot.bottom - slot.top)
				}

				tap(resizeButton)
				val collapsed = shown(scenario, ::masonry) { slots ->
					val tile3 = slots.firstOrNull { it.index == 3 }
					tile3 != null && abs(tile3.itemHeight - tileHeight) <= 1
				}
				for (slot in collapsed.filter { it.index in 1..LANES }) {
					assertNear("collapsed first line height for tile ${slot.index}", tileHeight, slot.bottom - slot.top)
				}
			} finally {
				tap(texts(scenario) { it.any { text -> text.text == "Back" } }.first { it.text == "Back" })
				texts(scenario) { it.any { text -> text.text == "Header grid" } }
			}
		}
	}

	@Test
	fun theSpacedGridStartsAndEndsPastItsPaddingAndPutsItsGapBetweenLines() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = dp(scenario, ALONG_START)
			val end = dp(scenario, ALONG_END)
			val gap = dp(scenario, ITEM_GAP)
			tap(texts(scenario) { it.any { text -> text.text == "Spaced" } }.first { it.text == "Spaced" })
			try {
				val first = shown(scenario, ::masonry, ::spaced)
				val lines = first.filter { it.index < 3 * LANES }.groupBy { it.index / LANES }
				for (slot in lines.getValue(0)) assertEquals("tile ${slot.index} starts past the padding", start, slot.top)
				for (line in 1..2) {
					val above = lines.getValue(line - 1).maxOf { it.bottom }
					for (slot in lines.getValue(line)) {
						assertEquals("tile ${slot.index} is a gap under the line above it", above + gap, slot.top)
					}
				}

				scenario.onActivity { masonry(it).scrollBy(0, 3_000_000) }

				val last = shown(scenario, ::masonry) { slots -> slots.last().index == TILES - 1 }
				val height = onActivity(scenario) { masonry(it).height }
				assertEquals("the last line ends past the padding", height - end, last.maxOf { it.bottom })
			} finally {
				tap(texts(scenario) { it.any { text -> text.text == "Back" } }.first { it.text == "Back" })
				texts(scenario) { it.any { text -> text.text == "Spaced" } }
			}
		}
	}

	@Test
	fun theSpacedGridSettlesALineAtItsStartWhenAScrollStopsAndRestsAtItsEnd() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = dp(scenario, ALONG_START)
			val end = dp(scenario, ALONG_END)
			val scroll = dp(scenario, 150f)
			tap(texts(scenario) { it.any { text -> text.text == "Spaced" } }.first { it.text == "Spaced" })
			try {
				shown(scenario, ::masonry, ::spaced)

				scenario.onActivity { masonry(it).smoothScrollBy(0, scroll) }

				val deadline = SystemClock.uptimeMillis() + 10_000
				while (true) {
					val settled = onActivity(scenario) { masonry(it).scrollState == RecyclerView.SCROLL_STATE_IDLE }
					val slots = shown(scenario, ::masonry)
					if (settled && slots.any { it.index > 0 && it.top == start }) break
					check(SystemClock.uptimeMillis() < deadline) { "the grid settled with $slots" }
					SystemClock.sleep(16)
				}

				scenario.onActivity { masonry(it).smoothScrollBy(0, 3_000_000) }

				val endDeadline = SystemClock.uptimeMillis() + 20_000
				while (true) {
					val settled = onActivity(scenario) { masonry(it).scrollState == RecyclerView.SCROLL_STATE_IDLE }
					if (settled && shown(scenario, ::masonry).last().index == TILES - 1) break
					check(SystemClock.uptimeMillis() < endDeadline) { "the grid did not reach its end" }
					SystemClock.sleep(16)
				}
				SystemClock.sleep(500)
				val (height, idle) = onActivity(scenario) { masonry(it).height to (masonry(it).scrollState == RecyclerView.SCROLL_STATE_IDLE) }
				assertTrue("the grid rests at its end", idle)
				assertEquals("the last line ends past the padding", height - end, shown(scenario, ::masonry).maxOf { it.bottom })
			} finally {
				tap(texts(scenario) { it.any { text -> text.text == "Back" } }.first { it.text == "Back" })
				texts(scenario) { it.any { text -> text.text == "Spaced" } }
			}
		}
	}

	@Test
	fun thePagedGridLoadsPagesWhileItIsFlungOrRefreshedAndKeepsEachHeadingOnALineOfItsOwn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(texts(scenario) { it.any { text -> text.text == "Paged" } }.first { it.text == "Paged" })
			try {
				paged(scenario) { slots, _ -> slots.any { it.label == "Page 0" } }
				val refresh = texts(scenario) { it.any { text -> text.text == "Refresh" } }.first { it.text == "Refresh" }
				flingToEnd(scenario)
				paged(scenario) { slots, _ -> slots.any { it.label == "End" } }

				// The refresh takes away every row that the fling moves through.
				scenario.onActivity { masonry(it).fling(0, -masonry(it).maxFlingVelocity) }
				tap(refresh)
				paged(scenario) { _, count -> count < PAGES * (PAGE + 1) + 1 }

				flingToEnd(scenario)
				paged(scenario) { slots, _ -> slots.any { it.label == "End" } }
				repeat(3) {
					scenario.onActivity { masonry(it).fling(0, -masonry(it).maxFlingVelocity) }
					SystemClock.sleep(50)
				}
				scenario.onActivity { masonry(it).scrollBy(0, -3_000_000) }
				paged(scenario) { slots, _ -> slots.first().index == 0 }
			} finally {
				tap(texts(scenario) { it.any { text -> text.text == "Back" } }.first { it.text == "Back" })
				texts(scenario) { it.any { text -> text.text == "Paged" } }
			}
		}
	}

	@Test
	fun aSpinnerTurnsOnInATileThatTheGridKeepsAsideOutOfSightAndBringsBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(texts(scenario) { it.any { text -> text.text == "Spinning" } }.first { it.text == "Spinning" })
			// The spinners turn on every frame, so the test reads the activity [now].
			withAnimators(scenario) {
				try {
					await("the grid to show the first tile") { now { elementOrNull(it, "Spinner 0")?.isAttachedToWindow == true } }
					val spinner = now { element(it, "Spinner 0") }
					awaitTurns(spinner)

					now {
						val grid = masonry(it)
						val slot = generateSequence(spinner) { view -> view.parent as? View }.first { view -> view.parent === grid }
						grid.scrollBy(0, slot.bottom + 1)
					}
					// RecyclerView keeps the slot of a tile that it scrolls just out of sight aside, out of the window but
					// with the tile's views still in it, while the spinner's value goes on asking whether they are shown.
					assertTrue("the first tile is kept aside", now { keptAside(spinner) })
					awaitTurns(spinner)

					now { masonry(it).scrollBy(0, -3_000_000) }
					assertTrue("the first tile is back in sight", now { spinner.isAttachedToWindow })
					awaitTurns(spinner)
				} finally {
					now { click(it, "Back") }
				}
			}
			texts(scenario) { it.any { text -> text.text == "Spinning" } }
		}
	}

	private fun awaitTurns(spinner: View) {
		val from = now { spinner.rotation }
		await("the spinner to turn on from $from degrees") { now { spinner.rotation } != from }
	}

	private fun keptAside(view: View) =
		!view.isAttachedToWindow && generateSequence(view) { it.parent as? View }.last().javaClass.simpleName == "RowView"

	// Each fling starts before the host has the pages that the last one loaded.
	private fun flingToEnd(scenario: ActivityScenario<GpuiActivity>) {
		val deadline = SystemClock.uptimeMillis() + 60_000
		while (onActivity(scenario) { slotsOf(it, masonry(it)) }.none { it.label == "End" }) {
			check(SystemClock.uptimeMillis() < deadline) { "the paged grid never reached its end" }
			scenario.onActivity { masonry(it).fling(0, masonry(it).maxFlingVelocity) }
			SystemClock.sleep(50)
		}
	}

	// Waits for the paged grid to rest as `ready` says, then checks that each slot in sight shows its own item and that
	// the headings and footer span the grid.
	private fun paged(scenario: ActivityScenario<GpuiActivity>, ready: (List<Slot>, Int) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val (slots, count, width) = onActivity(scenario) {
				val grid = masonry(it)
				Triple(if (atRest(it)) slotsOf(it, grid) else emptyList(), grid.adapter!!.itemCount, grid.width)
			}
			if (slots.isNotEmpty() && slots.all { it.label != null } && ready(slots, count)) {
				for (slot in slots) {
					val label = when {
						slot.index == count - 1 -> if (count == PAGES * (PAGE + 1) + 1) "End" else "Loading"
						slot.index % (PAGE + 1) == 0 -> "Page ${slot.index / (PAGE + 1)}"
						else -> "Tile ${slot.index}"
					}
					assertEquals("the item at ${slot.index} of $count", label, slot.label)
					if (label != "Tile ${slot.index}") assertEquals("$label spans the grid", 0 to width, slot.left to slot.right)
				}
				for (heading in slots.filter { it.label!!.startsWith("Page ") }) {
					val first = slots.singleOrNull { it.index == heading.index + 1 } ?: continue
					assertEquals("the first tile after ${heading.label} starts its first lane", 0 to heading.bottom, first.left to first.top)
				}
				return
			}
			check(SystemClock.uptimeMillis() < deadline) { "the paged grid showed $slots of $count" }
			SystemClock.sleep(16)
		}
	}

	// The main screen's last list stays in sight until the spaced screen replaces it.
	private fun spaced(slots: List<Slot>) = slots.any { it.index == 2 * LANES && it.label == "Tile ${2 * LANES}" }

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

	private fun strip(activity: GpuiActivity): RecyclerView = (masonry(activity).parent as ViewGroup).getChildAt(4) as RecyclerView

	private fun grid(activity: GpuiActivity): RecyclerView = (masonry(activity).parent as ViewGroup).getChildAt(5) as RecyclerView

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
				if (!given(activity) || which(activity).isLayoutRequested) emptyList() else slotsOf(activity, which(activity))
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

	private fun slotsOf(activity: GpuiActivity, list: RecyclerView): List<Slot> {
		val nodes = gpuiView(activity).inspectNodes()
		val slots = (0 until list.childCount).map { list.getChildAt(it) as ViewGroup }
		val inSight = slots.filter { it.right > 0 && it.left < list.width && it.bottom > 0 && it.top < list.height }
		return inSight.map { slot ->
			val item = slot.getChildAt(0)
			val flatItem = if (item == null) nodes.firstOrNull { it.host === slot && it.kind == GpuiView.FlatInspection.KIND_CONTAINER } else null
			val text = item?.let(::label) ?: nodes.firstOrNull { it.host === slot && it.kind == GpuiView.FlatInspection.KIND_TEXT }?.text
			Slot(
				list.getChildAdapterPosition(slot),
				text,
				slot.left,
				slot.top,
				slot.right,
				slot.bottom,
				item?.top ?: flatItem?.top ?: 0,
				item?.height ?: flatItem?.height ?: 0,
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
		val padStart = dp(scenario, PADDING_START)
		val padEnd = dp(scenario, PADDING_END)
		val gap = dp(scenario, LANE_GAP)
		val expectedWidth = (width - padStart - padEnd - (LANES - 1) * gap) / LANES
		assertEquals((slots.first().index..slots.last().index).toList(), slots.map { it.index })
		val lines = slots.groupBy { it.index - laneOf(it.index) }.values.filter { it.size == LANES }
		assertTrue("the grid shows ${lines.size} whole lines", lines.size >= 2)
		for (line in lines) {
			val ordered = line.sortedBy { laneOf(it.index) }
			val tallest = ordered.maxOf { TILE_HEIGHTS[it.index % TILE_HEIGHTS.size] }
			val firstStart = if (fromLeft) ordered.first().left else width - ordered.first().right
			val lastEnd = if (fromLeft) ordered.last().right else width - ordered.last().left
			assertEquals("first lane respects start padding", padStart, firstStart)
			assertEquals("last lane respects end padding", width - padEnd, lastEnd)
			ordered.zipWithNext { before, after ->
				val gutter = if (fromLeft) after.left - before.right else before.left - after.right
				assertEquals("consistent gutter between lanes", gap, gutter)
			}
			val widths = ordered.map { it.right - it.left }
			assertTrue("equal tile widths across lanes: $widths", widths.max() - widths.min() <= 1)
			for (slot in ordered) {
				assertEquals("Tile ${slot.index}", slot.label)
				assertNear("the width of tile ${slot.index}'s lane", expectedWidth, slot.right - slot.left)
				assertEquals("tile ${slot.index} is in line with the first of its line", ordered[0].top, slot.top)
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
		val padStart = dp(scenario, PADDING_START)
		val padEnd = dp(scenario, PADDING_END)
		val gap = dp(scenario, LANE_GAP)
		val contentWidth = width - padStart - padEnd
		val cell = contentWidth / LANES
		val ends = IntArray(LANES)
		val first = slots.withIndex().takeWhile { (index, slot) -> slot.index == index }.map { it.value }
		assertTrue("the staggered grid shows ${first.size} notes from its first", first.size >= 2 * LANES)
		for (slot in first) {
			val nearest = ends.indices.minBy { ends[it] }
			val start = if (fromLeft) slot.left else width - slot.right
			val expectedStart = padStart + nearest * cell + nearest * gap / LANES
			assertEquals("where note ${slot.index} starts in lane $nearest", expectedStart, start)
			assertEquals("the top of note ${slot.index}", ends[nearest], slot.top)
			ends[nearest] = slot.bottom
		}
	}

	private fun stacked(scenario: ActivityScenario<GpuiActivity>, slots: List<Slot>, width: Int, fromLeft: Boolean) {
		val margin = dp(scenario, TILE_MARGIN)
		val padStart = dp(scenario, PADDING_START)
		val padEnd = dp(scenario, PADDING_END)
		val gap = dp(scenario, LANE_GAP)
		val contentWidth = width - padStart - padEnd
		val cell = contentWidth / LANES
		val expectedWidth = (contentWidth - (LANES - 1) * gap) / LANES
		val laneStarts = IntArray(LANES) { lane -> padStart + lane * cell + lane * gap / LANES }
		for (slot in slots) {
			val height = TILE_HEIGHTS[slot.index % TILE_HEIGHTS.size]
			val start = if (fromLeft) slot.left else width - slot.right
			assertEquals("Note ${slot.index}", slot.label)
			assertTrue("note ${slot.index} starts at a lane start ($start not in ${laneStarts.toList()})", start in laneStarts)
			assertNear("the width of note ${slot.index}'s lane", expectedWidth, slot.right - slot.left)
			assertNear("the height of note ${slot.index}'s slot", dp(scenario, height + 2 * TILE_MARGIN), slot.bottom - slot.top)
			assertNear("the top of note ${slot.index} in its slot", margin, slot.itemTop)
			assertNear("the height of note ${slot.index}", dp(scenario, height), slot.itemHeight)
		}
		val byLane = slots.groupBy { if (fromLeft) it.left else width - it.right }
		assertEquals("all lanes have notes", LANES, byLane.size)
		val orderedLanes = byLane.values.map { it.first() }.sortedBy { if (fromLeft) it.left else width - it.right }
		orderedLanes.zipWithNext { before, after ->
			val gutter = if (fromLeft) after.left - before.right else before.left - after.right
			assertEquals("consistent staggered gutter between lanes", gap, gutter)
		}
		val widths = orderedLanes.map { it.right - it.left }
		assertTrue("equal staggered lane widths: $widths", widths.max() - widths.min() <= 1)
		for (inLane in byLane.values) {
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
