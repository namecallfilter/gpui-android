package io.github.namecallfilter.gpui.webview

import android.graphics.Bitmap
import android.net.Uri
import android.os.Message
import android.view.View
import android.webkit.ConsoleMessage
import android.webkit.GeolocationPermissions
import android.webkit.JsPromptResult
import android.webkit.JsResult
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import kotlinx.coroutines.channels.SendChannel
import org.json.JSONObject

/**
 * The WebChromeClient of a page, which tells the app of the page's title, its progress and, if [consoleMessages], what its
 * scripts write to their console. All that it is asked it leaves to [app], the client of `WebViewPlugin.webChromeClientFactory`,
 * and answers as a WebView without a client of its own does where the app gave none: a file chooser, a permission, a view in
 * full screen, a JavaScript dialog and the rest.
 */
internal open class PageChromeClient private constructor(
	private val events: SendChannel<JSONObject>,
	private val consoleMessages: Boolean,
	protected val app: WebChromeClient,
) : WebChromeClient() {
	override fun onReceivedTitle(view: WebView, title: String?) {
		tell("title_changed") { put("title", title.orEmpty()) }
		app.onReceivedTitle(view, title)
	}

	override fun onProgressChanged(view: WebView, newProgress: Int) {
		tell("progress_changed") { put("progress", newProgress) }
		app.onProgressChanged(view, newProgress)
	}

	override fun onConsoleMessage(message: ConsoleMessage): Boolean {
		if (consoleMessages) {
			tell("console_message") {
				put("level", message.messageLevel().name.lowercase())
				put("message", message.message())
				put("source", message.sourceId())
				put("line", message.lineNumber())
			}
		}
		return app.onConsoleMessage(message)
	}

	override fun onReceivedIcon(view: WebView, icon: Bitmap?) = app.onReceivedIcon(view, icon)

	override fun onReceivedTouchIconUrl(view: WebView, url: String?, precomposed: Boolean) =
		app.onReceivedTouchIconUrl(view, url, precomposed)

	override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message) =
		app.onCreateWindow(view, isDialog, isUserGesture, resultMsg)

	override fun onRequestFocus(view: WebView) = app.onRequestFocus(view)

	override fun onCloseWindow(window: WebView) = app.onCloseWindow(window)

	override fun onJsAlert(view: WebView, url: String?, message: String?, result: JsResult) =
		app.onJsAlert(view, url, message, result)

	override fun onJsConfirm(view: WebView, url: String?, message: String?, result: JsResult) =
		app.onJsConfirm(view, url, message, result)

	override fun onJsPrompt(view: WebView, url: String?, message: String?, defaultValue: String?, result: JsPromptResult) =
		app.onJsPrompt(view, url, message, defaultValue, result)

	override fun onJsBeforeUnload(view: WebView, url: String?, message: String?, result: JsResult) =
		app.onJsBeforeUnload(view, url, message, result)

	// `WebChromeClient`'s own prompt never answers, so the WebView denies a client that leaves it as is.
	override fun onGeolocationPermissionsShowPrompt(origin: String?, callback: GeolocationPermissions.Callback) {
		if (app.overrides("onGeolocationPermissionsShowPrompt", String::class.java, GeolocationPermissions.Callback::class.java)) {
			app.onGeolocationPermissionsShowPrompt(origin, callback)
		} else {
			callback.invoke(origin, false, false)
		}
	}

	override fun onGeolocationPermissionsHidePrompt() = app.onGeolocationPermissionsHidePrompt()

	override fun onPermissionRequest(request: PermissionRequest) = app.onPermissionRequest(request)

	override fun onPermissionRequestCanceled(request: PermissionRequest) = app.onPermissionRequestCanceled(request)

	override fun onShowFileChooser(
		webView: WebView,
		filePathCallback: ValueCallback<Array<Uri>>,
		fileChooserParams: FileChooserParams,
	) = app.onShowFileChooser(webView, filePathCallback, fileChooserParams)

	override fun getDefaultVideoPoster(): Bitmap? = app.defaultVideoPoster

	override fun getVideoLoadingProgressView(): View? = app.videoLoadingProgressView

	override fun getVisitedHistory(callback: ValueCallback<Array<String>>) = app.getVisitedHistory(callback)

	private fun tell(event: String, more: JSONObject.() -> Unit) {
		events.trySend(JSONObject().put("event", event).apply(more))
	}

	/** The client of a page that may show a view in full screen, which a WebView allows only if its client declares both. */
	private class FullScreen(events: SendChannel<JSONObject>, consoleMessages: Boolean, app: WebChromeClient) :
		PageChromeClient(events, consoleMessages, app) {
		override fun onShowCustomView(view: View, callback: CustomViewCallback) = app.onShowCustomView(view, callback)

		override fun onHideCustomView() = app.onHideCustomView()
	}

	/** Answers as a WebView without a WebChromeClient does, where `WebChromeClient`'s own answers differ. */
	private object NoClient : WebChromeClient() {
		override fun onJsAlert(view: WebView, url: String?, message: String?, result: JsResult) = cancel(result)

		override fun onJsConfirm(view: WebView, url: String?, message: String?, result: JsResult) = cancel(result)

		override fun onJsPrompt(view: WebView, url: String?, message: String?, defaultValue: String?, result: JsPromptResult) =
			cancel(result)

		override fun onJsBeforeUnload(view: WebView, url: String?, message: String?, result: JsResult) = cancel(result)

		private fun cancel(result: JsResult): Boolean {
			result.cancel()
			return true
		}
	}

	companion object {
		fun of(events: SendChannel<JSONObject>, consoleMessages: Boolean, app: WebChromeClient?): PageChromeClient = when {
			app == null -> PageChromeClient(events, consoleMessages, NoClient)
			app.overrides("onShowCustomView", View::class.java, CustomViewCallback::class.java) && app.overrides("onHideCustomView") ->
				FullScreen(events, consoleMessages, app)
			else -> PageChromeClient(events, consoleMessages, app)
		}

		private fun WebChromeClient.overrides(name: String, vararg parameters: Class<*>) =
			javaClass.getMethod(name, *parameters).declaringClass != WebChromeClient::class.java
	}
}
