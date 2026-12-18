package io.github.namecallfilter.gpui.video

import android.app.Notification
import android.content.ComponentName
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import androidx.media3.session.MediaSessionService
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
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
		val service = Robolectric.buildService(AudioPlaybackService::class.java).create().get()
		declare(service)
		Stream().use { stream ->
			stream.open(playing = true, background = JSONObject().put("title", "Episode 1").put("artist", "The Podcast"))
			stream.until { shadowOf(service).lastForegroundNotification != null }

			assertSame(stream.player, service.sessions.single().player)
			val notification = shadowOf(service).lastForegroundNotification
			assertEquals("Episode 1", notification.extras.getCharSequence(Notification.EXTRA_TITLE).toString())
			assertEquals("The Podcast", notification.extras.getCharSequence(Notification.EXTRA_TEXT).toString())

			stream.closePlayer()
			stream.until { service.sessions.isEmpty() && shadowOf(service).isForegroundStopped }
			assertEquals(component, shadowOf(context).nextStoppedService?.component)
		}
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
