package io.github.namecallfilter.gpui.webview

import android.os.Looper
import android.webkit.WebStorage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.launch
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.shadows.ShadowWebStorage

@RunWith(RobolectricTestRunner::class)
@Config(shadows = [WebViewPluginTest.Storage::class])
class WebViewPluginTest {
	@Test
	fun aPageThatTheAppDroppedIsDestroyedBeforeACallAfterItClearsBrowsingData() {
		val context = RuntimeEnvironment.getApplication()
		val plugin = WebViewPlugin()
		val host = CoroutineScope(Dispatchers.Main)
		val arguments = JSONObject(
			"""{"page":1,"url":"https://example.com/","user_agent":null,"dom_storage":true,"block_urls":[],"observe_requests":[],"theme":"system","background_color":null,"headless":false}""",
		)
		val events = host.launch { plugin.events(context, arguments).collect() }
		idle()
		val page = shadowOf(WebPages.open(arguments).web)
		val destroyedWhenCleared = ArrayList<Boolean>()
		Storage.deleted = { destroyedWhenCleared += page.wasDestroyCalled() }

		// The host runs the app's dropping of a stream and its next call each in a message of its own.
		host.launch { events.cancel() }
		host.launch { plugin.clearBrowsingData(context) }
		idle()

		assertEquals(listOf(true), destroyedWhenCleared)
		host.cancel()
	}

	private fun idle() = shadowOf(Looper.getMainLooper()).idle()

	@Implements(WebStorage::class)
	class Storage : ShadowWebStorage() {
		@Implementation
		fun deleteAllData() = deleted()

		companion object {
			var deleted = {}
		}
	}
}
