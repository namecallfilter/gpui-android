package io.github.namecallfilter.gpui.video

import android.content.Context
import android.util.AttributeSet
import android.util.Xml
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Metadata
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.text.CueGroup
import androidx.media3.common.util.Util
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import io.github.namecallfilter.gpui.GpuiHost
import io.github.namecallfilter.gpui.GpuiPlugin
import io.github.namecallfilter.gpui.GpuiView
import io.github.namecallfilter.gpui.NativeViewFactory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.ProducerScope
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.buffer
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.xmlpull.v1.XmlPullParser

/** Registers the stream that opens each player of the `gpui_android_video` crate, its other streams and methods, and the factory of its views. */
class VideoPlugin : GpuiPlugin {
	override fun register(context: Context) {
		GpuiHost.registerStream("$PREFIX.playback") { openPlayer(context, it) }
		GpuiHost.registerStream("$PREFIX.tracks", ::tracks)
		GpuiHost.registerStream("$PREFIX.cues", ::cues)
		GpuiHost.registerStream("$PREFIX.metadata", ::metadata)
		GpuiHost.registerStream("$PREFIX.background_session") { openBackgroundSession(context, it) }
		GpuiHost.registerMethod("$PREFIX.select_track") { selectTrack(it) }
		GpuiHost.registerMethod("$PREFIX.set_playing") { Players.open(it).player.playWhenReady = it.getBoolean("playing") }
		GpuiHost.registerMethod("$PREFIX.seek_to") { Players.open(it).player.seekTo(it.getLong("millis")) }
		GpuiHost.registerMethod("$PREFIX.seek_to_live") { Players.open(it).player.seekToDefaultPosition() }
		GpuiHost.registerMethod("$PREFIX.prepare") { Players.open(it).player.prepare() }
		GpuiHost.registerMethod("$PREFIX.current_playback") { playback(Players.open(it).player) }
		GpuiHost.registerMethod("$PREFIX.set_speed") { Players.open(it).player.setPlaybackSpeed(it.getDouble("speed").toFloat()) }
		GpuiHost.registerMethod("$PREFIX.set_volume") { Players.open(it).player.volume = it.getDouble("volume").toFloat() }
		GpuiHost.registerMethod("$PREFIX.set_looping") { Players.open(it).player.repeatMode = repeatMode(it.getBoolean("looping")) }
		GpuiHost.registerMethod("$PREFIX.set_background") { setPlayerBackground(it) }
		GpuiHost.registerMethod("$PREFIX.session_set_metadata") { setSessionMetadata(it) }
		GpuiHost.registerMethod("$PREFIX.session_set_player") { setSessionPlayer(it) }
		GpuiHost.registerMethod("$PREFIX.session_set_navigation") { setSessionNavigation(it) }
		GpuiHost.registerMethod("$PREFIX.session_set_timeline") { setSessionTimeline(it) }
		// The process's first MediaCodecList reads the list of the phone's codecs.
		GpuiHost.registerMethod("$PREFIX.decoders") { withContext(Dispatchers.Default) { decoders(it.getString("mime")) } }
		GpuiView.registerNativeView("$PREFIX.player", Views.surface)
		GpuiView.registerNativeView("$PREFIX.player.texture", Views.texture)
	}

