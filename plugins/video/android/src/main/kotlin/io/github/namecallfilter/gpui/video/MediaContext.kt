package io.github.namecallfilter.gpui.video

/** What a player loads, as [VideoPlugin.dataSourceFactory] is told of it. [playerId] is what the crate's `Player::id` gives. */
class MediaContext(val playerId: Long, val uri: String) {
	// The URI of a stream can hold a token.
	override fun toString() = "MediaContext(playerId=$playerId, uri=[redacted])"
}
