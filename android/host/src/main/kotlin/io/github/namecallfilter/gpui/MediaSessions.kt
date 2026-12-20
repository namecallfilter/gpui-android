package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.Bitmap
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.util.Log
import coil3.SingletonImageLoader
import coil3.request.Disposable
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.size.Precision
import coil3.toBitmap
import java.util.concurrent.TimeUnit
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.MutableSharedFlow
import org.json.JSONObject

// Main thread only.
internal object MediaSessions {
	// MediaSession scales artwork down to config_mediaMetadataBitmapMaxSize, which is 320 dp unless the device changes it.
	private const val ARTWORK_DP = 320

	var session: MediaSession? = null
		private set

	private val actions = MutableSharedFlow<Any>(extraBufferCapacity = 64)
	private var played: JSONObject? = null
	private var artwork: Artwork? = null

	private class Artwork(val uri: String) {
		var bitmap: Bitmap? = null
		var loading: Disposable? = null
	}

	fun registerMethods(context: Context) {
		GpuiHost.registerBuiltInMethod("gpui.set_media_session") { arguments ->
			val played = arguments.optJSONObject("session")
			if (played == null) {
				stop()
			} else {
				show(context, played, if (arguments.isNull("artwork")) null else arguments.getString("artwork"))
				// The app holds an image in its memory for the host to read only until this call returns.
				artwork?.loading?.job?.join()
			}
		}
		GpuiHost.registerBuiltInStream("gpui.media_actions") { actions }
	}

	private fun show(context: Context, played: JSONObject, artworkUri: String?) {
		this.played = played
		if (artworkUri != artwork?.uri) {
			artwork?.loading?.dispose()
			artwork = artworkUri?.let { load(context, it) }
		}
		val session = session ?: start(context).also { session = it }
		session.setMetadata(metadata(played, artwork?.bitmap))
		session.setPlaybackState(playbackState(played))
	}

	private fun stop() {
		artwork?.loading?.dispose()
		artwork = null
		played = null
		session?.release()
		session = null
	}

	private fun load(context: Context, uri: String): Artwork {
		val artwork = Artwork(uri)
		val request = ImageRequest.Builder(context)
			.data(uri)
			.fetcherFactory(InMemoryImages)
			.size((ARTWORK_DP * context.resources.displayMetrics.density).roundToInt())
			.precision(Precision.INEXACT)
			// System UI reads the pixels of the bitmap that MediaSession sends it.
			.allowHardware(false)
			.listener(
				onSuccess = { _, result ->
					artwork.bitmap = result.image.toBitmap()
					val played = played
					// An image in Coil's memory cache loads before show keeps its artwork, and show then puts it in the metadata.
					if (this.artwork === artwork && played != null) session?.setMetadata(metadata(played, artwork.bitmap))
				},
				onError = { _, result -> Log.w("gpui", "the media session's artwork does not load", result.throwable) },
			)
		artwork.loading = SingletonImageLoader.get(context).enqueue(RequestedImage.NONE.build(request, uri))
		return artwork
	}

	private fun start(context: Context) = MediaSession(context, "gpui").apply {
		setCallback(object : MediaSession.Callback() {
			override fun onPlay() = ask("play")

			override fun onPause() = ask("pause")

			override fun onStop() = ask("stop")

			override fun onSkipToNext() = ask("skip_to_next")

			override fun onSkipToPrevious() = ask("skip_to_previous")

			override fun onSeekTo(pos: Long) = ask(JSONObject().put("seek_to", duration(pos)))
		})
		GpuiHost.customizeMediaSession(this)
		isActive = true
	}

	private fun ask(action: Any) {
		actions.tryEmit(action)
	}

	private fun metadata(played: JSONObject, artwork: Bitmap?): MediaMetadata = MediaMetadata.Builder()
		.putString(MediaMetadata.METADATA_KEY_TITLE, played.getString("title"))
		.putString(MediaMetadata.METADATA_KEY_ARTIST, played.getString("artist"))
		.apply { played.optJSONObject("duration")?.let { putLong(MediaMetadata.METADATA_KEY_DURATION, millis(it)) } }
		.apply { artwork?.let { putBitmap(MediaMetadata.METADATA_KEY_ART, it) } }
		.build()

	private fun playbackState(played: JSONObject): PlaybackState {
		val state = when (val state = played.getString("state")) {
			"playing" -> PlaybackState.STATE_PLAYING
			"paused" -> PlaybackState.STATE_PAUSED
			"buffering" -> PlaybackState.STATE_BUFFERING
			else -> error("the app's playback state is $state")
		}
		var actions = PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_STOP
		if (!played.isNull("duration")) actions = actions or PlaybackState.ACTION_SEEK_TO
		if (played.getBoolean("has_next")) actions = actions or PlaybackState.ACTION_SKIP_TO_NEXT
		if (played.getBoolean("has_previous")) actions = actions or PlaybackState.ACTION_SKIP_TO_PREVIOUS
		return PlaybackState.Builder()
			.setState(state, millis(played.getJSONObject("position")), played.getDouble("speed").toFloat())
			.setActions(actions)
			.build()
	}

	private fun millis(duration: JSONObject): Long =
		TimeUnit.SECONDS.toMillis(duration.getLong("secs")) + TimeUnit.NANOSECONDS.toMillis(duration.getLong("nanos"))

	private fun duration(millis: Long): JSONObject =
		JSONObject().put("secs", millis / 1_000).put("nanos", TimeUnit.MILLISECONDS.toNanos(millis % 1_000))
}
