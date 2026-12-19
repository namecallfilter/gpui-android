package io.github.namecallfilter.gpui

import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.assertEquals
import org.junit.Test

class HostStringsTest {
	@Test
	fun packStringsEncodesLengthPrefixedUtf8() {
		val input = listOf("en-US", "", "مرحبًا", "日本語 🚀")
		val packed = packStrings(input)
		val buffer = ByteBuffer.wrap(packed).order(ByteOrder.LITTLE_ENDIAN)
		val decoded = ArrayList<String>()
		while (buffer.hasRemaining()) {
			val length = buffer.getInt()
			val bytes = ByteArray(length)
			buffer.get(bytes)
			decoded.add(bytes.decodeToString())
		}
		assertEquals(input, decoded)
	}
}
