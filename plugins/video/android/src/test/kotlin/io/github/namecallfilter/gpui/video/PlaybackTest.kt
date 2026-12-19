package io.github.namecallfilter.gpui.video

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.VideoSize
import androidx.media3.common.SimpleBasePlayer.MediaItemData
import androidx.media3.common.util.Util
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpDataSource
import androidx.media3.datasource.TransferListener
import androidx.media3.exoplayer.ExoPlaybackException
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.analytics.PlayerId
import androidx.media3.exoplayer.source.MediaSource.MediaPeriodId
import androidx.media3.test.utils.FakeClock
import androidx.media3.test.utils.FakePlayer
import androidx.media3.test.utils.FakeTimeline
import androidx.media3.test.utils.robolectric.RobolectricUtil.runMainLooperUntil
import java.io.FileNotFoundException
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

private const val URI = "https://example.com/live.m3u8?token=super-secret-value"

@RunWith(RobolectricTestRunner::class)
class PlaybackTest {
	@Test
	fun aPlayerInALiveStreamTellsHowFarBehindTheLiveEdgeItIsAndWhenTheStreamWasRecorded() {
		val start = System.currentTimeMillis() - 60_000
		val player = FakePlayer(Player.STATE_READY, playWhenReady = true, listOf(live(start)), playbackSpeed = 1.25f)
		player.seekTo(20_000)

		val playback = playback(player)

		val live = playback.getJSONObject("live")
		assertEquals(start, live.getLong("window_start_epoch_millis"))
		assertEquals(40_000.0, live.getDouble("offset_millis"), 5_000.0)
		assertEquals(20_000, playback.getLong("position_millis"))
		assertEquals(30_000, playback.getLong("duration_millis"))
		assertEquals(1.25, playback.getDouble("speed"), 0.0)
	}

	@Test
	fun aVideoThatIsNotLiveHasNoLivePosition() {
		val recorded = MediaItemData.Builder("video").setDurationUs(C.MICROS_PER_SECOND).build()
		val player = FakePlayer(Player.STATE_READY, playlist = listOf(recorded))

		assertFalse(playback(player).has("live"))
	}

	@Test
	fun aPlayerTellsTheSizeOfItsPictureOnceItKnowsIt() {
		assertFalse(playback(FakePlayer(Player.STATE_IDLE)).has("video_size"))

		val anamorphic = object : ForwardingPlayer(FakePlayer(Player.STATE_IDLE)) {
			override fun getVideoSize() = VideoSize(1440, 1080, 4f / 3f)
		}
		val size = playback(anamorphic).getJSONObject("video_size")

		assertEquals(1440, size.getInt("width"))
		assertEquals(1080, size.getInt("height"))
		assertEquals(4.0 / 3.0, size.getDouble("pixel_aspect_ratio"), 1e-6)
	}

	@Test
	fun aLiveStreamThatDoesNotSayWhenItWasRecordedHasNoLivePosition() {
		val player = FakePlayer(Player.STATE_READY, playlist = listOf(live(C.TIME_UNSET)))

		assertFalse(playback(player).has("live"))
	}

	@Test
	fun anErrorIsDescribedWithoutTheUriThatItsCausesQuote() {
		val spec = DataSpec(Uri.parse(URI))
		val status = HttpDataSource.InvalidResponseCodeException(403, URI, IOException(URI), emptyMap(), spec, byteArrayOf())
		val error = ExoPlaybackException.createForSource(status, PlaybackException.ERROR_CODE_IO_BAD_HTTP_STATUS)

		assertEquals("ERROR_CODE_IO_BAD_HTTP_STATUS: InvalidResponseCodeException 403: IOException", describe(error))
	}

	@Test
	fun theMediaThatTheAppsHooksAreToldOfRedactsItsUriHeadersAndExtrasInALog() {
		assertEquals(
			"MediaContext(playerId=7, uri=[redacted], tag=null, extras=null, mimeType=null, headers={})",
			MediaContext(7, URI).toString(),
		)
		val media = MediaContext(
			playerId = 7,
			uri = URI,
			tag = "episode",
			extras = JSONObject().put("token", "super-secret-value"),
			mimeType = "application/x-mpegURL",
			headers = mapOf("Authorization" to "Bearer super-secret-value"),
		)
		assertEquals(
			"MediaContext(playerId=7, uri=[redacted], tag=episode, extras=[redacted], mimeType=application/x-mpegURL, " +
				"headers={Authorization=[redacted]})",
			media.toString(),
		)
	}

