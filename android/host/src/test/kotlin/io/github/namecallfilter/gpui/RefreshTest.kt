package io.github.namecallfilter.gpui

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RefreshTest {
	@Test
	fun aPullFarEnoughDownIsToldOfAndShownUntilTheAppAnswersIt() {
		val refresh = Refresh().apply { refreshable = true }

		assertFalse(refresh.letGo(far = false))
		assertFalse(refresh.shown)
		assertTrue(refresh.letGo(far = true))
		assertTrue(refresh.shown)
		assertFalse("a list that shows it is not pulled again", refresh.letGo(far = true))
		refresh.answered()
		assertFalse(refresh.shown)
		assertTrue(refresh.letGo(far = true))
	}

	@Test
	fun aListShowsThatItRefreshesWhileTheAppSaysSoAndAnAnswerLeavesItSo() {
		val refresh = Refresh().apply {
			refreshable = true
			refreshing = true
		}

		assertTrue(refresh.shown)
		assertFalse(refresh.letGo(far = true))
		refresh.refreshing = false
		assertTrue(refresh.letGo(far = true))
		refresh.refreshing = true
		refresh.answered()
		assertTrue(refresh.shown)
	}

	@Test
	fun aListStartsToShowThatItRefreshesOnceUntilItStopsShowingIt() {
		val refresh = Refresh().apply { refreshable = true }

		assertFalse(refresh.started())
		refresh.letGo(far = true)
		assertTrue(refresh.started())
		refresh.refreshing = true
		refresh.answered()
		assertFalse("a list that goes on showing it does not start again", refresh.started())
		refresh.refreshing = false
		assertFalse(refresh.started())
		refresh.letGo(far = true)
		assertTrue(refresh.started())
	}

	@Test
	fun aPullOfAListThatCannotBePulledIsNotToldOf() {
		assertFalse(Refresh().letGo(far = true))
	}
}
