package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FlatLayerTest {
	@Test
	fun flatNodeFlagsVisualClipAndEffectProperties() {
		val container = FlatContainer(1)
		assertFalse(container.overflowCuts)
		assertFalse(container.hasTransform)
		assertFalse(container.hasVisualClipOrEffect)

		container.hidden = true
		assertTrue(container.hasVisualClipOrEffect)
		container.hidden = false

		container.alpha = 0.5f
		assertTrue(container.hasVisualClipOrEffect)
		container.alpha = 1f

		container.translationX = 4f
		assertTrue(container.hasTransform)
		assertTrue(container.hasVisualClipOrEffect)
		container.translationX = 0f

		container.scaleY = 1.2f
		assertTrue(container.hasTransform)
		assertTrue(container.hasVisualClipOrEffect)
		container.scaleY = 1f

		container.rotation = 15f
		assertTrue(container.hasTransform)
		assertTrue(container.hasVisualClipOrEffect)
		container.rotation = 0f

		container.overflowX = Wire.Overflow.HIDDEN
		assertTrue(container.overflowCuts)
		assertTrue(container.hasVisualClipOrEffect)
		container.overflowX = Wire.Overflow.VISIBLE

		container.accessibilityHidden = true
		assertTrue(container.hasVisualClipOrEffect)
		container.accessibilityHidden = false
		assertFalse(container.hasVisualClipOrEffect)
	}

	@Test
	fun flatSegmentDetectsChangesAndReusesSlotsWithoutMarkingDirty() {
		val segment = FlatSegment()
		val first = FlatContainer(1)
		val second = FlatContainer(2)

		assertTrue(segment.isEmpty)
		assertTrue(segment.add(FlatOp.KIND_SUBTREE, first, 10, 20))
		assertTrue(segment.add(FlatOp.KIND_SPLIT_FILL, second, 30, 40))
		segment.finish(previousSize = 0, changed = true)
		assertEquals(2, segment.size)
		assertFalse(segment.isEmpty)

		// Rebuilding with identical ops reports no change.
		segment.reset()
		assertFalse(segment.add(FlatOp.KIND_SUBTREE, first, 10, 20))
		assertFalse(segment.add(FlatOp.KIND_SPLIT_FILL, second, 30, 40))
		segment.finish(previousSize = 2, changed = false)

		// Changing coordinates, kind, or node reference reports a change.
		segment.reset()
		assertTrue(segment.add(FlatOp.KIND_SUBTREE, first, 12, 20))
		assertFalse(segment.add(FlatOp.KIND_SPLIT_FILL, second, 30, 40))
		segment.finish(previousSize = 2, changed = true)

		segment.reset()
		assertFalse(segment.add(FlatOp.KIND_SUBTREE, first, 12, 20))
		assertTrue(segment.add(FlatOp.KIND_SPLIT_BORDER, second, 30, 40))
		segment.finish(previousSize = 2, changed = true)

		segment.reset()
		assertTrue(segment.add(FlatOp.KIND_SUBTREE, second, 12, 20))
		segment.finish(previousSize = 2, changed = true)
		assertEquals(1, segment.size)

		segment.reset()
		segment.finish(previousSize = 1, changed = true)
		assertTrue(segment.isEmpty)
	}

	@Test
	fun flatSegmentCachesMultiOpAndNestedSubtreesButSkipsSingleBareOps() {
		val bare = FlatContainer(1)
		val nested = FlatContainer(2).apply { flatChildren.add(FlatContainer(3)) }

		val singleBare = FlatSegment()
		singleBare.add(FlatOp.KIND_SUBTREE, bare, 0, 0)
		assertFalse(singleBare.shouldCache())

		val singleSplit = FlatSegment()
		singleSplit.add(FlatOp.KIND_SPLIT_FILL, nested, 0, 0)
		assertFalse(singleSplit.shouldCache())

		val singleNested = FlatSegment()
		singleNested.add(FlatOp.KIND_SUBTREE, nested, 0, 0)
		assertTrue(singleNested.shouldCache())

		val multiOp = FlatSegment()
		multiOp.add(FlatOp.KIND_SUBTREE, bare, 0, 0)
		multiOp.add(FlatOp.KIND_SUBTREE, bare, 10, 0)
		assertTrue(multiOp.shouldCache())
	}

	@Test
	fun accessibleSignatureTracksVirtualNodeIdentityOrderBoundsAndClip() {
		val first = FlatContainer(10).apply {
			effectiveX = 4
			effectiveY = 8
			width = 100
			height = 24
		}
		val second = FlatContainer(20).apply {
			effectiveX = 4
			effectiveY = 36
			width = 80
			height = 24
		}
		val realView = Any()

		val baseline = accessibleSignature(listOf(first, realView, second))
		assertEquals(baseline, accessibleSignature(listOf(first, realView, second)))
		assertNotEquals(baseline, accessibleSignature(listOf(first, realView)))
		assertNotEquals(baseline, accessibleSignature(listOf(second, realView, first)))
		assertNotEquals(baseline, accessibleSignature(listOf(first, Any(), second)))

		first.effectiveX = 6
		assertNotEquals(baseline, accessibleSignature(listOf(first, realView, second)))
		first.effectiveX = 4
		assertEquals(baseline, accessibleSignature(listOf(first, realView, second)))

		first.clipRight = 50
		assertNotEquals(baseline, accessibleSignature(listOf(first, realView, second)))
		first.clipRight = Int.MAX_VALUE
		assertEquals(baseline, accessibleSignature(listOf(first, realView, second)))

		first.effectiveA11yHidden = true
		assertNotEquals(baseline, accessibleSignature(listOf(first, realView, second)))
		first.effectiveA11yHidden = false
		assertEquals(baseline, accessibleSignature(listOf(first, realView, second)))
	}
}
