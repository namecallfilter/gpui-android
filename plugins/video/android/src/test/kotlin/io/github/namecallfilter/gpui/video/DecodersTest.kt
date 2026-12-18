package io.github.namecallfilter.gpui.video

import android.media.MediaCodecInfo.CodecCapabilities
import android.media.MediaFormat
import androidx.media3.common.MimeTypes
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.MediaCodecInfoBuilder
import org.robolectric.shadows.MediaCodecInfoBuilder.CodecCapabilitiesBuilder
import org.robolectric.shadows.ShadowMediaCodecList

@RunWith(RobolectricTestRunner::class)
class DecodersTest {
	@Test
	fun thePhonesDecodersOfAMediaTypeAreListedWithWhetherTheyRunOnHardware() {
		codec("c2.vendor.hevc.decoder", MimeTypes.VIDEO_H265, encoder = false, hardware = true)
		codec("c2.android.hevc.decoder", MimeTypes.VIDEO_H265, encoder = false, hardware = false)
		codec("c2.android.hevc.encoder", MimeTypes.VIDEO_H265, encoder = true, hardware = false)
		codec("c2.android.avc.decoder", MimeTypes.VIDEO_H264, encoder = false, hardware = false)

		assertEquals(
			listOf("c2.vendor.hevc.decoder" to true, "c2.android.hevc.decoder" to false),
			listed(decoders("VIDEO/HEVC")),
		)
		assertEquals(emptyList<Pair<String, Boolean>>(), listed(decoders(MimeTypes.VIDEO_AV1)))
	}

	private fun codec(name: String, mime: String, encoder: Boolean, hardware: Boolean) {
		val capabilities = CodecCapabilitiesBuilder.newBuilder()
			.setMediaFormat(MediaFormat.createVideoFormat(mime, 1920, 1080))
			.setIsEncoder(encoder)
			.setColorFormats(intArrayOf(CodecCapabilities.COLOR_FormatYUV420Flexible))
			.build()
		ShadowMediaCodecList.addCodec(
			MediaCodecInfoBuilder.newBuilder()
				.setName(name)
				.setIsEncoder(encoder)
				.setIsHardwareAccelerated(hardware)
				.setCapabilities(capabilities)
				.build(),
		)
	}

	private fun listed(decoders: JSONArray) = (0 until decoders.length()).map(decoders::getJSONObject).map {
		it.getString("name") to it.getBoolean("hardware_accelerated")
	}
}
