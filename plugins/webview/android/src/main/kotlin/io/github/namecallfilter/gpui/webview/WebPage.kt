package io.github.namecallfilter.gpui.webview

import android.app.Presentation
import android.content.ComponentCallbacks
import android.content.Context
import android.content.MutableContextWrapper
import android.content.res.Configuration
import android.content.res.Configuration.UI_MODE_NIGHT_MASK
import android.content.res.Configuration.UI_MODE_NIGHT_YES
import android.content.res.Resources
import android.graphics.Bitmap
import android.graphics.PixelFormat
import android.hardware.display.DisplayManager
import android.media.ImageReader
import android.os.Build
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
import android.view.WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import io.github.namecallfilter.gpui.NativeViewFactory
import kotlin.math.roundToInt
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.SendChannel
import kotlinx.coroutines.joinAll
import org.json.JSONArray
import org.json.JSONObject

/**
 * A page of the Rust crate's `WebPage::open`. Its WebView outlives the views that show it, so its context is that of the
 * Activity that shows it only while one does.
 *
 * Chromium gives a WebView the autofill of the Activity that it is made in, which it keeps until the WebView is destroyed,
 * and none if it is made in no Activity, so the WebView is made in [opener], the Activity that shows the app if one does.
 */
internal class WebPage(
	opener: Context,
	arguments: JSONObject,
	events: SendChannel<JSONObject>,
	val stream: Job,
) {
	private val application = opener.applicationContext
	private val context = PageContext(opener)
	private val evaluations = SupervisorJob()
	private val headless = if (arguments.isNull("headless")) null else arguments.getJSONObject("headless")
	private val info = WebPageInfo(
		id = arguments.getLong("page"),
		tag = if (arguments.isNull("tag")) null else arguments.getString("tag"),
		extras = if (arguments.isNull("extras")) null else arguments.get("extras"),
	)
	private var offscreen: Offscreen? = null
	private val systemTheme = object : ComponentCallbacks {
		override fun onConfigurationChanged(newConfig: Configuration) = showTheme()

		@Deprecated("onTrimMemory has taken its place since Android 4.")
		override fun onLowMemory() = Unit
	}
	private val scriptOrigins = strings(arguments.getJSONArray("script_origins")).toSet()

	/** The `gpui` object of the main-frame document that last posted a message. */
	private var replies: JavaScriptReplyProxy? = null

	init {
		if (scriptOrigins.isNotEmpty()) {
			check(
				WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT) &&
					WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER),
			) { "the WebView cannot run scripts as a document starts or take its messages" }
		}
	}

	val web = WebView(context).apply {
		importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_YES
		isFocusable = true
		isFocusableInTouchMode = true
		webViewClient = Client(arguments, events, info)
		settings.javaScriptEnabled = true
		webChromeClient = PageChromeClient.of(
			events,
			arguments.getBoolean("console_messages"),
			WebViewPlugin.webChromeClientFactory?.invoke(this, info),
		)
		if (scriptOrigins.isNotEmpty()) {
			for (script in strings(arguments.getJSONArray("init_scripts"))) {
				WebViewCompat.addDocumentStartJavaScript(this, script, scriptOrigins)
			}
			WebViewCompat.addWebMessageListener(this, "gpui", scriptOrigins) { _, message, origin, mainFrame, reply ->
				if (message.type != WebMessageCompat.TYPE_STRING) return@addWebMessageListener
				if (mainFrame) replies = reply
				events.trySend(
					JSONObject()
						.put("event", "message")
						.put("data", message.data)
						.put("origin", origin.toString())
						.put("main_frame", mainFrame),
				)
			}
		}
	}

	init {
		context.baseContext = application
		configure(arguments)
		application.registerComponentCallbacks(systemTheme)
		WebViewPlugin.onCreateWebView?.invoke(web, info)
		web.loadUrl(arguments.getString("url"))
	}

	/** Changes the settings that [config], a `WebPageConfig` of the Rust crate or the options that opened the page, gives. */
	fun configure(config: JSONObject) {
		val settings = web.settings
		if (!config.isNull("theme")) setTheme(config.getString("theme"))
		if (!config.isNull("background_color")) web.setBackgroundColor(color(config.getString("background_color")))
		if (!config.isNull("user_agent")) settings.userAgentString = config.getString("user_agent")
		if (!config.isNull("dom_storage")) settings.domStorageEnabled = config.getBoolean("dom_storage")
		if (!config.isNull("text_zoom")) settings.textZoom = config.getInt("text_zoom")
		if (!config.isNull("audio_muted")) {
			check(WebViewFeature.isFeatureSupported(WebViewFeature.MUTE_AUDIO)) { "the WebView cannot mute a page" }
			WebViewCompat.setAudioMuted(web, config.getBoolean("audio_muted"))
		}
		if (!config.isNull("media_playback_requires_gesture")) {
			settings.mediaPlaybackRequiresUserGesture = config.getBoolean("media_playback_requires_gesture")
		}
		if (!config.isNull("third_party_cookies")) {
			CookieManager.getInstance().setAcceptThirdPartyCookies(web, config.getBoolean("third_party_cookies"))
		}
	}

	private fun setTheme(theme: String) {
		context.dark = when (theme) {
			"light" -> false
			"dark" -> true
			else -> null
		}
		showTheme()
	}

	/** Loads the `LoadRequest` of the Rust crate that [request] is. */
	fun load(request: JSONObject) {
		if (request.getString("kind") == "url") {
			val headers = request.getJSONArray("headers")
			val named = (0 until headers.length()).associate { headers.getJSONArray(it).run { getString(0) to getString(1) } }
			web.loadUrl(request.getString("url"), named)
		} else {
			web.loadDataWithBaseURL(
				if (request.isNull("base_url")) null else request.getString("base_url"),
				request.getString("html"),
				if (request.isNull("mime_type")) "text/html" else request.getString("mime_type"),
				"utf-8",
				null,
			)
		}
	}

	fun postMessage(message: String) =
		checkNotNull(replies) { "no document of the page's main frame has posted a message" }.postMessage(message)

	// From Android 13, for an app that targets it, Chromium gives the page the theme of its context, which it reads again
	// as a setting of the page changes, as algorithmic darkening does with the theme. Before, it gives it that of
	// `forceDark`.
	private fun showTheme() {
		val dark = context.isDark
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) web.settings.isAlgorithmicDarkeningAllowed = dark
		@Suppress("DEPRECATION")
		web.settings.forceDark = if (dark) WebSettings.FORCE_DARK_ON else WebSettings.FORCE_DARK_OFF
	}

	/** Runs [script] and returns the JSON of its value, or throws once the page is closed, as the WebView then never answers. */
	suspend fun evaluate(script: String): String {
		val value = CompletableDeferred<String>(evaluations)
		web.evaluateJavascript(script) { value.complete(it) }
		return value.await()
	}

	fun showIn(view: ViewGroup?) = put(view ?: offscreen(), view?.context ?: application)

	private fun offscreen(): ViewGroup? {
		val headless = headless ?: return null
		return (offscreen ?: Offscreen(application, headless.optJSONObject("size")).also { offscreen = it }).view
	}

	private fun put(parent: ViewGroup?, base: Context) {
		val before = web.parent as ViewGroup?
		if (before === parent) return
		before?.removeView(web)
		context.baseContext = base
		parent?.addView(web)
	}

	fun close() {
		application.unregisterComponentCallbacks(systemTheme)
		evaluations.cancel(CancellationException("the web page was closed"))
		web.stopLoading()
		put(null, application)
		offscreen?.close()
		web.loadUrl("about:blank")
		web.destroy()
	}

	private class Client(
		arguments: JSONObject,
		private val events: SendChannel<JSONObject>,
		private val info: WebPageInfo,
	) : WebViewClient() {
		private val blocked = UrlRule.list(arguments.getJSONArray("block_urls"))
		private val observed = UrlRule.list(arguments.getJSONArray("observe_requests"))

		override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
			val url = request.url.toString()
			if (blocked.any { it.matches(url) }) {
				tell("navigation_blocked", url) { put("main_frame", request.isForMainFrame) }
				return true
			}
			if (request.isForMainFrame) tell("navigating", url)
			return false
		}

		override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) = tell("started", url)

		override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) =
			tell("visited", url) { put("can_go_back", view.canGoBack()) }

		override fun onPageFinished(view: WebView, url: String) = tell("finished", url)

		override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
			if (!request.isForMainFrame) return
			tell("failed", request.url.toString()) {
				put("code", error.errorCode)
				put("description", error.description.toString())
			}
		}

		override fun onReceivedHttpError(view: WebView, request: WebResourceRequest, response: WebResourceResponse) {
			if (request.isForMainFrame) tell("http_error", request.url.toString()) { put("status", response.statusCode) }
		}

		// Android calls this on threads of its own.
		override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
			val url = request.url.toString()
			if (observed.any { it.matches(url) }) {
				tell("requested", url) {
					put("method", request.method)
					put("headers", JSONObject(request.requestHeaders as Map<*, *>))
				}
			}
			return WebViewPlugin.onInterceptRequest?.invoke(view, info, request)
		}

		// Android ends the app unless this returns true. The end of the events closes the page, whose WebView can show
		// nothing more.
		override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
			events.trySend(JSONObject().put("event", "renderer_gone").put("crashed", detail.didCrash()))
			events.close()
			return true
		}

		private fun tell(event: String, url: String, more: JSONObject.() -> Unit = {}) {
			events.trySend(JSONObject().put("event", event).put("url", url).apply(more))
		}
	}
}

