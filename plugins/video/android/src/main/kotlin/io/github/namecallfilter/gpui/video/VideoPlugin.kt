package io.github.namecallfilter.gpui.video

import android.content.Context
import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Metadata
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.util.Util
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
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

/** Registers the stream that opens each player of the `gpui_android_video` crate, its other streams and methods, and the factory of its views. */
class VideoPlugin : GpuiPlugin {
	override fun register(context: Context) {
		GpuiHost.registerStream("$PREFIX.playback") { openPlayer(context, it) }
		GpuiHost.registerStream("$PREFIX.video_tracks", ::videoTracks)
		GpuiHost.registerStream("$PREFIX.metadata", ::metadata)
		GpuiHost.registerMethod("$PREFIX.select_video") { selectVideo(it) }
		GpuiHost.registerMethod("$PREFIX.set_playing") { Players.open(it).player.playWhenReady = it.getBoolean("playing") }
		GpuiHost.registerMethod("$PREFIX.seek_to") { Players.open(it).player.seekTo(it.getLong("millis")) }
		GpuiHost.registerMethod("$PREFIX.seek_to_live") { Players.open(it).player.seekToDefaultPosition() }
		GpuiHost.registerMethod("$PREFIX.prepare") { Players.open(it).player.prepare() }
		GpuiHost.registerMethod("$PREFIX.current_playback") { playback(Players.open(it).player) }
		GpuiHost.registerMethod("$PREFIX.set_speed") { Players.open(it).player.setPlaybackSpeed(it.getDouble("speed").toFloat()) }
		// The process's first MediaCodecList reads the list of the phone's codecs.
		GpuiHost.registerMethod("$PREFIX.decoders") { withContext(Dispatchers.Default) { decoders(it.getString("mime")) } }
		GpuiView.registerNativeView("$PREFIX.player", Views)
	}

	// The player is open from the message that opens its stream, before any method that the app called after it, and
	// released even if the app dropped the stream in the turn that it opened it.
	internal fun openPlayer(context: Context, arguments: JSONObject): Flow<JSONObject> = flow {
		val media = MediaContext(arguments.getLong("player"), arguments.getString("uri"))
		val selector = VideoTrackSelector(context)
		val builder = playerBuilder(context).setTrackSelector(selector)
		val dataSources = dataSourceFactory?.invoke(media)
		dataSources?.let { builder.setMediaSourceFactory(DefaultMediaSourceFactory(it)) }
		arguments.optJSONObject("buffering")?.let { builder.setLoadControl(loadControl(it)) }
		val background = arguments.optJSONObject("background")
		val player = builder.build().apply {
			val item = MediaItem.Builder().setUri(media.uri)
				.apply { background?.let { setMediaMetadata(AudioPlaybackService.nowPlaying(it)) } }
				.build()
			if (Util.inferContentType(Uri.parse(media.uri)) == C.CONTENT_TYPE_HLS) {
				val schemes = arguments.getJSONArray("id3_emsg_schemes")
				val hls = HlsMediaSource.Factory(dataSources ?: DefaultDataSource.Factory(context))
					.setExtractorFactory(Id3ExtractorFactory((0 until schemes.length()).mapTo(HashSet(), schemes::getString)))
				setMediaSource(hls.createMediaSource(item))
			} else {
				setMediaItem(item)
			}
			val audio = arguments.getJSONObject("audio")
			setAudioAttributes(audioAttributes, audio.getBoolean("focus"))
			setHandleAudioBecomingNoisy(audio.getBoolean("pause_when_noisy"))
			repeatMode = if (arguments.getBoolean("looping")) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
			playWhenReady = arguments.getBoolean("playing")
			prepare()
		}
		Players.opened(media.playerId, OpenPlayer(player, selector))
		try {
			background?.let { AudioPlaybackService.Background(context, player, media.playerId) }.use {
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
			Players.closed(media.playerId)
			player.release()
		}
	}

	internal fun videoTracks(arguments: JSONObject): Flow<JSONArray> {
		val open = Players.open(arguments)
		return open.events {
			launch { open.selector.pinned.collect { trySend(videoTracks(open.player, it)) } }
			object : Player.Listener {
				override fun onTracksChanged(tracks: Tracks) {
					trySend(videoTracks(open.player, open.selector.pinned.value))
				}
			}
		}.conflate()
	}

	internal fun selectVideo(arguments: JSONObject) {
		val open = Players.open(arguments)
		selectVideo(open.player, open.selector, arguments.get("selection"))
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

	private class OpenPlayer(val player: ExoPlayer, val selector: VideoTrackSelector) {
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

	private object Views : NativeViewFactory<VideoView> {
		override fun create(context: Context) = VideoView(context)

		override fun update(view: VideoView, arguments: JSONObject) {
			view.shows = arguments.getLong("player")
			Players.connect(view)
		}
	}

	private class VideoView(context: Context) : PlayerView(context) {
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

		fun open(arguments: JSONObject): OpenPlayer {
			val id = arguments.getLong("player")
			return checkNotNull(open[id]) { "video player $id is not open" }
		}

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

	companion object {
		private const val PREFIX = "io.github.namecallfilter.gpui.video"

		/**
		 * Makes the builder of each player that the app opens. An app sets it before it opens a player, such as in
		 * `Application.onCreate`, to give its players other renderers or a cache. The player is given its own track selector,
		 * loads an HLS stream with what [dataSourceFactory] makes, and takes the audio focus and pauses as its audio becomes
		 * noisy as the crate's `Audio` says, whatever the builder has.
		 */
		@JvmStatic
		var playerBuilder: (Context) -> ExoPlayer.Builder = { ExoPlayer.Builder(it) }

		/**
		 * Makes what each player that the app opens loads its media with, such as an HLS stream's playlists and segments, to
		 * add headers to the requests or to leave some of them out of the player's estimate of the bandwidth. It takes the
		 * place of a media source factory that [playerBuilder] sets.
		 */
		@JvmStatic
		var dataSourceFactory: ((MediaContext) -> DataSource.Factory)? = null
	}
}
