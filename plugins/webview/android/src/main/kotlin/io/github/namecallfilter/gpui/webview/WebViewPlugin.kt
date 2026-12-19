package io.github.namecallfilter.gpui.webview

import android.content.Context
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import io.github.namecallfilter.gpui.GpuiHost
import io.github.namecallfilter.gpui.GpuiPlugin
import io.github.namecallfilter.gpui.GpuiView
import io.github.namecallfilter.gpui.NativeViewFactory
import io.github.namecallfilter.gpui.NoActivityException
import kotlin.coroutines.resume
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.job
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import org.json.JSONObject

/**
 * Registers the factories of the views of the `gpui_android_webview` crate, the stream that opens each of its pages, and
 * its methods.
 *
 * The host logs what a method or a stream throws, so nothing that they throw names a URL, a header, a cookie or a script.
 */
class WebViewPlugin : GpuiPlugin {
	override fun register(context: Context) {
		GpuiView.registerNativeView(PREFIX, WebViews)
		GpuiView.registerNativeView("$PREFIX.page", WebPageViews)
		GpuiHost.registerStream("$PREFIX.events") { events(context, it) }
		GpuiHost.registerMethod("$PREFIX.load") { WebPages.open(it).web.loadUrl(it.getString("url")) }
		GpuiHost.registerMethod("$PREFIX.reload") { WebPages.open(it).web.reload() }
		GpuiHost.registerMethod("$PREFIX.stop") { WebPages.open(it).web.stopLoading() }
		GpuiHost.registerMethod("$PREFIX.go_back") { WebPages.open(it).web.goBack() }
		GpuiHost.registerMethod("$PREFIX.can_go_back") { WebPages.open(it).web.canGoBack() }
		GpuiHost.registerMethod("$PREFIX.set_theme") { WebPages.open(it).setTheme(it.getString("theme")) }
		GpuiHost.registerMethod("$PREFIX.set_background_color") {
			WebPages.open(it).setBackgroundColor(it.getString("color"))
		}
		GpuiHost.registerMethod("$PREFIX.evaluate_javascript") { WebPages.open(it).evaluate(it.getString("script")) }
		GpuiHost.registerMethod("$PREFIX.cookies") { CookieManager.getInstance().getCookie(it.getString("url")) }
		GpuiHost.registerMethod("$PREFIX.set_cookie") { setCookie(it.getString("url"), it.getString("cookie")) }
		GpuiHost.registerMethod("$PREFIX.clear_browsing_data") { clearBrowsingData(context) }
	}

	// The page is open from the message that opens its stream, before any method that the app called after it, and closed
	// even if the app dropped the stream in the turn that it opened it.
	internal fun events(context: Context, arguments: JSONObject): Flow<JSONObject> = flow {
		val id = arguments.getLong("page")
		val events = Channel<JSONObject>(Channel.UNLIMITED)
		val stream = currentCoroutineContext().job
		val page = try {
			GpuiHost.withActivity { WebPage(it, arguments, events, stream) }
		} catch (_: NoActivityException) {
			WebPage(context, arguments, events, stream)
		}
		WebPages.opened(id, page)
		try {
			for (event in events) emit(event)
		} finally {
			WebPages.closed(id)
		}
	}

	private suspend fun setCookie(url: String, cookie: String) {
		val cookies = CookieManager.getInstance()
		val taken = suspendCancellableCoroutine { set -> cookies.setCookie(url, cookie) { set.resume(it) } }
		check(taken) { "the WebView did not take the cookie" }
		save(cookies)
	}

	internal suspend fun clearBrowsingData(context: Context) {
		// The host cancels the stream of a page that the app dropped before it runs a call that the app made after it, but the
		// stream ends, and closes its page, only in a later message.
		WebPages.awaitDropped()
		WebStorage.getInstance().deleteAllData()
		// The cache is the app's, but only a WebView clears it.
		WebView(context).run {
			clearCache(true)
			destroy()
		}
		val cookies = CookieManager.getInstance()
		suspendCancellableCoroutine { removed -> cookies.removeAllCookies { removed.resume(Unit) } }
		save(cookies)
	}

	private suspend fun save(cookies: CookieManager) = withContext(Dispatchers.IO) { cookies.flush() }

	private object WebViews : NativeViewFactory<WebElementView> {
		override fun create(context: Context) = WebElementView(context)

		// The host gives the view its arguments only when they change, which they do only with the URL.
		override fun update(view: WebElementView, arguments: JSONObject) = view.show(arguments.getString("url"))
	}

	private companion object {
		/** The Rust crate's `NATIVE_VIEW`, which the names of all else that the plugin registers start with. */
		const val PREFIX = "io.github.namecallfilter.gpui.webview"
	}
}

/**
 * The view of a `web_view` element. Its WebView can lose its renderer while the view is out of the window, as when the app
 * has dropped the element or a list keeps it in a row out of sight. The view then makes another once it is in a window again.
 */
private class WebElementView(context: Context) : ViewGroup(context) {
	private var url: String? = null

	fun show(url: String) {
		this.url = url
		if (childCount == 0) {
			addView(
				WebView(context).apply {
					// Without a client of its own, a WebView opens the page's links in the browser.
					webViewClient = Client()
					settings.javaScriptEnabled = true
				},
			)
		}
		(getChildAt(0) as WebView).loadUrl(url)
	}

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		if (childCount == 0) url?.let(::show)
	}

	override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
		val web = getChildAt(0) ?: return super.onMeasure(widthMeasureSpec, heightMeasureSpec)
		web.measure(widthMeasureSpec, heightMeasureSpec)
		setMeasuredDimension(web.measuredWidth, web.measuredHeight)
	}

	override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
		getChildAt(0)?.layout(0, 0, right - left, bottom - top)
	}

	private inner class Client : WebViewClient() {
		// Android ends the app unless this returns true, after which the WebView can only be destroyed.
		override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
			if (isAttachedToWindow) return false
			removeView(view)
			view.destroy()
			return true
		}
	}
}
