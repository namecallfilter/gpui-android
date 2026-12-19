package io.github.namecallfilter.gpui.video

/**
 * What a player loads, as the hooks of [VideoPlugin] are told of it. [playerId] is what the crate's `Player::id` gives, and
 * the others are the crate's `Media::mime_type`, `Media::headers`, `Media::tag` and `Media::extras`, the extras as
 * `org.json` reads them: a `JSONObject` for a JSON object, a `JSONArray` for an array, and a `String`, `Boolean` or
 * `Number` for the others.
 */
class MediaContext(
	val playerId: Long,
	val uri: String,
	val tag: String? = null,
	val extras: Any? = null,
	val mimeType: String? = null,
	val headers: Map<String, String> = emptyMap(),
) {
	// The URI of a stream can hold a token, and so can the values of its headers and the app's extras.
	override fun toString() =
		"MediaContext(playerId=$playerId, uri=[redacted], tag=$tag, extras=${extras?.let { "[redacted]" }}, mimeType=$mimeType, " +
			"headers=${headers.mapValues { "[redacted]" }})"
}
