package io.github.namecallfilter.gpui.webview

import android.app.Activity
import android.content.Context
import android.content.MutableContextWrapper
import android.hardware.display.DisplayManager
import android.net.Uri
import android.os.Looper
import android.view.View
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.webkit.JavaScriptExecutionException
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.ScriptHandler
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import androidx.webkit.WebViewOutcomeReceiver
import java.io.ByteArrayInputStream
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.annotation.RealObject
import org.robolectric.shadows.ShadowWebView

@RunWith(RobolectricTestRunner::class)
@Config(
	shadows = [WebPageTest.MadeIn::class, WebPageTest.Compat::class, WebPageTest.Features::class],
	instrumentedPackages = ["androidx.webkit"],
)
class WebPageTest {
	@Test
	fun aPageIsMadeInTheActivityThatShowsTheAppAndHoldsItOnlyWhileAViewThereShowsIt() {
		val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
		val page = WebPage(activity, pageArguments(), Channel(), Job())
		val context = page.web.context as MutableContextWrapper

		assertSame(activity, MadeIn.base)
		assertEquals(View.IMPORTANT_FOR_AUTOFILL_YES, page.web.importantForAutofill)
		assertTrue(page.web.isFocusable && page.web.isFocusableInTouchMode)
		assertSame(activity.application, context.baseContext)

		page.showIn(FrameLayout(activity))
		assertSame(activity, context.baseContext)
		page.close()
		assertSame(activity.application, context.baseContext)
	}

	@Test
	fun aPageIsAsDarkAsTheAppOrTheSystemSaysAndShowsItsBackgroundBeforeItDrawsADocument() {
		val application = RuntimeEnvironment.getApplication()
		val opened = pageArguments().put("theme", "dark").put("background_color", "#11223344")
		val page = WebPage(application, opened, Channel(), Job())
		val asDark = { dark: Boolean -> Darkness(theme = dark, forced = dark) }

		assertEquals(0x44112233, shadowOf(page.web).backgroundColor)
		page.setBackgroundColor("#aabbccff")
		assertEquals(0xffaabbcc.toInt(), shadowOf(page.web).backgroundColor)
		page.setBackgroundColor("#00000000")
		assertEquals(0x00000000, shadowOf(page.web).backgroundColor)
		assertEquals(asDark(true), darkness(page))
		page.setTheme("light")
		assertEquals(asDark(false), darkness(page))
		page.setTheme("system")
		assertEquals(asDark(false), darkness(page))

		RuntimeEnvironment.setQualifiers("+night")
		application.onConfigurationChanged(application.resources.configuration)
		assertEquals(asDark(true), darkness(page))
		page.close()
	}

	@Test
	fun aHeadlessPageIsInAWindowOfItsOwnWhileNoViewShowsIt() {
		val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
		val displays = activity.getSystemService(DisplayManager::class.java)
		val page = WebPage(activity, pageArguments().put("headless", true), Channel(), Job())

		page.showIn(null)
		idle()
		assertTrue(page.web.isAttachedToWindow)
		assertEquals(2, displays.displays.size)
		assertSame(activity.application, (page.web.context as MutableContextWrapper).baseContext)

		val view = FrameLayout(activity).also(activity::setContentView)
		page.showIn(view)
		assertSame(view, page.web.parent)
		page.showIn(null)
		idle()
		assertTrue(page.web.isAttachedToWindow)
		assertNotSame(view, page.web.parent)

		page.close()
		assertFalse(page.web.isAttachedToWindow)
		assertEquals(1, displays.displays.size)
	}

	@Test
	fun aVisitTellsWhetherThePageCanThenGoBack() {
		val events = Channel<JSONObject>(Channel.UNLIMITED)
		val page = WebPage(RuntimeEnvironment.getApplication(), pageArguments(), events, Job())
		val web = shadowOf(page.web)

		web.setCanGoBack(true)
		web.webViewClient.doUpdateVisitedHistory(page.web, "https://example.com/next", false)

		val visited = events.tryReceive().getOrThrow()
		assertEquals("visited", visited.getString("event"))
		assertTrue(visited.getBoolean("can_go_back"))
	}

