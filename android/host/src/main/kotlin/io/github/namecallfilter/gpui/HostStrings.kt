package io.github.namecallfilter.gpui

import android.content.res.Resources
import java.util.Locale
import java.util.concurrent.ExecutionException
import java.util.concurrent.FutureTask

// Encodes strings as little-endian u32 UTF-8 byte lengths followed by UTF-8 bytes; matches Rust PackedLocaleStrings.
internal fun packStrings(strings: List<String>): ByteArray {
	val encoded = Array(strings.size) { strings[it].toByteArray(Charsets.UTF_8) }
	var total = 0
	for (bytes in encoded) total += 4 + bytes.size
	val packed = ByteArray(total)
	var offset = 0
	for (bytes in encoded) {
		val len = bytes.size
		packed[offset] = len.toByte()
		packed[offset + 1] = (len ushr 8).toByte()
		packed[offset + 2] = (len ushr 16).toByte()
		packed[offset + 3] = (len ushr 24).toByte()
		bytes.copyInto(packed, offset + 4)
		offset += 4 + len
	}
	return packed
}

// Main-thread cache of packed locale strings (locales + hostStrings + calendarNames) with background prewarming.
internal object LocaleStrings {
	private var cachedLocales: String? = null
	private var cached: ByteArray? = null
	private var pending: FutureTask<ByteArray>? = null

	fun preparePrewarm(resources: Resources): FutureTask<ByteArray>? {
		val config = resources.configuration
		val locales = config.locales.toLanguageTags()
		if (cachedLocales == locales) return null
		val locale = config.locales[0]
		cachedLocales = locales
		cached = null
		return FutureTask { pack(resources, locales, locale) }.also { pending = it }
	}

	fun get(resources: Resources, locales: String, locale: Locale): ByteArray {
		if (cachedLocales == locales) {
			cached?.let { return it }
			pending?.let { task ->
				task.run()
				val packed = try {
					task.get()
				} catch (e: ExecutionException) {
					throw e.cause ?: e
				}
				cached = packed
				pending = null
				return packed
			}
		}
		val packed = pack(resources, locales, locale)
		cachedLocales = locales
		cached = packed
		pending = null
		return packed
	}

	private fun pack(resources: Resources, locales: String, locale: Locale): ByteArray {
		val all = ArrayList<String>(1 + HOST_STRINGS.size + 62)
		all.add(locales)
		for (id in HOST_STRINGS) all.add(resources.getString(id))
		all.addAll(calendarNames(locale))
		return packStrings(all)
	}
}

private val HOST_STRINGS = intArrayOf(
	R.string.gpui_bottom_sheet,
	R.string.gpui_drag_handle,
	R.string.gpui_dialog,
	R.string.gpui_alert,
	R.string.gpui_dismiss,
	R.string.gpui_navigation_rail,
	R.string.gpui_navigation_menu,
	R.string.gpui_tooltip,
	R.string.gpui_show_tooltip,
	R.string.gpui_range_start,
	R.string.gpui_range_end,
	R.string.gpui_side_sheet,
	R.string.gpui_menu_expanded,
	R.string.gpui_menu_collapsed,
	R.string.gpui_toggle_dropdown_menu,
	R.string.gpui_search,
	R.string.gpui_suggestions_available,
	R.string.gpui_date_picker_title,
	R.string.gpui_date_picker_headline,
	R.string.gpui_date_picker_switch_to_year_selection,
	R.string.gpui_date_picker_switch_to_day_selection,
	R.string.gpui_date_picker_switch_to_next_month,
	R.string.gpui_date_picker_switch_to_previous_month,
	R.string.gpui_date_picker_navigate_to_year_description,
	R.string.gpui_date_picker_headline_description,
	R.string.gpui_date_picker_no_selection_description,
	R.string.gpui_date_picker_today_description,
	R.string.gpui_date_picker_year_picker_pane_title,
	R.string.gpui_date_input_title,
	R.string.gpui_date_input_headline,
	R.string.gpui_date_input_label,
	R.string.gpui_date_input_headline_description,
	R.string.gpui_date_input_no_input_description,
	R.string.gpui_date_input_invalid_not_allowed,
	R.string.gpui_date_input_invalid_for_pattern,
	R.string.gpui_date_input_invalid_year_range,
	R.string.gpui_date_picker_switch_to_calendar_mode,
	R.string.gpui_date_picker_switch_to_input_mode,
	R.string.gpui_am,
	R.string.gpui_pm,
	R.string.gpui_select_am_or_pm,
	R.string.gpui_select_hour,
	R.string.gpui_select_minutes,
	R.string.gpui_hour_suffix,
	R.string.gpui_hour_24h_suffix,
	R.string.gpui_minute_suffix,
	R.string.gpui_hour,
	R.string.gpui_minute,
	R.string.gpui_hour_text_field,
	R.string.gpui_minute_text_field,
	R.string.gpui_hour_error,
	R.string.gpui_hour_error_24h,
	R.string.gpui_minute_error,
)
