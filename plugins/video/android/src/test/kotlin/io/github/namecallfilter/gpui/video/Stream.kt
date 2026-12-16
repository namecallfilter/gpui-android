package io.github.namecallfilter.gpui.video

import android.media.MediaCodecInfo.CodecProfileLevel
import android.os.Looper
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.datasource.ByteArrayDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.analytics.DefaultAnalyticsCollector
import androidx.media3.test.utils.FakeClock
import androidx.media3.test.utils.robolectric.CapturingRenderersFactory
import androidx.media3.test.utils.robolectric.RobolectricUtil.runMainLooperUntil
import androidx.media3.test.utils.robolectric.ShadowMediaCodecConfig
import androidx.media3.test.utils.robolectric.ShadowMediaCodecConfig.CODEC_INFO_AAC
import androidx.media3.test.utils.robolectric.ShadowMediaCodecConfig.CODEC_INFO_AVC
import androidx.media3.test.utils.robolectric.ShadowMediaCodecConfig.CodecInfo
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
import org.robolectric.shadows.ShadowMediaCodec.CodecConfig

private const val AAC_FRAME_SAMPLES = 1024

/** The files of the video fixture's stream: 12 segments of a second each in two qualities. */
internal val STREAM = listOf("stream.m3u8", "72p.m3u8", "72p.mp4", "144p.m3u8", "144p.mp4").associateWith { name ->
	checkNotNull(Stream::class.java.getResource("/stream/$name")).readBytes()
}

/** Has the phone decode the stream's videos, which are of H.264's baseline profile, but not others, and its audio. */
class Decoders : ExternalResource() {
	private val codecs = ShadowMediaCodecConfig.withNoDefaultSupportedCodecs()

	override fun apply(base: Statement, description: Description): Statement = codecs.apply(super.apply(base, description), description)

	override fun before() {
		val baseline = CodecProfileLevel().apply {
			profile = CodecProfileLevel.AVCProfileBaseline
			level = CodecProfileLevel.AVCLevel3
		}
		codecs.addDecoders(CodecInfo("baseline", MimeTypes.VIDEO_H264, ImmutableList.of(baseline), CODEC_INFO_AVC.colorFormats))
		// Media3's own has no output, so a player that has decoded all that is loaded is not ready.
		val silence = CodecConfig(/* inputBufferSize= */ 20_000, /* outputBufferSize= */ 20_000) { frame, output ->
			frame.position(frame.limit())
			output.put(ByteArray(AAC_FRAME_SAMPLES * Short.SIZE_BYTES))
		}
		codecs.addCodec(CODEC_INFO_AAC, /* isEncoder= */ false, silence)
	}
}

/** A player that the plugin opens of the HLS stream [files], which fills and then plays on with 4 seconds of it. */
internal class Stream(private val files: Map<String, ByteArray> = STREAM) : AutoCloseable {
	private val plugin = VideoPlugin()
	private val scope = CoroutineScope(Dispatchers.Main)
	private val playerBuilder = VideoPlugin.playerBuilder

	/** Each file that the player loaded, and from where in it. */
	val loaded = ArrayList<Pair<String, Long>>()

	/** Follow what the plugin tells of the player, its playback first. */
	val follows = ArrayList<Job>()

	lateinit var player: Player
		private set

	lateinit var playback: List<JSONObject>
		private set

	fun open(playing: Boolean, schemes: List<String> = emptyList()) = apply {
		VideoPlugin.playerBuilder = { context ->
			val clock = FakeClock(/* isAutoAdvancing= */ true)
			val analytics = object : DefaultAnalyticsCollector(clock) {
				override fun setPlayer(player: Player, looper: Looper) {
					super.setPlayer(player, looper)
					this@Stream.player = player
				}
			}
			ExoPlayer.Builder(context, CapturingRenderersFactory(context, clock)).setClock(clock).setAnalyticsCollector(analytics)
		}
		VideoPlugin.dataSourceFactory = {
			ResolvingDataSource.Factory({ ByteArrayDataSource { files.getValue(checkNotNull(it.lastPathSegment)) } }) { spec ->
				synchronized(loaded) { loaded += checkNotNull(spec.uri.lastPathSegment) to spec.position }
				spec
			}
		}
		val buffering = JSONObject()
			.put("min_millis", 4_000)
			.put("max_millis", 4_000)
			.put("for_playback_millis", 500)
			.put("after_rebuffer_millis", 500)
		val arguments = arguments()
			.put("uri", "https://example.com/stream.m3u8")
			.put("looping", false)
			.put("playing", playing)
			.put("buffering", buffering)
			.put("id3_emsg_schemes", JSONArray(schemes))
		playback = collect(plugin.openPlayer(RuntimeEnvironment.getApplication(), arguments))
	}

	fun tracks() = collect(plugin.videoTracks(arguments()))

	fun metadata() = collect(plugin.metadata(arguments()))

	fun select(selection: Any) = plugin.selectVideo(arguments().put("selection", selection))

	fun until(done: () -> Boolean) = try {
		runMainLooperUntil(done)
	} catch (_: TimeoutException) {
		throw AssertionError("the player loaded $loaded and is ${playback.lastOrNull()}", player.playerError)
	}

	private fun arguments() = JSONObject().put("player", 1)

	/** Closes the player, as the app does by dropping its playback. */
	fun closePlayer() = follows.first().cancel()

	private fun <T> collect(flow: Flow<T>): List<T> =
		ArrayList<T>().also { items -> follows += scope.launch { flow.collect(items::add) } }

	override fun close() {
		VideoPlugin.playerBuilder = playerBuilder
		VideoPlugin.dataSourceFactory = null
		scope.cancel()
	}
}
