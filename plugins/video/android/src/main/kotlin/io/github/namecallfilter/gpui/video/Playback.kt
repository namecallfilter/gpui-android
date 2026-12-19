package io.github.namecallfilter.gpui.video

import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import org.json.JSONObject

/** What [player] does, as the crate's `Playback` reads it. */
internal fun playback(player: Player): JSONObject {
	val state = when (player.playbackState) {
		Player.STATE_BUFFERING -> "buffering"
		Player.STATE_READY -> "ready"
		Player.STATE_ENDED -> "ended"
		else -> "idle"
	}
	val playback = JSONObject()
		.put("playing", player.playWhenReady)
		.put("is_playing", player.isPlaying)
		.put("state", state)
		// A paused player is before the start of a live window that has moved on.
		.put("position_millis", player.currentPosition.coerceAtLeast(0))
		.put("buffered_millis", player.bufferedPosition.coerceAtLeast(0))
		.put("speed", player.playbackParameters.speed.toDouble())
		.put("live", live(player))
		.put("error", player.playerError?.let { JSONObject().put("code", it.errorCode).put("message", describe(it)) })
	if (player.duration != C.TIME_UNSET) playback.put("duration_millis", player.duration)
	val size = player.videoSize
	if (size.width > 0 && size.height > 0) {
		val videoSize = JSONObject().put("width", size.width).put("height", size.height)
		playback.put("video_size", videoSize.put("pixel_aspect_ratio", size.pixelWidthHeightRatio.toDouble()))
	}
	return playback
}

private fun live(player: Player): JSONObject? {
	val offset = player.currentLiveOffset
	if (!player.isCurrentMediaItemLive || offset == C.TIME_UNSET) return null
	// A phone whose clock is slow is ahead of the live edge.
	val live = JSONObject().put("offset_millis", offset.coerceAtLeast(0))
	val start = player.currentTimeline.getWindow(player.currentMediaItemIndex, Timeline.Window()).windowStartTimeMs
	if (start != C.TIME_UNSET) live.put("window_start_epoch_millis", start)
	return live
}

/**
 * What [error] is, without the messages of its causes: they can quote the media's URI or a line of its playlist, whose
 * URIs can be relative, so no search for them would find them all.
 */
internal fun describe(error: PlaybackException): String {
	val causes = generateSequence(error.cause) { it.cause }.map { cause ->
		val status = (cause as? HttpDataSource.InvalidResponseCodeException)?.let { " ${it.responseCode}" }.orEmpty()
		cause.javaClass.simpleName + status
	}
	return (sequenceOf(error.errorCodeName) + causes).joinToString(": ")
}

internal fun loadControl(buffering: JSONObject): DefaultLoadControl {
	fun millis(name: String) = Math.toIntExact(buffering.getLong("${name}_millis"))
	return DefaultLoadControl.Builder()
		.setBufferDurationsMs(millis("min"), millis("max"), millis("for_playback"), millis("after_rebuffer"))
		.build()
}

/** [current] with the content type and usage of the crate's `Audio` that [audio] is, where it gives them. */
internal fun audioAttributes(current: AudioAttributes, audio: JSONObject): AudioAttributes = current.buildUpon().apply {
	if (!audio.isNull("content_type")) setContentType(audioContentType(audio.getString("content_type")))
	if (!audio.isNull("usage")) setUsage(audioUsage(audio.getString("usage")))
}.build()

private fun audioContentType(name: String) = when (name) {
	"speech" -> C.AUDIO_CONTENT_TYPE_SPEECH
	"music" -> C.AUDIO_CONTENT_TYPE_MUSIC
	"movie" -> C.AUDIO_CONTENT_TYPE_MOVIE
	"sonification" -> C.AUDIO_CONTENT_TYPE_SONIFICATION
	else -> throw IllegalArgumentException("unknown audio content type $name")
}

private fun audioUsage(name: String) = when (name) {
	"media" -> C.USAGE_MEDIA
	"game" -> C.USAGE_GAME
	"voice_communication" -> C.USAGE_VOICE_COMMUNICATION
	"alarm" -> C.USAGE_ALARM
	"notification" -> C.USAGE_NOTIFICATION
	"accessibility" -> C.USAGE_ASSISTANCE_ACCESSIBILITY
	"navigation_guidance" -> C.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE
	"sonification" -> C.USAGE_ASSISTANCE_SONIFICATION
	"assistant" -> C.USAGE_ASSISTANT
	else -> throw IllegalArgumentException("unknown audio usage $name")
}
