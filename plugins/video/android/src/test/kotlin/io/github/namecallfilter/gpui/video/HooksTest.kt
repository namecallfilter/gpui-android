package io.github.namecallfilter.gpui.video

import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.ui.PlayerView
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class HooksTest {
	@get:Rule
	val decoders = Decoders()

	@Test
	fun theAppsAndroidCodeSetsUpEachPlayerAndItsItemForItsMediaBeforeItPrepares() {
		Stream().use { stream ->
			val told = ArrayList<MediaContext>()
			var stateAsItWasSetUp: Int? = null
			VideoPlugin.mediaItemBuilder = { media ->
				told += media
				MediaItem.Builder().setUri(media.uri).setMediaId("episode-1")
			}
			VideoPlugin.onCreatePlayer = { player, media ->
				told += media
				stateAsItWasSetUp = player.playbackState
				player.volume = 0.5f
			}

			stream.open(playing = false, media = { put("tag", "episode").put("extras", JSONObject().put("drm", "widevine")) })
			stream.until { stream.player.playbackState == Player.STATE_READY }

			assertEquals(2, told.size)
			assertSame(told[0], told[1])
			assertEquals(1L, told[0].playerId)
			assertEquals("episode", told[0].tag)
			assertEquals("widevine", (told[0].extras as JSONObject).getString("drm"))
			assertEquals(Player.STATE_IDLE, stateAsItWasSetUp)
			assertEquals("episode-1", stream.player.currentMediaItem?.mediaId)
			assertEquals(0.5f, stream.player.volume)
		}
	}

	@Test
	fun theAppsAndroidCodeFindsAPlayerByItsIdWhileItIsOpen() {
		Stream().use { stream ->
			assertNull(VideoPlugin.player(1))

			stream.open(playing = false)
			assertSame(stream.player, VideoPlugin.player(1))

			stream.closePlayer()
			stream.until { VideoPlugin.player(1) == null }
		}
	}

	@Test
	fun theAppsAndroidCodeSetsUpEachViewOfAPlayer() {
		val made = ArrayList<PlayerView>()
		VideoPlugin.onCreatePlayerView = { view ->
			made += view
			view.useController = true
		}
		try {
			val view = VideoPlugin.Views.surface.create(RuntimeEnvironment.getApplication())

			assertEquals(listOf<PlayerView>(view), made)
			assertTrue(view.useController)
		} finally {
			VideoPlugin.onCreatePlayerView = null
		}
	}
}
