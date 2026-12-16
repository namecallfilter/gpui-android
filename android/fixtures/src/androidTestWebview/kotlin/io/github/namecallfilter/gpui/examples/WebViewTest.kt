package io.github.namecallfilter.gpui.examples

import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertSame
import org.junit.Test
import org.junit.runner.RunWith

@EmulatorOnly(Needs.VIDEO_AND_WEB)
@RunWith(AndroidJUnit4::class)
class WebViewTest {
	@Test
	fun aButtonLoadsItsPageInTheViewThatShowedTheOneBefore() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val first = awaitPage(scenario, "One")
			scenario.onActivity { click(it, "Page Two") }
			assertSame("the view that showed page One", first, awaitPage(scenario, "Two"))
		}
	}

	private fun awaitPage(scenario: ActivityScenario<GpuiActivity>, title: String): WebView {
		var shown: WebView? = null
		await("the web view to show page $title") {
			shown = onActivity(scenario) { activity ->
				webView(activity.findViewById(android.R.id.content))?.takeIf { it.title == title }
			}
			shown != null
		}
		return checkNotNull(shown)
	}

	private fun webView(view: View): WebView? = when (view) {
		is WebView -> view
		is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { webView(view.getChildAt(it)) }
		else -> null
	}
}
