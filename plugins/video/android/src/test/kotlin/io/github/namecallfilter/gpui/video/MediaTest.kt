package io.github.namecallfilter.gpui.video

import android.Manifest
import androidx.media3.common.C
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowPowerManager

@RunWith(RobolectricTestRunner::class)
class MediaTest {
	@get:Rule
	val decoders = Decoders()

	private val context = RuntimeEnvironment.getApplication()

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

	// Media3 makes a player's wake lock as its wake mode enables it. Robolectric's locks do not reliably tell whether they
	// are held and its Wi-Fi locks are not listed, so the tests tell whether a player has a wake lock.
	@Test
	fun aPlayerOfTheNetworkWakeModeKeepsThePhoneAwake() {
		shadowOf(context).grantPermissions(Manifest.permission.WAKE_LOCK)
		Stream().use { stream ->
			stream.open(playing = true, media = { put("wake_mode", "network") })

			stream.until { ShadowPowerManager.getLatestWakeLock() != null }
		}
	}

	@Test
	fun aPlayerWithoutAWakeModeKeepsTheOneOfTheAppsBuilder() {
		shadowOf(context).grantPermissions(Manifest.permission.WAKE_LOCK)
		Stream().use { stream ->
			stream.open(playing = true, builder = { setWakeMode(C.WAKE_MODE_LOCAL) })

			stream.until { ShadowPowerManager.getLatestWakeLock() != null }
		}
	}

	@Test
	fun aPlayerOfNoWakeModeKeepsNothingAwakeWhateverTheAppsBuilderSays() {
		shadowOf(context).grantPermissions(Manifest.permission.WAKE_LOCK)
		Stream().use { stream ->
			stream.open(playing = true, media = { put("wake_mode", "none") }, builder = { setWakeMode(C.WAKE_MODE_LOCAL) })
			stream.until { stream.player.isPlaying && stream.player.currentPosition >= 1_000 }

			assertNull(ShadowPowerManager.getLatestWakeLock())
		}
	}
}