/** The context of a page's WebView, whose theme's `isLightTheme` says whether the page is light or dark. */
private class PageContext(base: Context) : MutableContextWrapper(base) {
	/** Whether the page is dark, or `null` for whether the system is. */
	var dark: Boolean? = null

	val isDark: Boolean
		get() = dark ?: ((applicationContext.resources.configuration.uiMode and UI_MODE_NIGHT_MASK) == UI_MODE_NIGHT_YES)

	override fun getTheme(): Resources.Theme = resources.newTheme().apply {
		setTo(baseContext.theme)
		applyStyle(if (isDark) R.style.GpuiWebPageDark else R.style.GpuiWebPageLight, true)
	}
}

/**
 * The window of a headless page that no view shows: on a display of the app's own, of the Rust crate's `Size<Pixels>`
 * [size] or else as large as the screen, whose frames nobody sees. A WebView in no window has no size, and Chromium hides
 * its documents and gives them no animation frames.
 */
private class Offscreen(context: Context, size: JSONObject?) {
	private val screen = context.resources.displayMetrics
	private val width = size?.let { (it.getDouble("width") * screen.density).roundToInt() } ?: screen.widthPixels
	private val height = size?.let { (it.getDouble("height") * screen.density).roundToInt() } ?: screen.heightPixels
	private val frames = ImageReader.newInstance(width, height, PixelFormat.RGBA_8888, 2)
	private val display = context.getSystemService(DisplayManager::class.java).createVirtualDisplay(
		"gpui-webview-headless", width, height, screen.densityDpi, frames.surface, 0,
	)
	private val presentation = Presentation(context, display.display)
	val view = FrameLayout(presentation.context)

