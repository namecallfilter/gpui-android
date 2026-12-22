package io.github.namecallfilter.gpui

import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class BrushesTest {
	private val red = argb(RED)
	private val green = argb(GREEN)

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
		assertEquals(Brush.Radial(circle, BrushGradient(Wire.TileMode.REPEAT, stops, emptyList(), area)), brush)
		assertEquals(0, buffer.remaining())
		// The circle's three numbers, each stop's place and four channels of its color, and the area's four numbers.
		assertEquals(3 + 2 * 5 + 4, places.channelCount)
	}

	@Test
	fun theOffsetsInFrontOfAGradientMoveItsStopsByAPartOfItsLengthAndAreChannels() {
		val buffer = ByteBuffer.allocate(64).order(ByteOrder.LITTLE_ENDIAN)
			.put(Wire.BrushKind.OFFSETS.toByte())
			.putInt(2).putFloat(24f).putFloat(-24f)
			.put(Wire.BrushKind.LINEAR.toByte())
			.putFloat(180f)
			.put(Wire.TileMode.CLAMP.toByte())
			.putInt(2).putFloat(0f).putInt(RED).putFloat(1f).putInt(GREEN)
			.put(0)
		buffer.flip()
		val places = Places()

		val brush = readBrush(buffer, places)

		val stops = listOf(Wire.ColorStop(0f, RED), Wire.ColorStop(1f, GREEN))
		val gradient = BrushGradient(Wire.TileMode.CLAMP, stops, listOf(24f, -24f), null)
		assertEquals(Brush.Linear(180f, gradient), brush)
		assertEquals(0, buffer.remaining())
		assertEquals(2 + 1 + 2 * 5, places.channelCount)
		assertArrayEquals(floatArrayOf(0.25f, 0.75f), GradientStops(gradient, scale = 2f).along(192f), 0f)
	}

	@Test
	fun aPatternIsReadWithItsShapeAndEachOfItsNumbersAndColorsIsAChannel() {
		val buffer = ByteBuffer.allocate(64).order(ByteOrder.LITTLE_ENDIAN)
			.put(Wire.BrushKind.PATTERN.toByte())
			.put(Wire.PatternShape.CHECKERBOARD.toByte()).putInt(RED).putFloat(8f).putFloat(0f)
			.put(1).putFloat(10f).putFloat(20f).putFloat(30f).putFloat(40f)
		buffer.flip()
		val places = Places()

		val brush = readBrush(buffer, places)

		val pattern = Wire.BrushPattern(Wire.PatternShape.CHECKERBOARD, RED, 8f, 0f)
		assertEquals(Brush.Pattern(pattern, Wire.BrushArea(10f, 20f, 30f, 40f)), brush)
		assertEquals(0, buffer.remaining())
		assertEquals(4 + 2 + 4, places.channelCount)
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

	@Test
	fun aRepeatedSweepRepeatsItsStopsRoundTheTurn() {
		val (at, colors) = sweepStops(Wire.TileMode.REPEAT, floatArrayOf(0f, 0.5f), intArrayOf(red, green))

		assertArrayEquals(floatArrayOf(0f, 0.5f, 0.5f, 1f), at, 0f)
		assertArrayEquals(intArrayOf(red, green, red, green), colors)
	}

	@Test
	fun aMirroredSweepGoesBackAndForthFromItsFirstStopAndHasTheSameColorAtBothEndsOfItsTurn() {
		val (at, colors) = sweepStops(Wire.TileMode.MIRROR, floatArrayOf(0.25f, 0.75f), intArrayOf(red, green))

		assertArrayEquals(floatArrayOf(0f, 0.25f, 0.25f, 0.75f, 0.75f, 1f), at, 0f)
		val between = 0xff808000.toInt()
		assertArrayEquals(intArrayOf(between, red, red, green, green, between), colors)
	}

	@Test
	fun aRepeatThatEndsWhereTheTurnDoesGoesToItsLastStopThoughTheNextOneIsRoundedToBeforeIt() {
		val (at, colors) = sweepStops(Wire.TileMode.REPEAT, floatArrayOf(0.3f, 0.4f), intArrayOf(red, green))

		assertEquals(0.9f, at[at.size - 2], 0.0001f)
		assertEquals(red, colors[colors.size - 2])
		assertEquals(1f, at.last(), 0f)
		assertEquals(green, colors.last())
	}

	@Test
	fun aDecalSweepIsClearBeforeItsFirstStopAndPastItsLast() {
		val (at, colors) = sweepStops(Wire.TileMode.DECAL, floatArrayOf(0.25f, 0.75f), intArrayOf(red, green))

		assertArrayEquals(floatArrayOf(0f, 0.25f, 0.25f, 0.75f, 0.75f, 1f), at, 0f)
		assertArrayEquals(intArrayOf(0, 0, red, green, 0, 0), colors)
	}

	@Test
	fun aRepeatShorterThanA256thOfATurnIsDrawnThatLong() {
		val (at, _) = sweepStops(Wire.TileMode.REPEAT, floatArrayOf(0f, 0.001f), intArrayOf(red, green))

		assertEquals(1f / 256, at[1], 0f)
		assertEquals(1f / 256, at[2], 0f)
		assertEquals(2f / 256, at[3], 0f)
	}

	private companion object {
		const val RED = 0xff0000ff.toInt()
		const val GREEN = 0x00ff00ff
	}
}
