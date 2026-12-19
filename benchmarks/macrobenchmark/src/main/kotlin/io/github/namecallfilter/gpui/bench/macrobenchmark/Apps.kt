package io.github.namecallfilter.gpui.bench.macrobenchmark

import android.content.Intent
import android.net.Uri
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector

// sections: per-frame work slices summed across each journey.
enum class App(val packageName: String, val sections: List<String>) {
	Gpui(
		"io.github.namecallfilter.gpui.bench.gpui",
		sections = listOf("gpui:render", "gpui:apply"),
	),
	Compose(
		"io.github.namecallfilter.gpui.bench.compose",
		sections = listOf("Recomposer:recompose"),
	),
}

enum class Screen(private val link: String?, val drawn: BySelector) {
	Hello(null, By.res("count")),
	News("bench://news", By.desc("Save for later")),
	Chat("bench://chat", By.res("thread")),
	;

	fun intent(packageName: String): Intent? =
		link?.let { Intent(Intent.ACTION_VIEW, Uri.parse(it)).setPackage(packageName) }
}
