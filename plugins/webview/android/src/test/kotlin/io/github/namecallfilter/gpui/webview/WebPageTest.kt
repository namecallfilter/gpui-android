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
@Config(shadows = [WebPageTest.MadeIn::class])
class WebPageTest {
	@Test
	fun aPageIsMadeInTheActivityThatShowsTheAppAndHoldsItOnlyWhileAViewThereShowsIt() {
		val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
		val page = WebPage(activity, arguments(), Channel(), Job())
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
		val opened = arguments().put("theme", "dark").put("background_color", "#11223344")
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
		val page = WebPage(activity, arguments().put("headless", true), Channel(), Job())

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
		val page = WebPage(RuntimeEnvironment.getApplication(), arguments(), events, Job())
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
		val observing = arguments().put("observe_requests", JSONArray("""[{"prefix":"https://example.com/api/"}]"""))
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

	@After
	fun forgetTheHook() {
		WebViewPlugin.onInterceptRequest = null
	}

	private fun idle() = shadowOf(Looper.getMainLooper()).idle()

	private fun arguments() = JSONObject(
		"""{"page":1,"url":"https://example.com/","user_agent":null,"dom_storage":true,"block_urls":[],"observe_requests":[],"theme":"system","background_color":null,"headless":false}""",
	)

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
