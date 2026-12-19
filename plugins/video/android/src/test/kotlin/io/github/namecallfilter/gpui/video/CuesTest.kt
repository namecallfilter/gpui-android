package io.github.namecallfilter.gpui.video

import android.graphics.Bitmap
import androidx.media3.common.text.Cue
import androidx.media3.common.text.CueGroup
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class CuesTest {
	@get:Rule
	val decoders = Decoders()

	@Test
	fun aPlayerGivesTheSubtitlesThatItShowsAndNoneWhileItShowsNone() {
		Stream(SUBTITLED_STREAM).use { stream ->
			stream.open(playing = false)
			val cues = stream.cues()
			val tracks = stream.tracks("text")
			stream.until { tracks.lastOrNull()?.length() == 2 }
			assertEquals("[]", cues.last().toString())

			stream.select(JSONObject().put("track", tracks.last().getJSONObject(0).getString("id")), kind = "text")
			stream.until { cues.last().length() == 1 }
			val cue = cues.last().getJSONObject(0)
			assertEquals("Hello\nthere", cue.getString("text"))
			assertEquals(0.1, cue.getDouble("line"), 1e-6)
			assertEquals(0.2, cue.getDouble("position"), 1e-6)

			stream.select("off", kind = "text")
			stream.until { cues.last().length() == 0 }
		}
	}

	@Test
	fun subtitlesThatAreImagesAreLeftOut() {
		val image = Cue.Builder().setBitmap(Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)).build()
		val text = Cue.Builder().setText("Hi").build()

		assertEquals("""[{"text":"Hi"}]""", cues(CueGroup(listOf(image, text), 0)).toString())
	}
}
