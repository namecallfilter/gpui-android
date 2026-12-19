package io.github.namecallfilter.gpui.webview

import android.app.Activity
import android.content.Context
import android.content.MutableContextWrapper
import android.graphics.Point
import android.hardware.display.DisplayManager
import android.net.Uri
import android.os.Looper
import android.view.View
import android.webkit.ConsoleMessage
import android.webkit.GeolocationPermissions
import android.webkit.JsPromptResult
import android.webkit.PermissionRequest
import android.webkit.WebChromeClient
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
import kotlin.math.roundToInt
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
import org.robolectric.shadows.ShadowJsPromptResult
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
		page.configure(JSONObject().put("background_color", "#aabbccff"))
		assertEquals(0xffaabbcc.toInt(), shadowOf(page.web).backgroundColor)
		page.configure(JSONObject().put("background_color", "#00000000"))
		assertEquals(0x00000000, shadowOf(page.web).backgroundColor)
		assertEquals(asDark(true), darkness(page))
		page.configure(JSONObject().put("theme", "light"))
		assertEquals(asDark(false), darkness(page))
		page.configure(JSONObject().put("theme", "system"))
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
		val page = WebPage(activity, pageArguments().put("headless", JSONObject()), Channel(), Job())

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

	@Test
	fun aPageChangesTheSettingsThatTheAppGivesAndKeepsTheOthers() {
		val page = WebPage(RuntimeEnvironment.getApplication(), pageArguments().put("user_agent", "app/1"), Channel(), Job())
		val settings = page.web.settings
		val changed = { listOf(settings.userAgentString, settings.domStorageEnabled, settings.textZoom) }
		assertEquals(listOf("app/1", true, 100), changed())

		page.configure(JSONObject().put("text_zoom", 150).put("user_agent", JSONObject.NULL))
		assertEquals(listOf("app/1", true, 150), changed())
		page.configure(
			JSONObject()
				.put("user_agent", "app/2")
				.put("dom_storage", false)
				.put("audio_muted", true)
				.put("media_playback_requires_gesture", false)
				.put("third_party_cookies", true),
		)
		assertEquals(listOf("app/2", false, 150), changed())
		assertEquals(true, Compat.muted[page.web])
		assertFalse(settings.mediaPlaybackRequiresUserGesture)
		page.close()
	}

	@Test
	fun aPageTellsOfItsTitleProgressAndConsoleAndLeavesAllElseToTheAppsClient() {
		val asked = ArrayList<String>()
		WebViewPlugin.webChromeClientFactory = { _, _ ->
			object : WebChromeClient() {
				override fun onReceivedTitle(view: WebView, title: String?) {
					asked += "title $title"
				}

				override fun onPermissionRequest(request: PermissionRequest) {
					asked += "permission ${request.resources.single()}"
				}

				override fun onGeolocationPermissionsShowPrompt(origin: String?, callback: GeolocationPermissions.Callback) {
					asked += "location $origin"
				}

				override fun onShowCustomView(view: View, callback: CustomViewCallback) {
					asked += "full screen"
				}

				override fun onHideCustomView() {
					asked += "windowed"
				}
			}
		}
		val told = { console: Boolean ->
			val events = Channel<JSONObject>(Channel.UNLIMITED)
			val page = WebPage(RuntimeEnvironment.getApplication(), pageArguments().put("console_messages", console), events, Job())
			val chrome = shadowOf(page.web).webChromeClient
			chrome.onReceivedTitle(page.web, "Home")
			chrome.onProgressChanged(page.web, 40)
			chrome.onConsoleMessage(ConsoleMessage("hi", "https://example.com/app.js", 3, ConsoleMessage.MessageLevel.WARNING))
			chrome.onPermissionRequest(Camera())
			chrome.onGeolocationPermissionsShowPrompt("https://example.com") { _, _, _ -> }
			assertTrue(fullScreen(chrome))
			chrome.onShowCustomView(View(page.web.context)) {}
			chrome.onHideCustomView()
			page.close()
			generateSequence { events.tryReceive().getOrNull() }.map { it.fields() }.toList()
		}
		val title = mapOf("event" to "title_changed", "title" to "Home")
		val progress = mapOf("event" to "progress_changed", "progress" to 40)
		val console = mapOf(
			"event" to "console_message", "level" to "warning", "message" to "hi", "source" to "https://example.com/app.js",
			"line" to 3,
		)

		assertEquals(listOf(title, progress), told(false))
		assertEquals(listOf(title, progress, console), told(true))
		val forwarded = listOf("title Home", "permission camera", "location https://example.com", "full screen", "windowed")
		assertEquals(List(2) { forwarded }.flatten(), asked)
	}

	@Test
	fun whatTheAppsClientLeavesAPageAnswersAsAWebViewWithoutAClientDoes() {
		val chromeOf = { app: WebChromeClient? ->
			WebViewPlugin.webChromeClientFactory = { _, _ -> app }
			val page = WebPage(RuntimeEnvironment.getApplication(), pageArguments(), Channel(Channel.UNLIMITED), Job())
			page.close()
			page.web to shadowOf(page.web).webChromeClient
		}
		val (web, chrome) = chromeOf(null)
		val dialogs = listOf<(JsPromptResult) -> Boolean>(
			{ chrome.onJsAlert(web, "https://example.com", "hi", it) },
			{ chrome.onJsConfirm(web, "https://example.com", "ok?", it) },
			{ chrome.onJsPrompt(web, "https://example.com", "name?", "", it) },
			{ chrome.onJsBeforeUnload(web, "https://example.com", "leave?", it) },
		)
		for (dialog in dialogs) {
			val result = ShadowJsPromptResult.newInstance()
			assertTrue(dialog(result))
			assertTrue(shadowOf(result).wasCancelled())
		}

		val showsOnly = object : WebChromeClient() {
			override fun onShowCustomView(view: View, callback: CustomViewCallback) = Unit
		}
		for (app in listOf(null, WebChromeClient(), showsOnly)) {
			val located = ArrayList<String>()
			val (_, made) = chromeOf(app)
			made.onGeolocationPermissionsShowPrompt("https://example.com") { origin, allow, retain ->
				located += "$origin $allow $retain"
			}
			assertEquals(listOf("https://example.com false false"), located)
			assertFalse(fullScreen(made))
		}
	}

	@Test
	fun aHeadlessPageIsAsLargeAsTheAppSays() {
		val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
		val sized = JSONObject().put("size", JSONObject().put("width", 320.0).put("height", 200.5))
		val page = WebPage(activity, pageArguments().put("headless", sized), Channel(), Job())
		val density = activity.resources.displayMetrics.density

		page.showIn(null)
		idle()
		val display = activity.getSystemService(DisplayManager::class.java).displays.last()
		val size = Point()
		@Suppress("DEPRECATION")
		display.getRealSize(size)
		assertEquals(Point((320 * density).roundToInt(), (200.5 * density).roundToInt()), size)
		page.close()
	}

	@After
	fun forget() {
		WebViewPlugin.onInterceptRequest = null
		WebViewPlugin.webChromeClientFactory = null
		Compat.added.clear()
		Compat.listeners.clear()
		Compat.muted.clear()
	}

	private class Camera : PermissionRequest() {
		override fun getOrigin(): Uri = Uri.parse("https://example.com")

		override fun getResources() = arrayOf("camera")

		override fun grant(resources: Array<out String>?) = Unit

		override fun deny() = Unit
	}

	private fun idle() = shadowOf(Looper.getMainLooper()).idle()

	/** Whether a WebView lets its page show a view in full screen, which it does if its client declares both methods. */
	private fun fullScreen(chrome: WebChromeClient) = listOf(
		chrome.javaClass.getMethod("onShowCustomView", View::class.java, WebChromeClient.CustomViewCallback::class.java),
		chrome.javaClass.getMethod("onHideCustomView"),
	).all { it.declaringClass != WebChromeClient::class.java }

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

			val muted = HashMap<WebView, Boolean>()

			@JvmStatic
			@Implementation
			fun setAudioMuted(web: WebView, mute: Boolean) {
				muted[web] = mute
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
	"""{"page":1,"url":"https://example.com/","user_agent":null,"dom_storage":true,"block_urls":[],"observe_requests":[],"theme":"system","background_color":null,"headless":null,"console_messages":false,"tag":null,"extras":null,"init_scripts":[],"script_origins":[]}""",
)