	@Test
	fun aPlayerBuffersAsItsMediaSays() {
		val control = loadControl(buffering(min = 4_000, max = 20_000, forPlayback = 500, afterRebuffer = 2_000))
		val id = PlayerId("")
		control.onPrepared(id)

		fun loads(buffered: Long) = control.shouldContinueLoading(parameters(id, buffered, rebuffering = false))
		assertTrue(loads(3_999))
		assertTrue("the player loads on until it has the most", loads(19_999))
		assertFalse(loads(20_000))
		assertFalse("the player lets what it has run down", loads(4_000))
		assertTrue(loads(3_999))

		fun plays(buffered: Long, rebuffering: Boolean) = control.shouldStartPlayback(parameters(id, buffered, rebuffering))
		assertFalse(plays(499, rebuffering = false))
		assertTrue(plays(500, rebuffering = false))
		assertFalse(plays(1_999, rebuffering = true))
		assertTrue(plays(2_000, rebuffering = true))
	}

	@Test
	fun bufferingThatMedia3CannotDoFails() {
		assertThrows(IllegalArgumentException::class.java) {
			loadControl(buffering(min = 4_000, max = 3_000, forPlayback = 500, afterRebuffer = 2_000))
		}
	}

	@Test
	fun aPlayerLoadsHlsWithWhatTheAppMakesForItAndTellsWhyItStoppedWithoutTheUri() {
		val made = ArrayList<MediaContext>()
		val built = ArrayList<MediaContext>()
		val playerBuilder = VideoPlugin.playerBuilder
		VideoPlugin.playerBuilder = { context, media ->
			built += media
			ExoPlayer.Builder(context).setClock(FakeClock(/* isAutoAdvancing= */ true))
		}
		VideoPlugin.dataSourceFactory = { media ->
			made += media
			DataSource.Factory { Missing }
		}
		val scope = CoroutineScope(Dispatchers.Main)
		try {
			val arguments = JSONObject().put("player", 7).put("uri", URI).put("looping", false).put("playing", true)
				.put("audio", audio(focus = true, pauseWhenNoisy = true)).put("id3_emsg_schemes", JSONArray())
			val told = ArrayList<JSONObject>()
			scope.launch { VideoPlugin().openPlayer(RuntimeEnvironment.getApplication(), arguments).collect(told::add) }
			runMainLooperUntil { told.lastOrNull()?.has("error") == true }

			assertEquals(listOf(7L to URI), made.map { it.playerId to it.uri })
			assertEquals(made, built)
			val error = told.last().getJSONObject("error")
			assertEquals("idle", told.last().getString("state"))
			assertEquals(PlaybackException.ERROR_CODE_IO_UNSPECIFIED, error.getInt("code"))
			assertEquals("ERROR_CODE_IO_UNSPECIFIED: FileNotFoundException", error.getString("message"))
		} finally {
			VideoPlugin.playerBuilder = playerBuilder
			VideoPlugin.dataSourceFactory = null
			scope.cancel()
		}
	}

	private object Missing : DataSource {
		override fun open(dataSpec: DataSpec): Long = throw FileNotFoundException(dataSpec.uri.toString())

		override fun read(buffer: ByteArray, offset: Int, length: Int) = C.RESULT_END_OF_INPUT

		override fun getUri(): Uri? = null

		override fun close() = Unit

		override fun addTransferListener(transferListener: TransferListener) = Unit
	}

	private fun live(startMillis: Long) = MediaItemData.Builder("live")
		.setLiveConfiguration(MediaItem.LiveConfiguration.UNSET)
		.setWindowStartTimeMs(startMillis)
		.setIsDynamic(true)
		.setIsSeekable(true)
		.setDurationUs(30 * C.MICROS_PER_SECOND)
		.build()

	private fun buffering(min: Long, max: Long, forPlayback: Long, afterRebuffer: Long) = JSONObject()
		.put("min_millis", min)
		.put("max_millis", max)
		.put("for_playback_millis", forPlayback)
		.put("after_rebuffer_millis", afterRebuffer)

	private fun parameters(id: PlayerId, bufferedMillis: Long, rebuffering: Boolean): LoadControl.Parameters {
		val timeline = FakeTimeline()
		return LoadControl.Parameters(
			id,
			timeline,
			MediaPeriodId(timeline.getUidOfPeriod(0)),
			/* playbackPositionUs= */ 0,
			Util.msToUs(bufferedMillis),
			/* playbackSpeed= */ 1f,
			/* playWhenReady= */ true,
			rebuffering,
			/* targetLiveOffsetUs= */ C.TIME_UNSET,
			/* lastRebufferRealtimeMs= */ C.TIME_UNSET,
		)
	}
}
