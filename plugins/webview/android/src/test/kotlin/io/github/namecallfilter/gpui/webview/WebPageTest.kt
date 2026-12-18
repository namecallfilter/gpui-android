package io.github.namecallfilter.gpui.webview

import android.app.Activity
import android.content.Context
import android.content.MutableContextWrapper
import android.view.View
import android.webkit.WebView
import android.widget.FrameLayout
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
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
		val arguments = JSONObject(
			"""{"page":1,"url":"https://example.com/","user_agent":null,"dom_storage":true,"block_urls":[],"observe_requests":[]}""",
		)
		val page = WebPage(activity, arguments, Channel(), Job())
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
