package io.github.namecallfilter.gpui.video

import android.media.MediaCodecInfo.CodecProfileLevel
import android.os.Handler
import android.os.Looper
import androidx.media3.common.C
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.datasource.ByteArrayDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.RenderersFactory
import androidx.media3.exoplayer.analytics.DefaultAnalyticsCollector
import androidx.media3.test.utils.FakeAudioRenderer
import androidx.media3.test.utils.FakeClock
import androidx.media3.test.utils.robolectric.CapturingRenderersFactory
import androidx.media3.test.utils.robolectric.RobolectricUtil.runMainLooperUntil
import androidx.media3.test.utils.robolectric.ShadowMediaCodecConfig
import androidx.media3.test.utils.robolectric.ShadowMediaCodecConfig.CODEC_INFO_AVC
import androidx.media3.test.utils.robolectric.ShadowMediaCodecConfig.CodecInfo
import androidx.media3.test.utils.robolectric.TestPlayerRunHelper.play
import com.google.common.collect.ImmutableList
import java.util.concurrent.TimeoutException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.junit.rules.ExternalResource
import org.junit.runner.Description
import org.junit.runners.model.Statement
import org.robolectric.RuntimeEnvironment

/** The files of the video fixture's stream: 12 segments of a second each in two qualities. */
internal val STREAM = listOf("stream.m3u8", "72p.m3u8", "72p.mp4", "144p.m3u8", "144p.mp4").associateWith { name ->
	checkNotNull(Stream::class.java.getResource("/stream/$name")).readBytes()
}

/** [STREAM] with subtitles in English and in French, each a cue that lasts the whole stream. */
internal val SUBTITLED_STREAM = STREAM + mapOf(
	"stream.m3u8" to STREAM.getValue("stream.m3u8").decodeToString()
		.replace(
			"#EXT-X-INDEPENDENT-SEGMENTS",
			"""
				#EXT-X-INDEPENDENT-SEGMENTS
				#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID="subtitles",NAME="English",LANGUAGE="en",URI="en.m3u8"
				#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID="subtitles",NAME="French",LANGUAGE="fr",URI="fr.m3u8"
			""".trimIndent(),
		)
		.replace("mp4a.40.2\"", "mp4a.40.2\",SUBTITLES=\"subtitles\"")
		.encodeToByteArray(),
) + mapOf("en" to " line:10% position:20%\nHello\nthere", "fr" to "\nBonjour").flatMap { (language, cue) ->
	listOf(
		"$language.m3u8" to "#EXTM3U\n#EXT-X-TARGETDURATION:12\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXTINF:12,\n$language.vtt\n#EXT-X-ENDLIST\n",
		// The stream's media times start at 1000 seconds, which is 90000000 in MPEG-2's 90 kHz.
		"$language.vtt" to "WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:90000000,LOCAL:00:00:00.000\n\n00:00:00.000 --> 00:00:12.000$cue\n",
	)
}.associate { (name, file) -> name to file.encodeToByteArray() }

/** Has the phone decode the stream's videos, which are of H.264's baseline profile, but not others. */
class Decoders : ExternalResource() {
	private val codecs = ShadowMediaCodecConfig.withNoDefaultSupportedCodecs()

	override fun apply(base: Statement, description: Description): Statement = codecs.apply(super.apply(base, description), description)

	override fun before() {
		val baseline = CodecProfileLevel().apply {
			profile = CodecProfileLevel.AVCProfileBaseline
			level = CodecProfileLevel.AVCLevel3
		}
		codecs.addDecoders(CodecInfo("baseline", MimeTypes.VIDEO_H264, ImmutableList.of(baseline), CODEC_INFO_AVC.colorFormats))
	}
}

/** How a player's sound goes, as the crate's `Audio` says. */
internal fun audio(focus: Boolean, pauseWhenNoisy: Boolean): JSONObject = JSONObject().put("focus", focus).put("pause_when_noisy", pauseWhenNoisy)

/** A player that the plugin opens of the HLS stream [files], which fills and then plays on with 4 seconds of it. */
internal class Stream(private val files: Map<String, ByteArray> = STREAM) : AutoCloseable {
	internal val plugin = VideoPlugin()
	private val scope = CoroutineScope(Dispatchers.Main)
	private val playerBuilder = VideoPlugin.playerBuilder
	private val mediaItemBuilder = VideoPlugin.mediaItemBuilder

	/** Each file that the player loaded, and from where in it. */
	val loaded = ArrayList<Pair<String, Long>>()

	/** The HTTP headers of each request that the player made. */
	val requestHeaders = ArrayList<Map<String, String>>()

	/** Follow what the plugin tells of the player, its playback first. */
	val follows = ArrayList<Job>()

	lateinit var player: ExoPlayer
		private set

	lateinit var playback: List<JSONObject>
		private set

	private var latestPlayer: ExoPlayer? = null

	/**
	 * Opens the player, whose builder the app's `VideoPlugin.playerBuilder` sets up with [builder], and runs [inTheSameTurn]
	 * in the next message, as a method that the app calls in the turn that it opens the player runs.
	 */
	fun open(
		playing: Boolean,
		schemes: List<String> = emptyList(),
		audio: JSONObject = audio(focus = true, pauseWhenNoisy = true),
		background: JSONObject? = null,
		media: JSONObject.() -> Unit = {},
		builder: ExoPlayer.Builder.() -> Unit = {},
		inTheSameTurn: () -> Unit = {},
	) = apply {
		configureFactories(builder)
		latestPlayer = null
		val arguments = openArguments(1, playing, schemes, audio, background).apply(media)
		playback = collect { plugin.openPlayer(RuntimeEnvironment.getApplication(), arguments) }
		Handler(Looper.getMainLooper()).post(inTheSameTurn)
		until { latestPlayer != null }
		player = checkNotNull(latestPlayer)
	}

