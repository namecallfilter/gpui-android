package io.github.namecallfilter.gpui.video

import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Looper
import android.util.Base64
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.ForwardingSimpleBasePlayer
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.SimpleBasePlayer.PositionSupplier
import androidx.media3.common.util.UnstableApi
import androidx.media3.common.util.Util
import androidx.media3.session.MediaController
import androidx.media3.session.MediaNotification
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import org.json.JSONObject

/**
 * Has the players that the app opens with the crate's `Media::background` — or manages through a
 * `BackgroundSession` — play on while the user is out of the app: it runs in the foreground while
 * one of them plays, with Media3's media notification of it, whose buttons, like those of the lock
 * screen and of headsets, control playback or deliver commands to the app. An app that uses
 * background playback declares it in its manifest, as the crate's documentation shows.
 */
class AudioPlaybackService : MediaSessionService() {
	@OptIn(UnstableApi::class)
	override fun onCreate() {
		super.onCreate()
		mediaNotificationProvider?.let { setMediaNotificationProvider(it(this)) }
	}

	override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? {
		val hints = controllerInfo.connectionHints
		if (hints.containsKey(SESSION)) return hints.getString(SESSION)?.let(openSessions::get)
		return openSessions.values.lastOrNull()
	}

	/**
	 * A live Media3 session registered in [AudioPlaybackService] until [close]. Supports live
	 * metadata/artwork updates, optional command interception, and swapping the attached [Player]
	 * without tearing down the session or stopping the foreground service.
	 */
	internal class Session(
		private val context: Context,
		id: String,
		initialPlayer: Player?,
		metadata: MediaMetadata,
		interceptCommands: Boolean,
		hasNext: Boolean,
		hasPrevious: Boolean,
		onCommand: (JSONObject) -> Unit,
	) : AutoCloseable {
		private val standby = StandbyPlayer()
		private val statePlayer: SessionStatePlayer
		private val sessionPlayer: CommandInterceptingPlayer
		private val session: MediaSession
		private val connection: ListenableFuture<MediaController>

		val activePlayer: Player?
			get() = statePlayer.activePlayer

		init {
			// Fails if the app's manifest does not declare the service, before attaching any listener.
			val service = SessionToken(context, ComponentName(context, AudioPlaybackService::class.java))
			val app = context.packageManager.getLaunchIntentForPackage(context.packageName)
			statePlayer = SessionStatePlayer(
				standby = standby,
				initialPlayer = initialPlayer,
				initialMetadata = metadata,
				interceptCommands = interceptCommands,
				initialHasNext = hasNext,
				initialHasPrevious = hasPrevious,
			)
			sessionPlayer = CommandInterceptingPlayer(statePlayer, interceptCommands, onCommand)
			var builtSession: MediaSession? = null
			try {
				builtSession = MediaSession.Builder(context, sessionPlayer)
					.apply { app?.let { setSessionActivity(PendingIntent.getActivity(context, 0, it, PendingIntent.FLAG_IMMUTABLE)) } }
					.apply { customizeSession?.invoke(this) }
					.setId("$SESSION.$id")
					.build()
				session = builtSession
				openSessions[session.id] = session
				// Connecting creates the service and keeps it bound while the session is open, and the
				// service takes in the session that onGetSession gives the connection.
				connection = MediaController.Builder(context, service)
					.setConnectionHints(Bundle().apply { putString(SESSION, session.id) })
					.buildAsync()
			} catch (error: Throwable) {
				builtSession?.let {
					openSessions.remove(it.id)
					it.release()
				}
				statePlayer.detach()
				throw error
			}
		}

		fun attachPlayer(player: Player) = statePlayer.attach(player)

		fun detachPlayer() = statePlayer.detach()

		fun updateMetadata(metadata: MediaMetadata) = statePlayer.updateMetadata(metadata)

		fun updateNavigation(hasNext: Boolean, hasPrevious: Boolean) = statePlayer.updateNavigation(hasNext, hasPrevious)

		fun updateTimeline(timeline: SessionTimeline?) = statePlayer.updateTimeline(timeline)

		override fun close() {
			MediaController.releaseFuture(connection)
			openSessions.remove(session.id)
			// Releasing the session takes it out of the service.
			session.release()
			// Detach from any wrapped ExoPlayer so no listener outlives the session.
			statePlayer.close()
			// Media3 leaves the service started once it ran in the foreground.
			if (openSessions.isEmpty()) context.stopService(Intent(context, AudioPlaybackService::class.java))
		}
	}

