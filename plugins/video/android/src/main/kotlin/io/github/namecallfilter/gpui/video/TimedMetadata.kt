package io.github.namecallfilter.gpui.video

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.DataReader
import androidx.media3.common.Format
import androidx.media3.common.Metadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.util.ParsableByteArray
import androidx.media3.common.util.TimestampAdjuster
import androidx.media3.common.util.Util
import androidx.media3.exoplayer.analytics.PlayerId
import androidx.media3.exoplayer.hls.DefaultHlsExtractorFactory
import androidx.media3.exoplayer.hls.HlsExtractorFactory
import androidx.media3.exoplayer.hls.HlsMediaChunkExtractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.ExtractorOutput
import androidx.media3.extractor.ForwardingExtractorOutput
import androidx.media3.extractor.ForwardingTrackOutput
import androidx.media3.extractor.TrackOutput
import androidx.media3.extractor.metadata.emsg.EventMessageDecoder
import androidx.media3.extractor.metadata.id3.PrivFrame
import androidx.media3.extractor.metadata.id3.TextInformationFrame
import androidx.media3.extractor.mp4.Sniffer
import androidx.media3.extractor.text.SubtitleParser
import java.io.EOFException
import org.json.JSONArray
import org.json.JSONObject

/** The ID3 frames of [metadata], which [player] has come to, as the crate's `TimedMetadata` reads them, or `null` for none. */
internal fun timedMetadata(player: Player, metadata: Metadata): JSONObject? {
	val frames = JSONArray()
	for (index in 0 until metadata.length()) {
		when (val entry = metadata[index]) {
			is TextInformationFrame -> frames.put(
				JSONObject().put(
					"text",
					JSONObject().put("id", entry.id).put("description", entry.description).put("values", JSONArray(entry.values)),
				),
			)
			is PrivFrame -> frames.put(
				JSONObject().put(
					"private",
					JSONObject().put("owner", entry.owner).put("data", JSONArray(entry.privateData.map { it.toInt() and 0xff })),
				),
			)
			else -> {}
		}
	}
	if (frames.length() == 0) return null
	val period = player.currentTimeline.getPeriod(player.currentPeriodIndex, Timeline.Period())
	val position = Util.usToMs(metadata.presentationTimeUs + period.positionInWindowUs)
	return JSONObject().put("position_millis", position.coerceAtLeast(0)).put("frames", frames)
}

/**
 * Reads what Media3 reads of a segment of an HLS stream, with the ID3 tags of the fMP4 event messages of [schemes] too.
 *
 * Media3's own factory gives a version 0 event message a wrong time: it adds the offset of the stream's timestamps twice
 * unless the segment has a `sidx` box. So here its extractor reads the times of an fMP4 segment as they are in it.
 */
internal class Id3ExtractorFactory(private val schemes: Set<String>) : HlsExtractorFactory {
	private val media3 = DefaultHlsExtractorFactory()

	override fun createExtractor(
		uri: Uri,
		format: Format,
		muxedCaptionFormats: List<Format>?,
		timestampAdjuster: TimestampAdjuster,
		responseHeaders: Map<String, List<String>>,
		sniffingExtractorInput: ExtractorInput,
		playerId: PlayerId,
	): HlsMediaChunkExtractor {
		fun extractor(adjuster: TimestampAdjuster) =
			media3.createExtractor(uri, format, muxedCaptionFormats, adjuster, responseHeaders, sniffingExtractorInput, playerId)
		if (!isFragmentedMp4(sniffingExtractorInput)) return extractor(timestampAdjuster)
		val unadjusted = extractor(TimestampAdjuster(TimestampAdjuster.MODE_NO_OFFSET))
		return object : HlsMediaChunkExtractor by unadjusted {
			override fun init(extractorOutput: ExtractorOutput) =
				unadjusted.init(AdjustedOutput(extractorOutput, timestampAdjuster, schemes))
		}
	}

	private fun isFragmentedMp4(input: ExtractorInput): Boolean {
		input.resetPeekPosition()
		return try {
			Sniffer.sniffFragmented(input) == null
		} catch (_: EOFException) {
			false
		} finally {
			input.resetPeekPosition()
		}
	}

