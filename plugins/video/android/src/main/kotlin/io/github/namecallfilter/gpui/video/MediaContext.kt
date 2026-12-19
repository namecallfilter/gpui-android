package io.github.namecallfilter.gpui.video

/**
 * What a player loads, as the hooks of [VideoPlugin] are told of it. [playerId] is what the crate's `Player::id` gives, and
 * [tag] and [extras] are the crate's `Media::tag` and `Media::extras`, the extras as `org.json` reads them: a `JSONObject`
 * for a JSON object, a `JSONArray` for an array, and a `String`, `Boolean` or `Number` for the others.
 */
class MediaContext(val playerId: Long, val uri: String, val tag: String? = null, val extras: Any? = null) {
	// The URI of a stream can hold a token, and so can the app's extras.
	override fun toString() = "MediaContext(playerId=$playerId, uri=[redacted], tag=$tag, extras=${extras?.let { "[redacted]" }})"
}