	companion object {
		/**
		 * Makes the provider of the service's media notification in place of Media3's `DefaultMediaNotificationProvider`,
		 * such as one with the app's own small icon, channel or buttons. An app sets it before a player plays in the
		 * background, such as in `Application.onCreate`.
		 */
		@JvmStatic
		var mediaNotificationProvider: ((Context) -> MediaNotification.Provider)? = null

		/**
		 * Sets up the builder of each media session, such as to give it a callback, extras or another session activity than
		 * the app's launch activity, which the plugin gives it. The plugin keeps the session's id, which it finds it by.
		 */
		@JvmStatic
		var customizeSession: ((MediaSession.Builder) -> Unit)? = null

		private const val SESSION = "io.github.namecallfilter.gpui.video.session"

		// Main thread only.
		private val openSessions = LinkedHashMap<String, MediaSession>()

		/** What Android's media controls show of what plays, as the crate's `Background` says. */
		internal fun nowPlaying(background: JSONObject): MediaMetadata {
			val builder = MediaMetadata.Builder()
				.setTitle(background.getString("title"))
				.setArtist(background.getString("artist"))
			background.optJSONObject("artwork")?.let { artwork ->
				when {
					!artwork.isNull("uri") -> artwork.getString("uri").takeIf(String::isNotEmpty)?.let {
						builder.setArtworkUri(Uri.parse(it))
					}
					!artwork.isNull("bytes") -> Base64.decode(artwork.getString("bytes"), Base64.DEFAULT)
						.takeIf(ByteArray::isNotEmpty)
						?.let { builder.setArtworkData(it, MediaMetadata.PICTURE_TYPE_FRONT_COVER) }
				}
			}
			return builder.build()
		}

		internal fun activePlayerOf(player: Player): Player? = when (player) {
			is CommandInterceptingPlayer -> player.activePlayer
			is SessionStatePlayer -> player.activePlayer
			is ForwardingPlayer -> activePlayerOf(player.wrappedPlayer)
			else -> player
		}
	}
}

/**
 * What the crate's `SessionTimeline` says, which a session shows in place of its player's own position, duration, state and
 * speed. It fails for a speed that is not above 0.
 */
@OptIn(UnstableApi::class)
internal class SessionTimeline(positionMs: Long, val durationMs: Long?, state: String, speed: Float) {
	val parameters = PlaybackParameters(speed)

	val playbackState = when (state) {
		"playing", "paused" -> Player.STATE_READY
		"buffering" -> Player.STATE_BUFFERING
		"stopped" -> Player.STATE_IDLE
		else -> throw IllegalArgumentException("unknown playback state $state")
	}

	val playWhenReady = state == "playing" || state == "buffering"

	// Made once, as an extrapolating position moves on from when it is made and the session reads its state again at each
	// of its player's events.
	val position: PositionSupplier =
		if (state == "playing") PositionSupplier.getExtrapolating(positionMs, speed) else PositionSupplier.getConstant(positionMs)
}

@OptIn(UnstableApi::class)
private class StandbyPlayer : SimpleBasePlayer(Looper.getMainLooper()) {
	private var handoff = false

	fun setHandoff(active: Boolean) {
		if (handoff == active) return
		handoff = active
		invalidateState()
	}

