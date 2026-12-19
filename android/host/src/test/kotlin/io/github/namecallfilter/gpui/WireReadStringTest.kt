package io.github.namecallfilter.gpui

import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.assertEquals
import org.junit.Test

class WireReadStringTest {
	@Test
	fun readsStringsFromHeapSlicedAndDirectBuffers() {
		val large = "hello-world-".repeat(6000) // > 64 KiB scratch cap
		val cases = listOf("", "ascii", "café naïve 🚀 日本語", large)
		val total = cases.sumOf { Int.SIZE_BYTES + it.toByteArray(Charsets.UTF_8).size }

		fun fill(buffer: ByteBuffer) {
			buffer.order(ByteOrder.LITTLE_ENDIAN)
			for (text in cases) {
				val utf8 = text.toByteArray(Charsets.UTF_8)
				buffer.putInt(utf8.size)
				buffer.put(utf8)
			}
		}

		// Heap ByteBuffer with non-zero arrayOffset via slice().
		val backing = ByteArray(16 + total)
		val sliced = ByteBuffer.wrap(backing, 16, total).slice().order(ByteOrder.LITTLE_ENDIAN)
		fill(sliced)
		sliced.flip()
		for (expected in cases) {
			assertEquals(expected, Wire.readString(sliced))
		}
		assertEquals(0, sliced.remaining())

		// DirectByteBuffer (reuses thread-local scratch up to 64 KiB and handles > 64 KiB).
		val direct = ByteBuffer.allocateDirect(total).order(ByteOrder.LITTLE_ENDIAN)
		fill(direct)
		direct.flip()
		for (expected in cases) {
			assertEquals(expected, Wire.readString(direct))
		}
		assertEquals(0, direct.remaining())
	}
}
