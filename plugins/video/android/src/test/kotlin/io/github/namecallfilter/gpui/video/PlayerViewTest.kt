package io.github.namecallfilter.gpui.video

import android.graphics.drawable.ColorDrawable
import android.view.SurfaceView
import android.view.TextureView
import android.view.View
import androidx.media3.ui.AspectRatioFrameLayout
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class PlayerViewTest {
	private val context = RuntimeEnvironment.getApplication()

	@Test
	fun aViewShowsItsPlayersVideoAsItsOptionsSay() {
		val views = VideoPlugin.Views.surface
		val view = views.create(context)

		views.update(view, options(resizeMode = "zoom", keepScreenOn = true, shutterColor = "#ff000080"))

		assertTrue(view.videoSurfaceView is SurfaceView)
		assertEquals(AspectRatioFrameLayout.RESIZE_MODE_ZOOM, view.resizeMode)
		assertTrue(view.keepScreenOn)
		assertEquals(0x80FF0000.toInt(), shutterColor(view))

		views.update(view, options(resizeMode = "fixed_height", keepScreenOn = false, shutterColor = "#000000ff"))

		assertEquals(AspectRatioFrameLayout.RESIZE_MODE_FIXED_HEIGHT, view.resizeMode)
		assertFalse(view.keepScreenOn)
		assertEquals(0xFF000000.toInt(), shutterColor(view))
	}

	@Test
	fun aViewOfATextureViewShowsItsPlayersVideoOnOne() {
		val view = VideoPlugin.Views.texture.create(context)

		assertTrue(view.videoSurfaceView is TextureView)
	}

	private fun options(resizeMode: String, keepScreenOn: Boolean, shutterColor: String) = JSONObject()
		.put("player", 1)
		.put("resize_mode", resizeMode)
		.put("keep_screen_on", keepScreenOn)
		.put("shutter_color", shutterColor)

	private fun shutterColor(view: View) =
		(view.findViewById<View>(androidx.media3.ui.R.id.exo_shutter).background as ColorDrawable).color
}
