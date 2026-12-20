package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Test

class AnchorPlacementTest {
	private val area = AnchorArea(0f, 1000f, 48f)

	private companion object {
		const val TOP = Wire.AnchorSide.TOP
		const val BOTTOM = Wire.AnchorSide.BOTTOM
	}

	@Test
	fun contentThatFitsAgainstItsSideGoesThere() {
		assertEquals(140f, AnchorPlacement.across(BOTTOM, 0f, 100f, 140f, 200f, area))
		assertEquals(400f, AnchorPlacement.across(TOP, 0f, 600f, 640f, 200f, area))
	}

	@Test
	fun contentThatDoesNotFitAgainstItsSideGoesAgainstTheOpposite() {
		assertEquals(700f, AnchorPlacement.across(BOTTOM, 0f, 900f, 940f, 200f, area))
		assertEquals(140f, AnchorPlacement.across(TOP, 0f, 100f, 140f, 200f, area))
		assertEquals("not inside the margin at the area's start", 260f, AnchorPlacement.across(TOP, 0f, 220f, 260f, 200f, area))
	}

	@Test
	fun contentThatFitsAgainstNeitherSideIsCenteredOnTheAnchorsStart() {
		assertEquals(125f, AnchorPlacement.across(BOTTOM, 0f, 400f, 440f, 550f, area))
	}

	@Test
	fun contentLeftOrRightOfTheAnchorGoesToTheOppositeSideOrElseTheNearerEdge() {
		val area = AnchorArea(0f, 1000f, 8f)
		assertEquals(740f, AnchorPlacement.across(Wire.AnchorSide.RIGHT, 0f, 900f, 940f, 160f, area))
		assertEquals(140f, AnchorPlacement.across(Wire.AnchorSide.LEFT, 0f, 100f, 140f, 160f, area))
		assertEquals("not centered on the anchor's left", 8f, AnchorPlacement.across(Wire.AnchorSide.RIGHT, 0f, 400f, 440f, 600f, area))
		assertEquals(100f, AnchorPlacement.across(BOTTOM, 0f, 400f, 440f, 600f, area))
	}

	@Test
	fun contentThatFitsNowhereGoesInsideTheMarginAtTheEdgeNearerTheAnchor() {
		val area = AnchorArea(0f, 1000f, 10f)
		assertEquals(890f, AnchorPlacement.across(BOTTOM, 0f, 20f, 990f, 100f, area))
		assertEquals(10f, AnchorPlacement.across(BOTTOM, 0f, 5f, 960f, 100f, area))
	}

	@Test
	fun contentTooLongForTheAreaLessItsMarginsIsCenteredInIt() {
		assertEquals(25f, AnchorPlacement.across(BOTTOM, 0f, 100f, 140f, 950f, area))
		assertEquals(125f, AnchorPlacement.across(BOTTOM, 0f, 200f, 240f, 950f, AnchorArea(100f, 1100f, 48f)))
	}

	@Test
	fun contentLinedUpByItsStartOrEndIsLinedUpByTheOtherWhereItDoesNotFit() {
		val area = AnchorArea(0f, 1000f, 8f)
		assertEquals(100f, AnchorPlacement.along(Wire.AnchorAlign.START, 0f, 100f, 140f, 200f, area))
		assertEquals(740f, AnchorPlacement.along(Wire.AnchorAlign.START, 0f, 900f, 940f, 200f, area))
		assertEquals(740f, AnchorPlacement.along(Wire.AnchorAlign.END, 0f, 900f, 940f, 200f, area))
		assertEquals(100f, AnchorPlacement.along(Wire.AnchorAlign.END, 0f, 100f, 140f, 200f, area))
	}

	@Test
	fun centeredContentIsCenteredOnTheAnchorOrElseInsideTheMarginAtTheNearerEdge() {
		val area = AnchorArea(0f, 1000f, 8f)
		assertEquals(20f, AnchorPlacement.along(Wire.AnchorAlign.CENTER, 0f, 100f, 140f, 200f, area))
		assertEquals(8f, AnchorPlacement.along(Wire.AnchorAlign.CENTER, 0f, 0f, 40f, 200f, area))
		assertEquals("not lined up by its start", 8f, AnchorPlacement.along(Wire.AnchorAlign.CENTER, 0f, 20f, 60f, 200f, area))
		assertEquals(792f, AnchorPlacement.along(Wire.AnchorAlign.CENTER, 0f, 960f, 1000f, 200f, area))
	}

	@Test
	fun contentMovedAwayFromItsSideIsMovedAwayFromTheOppositeSideWhereItGoesThere() {
		assertEquals(148f, AnchorPlacement.across(BOTTOM, 8f, 100f, 140f, 200f, area))
		assertEquals(692f, AnchorPlacement.across(BOTTOM, 8f, 900f, 940f, 200f, area))
		assertEquals(148f, AnchorPlacement.across(TOP, 8f, 100f, 140f, 200f, area))
		assertEquals("over the anchor", 132f, AnchorPlacement.across(BOTTOM, -8f, 100f, 140f, 200f, area))
	}

	@Test
	fun contentMovedAwayIsNotMovedWhereItIsCenteredOnTheAnchorsStartOrAgainstAnEdge() {
		assertEquals(125f, AnchorPlacement.across(BOTTOM, 8f, 400f, 440f, 550f, area))
		assertEquals(25f, AnchorPlacement.across(BOTTOM, 8f, 100f, 140f, 950f, area))
	}

	@Test
	fun contentMovedAlongIsMovedTowardTheEndHoweverItIsLinedUp() {
		val area = AnchorArea(0f, 1000f, 8f)
		assertEquals(110f, AnchorPlacement.along(Wire.AnchorAlign.START, 10f, 100f, 140f, 200f, area))
		assertEquals("lined up by its end", 750f, AnchorPlacement.along(Wire.AnchorAlign.START, 10f, 900f, 940f, 200f, area))
		assertEquals("lined up by its start", 110f, AnchorPlacement.along(Wire.AnchorAlign.END, 10f, 100f, 140f, 200f, area))
		assertEquals(30f, AnchorPlacement.along(Wire.AnchorAlign.CENTER, 10f, 100f, 140f, 200f, area))
	}

	@Test
	fun contentMovedAlongOutOfTheAreaGoesWhereItWouldWithoutFitting() {
		val area = AnchorArea(0f, 1000f, 8f)
		assertEquals(8f, AnchorPlacement.along(Wire.AnchorAlign.START, -100f, 100f, 140f, 200f, area))
		assertEquals("not moved at the edge", 8f, AnchorPlacement.along(Wire.AnchorAlign.CENTER, 10f, 0f, 40f, 200f, area))
	}

	@Test
	fun contentScalesAboutItsEdgeNearerTheAnchorOrTheMiddleOfWhereTheyOverlap() {
		assertEquals("after the anchor", 0f, AnchorPlacement.pivot(140f, 340f, 100f, 140f))
		assertEquals("before it", 200f, AnchorPlacement.pivot(-100f, 100f, 100f, 140f))
		assertEquals("lined up by its start", 20f, AnchorPlacement.pivot(100f, 300f, 100f, 140f))
		assertEquals("centered on it", 100f, AnchorPlacement.pivot(20f, 220f, 100f, 140f))
	}
}
