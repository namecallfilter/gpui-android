package io.github.namecallfilter.gpui

import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.assertEquals
import org.junit.Test

class BrushesTest {
	@Test
	fun aRadialGradientIsReadWithItsCircleStopsAndAreaAndEachOfItsNumbersAndColorsIsAChannel() {
		val buffer = ByteBuffer.allocate(64).order(ByteOrder.LITTLE_ENDIAN)
			.put(Wire.BrushKind.RADIAL.toByte())
			.putFloat(0.25f).putFloat(0.75f).putFloat(0.5f)
			.put(Wire.RadialShape.ELLIPSE.toByte()).put(Wire.RadialSize.FARTHEST_CORNER.toByte())
			.put(Wire.TileMode.REPEAT.toByte())
			.putInt(2).putFloat(0f).putInt(RED).putFloat(1f).putInt(GREEN)
			.put(1).putFloat(10f).putFloat(20f).putFloat(30f).putFloat(40f)
		buffer.flip()
		val places = Places()

		val brush = readBrush(buffer, places)

		val circle = Wire.BrushCircle(0.25f, 0.75f, 0.5f, Wire.RadialShape.ELLIPSE, Wire.RadialSize.FARTHEST_CORNER)
		val stops = listOf(Wire.ColorStop(0f, RED), Wire.ColorStop(1f, GREEN))
		val area = Wire.BrushArea(10f, 20f, 30f, 40f)
		assertEquals(Brush.Radial(circle, Wire.BrushGradient(Wire.TileMode.REPEAT, stops, area)), brush)
		assertEquals(0, buffer.remaining())
		// The circle's three numbers, each stop's place and four channels of its color, and the area's four numbers.
		assertEquals(3 + 2 * 5 + 4, places.channelCount)
	}

	@Test
	fun anImageIsReadWithItsFitTileAndOpacityThenWhereItLoadsFromAndItsOpacityIsAChannel() {
		val source = "https://example.com/a.png".toByteArray()
		val buffer = ByteBuffer.allocate(64).order(ByteOrder.LITTLE_ENDIAN)
			.put(Wire.BrushKind.IMAGE.toByte())
			.put(Wire.ObjectFit.NONE.toByte()).put(Wire.TileMode.MIRROR.toByte()).putFloat(0.5f)
			.putInt(source.size).put(source)
			.put(0)
		buffer.flip()
		val places = Places()

		val brush = readBrush(buffer, places)

		val image = Wire.BrushImage(Wire.ObjectFit.NONE, Wire.TileMode.MIRROR, 0.5f)
		assertEquals(Brush.Image(image, "https://example.com/a.png", null), brush)
		assertEquals(0, buffer.remaining())
		assertEquals(1, places.channelCount)
	}

	private companion object {
		const val RED = 0xff0000ff.toInt()
		const val GREEN = 0x00ff00ff
	}
}
