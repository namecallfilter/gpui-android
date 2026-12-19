package io.github.namecallfilter.gpui.examples

import android.os.Build
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PaletteTest {
	@Test
	fun eachSwatchIsTheSystemColorOfItsShade() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
				texts(scenario) { texts -> texts.any { it.text == "No system palette" } }
				return
			}
			// The palette that the other test puts back can come while this one runs.
			awaitPalette(scenario) { true }
		}
	}

	@Test
	fun aViewAttachedAgainGivesTheAppTheSystemPalette() {
		assumeTrue("Android has a system palette from Android 12 on", Build.VERSION.SDK_INT >= Build.VERSION_CODES.S)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitPalette(scenario) { true }
			scenario.onActivity { activity ->
				reattach(activity)
			}
			awaitPalette(scenario) { true }
		}
	}

	// Updates theme_customization_overlay_packages (recreating the Activity); ignores slow SystemUI restoration (>30 s on busy emulators).
	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test(timeout = 300_000)
	fun aNewSystemPaletteReachesTheApp() {
		assumeTrue("Android has a system palette from Android 12 on", Build.VERSION.SDK_INT >= Build.VERSION_CODES.S)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { it.size == palettes().size }
			val before = onActivity(scenario) { system(it) }
			val original = shell("settings get secure $THEME").trim()
			val seed = if (original.contains("FF0000", ignoreCase = true)) "0000FF" else "FF0000"
			try {
				shell("settings put secure $THEME {\"android.theme.customization.system_palette\":\"$seed\",\"android.theme.customization.theme_style\":\"TONAL_SPOT\"}")
				awaitPalette(scenario) { it != before }
			} finally {
				shell(if (original == "null") "settings delete secure $THEME" else "settings put secure $THEME $original")
			}
			// Gives SystemUI time to put the palette back, which creates the Activity of whatever runs then
			// again.
			val deadline = SystemClock.uptimeMillis() + 120_000
			while (onActivity(scenario) { system(it) } != before && SystemClock.uptimeMillis() < deadline) {
				SystemClock.sleep(50)
			}
		}
	}

	private fun awaitPalette(scenario: ActivityScenario<GpuiActivity>, expected: (List<Int>) -> Boolean) {
		// SystemUI makes the new palette's overlays before Android creates the Activity again, which a busy
		// emulator has taken more than half a minute over.
		val deadline = SystemClock.uptimeMillis() + 120_000
		while (true) {
			val (system, shown) = onActivity(scenario) { system(it) to shown(it) }
			if (expected(system) && shown == system) return
			check(SystemClock.uptimeMillis() < deadline) { "the app shows $shown where the system has $system" }
			SystemClock.sleep(50)
		}
	}

	private fun system(activity: GpuiActivity): List<Int> = palettes().flatMap { palette ->
		SHADES.map { shade ->
			activity.getColor(activity.resources.getIdentifier("system_${palette}_$shade", "color", "android"))
		}
	}

	private fun shown(activity: GpuiActivity): List<Int>? = palettes().flatMap { palette ->
		if (textNodeOrNull(activity, palette)?.isLaidOut != true) return null
		SHADES.indices.map { Drawn(neighborNode(activity, palette, it - SHADES.size)).at(8, 8) }
	}

	private fun palettes(): List<String> =
		listOf("accent1", "accent2", "accent3", "neutral1", "neutral2") +
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) listOf("error") else emptyList()

	private companion object {
		val SHADES = listOf(0, 10, 50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 1000)

		const val THEME = "theme_customization_overlay_packages"
	}
}