	// The player is open from the message that opens its stream, before any method that the app called after it, and
	// released even if the app dropped the stream in the turn that it opened it.
	internal fun openPlayer(context: Context, arguments: JSONObject): Flow<JSONObject> = flow {
		val media = MediaContext(
			playerId = arguments.getLong("player"),
			uri = arguments.getString("uri"),
			tag = if (arguments.isNull("tag")) null else arguments.getString("tag"),
			extras = if (arguments.isNull("extras")) null else arguments.get("extras"),
			mimeType = if (arguments.isNull("mime_type")) null else arguments.getString("mime_type"),
			headers = arguments.optJSONObject("headers")?.let { headers -> headers.keys().asSequence().associateWith(headers::getString) }
				.orEmpty(),
		)
		val selector = VideoTrackSelector(context)
		val builder = playerBuilder(context, media).setTrackSelector(selector)
		val dataSources = dataSourceFactory?.invoke(media).let { app ->
			if (media.headers.isEmpty()) {
				app
			} else {
				ResolvingDataSource.Factory(app ?: DefaultDataSource.Factory(context)) { it.withAdditionalHeaders(media.headers) }
			}
		}
		dataSources?.let { builder.setMediaSourceFactory(DefaultMediaSourceFactory(it)) }
		arguments.optJSONObject("buffering")?.let { builder.setLoadControl(loadControl(it)) }
		if (!arguments.isNull("wake_mode")) builder.setWakeMode(wakeMode(arguments.getString("wake_mode")))
		val background = arguments.optJSONObject("background")
		val item = mediaItemBuilder(media)
			.apply {
				media.mimeType?.let(::setMimeType)
				background?.let { setMediaMetadata(AudioPlaybackService.nowPlaying(it)) }
			}
			.build()
		val local = checkNotNull(item.localConfiguration) { "the media item of video player ${media.playerId} has no URI" }
		val player = builder.build().apply {
			if (Util.inferContentTypeForUriAndMimeType(local.uri, local.mimeType) == C.CONTENT_TYPE_HLS) {
				val schemes = arguments.getJSONArray("id3_emsg_schemes")
				val hls = HlsMediaSource.Factory(dataSources ?: DefaultDataSource.Factory(context))
					.setExtractorFactory(Id3ExtractorFactory((0 until schemes.length()).mapTo(HashSet(), schemes::getString)))
				setMediaSource(hls.createMediaSource(item))
			} else {
				setMediaItem(item)
			}
			val audio = arguments.getJSONObject("audio")
			setAudioAttributes(audioAttributes(audioAttributes, audio), audio.getBoolean("focus"))
			setHandleAudioBecomingNoisy(audio.getBoolean("pause_when_noisy"))
			repeatMode = repeatMode(arguments.getBoolean("looping"))
			playWhenReady = arguments.getBoolean("playing")
		}
		val open = OpenPlayer(player, selector)
		Players.opened(media.playerId, open)
		try {
			onCreatePlayer?.invoke(player, media)
			player.prepare()
			val session = background?.let {
				AudioPlaybackService.Session(
					context = context,
					id = "player.${media.playerId}",
					initialPlayer = player,
					metadata = AudioPlaybackService.nowPlaying(it),
					interceptCommands = false,
					hasNext = false,
					hasPrevious = false,
					onCommand = {},
				)
			}
			open.background = session
			session.use {
				emitAll(
					callbackFlow {
						val listener = object : Player.Listener {
							override fun onEvents(player: Player, events: Player.Events) {
								trySend(playback(player))
							}
						}
						player.addListener(listener)
						trySend(playback(player))
						awaitClose { player.removeListener(listener) }
					}.conflate(),
				)
			}
		} finally {
			open.background = null
			BackgroundSessions.playerClosed(media.playerId)
			Players.closed(media.playerId)
			player.release()
		}
	}

	internal fun tracks(arguments: JSONObject): Flow<JSONArray> {
		val open = Players.open(arguments)
		val type = trackType(arguments.getString("kind"))
		return open.events {
			fun send(pinned: String?) = trySend(tracks(open.player, type, pinned))
			launch { open.selector.pinned.collect { send(it) } }
			object : Player.Listener {
				override fun onTracksChanged(tracks: Tracks) {
					send(open.selector.pinned.value)
				}
			}
		}.conflate()
	}

	internal fun selectTrack(arguments: JSONObject) {
		val open = Players.open(arguments)
		selectTrack(open.player, open.selector, trackType(arguments.getString("kind")), arguments.get("selection"))
	}

	internal fun cues(arguments: JSONObject): Flow<JSONArray> {
		val open = Players.open(arguments)
		return open.events {
			trySend(cues(open.player.currentCues))
			object : Player.Listener {
				override fun onCues(cueGroup: CueGroup) {
					trySend(cues(cueGroup))
				}
			}
		}.conflate()
	}

