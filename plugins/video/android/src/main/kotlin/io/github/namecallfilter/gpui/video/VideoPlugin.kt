package io.github.namecallfilter.gpui.video

import android.content.Context
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.datasource.DataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.ui.PlayerView
import io.github.namecallfilter.gpui.GpuiHost
import io.github.namecallfilter.gpui.GpuiPlugin
import io.github.namecallfilter.gpui.GpuiView
import io.github.namecallfilter.gpui.NativeViewFactory
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.conflate
import org.json.JSONObject

/** Registers the stream that opens each player of the `gpui_native_video` crate, its methods, and the factory of its views. */
class VideoPlugin : GpuiPlugin {
	override fun register(context: Context) {
		GpuiHost.registerStream("$PREFIX.playback") { openPlayer(context, it) }
		GpuiHost.registerMethod("$PREFIX.set_playing") { Players.open(it).playWhenReady = it.getBoolean("playing") }
		GpuiHost.registerMethod("$PREFIX.seek_to") { Players.open(it).seekTo(it.getLong("millis")) }
		GpuiHost.registerMethod("$PREFIX.seek_to_live") { Players.open(it).seekToDefaultPosition() }
		GpuiHost.registerMethod("$PREFIX.prepare") { Players.open(it).prepare() }
		GpuiHost.registerMethod("$PREFIX.current_playback") { playback(Players.open(it)) }
		GpuiHost.registerMethod("$PREFIX.set_speed") { Players.open(it).setPlaybackSpeed(it.getDouble("speed").toFloat()) }
		GpuiView.registerNativeView("$PREFIX.player", Views)
	}

	internal fun openPlayer(context: Context, arguments: JSONObject): Flow<JSONObject> {
		val media = MediaContext(arguments.getLong("player"), arguments.getString("uri"))
		// The flow's block runs in a later message than this, after a method that the app called in the turn it opened
		// the player, so the player is open from here.
		val builder = playerBuilder(context)
		dataSourceFactory?.let { builder.setMediaSourceFactory(DefaultMediaSourceFactory(it(media))) }
		arguments.optJSONObject("buffering")?.let { builder.setLoadControl(loadControl(it)) }
		val player = builder.build().apply {
			setMediaItem(MediaItem.fromUri(media.uri))
			repeatMode = if (arguments.getBoolean("looping")) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
			playWhenReady = arguments.getBoolean("playing")
			prepare()
		}
		Players.opened(media.playerId, player)
		return callbackFlow {
			val listener = object : Player.Listener {
				override fun onEvents(player: Player, events: Player.Events) {
					trySend(playback(player))
				}
			}
			player.addListener(listener)
			trySend(playback(player))
			awaitClose {
				player.removeListener(listener)
				Players.closed(media.playerId)
				player.release()
			}
		}.conflate()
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
		private val open = HashMap<Long, ExoPlayer>()
		private val inWindows = ArrayList<VideoView>()

		fun open(arguments: JSONObject): ExoPlayer {
			val id = arguments.getLong("player")
			return checkNotNull(open[id]) { "video player $id is not open" }
		}

		fun opened(id: Long, player: ExoPlayer) {
			open[id] = player
			inWindows.forEach(::connect)
		}

		fun closed(id: Long) {
			open.remove(id)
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
			view.player = if (view in inWindows) open[view.shows] else null
		}
	}

	companion object {
		private const val PREFIX = "io.github.namecallfilter.gpui.video"

		/**
		 * Makes the builder of each player that the app opens. An app sets it before it opens a player, such as in
		 * `Application.onCreate`, to give its players other renderers or a cache.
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
