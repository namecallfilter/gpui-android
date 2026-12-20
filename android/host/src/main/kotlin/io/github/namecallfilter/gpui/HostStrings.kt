package io.github.namecallfilter.gpui

import android.content.res.Resources
import java.nio.ByteBuffer
import java.nio.ByteOrder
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

// Main-thread cache of packed locale strings (locales, keyed hostStrings, calendarNames) with background prewarming.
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
		val hostStrings = ArrayList<String>(2 * HOST_STRINGS.size)
		for ((key, id) in HOST_STRINGS) {
			hostStrings.add(key)
			hostStrings.add(resources.getString(id))
		}
		val count = ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(HOST_STRINGS.size).array()
		return packStrings(listOf(locales)) + count + packStrings(hostStrings) + packStrings(calendarNames(locale))
	}
}

// Keyed by the names of Rust HostStrings' fields, which are the resources' names without `gpui_`.
private val HOST_STRINGS = arrayOf(
	"bottom_sheet" to R.string.gpui_bottom_sheet,
	"drag_handle" to R.string.gpui_drag_handle,
	"dialog" to R.string.gpui_dialog,
	"alert" to R.string.gpui_alert,
	"dismiss" to R.string.gpui_dismiss,
	"navigation_rail" to R.string.gpui_navigation_rail,
	"navigation_menu" to R.string.gpui_navigation_menu,
	"tooltip" to R.string.gpui_tooltip,
	"show_tooltip" to R.string.gpui_show_tooltip,
	"range_start" to R.string.gpui_range_start,
	"range_end" to R.string.gpui_range_end,
	"side_sheet" to R.string.gpui_side_sheet,
	"menu_expanded" to R.string.gpui_menu_expanded,
	"menu_collapsed" to R.string.gpui_menu_collapsed,
	"toggle_dropdown_menu" to R.string.gpui_toggle_dropdown_menu,
	"search" to R.string.gpui_search,
	"suggestions_available" to R.string.gpui_suggestions_available,
	"date_picker_title" to R.string.gpui_date_picker_title,
	"date_picker_headline" to R.string.gpui_date_picker_headline,
	"date_picker_switch_to_year_selection" to R.string.gpui_date_picker_switch_to_year_selection,
	"date_picker_switch_to_day_selection" to R.string.gpui_date_picker_switch_to_day_selection,
	"date_picker_switch_to_next_month" to R.string.gpui_date_picker_switch_to_next_month,
	"date_picker_switch_to_previous_month" to R.string.gpui_date_picker_switch_to_previous_month,
	"date_picker_navigate_to_year_description" to R.string.gpui_date_picker_navigate_to_year_description,
	"date_picker_headline_description" to R.string.gpui_date_picker_headline_description,
	"date_picker_no_selection_description" to R.string.gpui_date_picker_no_selection_description,
	"date_picker_today_description" to R.string.gpui_date_picker_today_description,
	"date_picker_year_picker_pane_title" to R.string.gpui_date_picker_year_picker_pane_title,
	"date_input_title" to R.string.gpui_date_input_title,
	"date_input_headline" to R.string.gpui_date_input_headline,
	"date_input_label" to R.string.gpui_date_input_label,
	"date_input_headline_description" to R.string.gpui_date_input_headline_description,
	"date_input_no_input_description" to R.string.gpui_date_input_no_input_description,
	"date_input_invalid_not_allowed" to R.string.gpui_date_input_invalid_not_allowed,
	"date_input_invalid_for_pattern" to R.string.gpui_date_input_invalid_for_pattern,
	"date_input_invalid_year_range" to R.string.gpui_date_input_invalid_year_range,
	"date_picker_switch_to_calendar_mode" to R.string.gpui_date_picker_switch_to_calendar_mode,
	"date_picker_switch_to_input_mode" to R.string.gpui_date_picker_switch_to_input_mode,
	"am" to R.string.gpui_am,
	"pm" to R.string.gpui_pm,
	"select_am_or_pm" to R.string.gpui_select_am_or_pm,
	"select_hour" to R.string.gpui_select_hour,
	"select_minutes" to R.string.gpui_select_minutes,
	"hour_suffix" to R.string.gpui_hour_suffix,
	"hour_24h_suffix" to R.string.gpui_hour_24h_suffix,
	"minute_suffix" to R.string.gpui_minute_suffix,
	"hour" to R.string.gpui_hour,
	"minute" to R.string.gpui_minute,
	"hour_text_field" to R.string.gpui_hour_text_field,
	"minute_text_field" to R.string.gpui_minute_text_field,
	"hour_error" to R.string.gpui_hour_error,
	"hour_error_24h" to R.string.gpui_hour_error_24h,
	"minute_error" to R.string.gpui_minute_error,
)