	@Test
	fun theAppAnswersARequestAfterThePageToldOfIt() {
		val events = Channel<JSONObject>(Channel.UNLIMITED)
		val observing = pageArguments().put("observe_requests", JSONArray("""[{"prefix":"https://example.com/api/"}]"""))
		val page = WebPage(RuntimeEnvironment.getApplication(), observing, events, Job())
		val answer = WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(byteArrayOf()))
		val asked = ArrayList<Pair<Long?, String>>()
		WebViewPlugin.onInterceptRequest = { _, info, request ->
			asked += info?.id to request.url.toString()
			answer.takeIf { request.url.path == "/api/user" }
		}
		val api = "https://example.com/api/user"
		val logo = "https://example.com/logo.png"

		val client = shadowOf(page.web).webViewClient
		assertSame(answer, client.shouldInterceptRequest(page.web, request(api)))
		assertEquals("requested", events.tryReceive().getOrThrow().getString("event"))
		assertNull(client.shouldInterceptRequest(page.web, request(logo)))
		assertTrue(events.tryReceive().isFailure)
		assertEquals(listOf(1L to api, 1L to logo), asked)
		page.close()
	}

	@Test
	fun aPageLoadsAUrlWithHeadersOrHtmlAsTheDocumentOfABaseUrl() {
		val page = WebPage(RuntimeEnvironment.getApplication(), pageArguments(), Channel(), Job())
		val web = shadowOf(page.web)

		page.load(JSONObject("""{"kind":"url","url":"https://example.com/next","headers":[["Authorization","Bearer 1"]]}"""))
		assertEquals("https://example.com/next", web.lastLoadedUrl)
		assertEquals(mapOf("Authorization" to "Bearer 1"), web.lastAdditionalHttpHeaders)

		page.load(JSONObject("""{"kind":"html","html":"<p>1</p>","base_url":null,"mime_type":null}"""))
		val html = web.lastLoadDataWithBaseURL
		assertEquals(listOf(null, "<p>1</p>", "text/html", "utf-8"), listOf(html.baseUrl, html.data, html.mimeType, html.encoding))
		page.close()
	}

	@Test
	fun aPageRunsItsScriptsAndTradesMessagesWithTheDocumentsOfItsOrigins() {
		val events = Channel<JSONObject>(Channel.UNLIMITED)
		val opened = pageArguments()
			.put("init_scripts", JSONArray().put("window.app = 1"))
			.put("script_origins", JSONArray().put("https://example.com"))
		val page = WebPage(RuntimeEnvironment.getApplication(), opened, events, Job())
		assertEquals(listOf(Compat.Added("window.app = 1", setOf("https://example.com"), loaded = null)), Compat.added)
		val listener = checkNotNull(Compat.listeners["gpui"])
		assertThrows(IllegalStateException::class.java) { page.postMessage("early") }

		val origin = Uri.parse("https://example.com")
		val frame = Replies()
		val main = Replies()
		listener.onPostMessage(page.web, WebMessageCompat("from a frame"), origin, false, frame)
		listener.onPostMessage(page.web, WebMessageCompat("ready"), origin, true, main)
		listener.onPostMessage(page.web, WebMessageCompat(byteArrayOf(1)), origin, true, frame)
		page.postMessage("hi")

		val told = generateSequence { events.tryReceive().getOrNull() }.map { it.fields() }.toList()
		val message = { data: String, mainFrame: Boolean ->
			mapOf("event" to "message", "data" to data, "origin" to "https://example.com", "main_frame" to mainFrame)
		}
		assertEquals(listOf(message("from a frame", false), message("ready", true)), told)
		assertEquals(listOf("hi"), main.posted)
		assertEquals(emptyList<String>(), frame.posted)
		page.close()
	}

	@After
	fun forget() {
		WebViewPlugin.onInterceptRequest = null
		Compat.added.clear()
		Compat.listeners.clear()
	}

	private fun idle() = shadowOf(Looper.getMainLooper()).idle()

	private fun JSONObject.fields() = keys().asSequence().associateWith(::get)

	/** The `gpui` object of a document, which records what the app posts it. */
	private class Replies : JavaScriptReplyProxy() {
		val posted = ArrayList<String>()

		override fun postMessage(message: String) {
			posted += message
		}

		override fun postMessage(arrayBuffer: ByteArray) = throw UnsupportedOperationException()

		override fun executeJavaScript(
			script: String,
			result: WebViewOutcomeReceiver<String, JavaScriptExecutionException>?,
		) = throw UnsupportedOperationException()
	}

	/** Records the scripts and listeners that a page adds to its WebView, which Robolectric's WebView has no provider for. */
	@Implements(WebViewCompat::class)
	class Compat {
		/** A script of a page, and the URL that the WebView had loaded as the page added it. */
		data class Added(val script: String, val origins: Set<String>, val loaded: String?)

		companion object {
			val added = ArrayList<Added>()
			val listeners = HashMap<String, WebViewCompat.WebMessageListener>()

			@JvmStatic
			@Implementation
			fun addDocumentStartJavaScript(web: WebView, script: String, origins: Set<String>): ScriptHandler {
				added += Added(script, origins, shadowOf(web).lastLoadedUrl)
				return ScriptHandler {}
			}

			@JvmStatic
			@Implementation
			fun addWebMessageListener(
				web: WebView,
				name: String,
				origins: Set<String>,
				listener: WebViewCompat.WebMessageListener,
			) {
				listeners[name] = listener
			}
		}
	}

	@Implements(WebViewFeature::class)
	class Features {
		companion object {
			@JvmStatic
			@Implementation
			fun isFeatureSupported(feature: String) = true
		}
	}

	/** Whether the page is dark where Chromium reads it: in its context's theme, and in `forceDark` before Android 13. */
	private data class Darkness(val theme: Boolean, val forced: Boolean)

	private fun darkness(page: WebPage): Darkness {
		val theme = page.web.context.theme.obtainStyledAttributes(intArrayOf(android.R.attr.isLightTheme))
		val light = theme.getBoolean(0, true)
		theme.recycle()
		@Suppress("DEPRECATION")
		return Darkness(theme = !light, forced = page.web.settings.forceDark == WebSettings.FORCE_DARK_ON)
	}

	/** Records the context that a WebView is made in as Chromium would see it. */
	@Implements(WebView::class)
	class MadeIn : ShadowWebView() {
		@RealObject
		private lateinit var web: WebView

		@Implementation
		override fun ensureProviderCreated() {
			base = (web.context as MutableContextWrapper).baseContext
			super.ensureProviderCreated()
		}

		companion object {
			var base: Context? = null
		}
	}
}

/** A request of the page's for [url], as Android gives a WebViewClient. */
internal fun request(url: String) = object : WebResourceRequest {
	override fun getUrl(): Uri = Uri.parse(url)

	override fun isForMainFrame() = false

	override fun isRedirect() = false

	override fun hasGesture() = false

	override fun getMethod() = "GET"

	override fun getRequestHeaders() = emptyMap<String, String>()
}

/** The arguments of the stream that opens page 1, as the Rust crate writes them for its default `WebPageOptions`. */
internal fun pageArguments() = JSONObject(
	"""{"page":1,"url":"https://example.com/","user_agent":null,"dom_storage":true,"block_urls":[],"observe_requests":[],"theme":"system","background_color":null,"headless":false,"tag":null,"extras":null,"init_scripts":[],"script_origins":[]}""",
)