	internal fun metadata(arguments: JSONObject): Flow<JSONObject> {
		val open = Players.open(arguments)
		return open.events {
			object : Player.Listener {
				override fun onMetadata(metadata: Metadata) {
					timedMetadata(open.player, metadata)?.let(::trySend)
				}
			}
		}.buffer(Channel.UNLIMITED)
	}

	internal fun setPlayerBackground(arguments: JSONObject) {
		val id = arguments.getLong("player")
		val session = checkNotNull(Players.open(arguments).background) { "video player $id has no background session" }
		session.updateMetadata(AudioPlaybackService.nowPlaying(arguments.getJSONObject("background")))
	}

	internal fun openBackgroundSession(context: Context, arguments: JSONObject): Flow<JSONObject> = flow {
		val id = arguments.getLong("session")
		val playerId = if (arguments.isNull("player")) null else arguments.getLong("player")
		val attached = playerId?.let(::attachablePlayer)
		val metadata = AudioPlaybackService.nowPlaying(arguments.getJSONObject("metadata"))
		val interceptCommands = arguments.getString("commands") == "intercept"
		val navigation = arguments.getJSONObject("navigation")
		val hasNext = navigation.getBoolean("has_next")
		val hasPrevious = navigation.getBoolean("has_previous")
		val commands = Channel<JSONObject>(Channel.UNLIMITED)
		val session = AudioPlaybackService.Session(
			context = context,
			id = "managed.$id",
			initialPlayer = attached?.player,
			metadata = metadata,
			interceptCommands = interceptCommands,
			hasNext = hasNext,
			hasPrevious = hasPrevious,
			onCommand = { commands.trySend(it) },
		)
		playerId?.let { BackgroundSessions.detachPlayerFromOthers(it, except = id) }
		BackgroundSessions.opened(id, ManagedSession(id, session, playerId))
		try {
			for (command in commands) emit(command)
		} finally {
			BackgroundSessions.closed(id)
			session.close()
			commands.close()
		}
	}

	internal fun setSessionMetadata(arguments: JSONObject) {
		val managed = BackgroundSessions.open(arguments)
		managed.session.updateMetadata(AudioPlaybackService.nowPlaying(arguments.getJSONObject("metadata")))
	}

	internal fun setSessionPlayer(arguments: JSONObject) {
		val managed = BackgroundSessions.open(arguments)
		val playerId = if (arguments.isNull("player")) null else arguments.getLong("player")
		if (playerId == null) {
			managed.playerId = null
			managed.session.detachPlayer()
			return
		}
		val target = attachablePlayer(playerId)
		BackgroundSessions.detachPlayerFromOthers(playerId, except = managed.id)
		managed.playerId = playerId
		managed.session.attachPlayer(target.player)
	}

	internal fun setSessionNavigation(arguments: JSONObject) {
		val managed = BackgroundSessions.open(arguments)
		val navigation = arguments.getJSONObject("navigation")
		managed.session.updateNavigation(navigation.getBoolean("has_next"), navigation.getBoolean("has_previous"))
	}

	internal fun setSessionTimeline(arguments: JSONObject) {
		val managed = BackgroundSessions.open(arguments)
		val timeline = arguments.optJSONObject("timeline")?.let {
			SessionTimeline(
				positionMs = it.getLong("position_millis"),
				durationMs = if (it.isNull("duration_millis")) null else it.getLong("duration_millis"),
				state = it.getString("state"),
				speed = it.getDouble("speed").toFloat(),
			)
		}
		managed.session.updateTimeline(timeline)
	}

	private fun attachablePlayer(playerId: Long): OpenPlayer {
		val open = Players.open(playerId)
		check(open.background == null) { "video player $playerId already has a Media::background session" }
		return open
	}

