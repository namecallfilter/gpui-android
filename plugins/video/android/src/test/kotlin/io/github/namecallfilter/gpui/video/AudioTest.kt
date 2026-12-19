package io.github.namecallfilter.gpui.video

import android.content.Intent
import android.media.AudioManager
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf

@RunWith(RobolectricTestRunner::class)
class AudioTest {
	@get:Rule
	val decoders = Decoders()

	private val context = RuntimeEnvironment.getApplication()
	private val audioManager = shadowOf(context.getSystemService(AudioManager::class.java))

	@Test
	fun aPlayerThatTakesTheAudioFocusPausesAsAnotherAppTakesIt() {
		Stream().use { stream ->
			stream.open(playing = true)
			stream.until { audioManager.lastAudioFocusRequest != null }

			checkNotNull(audioManager.lastAudioFocusRequest).listener.onAudioFocusChange(AudioManager.AUDIOFOCUS_LOSS)

			stream.until { !stream.playback.last().getBoolean("playing") }
		}
	}

	@Test
	fun aPlayerThatLeavesTheAudioFocusPlaysWithoutIt() {
		Stream().use { stream ->
			stream.open(playing = true, audio = audio(focus = false, pauseWhenNoisy = true))
			stream.until { stream.player.isPlaying }

			assertNull(audioManager.lastAudioFocusRequest)
		}
	}

	@Test
	fun aPlayerPausesAsItsSoundIsAboutToComeOutOfTheSpeaker() {
		Stream().use { stream ->
			stream.open(playing = true)
			stream.until(::listensForNoise)

			context.sendBroadcast(Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY))

			stream.until { !stream.playback.last().getBoolean("playing") }
		}
	}

	@Test
	fun aPlayerThatIsToldToPlayOnInTheSpeakerDoesNotListenForIt() {
		Stream().use { stream ->
			stream.open(playing = true, audio = audio(focus = true, pauseWhenNoisy = false))
			stream.until { stream.player.isPlaying }

			assertFalse(listensForNoise())
		}
	}

	@Test
	fun aPlayerPlaysItsSoundAsTheContentTypeAndUsageOfItsMedia() {
		Stream().use { stream ->
			stream.open(playing = false, audio = audio(focus = true, pauseWhenNoisy = true).put("content_type", "speech").put("usage", "alarm"))

			assertEquals(C.AUDIO_CONTENT_TYPE_SPEECH, stream.player.audioAttributes.contentType)
			assertEquals(C.USAGE_ALARM, stream.player.audioAttributes.usage)
		}
	}

	@Test
	fun aPlayerKeepsTheAudioAttributesThatTheAppGivesItsPlayersWhereItsMediaGivesNone() {
		val game = AudioAttributes.Builder().setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).setUsage(C.USAGE_GAME).build()

		val attributes = audioAttributes(game, audio(focus = true, pauseWhenNoisy = true).put("content_type", "movie"))

		assertEquals(C.AUDIO_CONTENT_TYPE_MOVIE, attributes.contentType)
		assertEquals(C.USAGE_GAME, attributes.usage)
	}

	private fun listensForNoise() =
		shadowOf(context).registeredReceivers.any { it.intentFilter.hasAction(AudioManager.ACTION_AUDIO_BECOMING_NOISY) }
}
