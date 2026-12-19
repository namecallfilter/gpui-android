package io.github.namecallfilter.gpui.video

import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class MediaTest {
	@get:Rule
	val decoders = Decoders()

	@Test
	fun aStreamWhoseUriHasNoExtensionPlaysAsItsMediaTypeSaysAndIsLoadedWithItsHeaders() {
		Stream(STREAM + ("master" to STREAM.getValue("stream.m3u8"))).use { stream ->
			var told: MediaContext? = null
			VideoPlugin.onCreatePlayer = { _, media -> told = media }

			stream.open(
				playing = false,
				media = {
					put("uri", "https://cdn.example.com/master?signature=secret")
					put("mime_type", MimeTypes.APPLICATION_M3U8)
					put("headers", JSONObject().put("Authorization", "Bearer secret").put("X-Client", "tv"))
				},
			)
			stream.until { stream.player.playbackState == Player.STATE_READY }

			assertEquals("master", stream.loaded.first().first)
			assertTrue(stream.requestHeaders.isNotEmpty())
			assertTrue(stream.requestHeaders.all { it == mapOf("Authorization" to "Bearer secret", "X-Client" to "tv") })
			val media = checkNotNull(told)
			assertEquals(MimeTypes.APPLICATION_M3U8, media.mimeType)
			assertEquals(mapOf("Authorization" to "Bearer secret", "X-Client" to "tv"), media.headers)
		}
	}
}
