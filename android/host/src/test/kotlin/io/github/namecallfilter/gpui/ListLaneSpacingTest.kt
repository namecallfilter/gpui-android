package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ListLaneSpacingTest {
	@Test
	fun gridLaneOffsetsGiveEqualTileWidthsExactGuttersAndFlushOuterEdges() {
		for (lanes in 2..8) {
			for (contentAcross in (0..60) + listOf(100, 320, 996, 1000, 1001, 1002, 1080)) {
				for (gap in listOf(0, 1, 2, 3, 7, 10, 11, 16, 26, 40, 200)) {
					val effectiveGap = if (contentAcross <= 0) 0 else minOf(gap, contentAcross / (lanes - 1))
					val starts = IntArray(lanes)
					val ends = IntArray(lanes)
					val widths = IntArray(lanes)
					for (lane in 0 until lanes) {
						val cellStart = gridBorderAt(contentAcross, lanes, lane)
						val cellEnd = gridBorderAt(contentAcross, lanes, lane + 1)
						val offsets = gridLaneOffsets(contentAcross, lanes, gap, lane)
						assertTrue("non-negative start for ($contentAcross, $lanes, $gap, $lane): $offsets", offsets.start >= 0)
						assertTrue("non-negative end for ($contentAcross, $lanes, $gap, $lane): $offsets", offsets.end >= 0)
						starts[lane] = cellStart + offsets.start
						ends[lane] = cellEnd - offsets.end
						widths[lane] = ends[lane] - starts[lane]
						assertTrue("non-negative width for ($contentAcross, $lanes, $gap, $lane)", widths[lane] >= 0)
					}
					if (contentAcross > 0) {
						assertEquals("first lane flush with start edge ($contentAcross, $lanes, $gap)", 0, starts[0])
						assertEquals("last lane flush with end edge ($contentAcross, $lanes, $gap)", contentAcross, ends[lanes - 1])
						for (lane in 0 until lanes - 1) {
							assertEquals("exact gutter between $lane and ${lane + 1} ($contentAcross, $lanes, $gap)", effectiveGap, starts[lane + 1] - ends[lane])
						}
						val spread = widths.max() - widths.min()
						assertTrue("tile widths differ by at most 1px ($contentAcross, $lanes, $gap): ${widths.toList()}", spread <= 1)
					}
				}
			}
		}
	}

	@Test
	fun staggeredLaneOffsetsGiveEqualTileWidthsExactGuttersAndFlushEdgesInLtrAndRtl() {
		for (lanes in 2..8) {
			for (contentAcross in (0..60) + listOf(100, 996, 1000, 1001, 1080)) {
				for (gap in listOf(0, 1, 2, 3, 10, 11, 26, 40, 200)) {
					val cell = contentAcross / lanes
					val effectiveGap = if (cell <= 0) 0 else minOf(gap, (lanes * cell) / (lanes - 1))
					val ltrStarts = IntArray(lanes)
					val ltrEnds = IntArray(lanes)
					val rtlStarts = IntArray(lanes)
					val rtlEnds = IntArray(lanes)
					val widths = IntArray(lanes)
					for (logicalLane in 0 until lanes) {
						val offsets = staggeredLaneOffsets(contentAcross, lanes, gap, logicalLane)
						assertTrue("non-negative start for ($contentAcross, $lanes, $gap, $logicalLane): $offsets", offsets.start >= 0)
						assertTrue("non-negative end for ($contentAcross, $lanes, $gap, $logicalLane): $offsets", offsets.end >= 0)
						// LTR: spanIndex == logicalLane, cell at [logicalLane * cell, (logicalLane + 1) * cell].
						ltrStarts[logicalLane] = logicalLane * cell + offsets.start
						ltrEnds[logicalLane] = (logicalLane + 1) * cell - offsets.end
						// RTL: StaggeredGridLayoutManager places spanIndex = lanes - 1 - logicalLane at
						// [contentAcross - (logicalLane + 1) * cell, contentAcross - logicalLane * cell],
						// with outRect.left = offsets.end and outRect.right = offsets.start.
						rtlEnds[logicalLane] = contentAcross - logicalLane * cell - offsets.start
						rtlStarts[logicalLane] = contentAcross - (logicalLane + 1) * cell + offsets.end
						widths[logicalLane] = ltrEnds[logicalLane] - ltrStarts[logicalLane]
						assertTrue("non-negative width for ($contentAcross, $lanes, $gap, $logicalLane)", widths[logicalLane] >= 0)
						assertEquals("RTL width matches LTR width", widths[logicalLane], rtlEnds[logicalLane] - rtlStarts[logicalLane])
					}
					if (contentAcross > 0 && cell > 0) {
						assertEquals(0, ltrStarts[0])
						assertEquals(contentAcross, rtlEnds[0])
						for (lane in 0 until lanes - 1) {
							assertEquals("LTR gutter", effectiveGap, ltrStarts[lane + 1] - ltrEnds[lane])
							assertEquals("RTL gutter", effectiveGap, rtlStarts[lane] - rtlEnds[lane + 1])
						}
						val spread = widths.max() - widths.min()
						assertTrue("staggered tile widths differ by at most 1px: ${widths.toList()}", spread <= 1)
					}
				}
			}
		}
	}

	@Test
	fun singleLaneOrZeroGapProducesZeroOffsets() {
		assertEquals(LaneOffsets(0, 0), gridLaneOffsets(1000, 1, 16, 0))
		assertEquals(LaneOffsets(0, 0), gridLaneOffsets(1000, 3, 0, 1))
		assertEquals(LaneOffsets(0, 0), staggeredLaneOffsets(1000, 1, 16, 0))
		assertEquals(LaneOffsets(0, 0), staggeredLaneOffsets(1000, 3, 0, 1))
	}
}
