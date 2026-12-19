package io.github.namecallfilter.gpui.webview

import android.os.Looper
import android.webkit.WebChromeClient
import android.webkit.WebResourceResponse
import android.webkit.WebStorage
import android.webkit.WebView
import java.io.ByteArrayInputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.launch
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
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

	@Test
	fun theHooksAreGivenEachWebViewThatThePluginMakesBeforeItLoadsAndAPageIsFoundByItsIdWhileItIsOpen() {
		val context = RuntimeEnvironment.getApplication()
		val host = CoroutineScope(Dispatchers.Main)
		val arguments = JSONObject(
			"""{"page":7,"url":"https://example.com/","user_agent":null,"dom_storage":true,"block_urls":[],"observe_requests":[],"theme":"system","background_color":null,"headless":false,"tag":"login","extras":{"account":3}}""",
		)
		val chrome = WebChromeClient()
		val created = ArrayList<Created>()
		WebViewPlugin.webChromeClientFactory = { _, _ -> chrome }
		WebViewPlugin.onCreateWebView = { web, page ->
			created += Created(web, page, shadowOf(web).webChromeClient, shadowOf(web).lastLoadedUrl)
		}

		val events = host.launch { WebViewPlugin().events(context, arguments).collect() }
		idle()
		val web = checkNotNull(WebViewPlugin.webView(7))
		val (madeWeb, page, madeChrome, loaded) = created.single()
		assertSame(web, madeWeb)
		assertEquals(7L, page?.id)
		assertEquals("login", page?.tag)
		assertEquals(3, (page?.extras as JSONObject).getInt("account"))
		assertSame(chrome, madeChrome)
		assertNull(loaded)
		assertEquals("https://example.com/", shadowOf(web).lastLoadedUrl)

		val answer = WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(byteArrayOf()))
		val asked = ArrayList<WebPageInfo?>()
		WebViewPlugin.onInterceptRequest = { _, info, _ -> answer.also { asked += info } }
		val element = WebElementView(context).apply { show("https://example.com/element") }
		val elementWeb = element.getChildAt(0) as WebView
		assertEquals(Created(elementWeb, null, chrome, null), created.last())
		val api = request("https://example.com/api/user")
		assertSame(answer, shadowOf(elementWeb).webViewClient.shouldInterceptRequest(elementWeb, api))
		assertEquals(listOf(null), asked)

		events.cancel()
		idle()
		assertNull(WebViewPlugin.webView(7))
		host.cancel()
	}

	@After
	fun forgetTheHooks() {
		WebViewPlugin.onCreateWebView = null
		WebViewPlugin.onInterceptRequest = null
		WebViewPlugin.webChromeClientFactory = null
	}

	/** What [WebViewPlugin.onCreateWebView] was given, and what the WebView had then. */
	private data class Created(val web: WebView, val page: WebPageInfo?, val chrome: WebChromeClient?, val loaded: String?)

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
