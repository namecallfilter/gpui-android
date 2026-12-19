package io.github.namecallfilter.gpui.video

import android.content.Context
import android.os.SystemClock
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.TrackGroup
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.MediaSource.MediaPeriodId
import androidx.media3.exoplayer.source.chunk.MediaChunk
import androidx.media3.exoplayer.source.chunk.MediaChunkIterator
import androidx.media3.exoplayer.trackselection.AdaptiveTrackSelection
import androidx.media3.exoplayer.trackselection.BaseTrackSelection
import androidx.media3.exoplayer.trackselection.DefaultTrackSelector
import androidx.media3.exoplayer.trackselection.ExoTrackSelection
import androidx.media3.exoplayer.upstream.BandwidthMeter
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import org.json.JSONObject

private fun trackId(group: TrackGroup, index: Int) = "${group.id}:$index"

/** The `C.TRACK_TYPE_` that the crate's `TrackKind` [kind] is. */
internal fun trackType(kind: String) = when (kind) {
	"video" -> C.TRACK_TYPE_VIDEO
	"audio" -> C.TRACK_TYPE_AUDIO
	"text" -> C.TRACK_TYPE_TEXT
	else -> throw IllegalArgumentException("there is no track kind $kind")
}

/** The tracks of [player] of [type], as the crate's `Track`s read them, of which the video one that is [pinned] plays while one is. */
internal fun tracks(player: ExoPlayer, type: Int, pinned: String?): JSONArray {
	// `Player.currentTracks` has each video track that can be pinned as selected, and not only those that Media3 picks from.
	@Suppress("DEPRECATION")
	val selections = player.currentTrackSelections
	val tracks = JSONArray()
	for (group in player.currentTracks.groups) {
		if (group.type != type) continue
		val pinnable = selections.all.firstOrNull { it?.trackGroup == group.mediaTrackGroup } as? PinnableTrackSelection
		for (index in 0 until group.length) {
			val id = trackId(group.mediaTrackGroup, index)
			val format = group.getTrackFormat(index)
			val selected = when {
				pinnable == null -> group.isTrackSelected(index)
				pinned != null -> id == pinned
				else -> pinnable.auto.indexOf(index) != C.INDEX_UNSET
			}
			tracks.put(
				JSONObject()
					.put("id", id)
					.put("label", format.label)
					.put("language", format.language)
					.put("width", format.width.takeIf { it != Format.NO_VALUE })
					.put("height", format.height.takeIf { it != Format.NO_VALUE })
					.put("frame_rate", format.frameRate.takeIf { it != Format.NO_VALUE.toFloat() }?.toDouble())
					.put("channel_count", format.channelCount.takeIf { it != Format.NO_VALUE })
					.put("sample_rate", format.sampleRate.takeIf { it != Format.NO_VALUE })
					.put("bitrate", format.bitrate.takeIf { it != Format.NO_VALUE })
					.put("codecs", format.codecs)
					.put("supported", group.isTrackSupported(index))
					.put("selected", selected),
			)
		}
	}
	return tracks
}

/**
 * Has [player], whose track selector is [selector], play the crate's `TrackSelection` that [selection] is of its tracks of
 * [type], and keeps the other parameters of [selector], such as the languages that the app prefers.
 */
internal fun selectTrack(player: Player, selector: VideoTrackSelector, type: Int, selection: Any) {
	val track = (selection as? JSONObject)?.getString("track")
	val override = track?.let { id ->
		val found = player.currentTracks.groups.firstNotNullOfOrNull { group ->
			(0 until group.length)
				.firstOrNull { group.type == type && group.isTrackSupported(it) && trackId(group.mediaTrackGroup, it) == id }
				?.let { TrackSelectionOverride(group.mediaTrackGroup, it) }
		}
		requireNotNull(found) { "the video has no track $id that the phone can play" }
	}
	val parameters = selector.buildUponParameters().setTrackTypeDisabled(type, selection == "off")
	if (type == C.TRACK_TYPE_VIDEO) {
		selector.pin(track)
	} else {
		parameters.clearOverridesOfType(type)
		override?.let(parameters::addOverride)
	}
	selector.setParameters(parameters)
}

