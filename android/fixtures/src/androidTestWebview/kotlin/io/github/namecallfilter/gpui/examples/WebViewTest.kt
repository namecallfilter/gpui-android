package io.github.namecallfilter.gpui.examples

import android.content.MutableContextWrapper
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketException
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@EmulatorOnly(Needs.VIDEO_AND_WEB)
@RunWith(AndroidJUnit4::class)
class WebViewTest {
	@Test
	fun aButtonLoadsItsPageInTheViewThatShowedTheOneBefore() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			press(scenario, "Page One")
			val first = awaitPage(scenario, "One")
			press(scenario, "Page Two")
			assertSame("the view that showed page One", first, awaitPage(scenario, "Two"))
		}
	}

	@Test
	fun aRedirectToABlockedUrlTellsTheWholeUrlAndLeavesThePageWhereItIs() = onAPage { scenario, server ->
		press(scenario, "Log in")
		awaitLine(scenario, "Blocked: $HOME$CALLBACK, main frame true")
		assertTrue("the page asked for the login", server.asked("/login") == 1)

		press(scenario, "Describe")
		assertTrue("the page that the login was opened from", "\"title\":\"Home\"" in awaitAnswer(scenario))
		assertEquals("the server was asked for the callback", 0, server.asked("/callback?code=1"))
	}

	@Test
	fun aRequestThatTheAppObservesIsToldOfAndStillMade() = onAPage { scenario, server ->
		awaitLine(scenario, "Requested: GET ${HOME}api/me?id=1, probe seen")
		await("the server to be asked") { server.asked("/api/me?id=1") == 1 }
		assertTrue(server.requests.single { "/api/me" in it }.contains("User-Agent: fixture"))
	}

	@Test
	fun theAppReadsAnHttpOnlyCookieAndItIsGoneOnceTheCallThatClearsItReturns() = onAPage { scenario, _ ->
		press(scenario, "Describe")
		val described = awaitAnswer(scenario)
		assertTrue("no script reads the cookie, but $described", "\"cookie\":\"\"" in described)
		assertTrue("the page has DOM storage, but $described", "\"storage\":true" in described)

		press(scenario, "Cookies")
		awaitLine(scenario, "Answer: session=secret")
		press(scenario, "Set cookie")
		awaitLine(scenario, "Answer: set")
		press(scenario, "Cookies")
		awaitLine(scenario, "Answer: session=secret; theme=dark")

		press(scenario, "Clear")
		// Looks as the call returns, rather than once the app's screen settles.
		await("the cookies to be cleared") { now { activity -> textViewOrNull(activity, "Answer: cleared") } != null }
		assertNull(CookieManager.getInstance().getCookie(HOME))
		press(scenario, "Cookies")
		awaitLine(scenario, "Answer: ")
	}

	@Test
	fun thePageMovesWithinItsDocumentAndGoesBackInItsHistory() = onAPage { scenario, _ ->
		press(scenario, "Can go back")
		awaitLine(scenario, "Answer: false")
		press(scenario, "Next")
		awaitLine(scenario, "Visited: ${HOME}next#section")
		press(scenario, "Missing")
		awaitLine(scenario, "Visited: ${HOME}missing")
		press(scenario, "Can go back")
		awaitLine(scenario, "Answer: true")
		press(scenario, "Back")
		awaitLine(scenario, "Visited: ${HOME}next#section")
	}

	@Test
	fun aPageThatDoesNotLoadTellsWhy() = onAPage { scenario, _ ->
		press(scenario, "Missing")
		awaitLine(scenario, "HTTP error: 404")
		press(scenario, "Unreachable")
		awaitLine(scenario, "Failed: net::ERR_UNSAFE_PORT")
	}

	@Test
	fun aNewActivityShowsThePageAsItWas() = onAPage { scenario, server ->
		press(scenario, "Next")
		awaitLine(scenario, "Visited: ${HOME}next#section")
		press(scenario, "Describe")
		val described = awaitAnswer(scenario)
		val (before, page) = onActivity(scenario) { it to checkNotNull(webView(it)) }
		val asked = server.asked("/next")

		scenario.recreate()

		awaitLine(scenario, "Visited: ${HOME}next#section")
		val after = onActivity(scenario) { activity ->
			assertSame("the page's view", page, webView(activity))
			assertSame("the view's context", activity, (page.context as MutableContextWrapper).baseContext)
			activity
		}
		assertNotEquals(before, after)
		assertEquals("the page is not loaded again", asked, server.asked("/next"))
		press(scenario, "Cookies")
		awaitLine(scenario, "Answer: session=secret")
		press(scenario, "Describe")
		awaitLine(scenario, "Answer: $described")
		press(scenario, "Back")
		press(scenario, "Back")
		awaitLine(scenario, "Visited: $HOME")
	}

	@Test
	fun aPageWhoseEventsTheAppDropsAsksForNothingMore() = onAPage { scenario, server ->
		await("the page to poll") { server.asked("/poll") > 2 }
		val page = onActivity(scenario) { checkNotNull(webView(it)) }

		press(scenario, "Close")

		awaitPage(scenario, null)
		assertNull("the view that had the page", now { page.parent })
		// What the page had asked for as it closed may still reach the server.
		SystemClock.sleep(500)
		val polled = server.asked("/poll")
		SystemClock.sleep(2_500)
		assertEquals(polled, server.asked("/poll"))
	}

	@Test
	fun aPageWhoseRendererCrashesIsClosedAndTheAppAndItsOtherPagesGoOn() = onAPage { scenario, _ ->
		press(scenario, "Close")
		// Its WebView has the same renderer, and is not collected while the test has the view.
		val element = awaitPage(scenario, null).parent as ViewGroup
		openPage(scenario)
		onActivity(scenario) { checkNotNull(webView(it)).loadUrl("chrome://crash") }
		awaitLine(scenario, "Gone")
		await("the page to leave the window") { onActivity(scenario) { webView(it) } == null }

		press(scenario, "Close")
		openPage(scenario)

		// A list adds the view of a row to the window again once the row is back in sight.
		onActivity(scenario) { activity ->
			(element.parent as ViewGroup?)?.removeView(element)
			activity.addContentView(element, ViewGroup.LayoutParams(1, 1))
		}
		await("the element to show its page again") { now { webView(element)?.title } in listOf("One", "Two") }
	}

	private fun onAPage(test: (ActivityScenario<GpuiActivity>, Server) -> Unit) = Server().use { server ->
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			// The app and its page outlive the Activity of a test that failed.
			texts(scenario) { true }.find { it.text == "Close" }?.let { press(scenario, "Close") }
			openPage(scenario)
			test(scenario, server)
			if (now { textViewOrNull(it, "Close") } != null) press(scenario, "Close")
		}
	}

	private fun openPage(scenario: ActivityScenario<GpuiActivity>) {
		press(scenario, "Open")
		awaitLine(scenario, "Visited: $HOME")
		awaitLine(scenario, "Loaded")
	}

	private fun press(scenario: ActivityScenario<GpuiActivity>, label: String) {
		awaitLine(scenario, label)
		onActivity(scenario) { click(it, label) }
	}

	private fun awaitLine(scenario: ActivityScenario<GpuiActivity>, line: String) {
		texts(scenario) { shown -> shown.any { it.text == line } }
	}

	private fun awaitAnswer(scenario: ActivityScenario<GpuiActivity>): String {
		val shown = texts(scenario) { shown -> shown.any { it.text.startsWith("Answer: {") } }
		return shown.first { it.text.startsWith("Answer: ") }.text.removePrefix("Answer: ")
	}

	private fun awaitPage(scenario: ActivityScenario<GpuiActivity>, title: String?): WebView {
		var shown: WebView? = null
		await("the web view to show page ${title ?: "of the app's own"}") {
			shown = onActivity(scenario) { activity ->
				webView(activity)?.takeIf { if (title == null) it.title in listOf("One", "Two") else it.title == title }
			}
			shown != null
		}
		return checkNotNull(shown)
	}

	private fun webView(activity: GpuiActivity): WebView? = webView(activity.findViewById<View>(android.R.id.content))

	private fun webView(view: View): WebView? = when (view) {
		is WebView -> view
		is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { webView(view.getChildAt(it)) }
		else -> null
	}

	/** Serves the pages that the app opens, and keeps the head of each request. */
	private class Server : AutoCloseable {
		val requests = CopyOnWriteArrayList<String>()
		private val socket = ServerSocket(8319, 50, InetAddress.getByName("127.0.0.1"))

		init {
			thread {
				try {
					while (true) {
						val client = socket.accept()
						// The WebView also opens connections ahead of its requests, so each has a thread.
						thread { client.use(::answer) }
					}
				} catch (_: SocketException) {
					// The test is over and has closed the server.
				}
			}
		}

		fun asked(path: String): Int = requests.count { it.split(' ')[1] == path }

		override fun close() = socket.close()

		private fun answer(client: Socket) {
			val reader = client.getInputStream().bufferedReader()
			val head = generateSequence { reader.readLine()?.ifEmpty { null } }.joinToString("\n")
			if (head.isEmpty()) return
			requests += head
			val (status, headers, body) = when (head.split(' ')[1]) {
				"/" -> Triple("200 OK", "Set-Cookie: session=secret; HttpOnly\r\n", page("Home", POLLING))
				"/next" -> Triple("200 OK", "", page("Next", "setTimeout(() => { location.hash = 'section' }, 0)"))
				"/login" -> Triple("302 Found", "Location: /$CALLBACK\r\n", "")
				"/missing" -> Triple("404 Not Found", "", page("Missing", ""))
				else -> Triple("200 OK", "", "{}")
			}
			val start = "HTTP/1.1 $status\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n" +
				"Content-Length: ${body.length}\r\nConnection: close\r\n$headers\r\n"
			client.getOutputStream().write((start + body).toByteArray())
		}

		private fun page(title: String, script: String) =
			"<title>$title</title><h1>$title</h1><script>var opened = Math.random(); $script</script>"
	}

	private companion object {
		const val HOME = "http://127.0.0.1:8319/"
		const val CALLBACK = "callback?code=1#token=2"
		const val POLLING =
			"fetch('/api/me?id=1', { headers: { 'X-Probe': 'seen' } }); setInterval(() => fetch('/poll'), 200)"
	}
}
