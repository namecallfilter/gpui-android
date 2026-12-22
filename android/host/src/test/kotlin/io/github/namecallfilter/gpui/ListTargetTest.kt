package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ListTargetTest {
	@Test
	fun aRowThatIsAskedForMovesWithTheRowsThatComeAndGoBeforeIt() {
		val target = ListTarget()
		target.scrollTo(40, 12)

		target.splice(0, 0, 10)
		assertEquals(ListTarget.Row(50, 12), target.next(110))
		target.splice(5, 5, 0)
		assertEquals(ListTarget.Row(45, 12), target.next(105))
		target.splice(46, 10, 3)
		assertEquals("a splice after the row leaves it", ListTarget.Row(45, 12), target.next(98))
		target.splice(45, 0, 2)
		assertEquals("rows put at the row come before it", ListTarget.Row(47, 12), target.next(100))
	}

	@Test
	fun aRowThatIsAskedForMovesWithTheRowsThatMovePastIt() {
		val target = ListTarget()
		target.scrollTo(40, 12)

		target.moveRow(10, 60)
		assertEquals(ListTarget.Row(39, 12), target.next(100))
		target.moveRow(70, 0)
		assertEquals(ListTarget.Row(40, 12), target.next(100))
		target.moveRow(50, 45)
		assertEquals("a move after the row leaves it", ListTarget.Row(40, 12), target.next(100))
		target.moveRow(40, 80)
		assertEquals("the row that takes the place of a moved one is at its top", ListTarget.Row(40, 0), target.next(100))
	}

	@Test
	fun aDistanceIsAddedToWhereAGlideThatHasYetToStartWouldEnd() {
		val target = ListTarget()
		target.glideTo(ListTarget.Row(40, 12))

		assertTrue(target.jump(30, 100))

		assertNull(target.startGlide())
		assertEquals(ListTarget.Row(40, 42), target.next(100))
	}

	@Test
	fun aRowThatIsAskedForAndGoesTakesTheListToTheTopOfTheRowsThatTakeItsPlace() {
		val target = ListTarget()
		target.scrollTo(40, 12)

		target.splice(30, 20, 3)

		assertEquals(ListTarget.Row(30, 0), target.next(83))
	}

	@Test
	fun aRowThatIsAskedForRightAfterTheRowsThatGoKeepsItsOffset() {
		val kept = ListTarget()
		kept.scrollTo(40, 12)
		kept.splice(30, 10, 0)
		assertEquals(ListTarget.Row(30, 12), kept.next(90))

		val gone = ListTarget()
		gone.scrollTo(40, 12)
		gone.splice(31, 10, 0)
		assertEquals(ListTarget.Row(31, 0), gone.next(90))
	}

	@Test
	fun theEndThatIsAskedForStaysTheEnd() {
		val target = ListTarget()
		target.scrollTo(100, 0)

		target.splice(100, 0, 5)
		assertEquals(ListTarget.End, target.next(105))
		target.splice(0, 0, 5)
		assertEquals(ListTarget.End, target.next(110))
		target.splice(95, 15, 0)
		assertEquals(ListTarget.End, target.next(95))
	}

	@Test
	fun aNewListIsLaidOutAtItsStart() {
		assertEquals(ListTarget.Start, ListTarget().next(100))
	}

	@Test
	fun aListThatIsAskedForItsStartStaysThereWhateverRowsCome() {
		val target = ListTarget()
		target.atStart = false
		target.scrollTo(40, 12)

		target.scrollToStart()
		target.splice(0, 0, 5)
		target.splice(105, 0, 5)
		target.splice(0, 20, 0)

		assertEquals(ListTarget.Start, target.next(90))
		assertFalse("the list says where it is as soon as it is laid out", target.asking)
	}

	@Test
	fun aListAtItsStartThatFollowsItsEndIsHeldAtItsEndUnlessItIsAskedForARow() {
		val target = ListTarget()
		target.following = true

		assertNull("the list stays at its end", target.next(5))

		target.scrollTo(2, 0)
		assertEquals(ListTarget.Row(2, 0), target.next(5))
	}

	@Test
	fun anAskFromTheAppStopsAListFollowingItsEnd() {
		val asks = listOf<(ListTarget) -> Unit>(
			{ it.scrollToStart() },
			{ it.scrollTo(2, 0) },
			{ it.reveal(2, Wire.RevealAt.NEAREST) },
			{ it.glideTo(ListTarget.Row(2, 0)) },
		)
		for (ask in asks) {
			val target = ListTarget()
			target.following = true

			ask(target)

			assertFalse("the list follows its end", target.following)
		}

		val target = ListTarget()
		target.following = true
		target.scrollToStart()
		assertEquals("the list goes to its start", ListTarget.Start, target.next(5))
	}

	@Test
	fun rowZeroThatIsAskedForMovesWithTheRowsPutBeforeIt() {
		val target = ListTarget()
		target.atStart = false
		target.scrollTo(0, 0)

		target.splice(0, 0, 5)

		assertEquals(ListTarget.Row(5, 0), target.next(105))
	}

	@Test
	fun aListThatIsAskedForARowLeavesItsStart() {
		val target = ListTarget()
		target.scrollToStart()

		target.scrollTo(3, 0)

		assertEquals(ListTarget.Row(3, 0), target.next(100))
	}

	@Test
	fun aListIsWhereItWasAskedToBeOnceTheRowShowsItsNode() {
		val target = ListTarget()
		target.scrollTo(40, 12)
		target.atStart = false

		target.laidOut(100) { false }
		assertTrue("a blank is not as high as the row", target.asking)
		target.laidOut(100) { it == 40 }

		assertFalse(target.asking)
		assertNull("the list stays where it is", target.next(100))
	}

	@Test
	fun aListIsAtTheEndItWasAskedForOnceItsLastRowShowsItsNode() {
		val target = ListTarget()
		target.scrollTo(100, 0)

		target.laidOut(100) { it == 99 }

		assertFalse(target.asking)
	}

	@Test
	fun aListWithNoRowsIsWhereItWasAskedToBeOnceItIsLaidOut() {
		val target = ListTarget()
		target.scrollTo(0, 0)
		assertEquals(ListTarget.End, target.next(0))

		target.laidOut(0) { false }

		assertFalse(target.asking)
	}

	@Test
	fun aListThatIsScrolledIsNoLongerWhereItWasAskedToBe() {
		val target = ListTarget()
		target.scrollTo(40, 12)
		target.atStart = false

		target.scrolled()

		assertFalse(target.asking)
		assertNull(target.next(100))
	}
	@Test
	fun aRowThatIsToBeRevealedMovesWithTheRowsThatComeAndGoBeforeItAndKeepsWhereItGoes() {
		val target = ListTarget()
		target.atStart = false
		target.reveal(40, Wire.RevealAt.NEAREST)

		target.splice(0, 0, 10)
		assertEquals(ListTarget.Reveal(50, Wire.RevealAt.NEAREST, moving = false), target.next(110))
		target.move(Wire.RevealAt.END)
		target.splice(5, 5, 0)
		assertEquals(ListTarget.Reveal(45, Wire.RevealAt.END, moving = true), target.next(105))
		target.splice(40, 10, 1)
		assertEquals(
			"a row that goes is the first that takes its place",
			ListTarget.Reveal(40, Wire.RevealAt.END, moving = true),
			target.next(96),
		)
	}

	@Test
	fun aRowPastTheLastThatIsToBeRevealedIsTheLastAndAListWithNoRowsRevealsNone() {
		val target = ListTarget()
		target.atStart = false
		target.reveal(100, Wire.RevealAt.START)

		assertEquals(ListTarget.Reveal(99, Wire.RevealAt.START, moving = false), target.next(100))
		assertNull(target.next(0))
		target.laidOut(0) { false }
		assertFalse(target.asking)
	}

	@Test
	fun aListHasRevealedTheRowOnceTheRowShowsItsNodeOrItIsScrolled() {
		val target = ListTarget()
		target.atStart = false
		target.reveal(40, Wire.RevealAt.CENTER)

		target.laidOut(100) { false }
		assertTrue("a blank is not as long as the row", target.asking)
		target.laidOut(100) { it == 40 }
		assertFalse(target.asking)
		assertNull("the list stays where it is", target.next(100))

		target.reveal(40, Wire.RevealAt.CENTER)
		target.scrolled()
		assertFalse(target.asking)
	}

	@Test
	fun aGlideMovesWithTheRowsThatComeAndGoUntilTheListStartsIt() {
		val target = ListTarget()
		target.atStart = false
		target.scrollTo(10, 3)
		target.glideTo(ListTarget.Row(40, 12))
		assertNull("a glide takes the place of a jump", target.next(100))

		target.splice(0, 0, 10)
		target.moveRow(70, 0)
		assertEquals(ListTarget.Row(51, 12), target.startGlide())
		assertNull("the list starts a glide once", target.startGlide())

		target.glideTo(ListTarget.Reveal(40, Wire.RevealAt.CENTER, moving = false))
		target.scrollTo(10, 3)
		assertNull("a jump takes the place of a glide", target.startGlide())
	}
}