/** Selects tracks as Media3 does, but for the video track, which is the one that is [pinned] while one is. */
internal class VideoTrackSelector private constructor(context: Context, private val selections: Selections) :
	DefaultTrackSelector(context, selections) {
	constructor(context: Context) : this(context, Selections())

	val pinned: StateFlow<String?> get() = selections.pinned

	fun pin(track: String?) {
		selections.pinned.value = track
		invalidate(null)
	}

	override fun selectAllTracks(
		definitions: Array<ExoTrackSelection.Definition?>,
		mappedTrackInfo: MappedTrackInfo,
		rendererFormatSupports: Array<Array<IntArray>>,
		rendererMixedMimeTypeAdaptationSupports: IntArray,
		params: Parameters,
	) {
		super.selectAllTracks(definitions, mappedTrackInfo, rendererFormatSupports, rendererMixedMimeTypeAdaptationSupports, params)
		selections.playable.clear()
		for (renderer in definitions.indices) {
			if (mappedTrackInfo.getRendererType(renderer) != C.TRACK_TYPE_VIDEO) continue
			val groups = mappedTrackInfo.getTrackGroups(renderer)
			for (index in 0 until groups.length) {
				val group = groups[index]
				val playable = (0 until group.length)
					.filter { mappedTrackInfo.getTrackSupport(renderer, index, it) == C.FORMAT_HANDLED }
					.toIntArray()
				selections.playable[group] = playable
				if (playable.any { trackId(group, it) == pinned.value } && definitions[renderer]?.group != group) {
					definitions[renderer] = ExoTrackSelection.Definition(group, *playable)
				}
			}
		}
	}

	private class Selections : ExoTrackSelection.Factory {
		val pinned = MutableStateFlow<String?>(null)

		// The player's playback thread only.
		val playable = HashMap<TrackGroup, IntArray>()

		override fun createTrackSelections(
			definitions: Array<ExoTrackSelection.Definition?>,
			bandwidthMeter: BandwidthMeter,
			mediaPeriodId: MediaPeriodId,
			timeline: Timeline,
		): Array<ExoTrackSelection?> {
			val selections = AdaptiveTrackSelection.Factory().createTrackSelections(definitions, bandwidthMeter, mediaPeriodId, timeline)
			return Array(selections.size) { index ->
				selections[index]?.let { auto -> playable[auto.trackGroup]?.let { PinnableTrackSelection(auto, it, pinned) } ?: auto }
			}
		}
	}
}

/**
 * The tracks that [auto] picks from and the other [playable] ones of its group: what [auto] picks, or the one that is
 * [pinned] while one is.
 *
 * ExoPlayer drops what it has loaded of an HLS stream when it is given another selection, as it is for a
 * `TrackSelectionOverride`. This is the same selection whichever track is pinned, so the next segment that the player
 * loads is of that track, and it plays what it has loaded until then.
 */
internal class PinnableTrackSelection(
	val auto: ExoTrackSelection,
	playable: IntArray,
	private val pinned: StateFlow<String?>,
) : BaseTrackSelection(
	auto.trackGroup,
	(IntArray(auto.length(), auto::getIndexInTrackGroup) + playable).distinct().toIntArray(),
	auto.type,
) {
	private var pinnedIndex = C.INDEX_UNSET

	// A player leaves out a track whose segments fail to load for a while, a pinned one too.
	private fun findPinned(): Int {
		val id = pinned.value ?: return C.INDEX_UNSET
		val now = SystemClock.elapsedRealtime()
		return (0 until length).firstOrNull { trackId(group, getIndexInTrackGroup(it)) == id && !isTrackExcluded(it, now) } ?: C.INDEX_UNSET
	}

	override fun updateSelectedTrack(
		playbackPositionUs: Long,
		bufferedDurationUs: Long,
		availableDurationUs: Long,
		queue: List<MediaChunk>,
		mediaChunkIterators: Array<MediaChunkIterator>,
	) {
		pinnedIndex = findPinned()
		if (pinnedIndex != C.INDEX_UNSET) return
		val iterators = Array(auto.length()) { mediaChunkIterators[indexOf(auto.getIndexInTrackGroup(it))] }
		auto.updateSelectedTrack(playbackPositionUs, bufferedDurationUs, availableDurationUs, queue, iterators)
	}

	override fun getSelectedIndex() = if (pinnedIndex != C.INDEX_UNSET) pinnedIndex else indexOf(auto.selectedIndexInTrackGroup)

	override fun getSelectionReason() = if (pinnedIndex != C.INDEX_UNSET) C.SELECTION_REASON_MANUAL else auto.selectionReason

	override fun getSelectionData() = auto.selectionData

	override fun evaluateQueueSize(playbackPositionUs: Long, queue: List<MediaChunk>) =
		if (findPinned() != C.INDEX_UNSET) queue.size else auto.evaluateQueueSize(playbackPositionUs, queue)

	override fun excludeTrack(index: Int, exclusionDurationMs: Long): Boolean {
		val picked = auto.indexOf(getIndexInTrackGroup(index))
		if (picked != C.INDEX_UNSET && !auto.excludeTrack(picked, exclusionDurationMs)) return false
		return super.excludeTrack(index, exclusionDurationMs)
	}

	override fun clearTrackExclusions() {
		super.clearTrackExclusions()
		auto.clearTrackExclusions()
	}

	override fun enable() = auto.enable()

	override fun disable() = auto.disable()

	override fun onPlaybackSpeed(playbackSpeed: Float) = auto.onPlaybackSpeed(playbackSpeed)

	override fun onDiscontinuity() = auto.onDiscontinuity()

	override fun onRebuffer() = auto.onRebuffer()

	override fun onPlayWhenReadyChanged(playWhenReady: Boolean) {
		super.onPlayWhenReadyChanged(playWhenReady)
		auto.onPlayWhenReadyChanged(playWhenReady)
	}

	override fun getLatestBitrateEstimate() = auto.latestBitrateEstimate

	override fun equals(other: Any?) = super.equals(other) && auto == (other as PinnableTrackSelection).auto

	override fun hashCode() = super.hashCode()
}
