package io.github.namecallfilter.gpui.video

import android.app.Notification
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Base64
import androidx.media3.common.Player
import androidx.media3.common.util.Util
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSessionService
import java.io.ByteArrayOutputStream
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf

@RunWith(RobolectricTestRunner::class)
class AudioPlaybackServiceTest {
	@get:Rule
	val decoders = Decoders()

	private val context = RuntimeEnvironment.getApplication()
	private val component = ComponentName(context, AudioPlaybackService::class.java)

	@Test
	fun aPlayerThatPlaysInTheBackgroundIsInTheForegroundServiceUntilItCloses() {
		val service = startService()
		Stream().use { stream ->
			stream.open(playing = true, background = metadata("Episode 1", "The Podcast"))
			stream.until { shadowOf(service).lastForegroundNotification != null }

			assertSame(stream.player, AudioPlaybackService.activePlayerOf(service.sessions.single().player))
			val notification = shadowOf(service).lastForegroundNotification
			assertEquals("Episode 1", notification.extras.getCharSequence(Notification.EXTRA_TITLE).toString())
			assertEquals("The Podcast", notification.extras.getCharSequence(Notification.EXTRA_TEXT).toString())

			// Default direct-to-ExoPlayer controls (such as restart via previous) remain intact.
			val sessionPlayer = service.sessions.single().player
			stream.until { stream.player.playbackState == Player.STATE_READY }
			assertTrue(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_PREVIOUS))
			stream.player.seekTo(4_000L)
			stream.until { stream.player.currentPosition >= 4_000L }
			sessionPlayer.seekToPrevious()
			stream.until { stream.player.currentPosition < 1_000L }

			stream.closePlayer()
			stream.until { service.sessions.isEmpty() && shadowOf(service).isForegroundStopped }
			assertEquals(component, shadowOf(context).nextStoppedService?.component)
		}
	}

	@Test
	fun theServiceShowsItsMediaNotificationWithTheAppsProvider() {
		AudioPlaybackService.mediaNotificationProvider = {
			DefaultMediaNotificationProvider.Builder(it).setChannelId("episodes").setNotificationId(7).build()
		}
		try {
			val service = startService()
			Stream().use { stream ->
				stream.open(playing = true, background = metadata("Episode 1", "The Podcast"))
				stream.until { shadowOf(service).lastForegroundNotification != null }

				assertEquals(7, shadowOf(service).lastForegroundNotificationId)
				assertEquals("episodes", shadowOf(service).lastForegroundNotification.channelId)
			}
		} finally {
			AudioPlaybackService.mediaNotificationProvider = null
		}
	}

	@Test
	fun theAppSetsUpEachMediaSessionAndThePluginKeepsItsId() {
		val activity = PendingIntent.getActivity(context, 1, Intent("episodes"), PendingIntent.FLAG_IMMUTABLE)
		AudioPlaybackService.customizeSession = { it.setSessionActivity(activity).setId("the app's") }
		try {
			val service = startService()
			Stream().use { stream ->
				stream.open(playing = true, background = metadata("Episode 1", "The Podcast"))
				stream.until { service.sessions.isNotEmpty() }

				val session = service.sessions.single()
				assertSame(activity, session.sessionActivity)
				assertEquals("io.github.namecallfilter.gpui.video.session.player.1", session.id)
			}
		} finally {
			AudioPlaybackService.customizeSession = null
		}
	}

	@Test
	fun backgroundMetadataIncludesArtworkAndUpdatesLiveWithoutRestartingTheService() {
		val service = startService()
		val png = tinyPng()
		val base64 = Base64.encodeToString(png, Base64.NO_WRAP)
		Stream().use { stream ->
			stream.open(
				playing = true,
				background = metadata("Episode 1", "The Podcast", JSONObject().put("bytes", base64)),
			)
			stream.until { shadowOf(service).lastForegroundNotification?.getLargeIcon() != null }

			val originalSession = service.sessions.single()
			assertArrayEquals(png, originalSession.player.mediaMetadata.artworkData)
			assertNull(originalSession.player.mediaMetadata.artworkUri)
			assertNotNull(shadowOf(service).lastForegroundNotification.getLargeIcon())

			stream.plugin.setPlayerBackground(
				JSONObject()
					.put("player", 1)
					.put(
						"background",
						metadata("Episode 2", "New Host", JSONObject().put("uri", "https://example.com/cover.png")),
					),
			)
			stream.until {
				shadowOf(service).lastForegroundNotification?.extras?.getCharSequence(Notification.EXTRA_TITLE)?.toString() == "Episode 2"
			}

			assertSame(originalSession, service.sessions.single())
			assertEquals("Episode 2", originalSession.player.mediaMetadata.title.toString())
			assertEquals("New Host", originalSession.player.mediaMetadata.artist.toString())
			assertEquals(Uri.parse("https://example.com/cover.png"), originalSession.player.mediaMetadata.artworkUri)
			assertNull(originalSession.player.mediaMetadata.artworkData)
			assertFalse(shadowOf(service).isForegroundStopped)
			assertNull(shadowOf(context).nextStoppedService)

			stream.plugin.setPlayerBackground(
				JSONObject().put("player", 1).put("background", metadata("Episode 3", "New Host")),
			)
			assertNull(originalSession.player.mediaMetadata.artworkUri)
			assertNull(originalSession.player.mediaMetadata.artworkData)
		}
	}

	@Test
	fun anInterceptedBackgroundSessionDeliversCommandsInsteadOfMutatingThePlayer() {
		val service = startService()
		Stream().use { stream ->
			stream.open(playing = false)
			stream.until { stream.player.playbackState == Player.STATE_READY }

			val (commands, sessionJob) = stream.openBackgroundSession(
				sessionOptions(
					sessionId = 1,
					playerId = 1,
					metadata = metadata("Live Stream", "Station"),
					commands = "intercept",
					hasNext = true,
					hasPrevious = true,
				),
			)
			stream.until { service.sessions.size == 1 }
			val sessionPlayer = service.sessions.single().player

			assertTrue(sessionPlayer.isCommandAvailable(Player.COMMAND_PLAY_PAUSE))
			assertTrue(sessionPlayer.isCommandAvailable(Player.COMMAND_STOP))
			assertTrue(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_NEXT))
			assertTrue(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_PREVIOUS))
			assertFalse(sessionPlayer.isCommandAvailable(Player.COMMAND_PREPARE))
			assertFalse(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_DEFAULT_POSITION))

			Util.handlePlayButtonAction(sessionPlayer)
			sessionPlayer.pause()
			sessionPlayer.seekTo(5_000L)
			sessionPlayer.seekBack()
			sessionPlayer.seekForward()
			sessionPlayer.seekToNext()
			sessionPlayer.seekToPrevious()
			sessionPlayer.stop()
			stream.until { commands.size == 8 }

			assertFalse(stream.player.playWhenReady)
			assertEquals(0L, stream.player.currentPosition)
			assertEquals(Player.STATE_READY, stream.player.playbackState)
			assertEquals(
				listOf("play", "pause", "seek_to", "seek_back", "seek_forward", "skip_to_next", "skip_to_previous", "stop"),
				commands.map { it.getString("command") },
			)
			assertEquals(5_000L, commands[2].getLong("position_millis"))

			// Disabling navigation in intercept mode removes both skip commands.
			stream.plugin.setSessionNavigation(
				JSONObject()
					.put("session", 1)
					.put("navigation", JSONObject().put("has_next", false).put("has_previous", false)),
			)
			assertFalse(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_NEXT))
			assertFalse(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_PREVIOUS))

			// Detaching to standby keeps intercepting commands until a new player is attached.
			stream.plugin.setSessionPlayer(JSONObject().put("session", 1).put("player", JSONObject.NULL))
			Util.handlePlayButtonAction(sessionPlayer)
			stream.until { commands.size == 9 }
			assertEquals("play", commands.last().getString("command"))

			sessionJob.cancel()
			stream.until { service.sessions.isEmpty() }
		}
	}

	@Test
	fun aDirectBackgroundSessionForwardsPlaybackCommandsToThePlayerAndDeliversSkips() {
		val service = startService()
		Stream().use { stream ->
			stream.open(playing = false)
			stream.until { stream.player.playbackState == Player.STATE_READY }

			val (commands, sessionJob) = stream.openBackgroundSession(
				sessionOptions(
					sessionId = 1,
					playerId = 1,
					metadata = metadata("Episode 1", "The Podcast"),
					commands = "direct",
					hasNext = true,
					hasPrevious = false,
				),
			)
			stream.until { service.sessions.size == 1 }
			val sessionPlayer = service.sessions.single().player

			assertTrue(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_NEXT))
			// Direct mode leaves ExoPlayer's own previous command (restart track) intact when has_previous is false.
			assertTrue(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_PREVIOUS))

			sessionPlayer.play()
			stream.until { stream.player.playWhenReady }
			sessionPlayer.seekTo(4_000L)
			stream.until { stream.player.currentPosition >= 4_000L }
			sessionPlayer.seekToPrevious()
			stream.until { stream.player.currentPosition < 1_000L }
			assertTrue(commands.isEmpty())

			sessionPlayer.seekToNext()
			stream.until { commands.size == 1 }
			assertEquals("skip_to_next", commands.single().getString("command"))

			stream.plugin.setSessionNavigation(
				JSONObject()
					.put("session", 1)
					.put("navigation", JSONObject().put("has_next", false).put("has_previous", true)),
			)
			assertFalse(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_NEXT))
			assertTrue(sessionPlayer.isCommandAvailable(Player.COMMAND_SEEK_TO_PREVIOUS))

			sessionPlayer.seekToPrevious()
			stream.until { commands.size == 2 }
			assertEquals("skip_to_previous", commands.last().getString("command"))

			sessionJob.cancel()
			stream.until { service.sessions.isEmpty() }
		}
	}

	@Test
	fun aBackgroundSessionHandsOffAcrossPlayerSwapsWithoutRecreatingTheSessionOrStoppingTheService() {
		val service = startService()
		Stream().use { stream ->
			stream.open(playing = true)
			val (_, sessionJob) = stream.openBackgroundSession(
				sessionOptions(
					sessionId = 1,
					playerId = 1,
					metadata = metadata("Episode 1", "The Podcast"),
					commands = "direct",
					hasNext = true,
					hasPrevious = false,
				),
			)
			stream.until { shadowOf(service).lastForegroundNotification != null }
			val originalSession = service.sessions.single()
			assertSame(stream.player, AudioPlaybackService.activePlayerOf(originalSession.player))

			// Overlap handoff: attach player 2 before closing player 1.
			val (player2, player2Job) = stream.openAdditional(playerId = 2, playing = true)
			stream.plugin.setSessionPlayer(JSONObject().put("session", 1).put("player", 2))
			stream.plugin.setSessionMetadata(
				JSONObject().put("session", 1).put("metadata", metadata("Episode 2", "The Podcast")),
			)
			stream.closePlayer()
			stream.until {
				stream.player.isReleased &&
					shadowOf(service).lastForegroundNotification?.extras?.getCharSequence(Notification.EXTRA_TITLE)?.toString() == "Episode 2"
			}

			assertEquals(1, service.sessions.size)
			assertSame(originalSession, service.sessions.single())
			assertSame(player2, AudioPlaybackService.activePlayerOf(originalSession.player))
			assertFalse(shadowOf(service).isForegroundStopped)
			assertNull(shadowOf(context).nextStoppedService)

			// Standby handoff: close player 2 before player 3 exists, keeping the session and foreground service alive.
			stream.until { player2.playbackState == Player.STATE_READY && player2.playWhenReady }
			player2Job.cancel()
			stream.until { player2.isReleased }
			service.triggerNotificationUpdate()
			var flushed = false
			Handler(Looper.getMainLooper()).post { flushed = true }
			stream.until { flushed }
			assertEquals(1, service.sessions.size)
			assertSame(originalSession, service.sessions.single())
			assertNull(AudioPlaybackService.activePlayerOf(originalSession.player))
			assertTrue(service.isPlaybackOngoing)
			assertFalse(shadowOf(service).isForegroundStopped)
			assertNotNull(shadowOf(service).lastForegroundNotification)
			assertNull(shadowOf(context).nextStoppedService)

			val (player3, _) = stream.openAdditional(playerId = 3, playing = true)
			stream.plugin.setSessionPlayer(JSONObject().put("session", 1).put("player", 3))
			assertSame(originalSession, service.sessions.single())
			assertSame(player3, AudioPlaybackService.activePlayerOf(originalSession.player))
			assertFalse(shadowOf(service).isForegroundStopped)

			sessionJob.cancel()
			stream.until { service.sessions.isEmpty() && shadowOf(service).isForegroundStopped }
			assertEquals(component, shadowOf(context).nextStoppedService?.component)
		}
	}

	@Test
	fun attachingAPlayerWithItsOwnBackgroundSessionIsRejected() {
		startService()
		Stream().use { stream ->
			stream.open(playing = true, background = metadata("Owned", "Artist"))
			val (_, sessionJob) = stream.openBackgroundSession(
				sessionOptions(
					sessionId = 1,
					playerId = null,
					metadata = metadata("Managed", "Artist"),
					commands = "direct",
					hasNext = false,
					hasPrevious = false,
				),
			)
			stream.until {
				runCatching {
					stream.plugin.setSessionMetadata(
						JSONObject().put("session", 1).put("metadata", metadata("Managed", "Artist")),
					)
				}.isSuccess
			}

			assertThrows(IllegalStateException::class.java) {
				stream.plugin.setSessionPlayer(JSONObject().put("session", 1).put("player", 1))
			}
			sessionJob.cancel()
		}
	}

	private fun startService(): AudioPlaybackService {
		val service = Robolectric.buildService(AudioPlaybackService::class.java).create().get()
		declare(service)
		return service
	}

	private fun metadata(title: String, artist: String, artwork: JSONObject? = null): JSONObject = JSONObject()
		.put("title", title)
		.put("artist", artist)
		.put("artwork", artwork ?: JSONObject.NULL)

	private fun sessionOptions(
		sessionId: Long,
		playerId: Long?,
		metadata: JSONObject,
		commands: String,
		hasNext: Boolean,
		hasPrevious: Boolean,
	): JSONObject = JSONObject()
		.put("session", sessionId)
		.put("metadata", metadata)
		.put("player", playerId ?: JSONObject.NULL)
		.put("commands", commands)
		.put("navigation", JSONObject().put("has_next", hasNext).put("has_previous", hasPrevious))

	private fun tinyPng(): ByteArray {
		val bitmap = Bitmap.createBitmap(2, 2, Bitmap.Config.ARGB_8888)
		val out = ByteArrayOutputStream()
		bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)
		bitmap.recycle()
		return out.toByteArray()
	}

	/** Declares [service] as an app's manifest does, and has it bound as Android would bind it. */
	private fun declare(service: AudioPlaybackService) {
		shadowOf(context.packageManager).apply {
			addOrUpdateService(ServiceInfo().apply {
				packageName = component.packageName
				name = component.className
			})
			addIntentFilterForService(component, IntentFilter(MediaSessionService.SERVICE_INTERFACE))
		}
		val binder = service.onBind(Intent(MediaSessionService.SERVICE_INTERFACE).setComponent(component))
		shadowOf(context).setComponentNameAndServiceForBindService(component, binder)
	}
}
