package io.github.namecallfilter.gpui.examples

import android.app.Application
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.widget.ImageView
import android.widget.TextView
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiHost
import io.github.namecallfilter.gpui.GpuiView
import io.github.namecallfilter.gpui.video.VideoPlugin

class VideoApp : Application() {
	override fun onCreate() {
		super.onCreate()
		// Prefer software decoders on Android 17 emulators, where hardware decoders fail on first input due to SELinux policy.
		VideoPlugin.playerBuilder = { context, _ ->
			val renderers = DefaultRenderersFactory(context).setMediaCodecSelector { mimeType, secure, tunneling ->
				MediaCodecSelector.DEFAULT.getDecoderInfos(mimeType, secure, tunneling).sortedBy { it.hardwareAccelerated }
			}
			ExoPlayer.Builder(context, renderers)
		}
		GpuiView.registerNativeView("poster", ::poster)
		GpuiView.registerNativeView("caption", ::caption)
		GpuiHost.customizeMediaSession = { it.setSessionActivity(opensApp(this)) }
	}

	private fun poster(context: Context): ImageView {
		val view = ImageView(context)
		view.contentDescription = POSTER
		view.adjustViewBounds = true
		val quadrants = IntArray(32 * 18) { pixel ->
			val right = pixel % 32 >= 16
			val bottom = pixel / 32 >= 9
			when {
				bottom && right -> Color.YELLOW
				bottom -> Color.BLUE
				right -> Color.GREEN
				else -> Color.RED
			}
		}
		view.setImageBitmap(Bitmap.createBitmap(quadrants, 32, 18, Bitmap.Config.ARGB_8888))
		return view
	}

	companion object {
		const val CAPTION = "Made by the app's Android code"
		const val POSTER = "The video's poster"

		fun opensApp(context: Context): PendingIntent =
			PendingIntent.getActivity(context, 0, Intent(context, GpuiActivity::class.java), PendingIntent.FLAG_IMMUTABLE)

		fun caption(context: Context): TextView {
			val view = TextView(context)
			view.isFocusable = true
			view.text = CAPTION
			view.setTextColor(Color.WHITE)
			return view
		}
	}
}
