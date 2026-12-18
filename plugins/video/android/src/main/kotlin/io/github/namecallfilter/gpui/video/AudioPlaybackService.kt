package io.github.namecallfilter.gpui.video

import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import org.json.JSONObject

/**
 * Has the players that the app opens with the crate's `Media::background` play on while the user is out of the app: it
 * runs in the foreground while one of them plays, with Media3's media notification of it, whose buttons, like those of
 * the lock screen and of headsets, control the player. An app that opens such players declares it in its manifest, as
 * the crate's documentation shows.
 */
class AudioPlaybackService : MediaSessionService() {
	override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? =
		controllerInfo.connectionHints.getString(SESSION)?.let(openSessions::get)

	/** The media session of a player that plays on in the background, which is in the service until it is closed. */
	internal class Background(private val context: Context, player: Player, playerId: Long) : AutoCloseable {
		private val session: MediaSession
		private val connection: ListenableFuture<MediaController>

		init {
			// Fails if the app's manifest does not declare the service.
			val service = SessionToken(context, ComponentName(context, AudioPlaybackService::class.java))
			val app = context.packageManager.getLaunchIntentForPackage(context.packageName)
			session = MediaSession.Builder(context, player)
				.setId("$SESSION.$playerId")
				.apply { app?.let { setSessionActivity(PendingIntent.getActivity(context, 0, it, PendingIntent.FLAG_IMMUTABLE)) } }
				.build()
			openSessions[session.id] = session
			// Connecting creates the service and keeps it bound while the player is open, and the service takes in the session
			// that onGetSession gives the connection.
			connection = MediaController.Builder(context, service)
				.setConnectionHints(Bundle().apply { putString(SESSION, session.id) })
				.buildAsync()
		}

		override fun close() {
			MediaController.releaseFuture(connection)
			openSessions.remove(session.id)
			// Releasing the session takes it out of the service.
			session.release()
			// Media3 leaves the service started once it ran in the foreground.
			if (openSessions.isEmpty()) context.stopService(Intent(context, AudioPlaybackService::class.java))
		}
	}

	internal companion object {
		private const val SESSION = "io.github.namecallfilter.gpui.video.session"

		// Main thread only.
		private val openSessions = HashMap<String, MediaSession>()

		/** What Android's media controls show of what a player plays, as the crate's `Background` says. */
		fun nowPlaying(background: JSONObject): MediaMetadata = MediaMetadata.Builder()
			.setTitle(background.getString("title"))
			.setArtist(background.getString("artist"))
			.build()
	}
}