	init {
		// The display draws no more frames once all of the reader's images are taken.
		frames.setOnImageAvailableListener({ it.acquireLatestImage()?.close() }, null)
		presentation.window?.addFlags(FLAG_NOT_FOCUSABLE or FLAG_NOT_TOUCHABLE)
		presentation.setContentView(view)
		presentation.show()
	}

	fun close() {
		presentation.dismiss()
		display.release()
		frames.close()
	}
}

private fun strings(array: JSONArray) = List(array.length(), array::getString)

/** The Android color of one that the Rust crate wrote as `#rrggbbaa`. */
private fun color(rgba: String) = rgba.removePrefix("#").toLong(16).toInt().rotateRight(8)

/** The pages that are open, and the views in windows that show them. Main-thread only. */
internal object WebPages {
	private val open = HashMap<Long, WebPage>()
	private val inWindows = ArrayList<WebPageView>()

	operator fun get(id: Long): WebPage? = open[id]

	fun open(arguments: JSONObject): WebPage {
		val id = arguments.getLong("page")
		return checkNotNull(open[id]) { "web page $id is not open" }
	}

	fun opened(id: Long, page: WebPage) {
		open[id] = page
		place(id)
	}

	fun closed(id: Long) {
		open.remove(id)?.close()
	}

	/** Waits for the pages whose streams are cancelled to close. */
	suspend fun awaitDropped() = open.values.map { it.stream }.filter { it.isCancelled }.joinAll()

	fun attached(view: WebPageView) {
		inWindows += view
		place(view.shows)
	}

	fun detached(view: WebPageView) {
		inWindows -= view
		place(view.shows)
	}

	fun show(view: WebPageView, id: Long) {
		val before = view.shows
		view.shows = id
		place(before)
		place(id)
	}

	// A WebView has one parent: the view that was last attached to a window, of those that show the page.
	private fun place(id: Long) {
		open[id]?.showIn(inWindows.lastOrNull { it.shows == id })
	}
}

internal class WebPageView(context: Context) : FrameLayout(context) {
	var shows = 0L

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		WebPages.attached(this)
	}

	override fun onDetachedFromWindow() {
		WebPages.detached(this)
		super.onDetachedFromWindow()
	}
}

internal object WebPageViews : NativeViewFactory<WebPageView> {
	override fun create(context: Context) = WebPageView(context)

	override fun update(view: WebPageView, arguments: JSONObject) = WebPages.show(view, arguments.getLong("page"))
}