	/** Opens an additional player with [playerId], returning its [ExoPlayer] and the [Job] keeping it open. */
	fun openAdditional(
		playerId: Long,
		playing: Boolean,
		background: JSONObject? = null,
	): Pair<ExoPlayer, Job> {
		configureFactories()
		latestPlayer = null
		val job = scope.launch {
			plugin.openPlayer(
				RuntimeEnvironment.getApplication(),
				openArguments(playerId, playing, emptyList(), audio(focus = true, pauseWhenNoisy = true), background),
			).collect {}
		}
		follows += job
		until { latestPlayer != null }
		return checkNotNull(latestPlayer) to job
	}

	private fun configureFactories(builder: ExoPlayer.Builder.() -> Unit = {}) {
		VideoPlugin.playerBuilder = { context, _ ->
			val clock = FakeClock(/* isAutoAdvancing= */ true)
			val analytics = object : DefaultAnalyticsCollector(clock) {
				override fun setPlayer(player: Player, looper: Looper) {
					super.setPlayer(player, looper)
					latestPlayer = player as ExoPlayer
				}
			}
			// Robolectric's `AudioTrack` has played what is written to it at once, so a player of real audio is ahead of the clock.
			val renderers = RenderersFactory { handler, video, audio, text, metadata ->
				CapturingRenderersFactory(context, clock).createRenderers(handler, video, audio, text, metadata)
					.filter { it.trackType != C.TRACK_TYPE_AUDIO }
					.plus(FakeAudioRenderer(clock.createHandler(handler.looper, /* callback= */ null), audio))
					.toTypedArray()
			}
			ExoPlayer.Builder(context, renderers).setClock(clock).setAnalyticsCollector(analytics).apply(builder)
		}
		VideoPlugin.dataSourceFactory = {
			ResolvingDataSource.Factory({ ByteArrayDataSource { files.getValue(checkNotNull(it.lastPathSegment)) } }) { spec ->
				synchronized(loaded) {
					loaded += checkNotNull(spec.uri.lastPathSegment) to spec.position
					requestHeaders += spec.httpRequestHeaders
				}
				spec
			}
		}
	}

	private fun openArguments(
		playerId: Long,
		playing: Boolean,
		schemes: List<String>,
		audio: JSONObject,
		background: JSONObject?,
	): JSONObject {
		val buffering = JSONObject()
			.put("min_millis", 4_000)
			.put("max_millis", 4_000)
			.put("for_playback_millis", 500)
			.put("after_rebuffer_millis", 500)
		return JSONObject()
			.put("player", playerId)
			.put("uri", "https://example.com/stream.m3u8")
			.put("looping", false)
			.put("playing", playing)
			.put("audio", audio)
			.put("buffering", buffering)
			.put("id3_emsg_schemes", JSONArray(schemes))
			.put("background", background)
	}

	fun openBackgroundSession(arguments: JSONObject): Pair<List<JSONObject>, Job> {
		val items = ArrayList<JSONObject>()
		val job = scope.launch {
			plugin.openBackgroundSession(RuntimeEnvironment.getApplication(), arguments).collect(items::add)
		}
		follows += job
		return items to job
	}

	fun tracks(kind: String = "video") = collect { plugin.tracks(arguments().put("kind", kind)) }

	fun cues() = collect { plugin.cues(arguments()) }

	fun metadata() = collect { plugin.metadata(arguments()) }

	fun select(selection: Any, kind: String = "video") = plugin.selectTrack(arguments().put("kind", kind).put("selection", selection))

	fun until(done: () -> Boolean) = try {
		runMainLooperUntil(done)
	} catch (_: TimeoutException) {
		val error = if (::player.isInitialized) player.playerError else null
		val last = if (::playback.isInitialized) playback.lastOrNull() else null
		throw AssertionError("the player loaded $loaded and is $last", error)
	}

	/**
	 * Plays to the end a second at a time, and has what is loading end after each. The player's clock does not wait for the
	 * thread that loads, so a player that plays on can run out of what is loaded.
	 */
	fun playToTheEnd() {
		for (position in 1_000 until player.duration step 1_000) {
			play(player).untilPositionAtLeast(position)
			player.pause()
			until { !player.isLoading }
		}
		player.play()
		until { playback.last().getString("state") == "ended" }
	}

	private fun arguments() = JSONObject().put("player", 1)

	/** Closes the player, as the app does by dropping its playback. */
	fun closePlayer() = follows.first().cancel()

	private fun <T> collect(open: () -> Flow<T>): List<T> =
		ArrayList<T>().also { items -> follows += scope.launch { open().collect(items::add) } }

	override fun close() {
		VideoPlugin.playerBuilder = playerBuilder
		VideoPlugin.dataSourceFactory = null
		VideoPlugin.mediaItemBuilder = mediaItemBuilder
		VideoPlugin.onCreatePlayer = null
		scope.cancel()
		until { follows.all(Job::isCompleted) }
	}
}
