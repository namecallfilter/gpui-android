package io.github.namecallfilter.gpui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class WireVersionTest {
	@Test
	fun aLibraryOfTheHostsVersionLoads() {
		checkWireVersion("libapp.so", Wire.VERSION)
	}

	@Test
	fun aLibraryOfAnotherVersionFailsNamingBothVersions() {
		val failure = assertThrows(IllegalStateException::class.java) { checkWireVersion("libapp.so", 22) }
		assertEquals(
			"libapp.so speaks version 22 of the wire format and this host speaks version 23: " +
				"build both from the same release of gpui-android",
			failure.message,
		)
	}
}
