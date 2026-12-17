package io.github.namecallfilter.gpui

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PictureInPictureTest {
	// The app's window is below a 50 px status bar, 1080 px wide.
	private val view = WindowRect(0, 50, 1080, 2050)

	@Test
	fun theHintIsInThePixelsOfTheActivitysWindowWhereTheAppsWindowIs() {
		assertEquals(WindowRect(32, 98, 672, 458), sourceRectHint(hint(16, 24, 320, 180), 2f, rtl = false, view))
	}

	@Test
	fun inAWindowLaidOutFromRightToLeftTheHintIsMeasuredFromTheRight() {
		assertEquals(WindowRect(408, 98, 1048, 458), sourceRectHint(hint(16, 24, 320, 180), 2f, rtl = true, view))
	}

	@Test
	fun theEdgesAreRoundedToWholePixels() {
		assertEquals(WindowRect(26, 87, 289, 234), sourceRectHint(hint(10, 14, 100, 56), 2.625f, rtl = false, view))
	}

	@Test
	fun thePartOfTheHintOutsideTheAppsWindowIsLeftOut() {
		assertEquals(WindowRect(0, 50, 1080, 410), sourceRectHint(hint(-20, -40, 600, 220), 2f, rtl = false, view))
	}

	@Test
	fun aHintWithNoAreaInTheAppsWindowIsNone() {
		assertNull("wholly outside", sourceRectHint(hint(0, 1100, 320, 180), 2f, rtl = false, view))
		assertNull("empty", sourceRectHint(hint(16, 24, 0, 180), 2f, rtl = false, view))
		assertNull("of a negative size", sourceRectHint(hint(16, 24, -320, 180), 2f, rtl = false, view))
	}

	@Test
	fun aHintWithAnEdgeThatIsNoNumberIsNone() {
		val hint = hint(16, 24, 320, 180)
		hint.getJSONObject("size").put("width", JSONObject.NULL)
		assertNull(sourceRectHint(hint, 2f, rtl = false, view))
	}

	private fun hint(x: Int, y: Int, width: Int, height: Int) = JSONObject()
		.put("origin", JSONObject().put("x", x.toDouble()).put("y", y.toDouble()))
		.put("size", JSONObject().put("width", width.toDouble()).put("height", height.toDouble()))
}
