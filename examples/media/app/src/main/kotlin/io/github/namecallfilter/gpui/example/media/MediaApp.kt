package io.github.namecallfilter.gpui.example.media

import android.app.Application
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import io.github.namecallfilter.gpui.video.VideoPlugin

/** Gives the players of the `gpui-android-video` plugin software decoders before hardware ones. */
class MediaApp : Application() {
	@OptIn(UnstableApi::class)
	override fun onCreate() {
		super.onCreate()
		// The hardware decoders of the Android 17 emulator fail on their first input: the emulator's policy denies
		// their process the app's queue to them. The app's clip is small enough for a software decoder on any phone.
		VideoPlugin.playerBuilder = { context, _ ->
			val renderers = DefaultRenderersFactory(context).setMediaCodecSelector { mimeType, secure, tunneling ->
				MediaCodecSelector.DEFAULT.getDecoderInfos(mimeType, secure, tunneling).sortedBy { it.hardwareAccelerated }
			}
			ExoPlayer.Builder(context, renderers)
		}
	}
}
