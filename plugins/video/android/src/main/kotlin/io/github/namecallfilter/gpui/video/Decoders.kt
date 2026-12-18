package io.github.namecallfilter.gpui.video

import android.media.MediaCodecList
import org.json.JSONArray
import org.json.JSONObject

/** The phone's decoders of the media type [mime], as the crate's `Decoder`s read them. */
internal fun decoders(mime: String): JSONArray {
	val decoders = MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { codec ->
		// A codec is also listed by each of its old names, as an alias.
		!codec.isEncoder && !codec.isAlias && codec.supportedTypes.any { it.equals(mime, ignoreCase = true) }
	}
	return JSONArray(decoders.map { JSONObject().put("name", it.name).put("hardware_accelerated", it.isHardwareAccelerated) })
}