	private class OpenPlayer(
		val player: ExoPlayer,
		val selector: VideoTrackSelector,
		var background: AudioPlaybackService.Session? = null,
	) {
		val closed = Job()

		/** What the listener that [listen] makes sends, until the player closes. */
		fun <T> events(listen: ProducerScope<T>.() -> Player.Listener): Flow<T> = callbackFlow {
			val listener = listen()
			player.addListener(listener)
			val closing = closed.invokeOnCompletion { close() }
			awaitClose {
				closing.dispose()
				player.removeListener(listener)
				coroutineContext.cancelChildren()
			}
		}
	}

	internal class Views(private val make: (Context) -> VideoView) : NativeViewFactory<VideoView> {
		override fun create(context: Context) = make(context).also { onCreatePlayerView?.invoke(it) }

		override fun update(view: VideoView, arguments: JSONObject) {
			view.shows = arguments.getLong("player")
			view.resizeMode = resizeMode(arguments.getString("resize_mode"))
			view.keepScreenOn = arguments.getBoolean("keep_screen_on")
			view.setShutterBackgroundColor(argb(arguments.getString("shutter_color")))
			Players.connect(view)
		}

		companion object {
			val surface = Views { VideoView(it) }

			// A PlayerView takes its surface type from the attributes that it is made with alone.
			val texture = Views { context ->
				context.resources.getLayout(R.layout.gpui_video_texture_player).use { parser ->
					while (parser.next() != XmlPullParser.START_TAG) Unit
					VideoView(context, Xml.asAttributeSet(parser))
				}
			}

			private fun resizeMode(name: String) = when (name) {
				"fit" -> AspectRatioFrameLayout.RESIZE_MODE_FIT
				"fixed_width" -> AspectRatioFrameLayout.RESIZE_MODE_FIXED_WIDTH
				"fixed_height" -> AspectRatioFrameLayout.RESIZE_MODE_FIXED_HEIGHT
				"fill" -> AspectRatioFrameLayout.RESIZE_MODE_FILL
				"zoom" -> AspectRatioFrameLayout.RESIZE_MODE_ZOOM
				else -> throw IllegalArgumentException("unknown resize mode $name")
			}

			/** The color that GPUI writes as `#rrggbbaa`, as Android's `0xAARRGGBB`. */
			private fun argb(rgba: String): Int {
				val value = rgba.removePrefix("#").toLong(16)
				return ((value and 0xFF) shl 24 or (value ushr 8)).toInt()
			}
		}
	}

	internal class VideoView(context: Context, attributes: AttributeSet? = null) : PlayerView(context, attributes) {
		var shows = 0L

		init {
			useController = false
		}

		override fun onAttachedToWindow() {
			super.onAttachedToWindow()
			Players.attached(this)
		}

		override fun onDetachedFromWindow() {
			Players.detached(this)
			super.onDetachedFromWindow()
		}
	}

	// Main-thread only.
	private object Players {
		private val open = HashMap<Long, OpenPlayer>()
		private val inWindows = ArrayList<VideoView>()

		fun open(arguments: JSONObject): OpenPlayer = open(arguments.getLong("player"))

		fun open(id: Long): OpenPlayer = checkNotNull(find(id)) { "video player $id is not open" }

		fun find(id: Long): OpenPlayer? = open[id]

		fun opened(id: Long, player: OpenPlayer) {
			open[id] = player
			inWindows.forEach(::connect)
		}

		fun closed(id: Long) {
			open.remove(id)?.closed?.complete()
			inWindows.forEach(::connect)
		}

		fun attached(view: VideoView) {
			inWindows += view
			connect(view)
		}

		fun detached(view: VideoView) {
			inWindows -= view
			view.player = null
		}

		fun connect(view: VideoView) {
			view.player = if (view in inWindows) open[view.shows]?.player else null
		}
	}

	private class ManagedSession(
		val id: Long,
		val session: AudioPlaybackService.Session,
		var playerId: Long?,
	)

	// Main-thread only.
	private object BackgroundSessions {
		private val open = HashMap<Long, ManagedSession>()

