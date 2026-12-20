package io.github.namecallfilter.gpui

import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.os.Bundle
import java.lang.ref.WeakReference
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.ProducerScope
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestCoroutineScheduler
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import kotlinx.coroutines.withTimeout
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class HostRequestsTest {
	private val mainThread = TestCoroutineScheduler()
	private val answers = ArrayList<String>()
	private val activities = ArrayList<Activity>()

	private val requests by lazy {
		HostRequests(object : HostRequests.Answers {
			override fun reply(request: Long, value: String) = answer("$request replies $value")

			override fun replyBytes(request: Long, value: ByteArray) = answer("$request replies bytes ${value.toList()}")

			override fun streamItem(request: Long, value: String) = answer("$request gives $value")

			override fun streamItemBytes(request: Long, value: ByteArray) = answer("$request gives bytes ${value.toList()}")

			override fun streamEnded(request: Long) = answer("$request ends")

			override fun notRegistered(request: Long, name: String) = answer("$request finds no $name")

			override fun coded(request: Long, exception: HostCallException) =
				answer("$request fails with ${exception.code}: ${exception.message} ${exception.details}")

			override fun failed(request: Long, exception: Exception) = answer("$request fails with ${exception.javaClass.simpleName}")
		})
	}

	private fun answer(answer: String) {
		answers += answer
	}

	private fun answers(): List<String> {
		mainThread.advanceUntilIdle()
		return answers.toList().also { answers.clear() }
	}

	private fun show(): Activity = Activity().also {
		activities += it
		GpuiHost.shows(it)
	}

	private fun destroyAll() {
		activities.forEach(GpuiHost::destroyed)
		activities.clear()
	}

	@Before
	fun setUp() {
		Dispatchers.setMain(StandardTestDispatcher(mainThread))
		SystemIntents.register()
	}

	@After
	fun tearDown() {
		destroyAll()
		Dispatchers.resetMain()
	}

	@Test
	fun aMethodIsGivenTheArgumentsOfItsCallAndReturnsJson() {
		GpuiHost.registerMethod("add") { it.getInt("a") + it.getInt("b") }
		GpuiHost.registerMethod("count") { it.length() }
		requests.call(1, "add", """{"a":2,"b":3}""")
		requests.call(2, "count", "null")
		assertEquals(listOf("1 replies 5", "2 replies 0"), answers())

		val json = listOf(
			Unit to "null",
			null to "null",
			true to "true",
			1.5f to "1.5",
			"[a \"b\"]" to """"[a \"b\"]"""",
			listOf(1, listOf("a")) to """[1,["a"]]""",
			mapOf("a" to mapOf("b" to 1)) to """{"a":{"b":1}}""",
		)
		for ((value, expected) in json) {
			GpuiHost.registerMethod("value") { value }
			requests.call(3, "value", "null")
			assertEquals(listOf("3 replies $expected"), answers())
		}
	}

	@Test
	fun aByteArrayCrossesAsItsBytesRatherThanAsJson() {
		GpuiHost.registerMethod("bytes") { byteArrayOf(1, 2, 3) }
		GpuiHost.registerStream("bytes") { flowOf(byteArrayOf(4), "text") }
		requests.call(1, "bytes", "null")
		requests.openStream(2, "bytes", "null")
		assertEquals(listOf("1 replies bytes [1, 2, 3]", "2 gives bytes [4]", "2 gives \"text\"", "2 ends"), answers())
	}

	@Test
	fun aHostCallExceptionFailsTheRequestWithItsCodeMessageAndDetails() {
		GpuiHost.registerMethod("denied") { throw HostCallException("denied", "the user said no", JSONObject().put("retry", false)) }
		GpuiHost.registerStream("gone") { flow<Int> { throw HostCallException("gone", "no more") } }
		requests.call(1, "denied", "null")
		requests.openStream(2, "gone", "null")
		assertEquals(listOf("1 fails with denied: the user said no {\"retry\":false}", "2 fails with gone: no more null"), answers())
	}

	@Test
	fun aRequestThatCannotBeAnsweredFails() {
		GpuiHost.registerMethod("throws") { error("no") }
		GpuiHost.registerMethod("times out") { withTimeout(10) { awaitCancellation() } }
		GpuiHost.registerMethod("not a number") { Double.NaN }
		GpuiHost.registerStream("breaks") {
			flow {
				emit(1)
				error("no")
			}
		}

		requests.call(1, "throws", "null")
		assertEquals(listOf("1 fails with IllegalStateException"), answers())
		requests.call(2, "times out", "null")
		assertEquals(listOf("2 fails with TimeoutCancellationException"), answers())
		requests.call(3, "not a number", "null")
		assertEquals(listOf("3 fails with JSONException"), answers())
		requests.call(4, "throws", "[1]")
		assertEquals("arguments are an object", listOf("4 fails with JSONException"), answers())
		requests.openStream(5, "breaks", "null")
		assertEquals(listOf("5 gives 1", "5 fails with IllegalStateException"), answers())

		requests.call(6, "breaks", "null")
		requests.openStream(7, "throws", "null")
		assertEquals("methods and streams have names of their own", listOf("6 finds no breaks", "7 finds no throws"), answers())
	}

	@Test
	fun aCallThatTheAppDropsIsCancelledAndNotAnswered() {
		var cancelled = 0
		GpuiHost.registerMethod("waits") { suspendCancellableCoroutine<Unit> { it.invokeOnCancellation { cancelled++ } } }
		requests.call(1, "waits", "null")
		requests.call(2, "waits", "null")
		assertEquals(emptyList<String>(), answers())

		requests.cancel(1)
		assertEquals(emptyList<String>(), answers())
		assertEquals("the other call goes on", 1, cancelled)

		requests.call(3, "waits", "null")
		requests.cancel(3)
		assertEquals(emptyList<String>(), answers())
		assertEquals("a call dropped at once is cancelled too", 2, cancelled)
	}

	@Test
	fun aStreamGivesEachValueUntilItsFlowEndsOrTheAppDropsIt() {
		val sources = ArrayList<ProducerScope<Any?>>()
		var closed = 0
		GpuiHost.registerStream("levels") {
			callbackFlow {
				sources += this
				awaitClose { closed++ }
			}
		}
		requests.openStream(1, "levels", "null")
		requests.openStream(2, "levels", "null")
		assertEquals(emptyList<String>(), answers())

		for (level in listOf(3, 3, 5)) sources[0].trySend(level)
		assertEquals(listOf("1 gives 3", "1 gives 3", "1 gives 5"), answers())
		sources[0].close()
		assertEquals(listOf("1 ends"), answers())

		requests.cancel(2)
		answers()
		sources[1].trySend(3)
		assertEquals(emptyList<String>(), answers())
		assertEquals(2, closed)
	}

	@Test
	fun aMethodIsGivenTheActivityThatShowedTheAppLastAndIsNotDestroyed() {
		var given: Activity? = null
		GpuiHost.registerMethod("activity") { GpuiHost.withActivity { given = it } }
		fun given(): Activity? {
			given = null
			requests.call(1, "activity", "null")
			answers()
			return given
		}

		requests.call(1, "activity", "null")
		assertEquals(listOf("1 fails with NoActivityException"), answers())

		val first = show()
		assertEquals(first, given())
		val second = show()
		assertEquals(second, given())
		GpuiHost.shows(first)
		assertEquals(first, given())
		GpuiHost.destroyed(first)
		assertEquals(second, given())
		GpuiHost.destroyed(second)
		assertNull(given())
	}

	@Test
	fun workInAnActivityIsCancelledAndLetsGoOfItAsItIsDestroyed() {
		var cancelled = false
		// Android keeps what calls back from a dialog for as long as a thread that last ran its message is idle.
		val callbacks = ArrayList<Any>()
		GpuiHost.registerMethod("dialog") {
			GpuiHost.withActivity {
				suspendCancellableCoroutine<Unit> { waiting ->
					callbacks += waiting
					waiting.invokeOnCancellation { cancelled = true }
				}
			}
		}
		val shown = WeakReference(show())
		requests.call(1, "dialog", "null")
		assertEquals(emptyList<String>(), answers())

		destroyAll()
		assertTrue("the work ends before Android takes the Activity's windows", cancelled)
		assertEquals(listOf("1 fails with NoActivityException"), answers())

		System.gc()
		assertEquals(1, callbacks.size)
		assertNull("not even what would have called back holds on to the Activity", shown.get())
	}

	@Test
	fun aCallGoesOnAcrossActivitiesOutsideTheWorkInOne() {
		val result = CompletableDeferred<String>()
		GpuiHost.registerMethod("picks") {
			val first = GpuiHost.withActivity { it }
			val picked = result.await()
			GpuiHost.withActivity { "$picked, in another: ${it !== first}" }
		}
		val first = show()
		requests.call(1, "picks", "null")
		assertEquals(emptyList<String>(), answers())

		GpuiHost.destroyed(first)
		show()
		result.complete("a photo")
		assertEquals(listOf("""1 replies "a photo, in another: true""""), answers())
	}

	@Test
	fun workInAnActivityIsCancelledWithItsCallAndAnotherInItGoesOn() {
		val cancelled = ArrayList<Int>()
		GpuiHost.registerMethod("works") { arguments ->
			GpuiHost.withActivity {
				suspendCancellableCoroutine<Unit> { it.invokeOnCancellation { cancelled += arguments.getInt("id") } }
			}
		}
		show()
		requests.call(1, "works", """{"id":1}""")
		requests.call(2, "works", """{"id":2}""")
		answers()

		requests.cancel(1)
		assertEquals(emptyList<String>(), answers())
		assertEquals(listOf(1), cancelled)
	}

	@Test
	fun intentsWaitForTheFirstStreamAndThenGoToEachThatIsOpen() {
		GpuiHost.deliverIntent(intent("MAIN", null))
		GpuiHost.deliverIntent(intent("VIEW", "app:a"))
		requests.openStream(1, "gpui.intents", "null")
		assertEquals(listOf("1 gives ${delivered("MAIN", null)}", "1 gives ${view("app:a")}"), answers())

		requests.openStream(2, "gpui.intents", "null")
		assertEquals("an intent is not given again", emptyList<String>(), answers())
		GpuiHost.deliverIntent(intent("VIEW", "app:b"))
		GpuiHost.deliverIntent(intent("VIEW", "app:c"))
		assertEquals(
			listOf("1 gives ${view("app:b")}", "1 gives ${view("app:c")}", "2 gives ${view("app:b")}", "2 gives ${view("app:c")}"),
			answers().sorted(),
		)

		requests.cancel(1)
		requests.cancel(2)
		answers()
		GpuiHost.deliverIntent(intent("VIEW", "app:d"))
		requests.openStream(3, "gpui.intents", "null")
		assertEquals("an intent that no stream was open for waits again", listOf("3 gives ${view("app:d")}"), answers())
		requests.cancel(3)
		answers()
	}

	@Test
	fun anIntentThatAndroidStartsTheActivityWithAgainFromRecentsIsLeftOut() {
		GpuiHost.deliverIntent(intent("VIEW", "app:a", Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY))
		requests.openStream(1, "gpui.intents", "null")
		assertEquals(emptyList<String>(), answers())
		requests.cancel(1)
		answers()
	}

	@Test
	fun theAppsOwnMethodOfAHostNameTakesThePlaceOfTheHostsWhicheverRegistersFirst() {
		GpuiHost.registerMethod("gpui.share") { "the app's" }
		SystemIntents.register()
		requests.call(1, "gpui.share", "null")
		assertEquals(listOf("1 replies \"the app's\""), answers())
	}

	@Test
	fun anActivityControlAppliesToTheActivityShowingTheAppAndAgainToEachShownAfter() {
		val applied = ArrayList<Pair<Activity, Int>>()
		GpuiHost.registerActivityControl("level") { activity, arguments -> applied += activity to arguments.getInt("level") }
		requests.call(1, "level", """{"level":1}""")
		assertEquals("a call with no Activity succeeds", listOf("1 replies null"), answers())
		val first = show()
		requests.call(2, "level", """{"level":2}""")
		assertEquals(listOf("2 replies null"), answers())
		val second = show()
		assertEquals(listOf(first to 1, first to 2, second to 2), applied)
	}

	private fun intent(action: String, data: String?, flags: Int = 0) = object : Intent() {
		override fun getAction() = action

		override fun getDataString() = data

		override fun getFlags() = flags

		override fun getType(): String? = null

		override fun getCategories(): Set<String>? = null

		override fun getClipData(): ClipData? = null

		override fun getExtras(): Bundle? = null
	}

	private fun delivered(action: String, data: String?) = JSONObject(
		mapOf(
			"action" to action,
			"data" to data,
			"mime_type" to null,
			"categories" to emptyList<String>(),
			"clip_uris" to emptyList<String>(),
			"extras" to emptyMap<String, Any>(),
		),
	)

	private fun view(data: String) = delivered("VIEW", data)
}
