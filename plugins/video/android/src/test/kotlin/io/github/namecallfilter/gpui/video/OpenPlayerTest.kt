package io.github.namecallfilter.gpui.video

import kotlinx.coroutines.Job
import org.json.JSONObject
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class OpenPlayerTest {
	@get:Rule
	val decoders = Decoders()

	@Test
	fun aPlaybackThatIsDroppedBeforeItIsCollectedOpensNoPlayer() {
		val plugin = VideoPlugin()
		val arguments = JSONObject()
			.put("player", 1)
			.put("uri", "https://example.com/video.mp4")
			.put("looping", false)
			.put("playing", false)
			.put("audio", audio(focus = true, pauseWhenNoisy = true))

		plugin.openPlayer(RuntimeEnvironment.getApplication(), arguments)

		val select = JSONObject().put("player", 1).put("kind", "video").put("selection", "auto")
		assertThrows(IllegalStateException::class.java) { plugin.selectTrack(select) }
	}

	@Test
	fun aPlayerWhosePlaybackIsDroppedInTheTurnThatOpensItIsReleased() {
		Stream().use { stream ->
			stream.open(playing = false) { stream.closePlayer() }
			stream.until { stream.follows.all(Job::isCompleted) }

			assertTrue(stream.player.isReleased)
			assertThrows(IllegalStateException::class.java) { stream.select("auto") }
		}
	}

	@Test
	fun aMethodThatTheAppCallsInTheTurnThatOpensAPlayerFindsIt() {
		Stream().use { stream ->
			var selected: Result<Unit>? = null
			stream.open(playing = false) { selected = runCatching { stream.select("off") } }
			stream.until { selected != null }

			checkNotNull(selected).getOrThrow()
		}
	}
}