		fun open(arguments: JSONObject): ManagedSession {
			val id = arguments.getLong("session")
			return checkNotNull(open[id]) { "background session $id is not open" }
		}

		fun opened(id: Long, session: ManagedSession) {
			open[id] = session
		}

		fun closed(id: Long) {
			open.remove(id)
		}

		fun detachPlayerFromOthers(playerId: Long, except: Long) {
			for (managed in open.values) {
				if (managed.id != except && managed.playerId == playerId) {
					managed.playerId = null
					managed.session.detachPlayer()
				}
			}
		}

		fun playerClosed(playerId: Long) {
			for (managed in open.values) {
				if (managed.playerId == playerId) {
					managed.playerId = null
					managed.session.detachPlayer()
				}
			}
		}
	}

	companion object {
		private const val PREFIX = "io.github.namecallfilter.gpui.video"

		/**
		 * Makes the builder of each player that the app opens, for the media that it plays. An app sets it, as each hook of
		 * the plugin, before it opens a player, such as in `Application.onCreate`, to give its players other renderers or a
		 * cache. The player is given its own track selector, whose parameters [onCreatePlayer] sets, loads an HLS stream with
		 * what [dataSourceFactory] makes, and takes the audio focus and pauses as its audio becomes noisy as the crate's
		 * `Audio` says, and keeps the phone awake as its `Media::wake_mode` says if it has one, whatever the builder has.
		 */
		@JvmStatic
		var playerBuilder: (Context, MediaContext) -> ExoPlayer.Builder = { context, _ -> ExoPlayer.Builder(context) }

		/**
		 * Makes what each player that the app opens loads its media with, such as an HLS stream's playlists and segments, to
		 * sign the requests or to leave some of them out of the player's estimate of the bandwidth. The crate's
		 * `Media::headers` are added to its requests. It, or headers, take the place of a media source factory that
		 * [playerBuilder] sets.
		 */
		@JvmStatic
		var dataSourceFactory: ((MediaContext) -> DataSource.Factory)? = null

		/**
		 * Makes the builder of the item that each player plays, such as to give it a DRM configuration. The plugin then sets
		 * the crate's `Media::mime_type` if it has one and the metadata of its `Media::background`, and plays the URI and
		 * media type that the item has as an HLS stream if they say it is one. An HLS stream plays without the item's
		 * subtitle configurations and clipping, which only Media3's `DefaultMediaSourceFactory` adds.
		 */
		@JvmStatic
		var mediaItemBuilder: (MediaContext) -> MediaItem.Builder = { MediaItem.Builder().setUri(it.uri) }

		/**
		 * Sets up each player that the app opens once the plugin has, before it prepares, such as to add an analytics
		 * listener, to change what the crate's `Media` set, or to prefer languages of sound and subtitles in its
		 * `trackSelectionParameters`, which the crate's `Player::select_track` keeps. The player stays the plugin's, which
		 * releases it as the crate's `Player` closes.
		 */
		@JvmStatic
		var onCreatePlayer: ((ExoPlayer, MediaContext) -> Unit)? = null

		/**
		 * Sets up each `PlayerView` that the plugin makes, which shows no controls unless this gives it them, such as to
		 * style its subtitles. A view shows whichever player its element's arguments name, so it is not told of one.
		 */
		@JvmStatic
		var onCreatePlayerView: ((PlayerView) -> Unit)? = null

		/**
		 * The open player that the crate's `Player::id` names, or `null` if it is not open, for the app's Android code to
		 * call what the crate does not. The plugin releases it as the crate's `Player` closes. Main-thread only.
		 */
		@JvmStatic
		fun player(id: Long): ExoPlayer? = Players.find(id)?.player
	}
}

private fun repeatMode(looping: Boolean) = if (looping) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF

private fun wakeMode(name: String) = when (name) {
	"none" -> C.WAKE_MODE_NONE
	"local" -> C.WAKE_MODE_LOCAL
	"network" -> C.WAKE_MODE_NETWORK
	else -> throw IllegalArgumentException("unknown wake mode $name")
}