	// Kotlin's delegation leaves out the default methods of a Java interface.
	override fun setSubtitleParserFactory(subtitleParserFactory: SubtitleParser.Factory) = apply {
		media3.setSubtitleParserFactory(subtitleParserFactory)
	}

	override fun experimentalParseSubtitlesDuringExtraction(parseSubtitlesDuringExtraction: Boolean) = apply {
		media3.experimentalParseSubtitlesDuringExtraction(parseSubtitlesDuringExtraction)
	}

	override fun experimentalSetCodecsToParseWithinGopSampleDependencies(codecsToParseWithinGopSampleDependencies: Int) = apply {
		media3.experimentalSetCodecsToParseWithinGopSampleDependencies(codecsToParseWithinGopSampleDependencies)
	}

	override fun getOutputTextFormat(sourceFormat: Format): Format = media3.getOutputTextFormat(sourceFormat)
}

/** Gives [output] the samples of an extractor that does not adjust their times, at the times that [adjuster] makes them. */
private class AdjustedOutput(
	output: ExtractorOutput,
	private val adjuster: TimestampAdjuster,
	private val schemes: Set<String>,
) : ForwardingExtractorOutput(output) {
	private val messages = ArrayList<EventMessages>()

	override fun track(id: Int, type: Int): TrackOutput {
		val track = super.track(id, type)
		if (type == C.TRACK_TYPE_METADATA) return EventMessages(track).also(messages::add)
		return object : ForwardingTrackOutput(track) {
			override fun sampleMetadata(timeUs: Long, flags: Int, size: Int, offset: Int, cryptoData: TrackOutput.CryptoData?) {
				super.sampleMetadata(adjuster.adjustSampleTimestamp(timeUs), flags, size, offset, cryptoData)
				messages.forEach(EventMessages::flush)
			}
		}
	}

	private class Message(val timeUs: Long, val flags: Int, val id3: ByteArray)

	private inner class EventMessages(private val track: TrackOutput) : TrackOutput {
		private var bytes = ByteArray(0)
		private var isEventMessage = false

		// The time of the first sample that an adjuster is given is the start of the segment to it, which the time of a
		// message need not be, so messages that come before any other sample wait for one.
		private val waiting = ArrayDeque<Message>()

		override fun format(format: Format) {
			isEventMessage = format.sampleMimeType == MimeTypes.APPLICATION_EMSG
			track.format(ID3)
		}

		override fun sampleData(input: DataReader, length: Int, allowEndOfInput: Boolean, sampleDataPart: Int): Int {
			val read = ByteArray(length)
			val count = input.read(read, 0, length)
			if (count != C.RESULT_END_OF_INPUT) {
				bytes += read.copyOf(count)
			} else if (!allowEndOfInput) {
				throw EOFException()
			}
			return count
		}

		override fun sampleData(data: ParsableByteArray, length: Int, sampleDataPart: Int) {
			val read = ByteArray(length)
			data.readBytes(read, 0, length)
			bytes += read
		}

		override fun sampleMetadata(timeUs: Long, flags: Int, size: Int, offset: Int, cryptoData: TrackOutput.CryptoData?) {
			val end = bytes.size - offset
			val sample = bytes.copyOfRange(end - size, end)
			bytes = bytes.copyOfRange(end, bytes.size)
			if (!isEventMessage) return
			val message = EventMessageDecoder().decode(ParsableByteArray(sample))
			if (message.schemeIdUri !in schemes && message.wrappedMetadataFormat != ID3) return
			waiting += Message(timeUs, flags, message.messageData)
			if (adjuster.isInitialized) flush()
		}

		fun flush() {
			while (waiting.isNotEmpty()) {
				val message = waiting.removeFirst()
				track.sampleData(ParsableByteArray(message.id3), message.id3.size)
				track.sampleMetadata(adjuster.adjustSampleTimestamp(message.timeUs), message.flags, message.id3.size, 0, null)
			}
		}
	}

	private companion object {
		val ID3: Format = Format.Builder().setSampleMimeType(MimeTypes.APPLICATION_ID3).build()
	}
}
