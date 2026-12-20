package io.github.namecallfilter.gpui

import android.content.res.Resources
import android.os.Build

// Matches Rust SystemPalette::from_argb's order: accent1..3, neutral1..2 (API 31+), plus error (API 35+).
internal fun systemPalette(resources: Resources): IntArray? {
	val ids = when {
		Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM -> TONAL_PALETTES + ERROR_PALETTE
		Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> TONAL_PALETTES
		else -> return null
	}
	return IntArray(ids.size) { resources.getColor(ids[it], null) }
}

private val TONAL_PALETTES = intArrayOf(
	android.R.color.system_accent1_0,
	android.R.color.system_accent1_10,
	android.R.color.system_accent1_50,
	android.R.color.system_accent1_100,
	android.R.color.system_accent1_200,
	android.R.color.system_accent1_300,
	android.R.color.system_accent1_400,
	android.R.color.system_accent1_500,
	android.R.color.system_accent1_600,
	android.R.color.system_accent1_700,
	android.R.color.system_accent1_800,
	android.R.color.system_accent1_900,
	android.R.color.system_accent1_1000,
	android.R.color.system_accent2_0,
	android.R.color.system_accent2_10,
	android.R.color.system_accent2_50,
	android.R.color.system_accent2_100,
	android.R.color.system_accent2_200,
	android.R.color.system_accent2_300,
	android.R.color.system_accent2_400,
	android.R.color.system_accent2_500,
	android.R.color.system_accent2_600,
	android.R.color.system_accent2_700,
	android.R.color.system_accent2_800,
	android.R.color.system_accent2_900,
	android.R.color.system_accent2_1000,
	android.R.color.system_accent3_0,
	android.R.color.system_accent3_10,
	android.R.color.system_accent3_50,
	android.R.color.system_accent3_100,
	android.R.color.system_accent3_200,
	android.R.color.system_accent3_300,
	android.R.color.system_accent3_400,
	android.R.color.system_accent3_500,
	android.R.color.system_accent3_600,
	android.R.color.system_accent3_700,
	android.R.color.system_accent3_800,
	android.R.color.system_accent3_900,
	android.R.color.system_accent3_1000,
	android.R.color.system_neutral1_0,
	android.R.color.system_neutral1_10,
	android.R.color.system_neutral1_50,
	android.R.color.system_neutral1_100,
	android.R.color.system_neutral1_200,
	android.R.color.system_neutral1_300,
	android.R.color.system_neutral1_400,
	android.R.color.system_neutral1_500,
	android.R.color.system_neutral1_600,
	android.R.color.system_neutral1_700,
	android.R.color.system_neutral1_800,
	android.R.color.system_neutral1_900,
	android.R.color.system_neutral1_1000,
	android.R.color.system_neutral2_0,
	android.R.color.system_neutral2_10,
	android.R.color.system_neutral2_50,
	android.R.color.system_neutral2_100,
	android.R.color.system_neutral2_200,
	android.R.color.system_neutral2_300,
	android.R.color.system_neutral2_400,
	android.R.color.system_neutral2_500,
	android.R.color.system_neutral2_600,
	android.R.color.system_neutral2_700,
	android.R.color.system_neutral2_800,
	android.R.color.system_neutral2_900,
	android.R.color.system_neutral2_1000,
)

private val ERROR_PALETTE = intArrayOf(
	android.R.color.system_error_0,
	android.R.color.system_error_10,
	android.R.color.system_error_50,
	android.R.color.system_error_100,
	android.R.color.system_error_200,
	android.R.color.system_error_300,
	android.R.color.system_error_400,
	android.R.color.system_error_500,
	android.R.color.system_error_600,
	android.R.color.system_error_700,
	android.R.color.system_error_800,
	android.R.color.system_error_900,
	android.R.color.system_error_1000,
)