	override fun getState(): State {
		if (!handoff) {
			return State.Builder()
				.setAvailableCommands(Player.Commands.Builder().add(Player.COMMAND_GET_METADATA).build())
				.setPlaybackState(Player.STATE_IDLE)
				.build()
		}
		val commands = Player.Commands.Builder()
			.add(Player.COMMAND_GET_METADATA)
			.add(Player.COMMAND_GET_CURRENT_MEDIA_ITEM)
			.add(Player.COMMAND_GET_TIMELINE)
			.build()
		return State.Builder()
			.setAvailableCommands(commands)
			.setPlaybackState(Player.STATE_BUFFERING)
			.setPlayWhenReady(true, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
			.setPlaylist(listOf(MediaItemData.Builder("handoff").build()))
			.setCurrentMediaItemIndex(0)
			.build()
	}
}

@OptIn(UnstableApi::class)
private class SessionStatePlayer(
	private val standby: StandbyPlayer,
	initialPlayer: Player?,
	initialMetadata: MediaMetadata,
	private val interceptCommands: Boolean,
	initialHasNext: Boolean,
	initialHasPrevious: Boolean,
) : ForwardingSimpleBasePlayer(initialPlayer ?: standby) {
	private var metadata = initialMetadata
	private var timeline: SessionTimeline? = null
	var hasNext = initialHasNext
		private set
	var hasPrevious = initialHasPrevious
		private set

	val hasTimeline: Boolean
		get() = timeline != null

	val isStandby: Boolean
		get() = player === standby

	val activePlayer: Player?
		get() = player.takeIf { it !== standby }

	fun attach(newPlayer: Player) {
		setPlayer(newPlayer)
		standby.setHandoff(false)
	}

	// Preserve engaged buffering state across a detach while playback was active so Media3 keeps
	// the foreground service and notification alive across Android 12+ player swaps.
	fun detach() {
		val wasEngaged = activePlayer?.let {
			it.playWhenReady && (it.playbackState == Player.STATE_BUFFERING || it.playbackState == Player.STATE_READY)
		} == true
		standby.setHandoff(wasEngaged)
		setPlayer(standby)
	}

	fun close() {
		standby.setHandoff(false)
		setPlayer(standby)
	}

	fun updateMetadata(newMetadata: MediaMetadata) {
		metadata = newMetadata
		invalidateState()
	}

	fun updateNavigation(hasNext: Boolean, hasPrevious: Boolean) {
		this.hasNext = hasNext
		this.hasPrevious = hasPrevious
		invalidateState()
	}

	fun updateTimeline(newTimeline: SessionTimeline?) {
		timeline = newTimeline
		invalidateState()
	}

	override fun getState(): State {
		val state = super.getState()
		val timeline = timeline ?: return state.buildUpon()
			.setAvailableCommands(effectiveCommands(state.availableCommands))
			.setPlaylist(state.timeline, state.currentTracks, metadata)
			.setPlaylistMetadata(metadata)
			.build()
		val seekable = timeline.durationMs != null
		val item = MediaItemData.Builder("timeline")
			.setTracks(state.currentTracks)
			.setMediaMetadata(metadata)
			.setDurationUs(timeline.durationMs?.let(Util::msToUs) ?: C.TIME_UNSET)
			.setIsSeekable(seekable)
			.setIsDynamic(!seekable)
			.build()
		val commands = state.availableCommands.buildUpon()
			.addAll(Player.COMMAND_GET_CURRENT_MEDIA_ITEM, Player.COMMAND_GET_TIMELINE)
			.apply { if (seekable) add(Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM) else remove(Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM) }
			.build()
		// The player's own positions, ads, errors and loading are of its timeline, not of this one.
		return state.buildUpon()
			.setAvailableCommands(effectiveCommands(commands))
			.setPlaylist(listOf(item))
			.setPlaylistMetadata(metadata)
			.setCurrentMediaItemIndex(0)
			.setCurrentAd(C.INDEX_UNSET, C.INDEX_UNSET)
			.clearPositionDiscontinuity()
			.setContentPositionMs(timeline.position)
			.setContentBufferedPositionMs(timeline.position)
			.setTotalBufferedDurationMs(PositionSupplier.ZERO)
			.setPlaybackState(timeline.playbackState)
			.setPlayWhenReady(timeline.playWhenReady, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
			.setPlaybackSuppressionReason(Player.PLAYBACK_SUPPRESSION_REASON_NONE)
			.setPlaybackParameters(timeline.parameters)
			.setPlayerError(null)
			.setIsLoading(false)
			.build()
	}

	// VideoPlugin owns ExoPlayer.release(); releasing the session must never release an attached player.
	override fun handleRelease(): ListenableFuture<*> = Futures.immediateVoidFuture()

	private fun effectiveCommands(base: Player.Commands): Player.Commands = base.buildUpon().apply {
		add(Player.COMMAND_GET_METADATA)
		if (interceptCommands) {
			remove(Player.COMMAND_PREPARE)
			remove(Player.COMMAND_SEEK_TO_DEFAULT_POSITION)
			add(Player.COMMAND_PLAY_PAUSE)
			add(Player.COMMAND_STOP)
		}
		if (hasNext) {
			add(Player.COMMAND_SEEK_TO_NEXT)
			add(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
		} else if (interceptCommands) {
			remove(Player.COMMAND_SEEK_TO_NEXT)
			remove(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
		}
		if (hasPrevious) {
			add(Player.COMMAND_SEEK_TO_PREVIOUS)
			add(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
		} else if (interceptCommands) {
			remove(Player.COMMAND_SEEK_TO_PREVIOUS)
			remove(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
		}
	}.build()
}

// Wraps SessionStatePlayer as a ForwardingPlayer because BasePlayer's seekToNext/seekToPrevious/seekTo
// are final and ignore commands on single-item or empty timelines before handleSeek is reached.
private class CommandInterceptingPlayer(
	private val statePlayer: SessionStatePlayer,
	private val interceptCommands: Boolean,
	private val onCommand: (JSONObject) -> Unit,
) : ForwardingPlayer(statePlayer) {
	val activePlayer: Player?
		get() = statePlayer.activePlayer

	override fun hasNextMediaItem(): Boolean = when {
		statePlayer.hasNext -> true
		interceptCommands -> false
		else -> super.hasNextMediaItem()
	}

	override fun hasPreviousMediaItem(): Boolean = when {
		statePlayer.hasPrevious -> true
		interceptCommands -> false
		else -> super.hasPreviousMediaItem()
	}

	override fun play() {
		if (interceptCommands) {
			emit("play")
		} else if (!statePlayer.isStandby) {
			super.play()
		}
	}

	override fun pause() {
		if (interceptCommands) {
			emit("pause")
		} else if (!statePlayer.isStandby) {
			super.pause()
		}
	}

	override fun setPlayWhenReady(playWhenReady: Boolean) {
		if (interceptCommands) {
			emit(if (playWhenReady) "play" else "pause")
		} else if (!statePlayer.isStandby) {
			super.setPlayWhenReady(playWhenReady)
		}
	}

	override fun prepare() {
		if (!interceptCommands && !statePlayer.isStandby) super.prepare()
	}

	override fun stop() {
		if (interceptCommands) {
			emit("stop")
		} else if (!statePlayer.isStandby) {
			super.stop()
		}
	}

	// A timeline's positions are the app's, not the player's.
	override fun seekTo(positionMs: Long) {
		if (interceptCommands || statePlayer.hasTimeline) {
			emitSeekTo(positionMs)
		} else if (!statePlayer.isStandby) {
			super.seekTo(positionMs)
		}
	}

	override fun seekTo(mediaItemIndex: Int, positionMs: Long) {
		if (interceptCommands || statePlayer.hasTimeline) {
			emitSeekTo(positionMs)
		} else if (!statePlayer.isStandby) {
			super.seekTo(mediaItemIndex, positionMs)
		}
	}

	override fun seekToDefaultPosition() {
		if (!interceptCommands && !statePlayer.isStandby) super.seekToDefaultPosition()
	}

	override fun seekToDefaultPosition(mediaItemIndex: Int) {
		if (!interceptCommands && !statePlayer.isStandby) super.seekToDefaultPosition(mediaItemIndex)
	}

	override fun seekBack() {
		if (interceptCommands) {
			emit("seek_back")
		} else if (!statePlayer.isStandby) {
			super.seekBack()
		}
	}

	override fun seekForward() {
		if (interceptCommands) {
			emit("seek_forward")
		} else if (!statePlayer.isStandby) {
			super.seekForward()
		}
	}

	override fun seekToNext() {
		if (statePlayer.hasNext) {
			emit("skip_to_next")
		} else if (!interceptCommands && !statePlayer.isStandby) {
			super.seekToNext()
		}
	}

	override fun seekToNextMediaItem() {
		if (statePlayer.hasNext) {
			emit("skip_to_next")
		} else if (!interceptCommands && !statePlayer.isStandby) {
			super.seekToNextMediaItem()
		}
	}

	override fun seekToPrevious() {
		if (statePlayer.hasPrevious) {
			emit("skip_to_previous")
		} else if (!interceptCommands && !statePlayer.isStandby) {
			super.seekToPrevious()
		}
	}

	override fun seekToPreviousMediaItem() {
		if (statePlayer.hasPrevious) {
			emit("skip_to_previous")
		} else if (!interceptCommands && !statePlayer.isStandby) {
			super.seekToPreviousMediaItem()
		}
	}

	private fun emit(name: String) = onCommand(JSONObject().put("command", name))

	private fun emitSeekTo(positionMs: Long) {
		if (positionMs != C.TIME_UNSET) {
			onCommand(JSONObject().put("command", "seek_to").put("position_millis", positionMs.coerceAtLeast(0)))
		}
	}
}
