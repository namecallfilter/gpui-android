package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Test

class TextNodeViewTest {
	// Models "ab:wave:cd:wave:" with inline images replacing each ":wave:" and bold "cd".
	private val runs = listOf(image(2, 8), bold(8, 10), image(10, 16))

	@Test
	fun anOffsetIsWhereItIsOnceEachImageBeforeItIsOneCharacter() {
		val shown = (0..16).filter { it !in 3..7 && it !in 11..15 }.map { shownOffset(runs, it, atStart = true) }
		assertEquals(listOf(0, 1, 2, 3, 4, 5, 6), shown)
	}

	@Test
	fun anOffsetInsideAnImageIsAtTheStartOrTheEndOfIt() {
		for (offset in 3..7) {
			assertEquals(2, shownOffset(runs, offset, atStart = true))
			assertEquals(3, shownOffset(runs, offset, atStart = false))
		}
		assertEquals(5, shownOffset(runs, 13, atStart = true))
		assertEquals(6, shownOffset(runs, 13, atStart = false))
	}

	@Test
	fun anOffsetInWhatIsDrawnIsAfterAllOfEachImageBeforeItInTheText() {
		assertEquals(listOf(0, 1, 2, 8, 9, 10, 16), (0..6).map { textOffset(runs, it) })
	}

	private fun image(start: Int, end: Int) =
		Wire.TextRun(start, end, null, null, null, null, null, null, null, Wire.InlineImage("wave.png", 20f, 20f, false, null, false, Wire.InlineAlignment.CENTER, null), null, emptyList(), null, null, null, null)

	private fun bold(start: Int, end: Int) = Wire.TextRun(start, end, null, null, 700f, null, null, null, null, null, null, emptyList(), null, null, null, null)
}
