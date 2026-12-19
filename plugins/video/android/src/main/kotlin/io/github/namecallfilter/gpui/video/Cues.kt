package io.github.namecallfilter.gpui.video

import androidx.media3.common.text.Cue
import androidx.media3.common.text.CueGroup
import org.json.JSONArray
import org.json.JSONObject

/** The subtitles of [group] that are text, as the crate's `Cue`s read them. */
internal fun cues(group: CueGroup): JSONArray {
	val cues = JSONArray()
	for (cue in group.cues) {
		val text = cue.text ?: continue
		cues.put(
			JSONObject()
				.put("text", text.toString())
				.put("line", cue.line.takeIf { cue.lineType == Cue.LINE_TYPE_FRACTION && it != Cue.DIMEN_UNSET }?.toDouble())
				.put("position", cue.position.takeIf { it != Cue.DIMEN_UNSET }?.toDouble()),
		)
	}
	return cues
}
