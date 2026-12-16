package io.github.namecallfilter.gpui.video

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.common.util.TimestampAdjuster
import androidx.media3.exoplayer.analytics.PlayerId
import androidx.media3.extractor.metadata.id3.Id3Decoder
import androidx.media3.extractor.metadata.id3.TextInformationFrame
import androidx.media3.test.utils.FakeExtractorInput
import androidx.media3.test.utils.FakeExtractorOutput
import java.nio.ByteBuffer
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val SCHEME = "urn:example:id3"
private const val AOM_SCHEME = "https://aomedia.org/emsg/ID3"

@RunWith(RobolectricTestRunner::class)
class TimedMetadataTest {
	@get:Rule
	val decoders = Decoders()

	@Test
	fun aPlayerTellsOfTheFramesOfEachSegmentAsItPlaysThemWhicheverTrackTheyAreOf() {
		Stream().use { stream ->
			stream.open(playing = false, schemes = listOf(SCHEME))
			val metadata = stream.metadata()
			stream.until { stream.player.isLoading }
			stream.until { !stream.player.isLoading }
			assertEquals(emptyList<JSONObject>(), metadata)

			stream.select(JSONObject().put("track", "main:0"))
			stream.player.play()
			stream.until { metadata.size == 12 }

			val seconds = metadata.mapIndexed { index, item ->
				val text = item.getJSONArray("frames").getJSONObject(0).getJSONObject("text")
				assertEquals("""{"id":"TXXX","description":"segment","values":["$index"]}""", text.toString())
				val private = item.getJSONArray("frames").getJSONObject(1).getJSONObject("private")
				assertEquals("""{"owner":"example.com","data":[0,127,255,$index]}""", private.toString())
				item.getLong("position_millis") / 1000.0
			}
			seconds.forEachIndexed { index, at -> assertEquals("segment $index", index + 0.25, at, 0.1) }
		}
	}

	@Test
	fun noneOfManyFramesThatComeAtOnceIsDropped() {
		val playlist = "#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXTINF:1,\nsegment.mp4\n#EXT-X-ENDLIST"
		val messages = Array(200) { emsg(version = 0, SCHEME, millis = 250, text = "$it") }
		val files = mapOf("stream.m3u8" to playlist.encodeToByteArray(), "segment.mp4" to segment(*messages))
		Stream(files).use { stream ->
			stream.open(playing = true, schemes = listOf(SCHEME))
			val metadata = stream.metadata()
			stream.until { stream.playback.lastOrNull()?.getString("state") == "ended" }

			val texts = metadata.map { it.getJSONArray("frames").getJSONObject(0).getJSONObject("text").getJSONArray("values").getString(0) }
			assertEquals(List(200, Int::toString), texts)
		}
	}

	@Test
	fun aMessageOfVersion0IsAtItsDeltaFromTheStartOfItsSegment() {
		val read = read(segment(emsg(version = 0, AOM_SCHEME, millis = 250)))
		assertEquals(listOf(START_US + 250_000), read.messages.map { it.first })
	}

	@Test
	fun aMessageOfVersion1IsAtItsTimeAndDoesNotMoveTheSegmentThatItIsIn() {
		val without = read(segment())
		val read = read(segment(emsg(version = 1, AOM_SCHEME, millis = SEGMENT_MILLIS + 250)))
		assertEquals(listOf(START_US + 250_000), read.messages.map { it.first })
		assertEquals(without.samples, read.samples)
		assertEquals(START_US, read.samples.min())
	}

	@Test
	fun messagesOfTheSchemesThatTheAppNamesAreReadWithThoseOfTheStandardOneAndOthersAreNot() {
		val segment = segment(
			emsg(version = 0, AOM_SCHEME, millis = 0, text = "standard"),
			emsg(version = 0, SCHEME, millis = 100, text = "named"),
			emsg(version = 0, "urn:example:other", millis = 200, text = "other"),
		)
		assertEquals(listOf("standard", "named"), read(segment, SCHEME).messages.map { it.second })
		assertEquals(listOf("standard"), read(segment).messages.map { it.second })
	}

	private class Read(val samples: List<Long>, val messages: List<Pair<Long, String>>)

	private fun read(segment: ByteArray, vararg schemes: String): Read {
		val input = FakeExtractorInput.Builder().setData(segment).build()
		val output = FakeExtractorOutput()
		val extractor = Id3ExtractorFactory(schemes.toSet()).createExtractor(
			Uri.parse("https://example.com/segment.mp4"),
			Format.Builder().build(),
			/* muxedCaptionFormats= */ null,
			TimestampAdjuster(START_US),
			emptyMap(),
			input,
			PlayerId.UNSET,
		)
		extractor.init(output)
		while (extractor.read(input)) continue
		val messages = output.getTrackOutputsForType(C.TRACK_TYPE_METADATA).single()
		assertEquals(MimeTypes.APPLICATION_ID3, messages.lastFormat?.sampleMimeType)
		return Read(
			output.getTrackOutputsForType(C.TRACK_TYPE_VIDEO).single().sampleTimesUs,
			List(messages.sampleCount) {
				val id3 = checkNotNull(Id3Decoder().decode(messages.getSampleData(it), messages.getSampleData(it).size))
				messages.getSampleTimeUs(it) to (id3[0] as TextInformationFrame).values.single()
			},
		)
	}

	/** The first segment of a stream's video, whose times start at [SEGMENT_MILLIS], with [messages] before it. */
	private fun segment(vararg messages: ByteArray): ByteArray {
		val stream = STREAM.getValue("72p.mp4")
		val boxes = generateSequence(0) { it + size(stream, it) }.takeWhile { it < stream.size }.map { start ->
			stream.decodeToString(start + 4, start + 8) to stream.copyOfRange(start, start + size(stream, start))
		}
		val (header, media) = boxes.filter { it.first != "emsg" }.map { it.second }.take(4).chunked(2).toList()
		return (header + messages + media).reduce(ByteArray::plus)
	}

	private fun size(boxes: ByteArray, start: Int) = ByteBuffer.wrap(boxes).getInt(start)

	private fun emsg(version: Int, scheme: String, millis: Int, text: String = ""): ByteArray {
		val names = "$scheme\u0000\u0000".encodeToByteArray()
		val scale = 1000
		val fields = when (version) {
			0 -> names + ints(scale, millis, /* duration= */ -1, /* id= */ 0)
			else -> ints(scale, 0, millis, /* duration= */ -1, /* id= */ 0) + names
		}
		val utf8 = byteArrayOf(3)
		val frame = utf8 + "\u0000$text".encodeToByteArray()
		val tag = "TXXX".encodeToByteArray() + ints(frame.size) + ByteArray(2) + frame
		val id3 = "ID3".encodeToByteArray() + byteArrayOf(4, 0, 0) + ints(tag.size) + tag
		val body = ints(version shl 24) + fields + id3
		return ints(body.size + 8) + "emsg".encodeToByteArray() + body
	}

	private fun ints(vararg values: Int): ByteArray = ByteBuffer.allocate(4 * values.size).apply { values.forEach(::putInt) }.array()

	private companion object {
		const val START_US = 5_000_000L
		const val SEGMENT_MILLIS = 1_000_000
	}
}
