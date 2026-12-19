package io.github.namecallfilter.gpui.video

import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.common.TrackGroup
import androidx.media3.exoplayer.source.chunk.MediaChunk
import androidx.media3.exoplayer.source.chunk.MediaChunkIterator
import androidx.media3.exoplayer.trackselection.BaseTrackSelection
import androidx.media3.exoplayer.trackselection.ExoTrackSelection
import androidx.media3.test.utils.FakeMediaChunk
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class VideoTracksTest {
	@get:Rule
	val decoders = Decoders()

	@Test
	fun aTrackThatTheAppPicksPlaysFromTheNextSegmentAndNothingThatIsLoadedIsLoadedAgain() {
		Stream().use { stream ->
			stream.open(playing = false)
			stream.until { stream.player.playbackState == Player.STATE_READY && !stream.player.isLoading }
			val tracks = stream.tracks()
			stream.until { selected(tracks) == listOf("main:0", "main:1") }

			stream.select(track("main:0"))
			stream.until { selected(tracks) == listOf("main:0") }
			stream.playToTheEnd()

			val segments = stream.loaded.filter { (name, position) -> name.endsWith(".mp4") && position > 0 }
			val (before, after) = segments.partition { it.first == "144p.mp4" }
			assertEquals("each segment is loaded once", before + after, segments)
			assertEquals(12, segments.size)
			assertTrue("the player had loaded a part of the stream: $segments", before.size in 4..6)
			assertEquals(
				listOf("buffering", "ready", "ended"),
				stream.playback.map { it.getString("state") }.fold(emptyList<String>()) { states, state ->
					if (states.lastOrNull() == state) states else states + state
				},
			)
		}
	}

	@Test
	fun theTracksSayWhatTheyAreAndWhichOfThemPlay() {
		Stream().use { stream ->
			stream.open(playing = false)
			val tracks = stream.tracks()
			stream.until { tracks.lastOrNull()?.length() == 2 }

			val small = tracks.last().getJSONObject(0)
			assertEquals(
				JSONObject()
					.put("id", "main:0")
					.put("width", 128)
					.put("height", 72)
					.put("frame_rate", 5.0)
					.put("bitrate", 40_000)
					.put("codecs", "avc1.42c00b")
					.put("supported", true)
					.put("selected", true)
					.toString(),
				small.toString(),
			)

			stream.select("off")
			stream.until { selected(tracks).isEmpty() }
			assertFalse(stream.player.currentTracks.isTypeSelected(C.TRACK_TYPE_VIDEO))
			assertTrue("the audio plays on", stream.player.currentTracks.isTypeSelected(C.TRACK_TYPE_AUDIO))

			stream.select("auto")
			stream.until { selected(tracks) == listOf("main:0", "main:1") }
		}
	}

	@Test
	fun subtitlesAreTracksThatTheAppPicksOrTurnsOffAndThePreferencesOfItsAndroidCodeHold() {
		VideoPlugin.onCreatePlayer = { player, _ ->
			player.trackSelectionParameters = player.trackSelectionParameters.buildUpon().setPreferredTextLanguage("fr").build()
		}
		Stream(SUBTITLED_STREAM).use { stream ->
			stream.open(playing = false)
			val tracks = stream.tracks("text")
			stream.until { tracks.lastOrNull()?.length() == 2 }

			assertEquals(
				JSONObject()
					.put("id", ENGLISH)
					.put("label", "English")
					.put("language", "en")
					.put("codecs", "text/vtt")
					.put("supported", true)
					.put("selected", false)
					.toString(),
				tracks.last().getJSONObject(0).toString(),
			)
			stream.until { selected(tracks) == listOf(FRENCH) }

			stream.select(track(ENGLISH), kind = "text")
			stream.until { selected(tracks) == listOf(ENGLISH) }

			stream.select("off", kind = "text")
			stream.until { selected(tracks).isEmpty() }
			assertFalse(stream.player.currentTracks.isTypeSelected(C.TRACK_TYPE_TEXT))

			stream.select("auto", kind = "text")
			stream.until { selected(tracks) == listOf(FRENCH) }

			assertThrows(IllegalArgumentException::class.java) { stream.select(track("main:0"), kind = "text") }
		}
	}

	@Test
	fun theSoundOfAVideoIsATrack() {
		Stream().use { stream ->
			stream.open(playing = false)
			val tracks = stream.tracks("audio")
			stream.until { tracks.lastOrNull()?.length() == 1 }

			assertEquals(
				JSONObject()
					.put("id", "main:audio:0")
					.put("codecs", "mp4a.40.2")
					.put("supported", true)
					.put("selected", true)
					.toString(),
				tracks.last().getJSONObject(0).toString(),
			)
		}
	}

	@Test
	fun aTrackThatTheVideoDoesNotHaveOrThePhoneCannotPlayCannotBePicked() {
		val playlist = STREAM.getValue("stream.m3u8").decodeToString()
		val best = playlist.lastIndexOf("avc1.42c00b")
		val highProfile = playlist.replaceRange(best, best + "avc1.42c00b".length, "avc1.64000b").encodeToByteArray()
		Stream(STREAM + ("stream.m3u8" to highProfile)).use { stream ->
			stream.open(playing = false)
			val tracks = stream.tracks()
			stream.until { tracks.lastOrNull()?.length() == 2 }

			assertThrows(IllegalArgumentException::class.java) { stream.select(track("main:1")) }
			assertThrows(IllegalArgumentException::class.java) { stream.select(track("main:2")) }

			assertEquals(listOf("main:0"), selected(tracks))
		}
	}

	@Test
	fun theTracksTheSubtitlesAndTheMetadataOfAPlayerEndAsItCloses() {
		Stream().use { stream ->
			stream.open(playing = false)
			val tracks = stream.tracks()
			stream.cues()
			stream.metadata()
			stream.until { tracks.lastOrNull()?.length() == 2 }

			stream.closePlayer()

			stream.until { stream.follows.all(Job::isCompleted) }
		}
	}

	@Test
	fun theTrackThatIsPinnedPlaysAndWhatMedia3PicksDoesOtherwise() {
		val selection = selection()
		update(selection)
		assertEquals(HIGH, selection.selectedIndexInTrackGroup)
		assertSame("Media3 is told of the segments of the tracks it picks from", iterators(selection)[1], auto.iterators[0])
		assertEquals(C.SELECTION_REASON_ADAPTIVE, selection.selectionReason)

		pinned.value = "video:$LARGEST"
		assertEquals("a pin holds from the next segment", HIGH, selection.selectedIndexInTrackGroup)
		update(selection)
		assertEquals(LARGEST, selection.selectedIndexInTrackGroup)
		assertEquals(C.SELECTION_REASON_MANUAL, selection.selectionReason)

		pinned.value = null
		update(selection)
		assertEquals(HIGH, selection.selectedIndexInTrackGroup)
	}

	@Test
	fun whatIsLoadedIsKeptWhileATrackIsPinned() {
		val selection = selection()
		val queue = List(3) { FakeMediaChunk(group.getFormat(LOW), it * 1_000_000L, (it + 1) * 1_000_000L) }
		assertEquals(1, selection.evaluateQueueSize(0, queue))
		pinned.value = "video:$HIGH"
		assertEquals(3, selection.evaluateQueueSize(0, queue))
	}

	@Test
	fun aPinnedTrackThatFailsToLoadIsLeftToWhatMedia3Picks() {
		val selection = selection()
		pinned.value = "video:$LARGEST"
		assertTrue(selection.excludeTrack(selection.indexOf(LARGEST), 60_000))
		update(selection)
		assertEquals(HIGH, selection.selectedIndexInTrackGroup)

		selection.clearTrackExclusions()
		update(selection)
		assertEquals(LARGEST, selection.selectedIndexInTrackGroup)
	}

	@Test
	fun media3IsToldOfTheTracksThatFailToLoadAndKeepsTheLastItCanPickFrom() {
		val selection = selection()
		assertTrue(selection.excludeTrack(selection.indexOf(HIGH), 60_000))
		assertTrue(auto.isTrackExcluded(auto.indexOf(HIGH), 0))
		assertFalse(selection.excludeTrack(selection.indexOf(LOW), 60_000))
		assertFalse(selection.isTrackExcluded(selection.indexOf(LOW), 0))
	}

	@Test
	fun selectionsOfTheSameTracksAreEqualWhicheverIsPinned() {
		val selection = selection()
		pinned.value = "video:$LOW"
		update(selection)
		assertEquals(selection, PinnableTrackSelection(Auto(group, HIGH, LOW), PLAYABLE, pinned))
		assertNotEquals("Media3 picks from others", selection, PinnableTrackSelection(Auto(group, LOW), PLAYABLE, pinned))
	}

	private val group = TrackGroup(
		"video",
		*Array(3) { Format.Builder().setSampleMimeType(MimeTypes.VIDEO_H264).setAverageBitrate((it + 1) * 100_000).build() },
	)
	private val pinned = MutableStateFlow<String?>(null)
	private val auto = Auto(group, HIGH, LOW)

	private fun selection() = PinnableTrackSelection(auto, PLAYABLE, pinned)

	private val told = List(3) { object : MediaChunkIterator by MediaChunkIterator.EMPTY {} }

	// The iterator of each track is at the track's place in the selection.
	private fun iterators(selection: ExoTrackSelection) =
		Array<MediaChunkIterator>(selection.length()) { told[selection.getIndexInTrackGroup(it)] }.also { assertEquals(3, it.size) }

	private fun update(selection: ExoTrackSelection) = selection.updateSelectedTrack(0, 0, 0, emptyList(), iterators(selection))

	/** Picks the best of [tracks] that has not failed to load, and keeps one segment. */
	private class Auto(group: TrackGroup, vararg tracks: Int) : BaseTrackSelection(group, *tracks) {
		var iterators = emptyArray<MediaChunkIterator>()
		private var selected = 0

		override fun updateSelectedTrack(
			playbackPositionUs: Long,
			bufferedDurationUs: Long,
			availableDurationUs: Long,
			queue: List<MediaChunk>,
			mediaChunkIterators: Array<MediaChunkIterator>,
		) {
			iterators = mediaChunkIterators
			selected = (0 until length).first { !isTrackExcluded(it, 0) }
		}

		override fun getSelectedIndex() = selected

		override fun getSelectionReason() = C.SELECTION_REASON_ADAPTIVE

		override fun getSelectionData() = null

		override fun evaluateQueueSize(playbackPositionUs: Long, queue: List<MediaChunk>) = 1
	}

	private fun track(id: String) = JSONObject().put("track", id)

	private fun selected(tracks: List<JSONArray>): List<String> {
		val last = tracks.lastOrNull() ?: return emptyList()
		return (0 until last.length()).map(last::getJSONObject).filter { it.getBoolean("selected") }.map { it.getString("id") }
	}

	private companion object {
		const val LOW = 0
		const val HIGH = 1
		const val LARGEST = 2
		val PLAYABLE = intArrayOf(LOW, HIGH, LARGEST)
		const val ENGLISH = "subtitle:English:0"
		const val FRENCH = "subtitle:French:0"
	}
}
