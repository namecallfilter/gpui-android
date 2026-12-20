package io.github.namecallfilter.gpui.examples

import android.Manifest
import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.AccessibilityServiceInfo
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Intent
import android.os.Build
import android.service.notification.StatusBarNotification
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkInfo
import androidx.work.WorkManager
import io.github.namecallfilter.gpui.AppCallException
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiHost
import java.io.File
import java.util.UUID
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.FixMethodOrder
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.MethodSorters

// Ordered by method name: first test needs a fresh process/permission state; last disables the
// notification channel (irreversible without user action).
@RunWith(AndroidJUnit4::class)
@FixMethodOrder(MethodSorters.NAME_ASCENDING)
class BackgroundTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()
	private val context = instrumentation.targetContext
	private val work = WorkManager.getInstance(context)
	private val notifications = context.getSystemService(NotificationManager::class.java)

	// Otherwise Android notes a new active window only from an event of a window that already has focus, and
	// `rootInActiveWindow` can go on being a window that closed.
	@Before
	fun followTheFocusedWindow() {
		val info = instrumentation.uiAutomation.serviceInfo
		info.flags = info.flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
		instrumentation.uiAutomation.serviceInfo = info
	}

	@After
	fun clear() {
		work.cancelAllWork().result.get()
		notifications.cancelAll()
		shell("cmd statusbar collapse")
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun aCheckStartsTheAppWithNoActivityAndTheUserThenLetsItPost() {
		assertFalse("the app has not started", appRuns())
		val check = enqueueCheck()
		await("the check") { work.getWorkInfoById(check).get()?.state == WorkInfo.State.SUCCEEDED }
		assertEquals(1, work.getWorkInfoById(check).get()?.outputData?.getInt(CheckWorker.MESSAGES, 0))
		assertTrue("the check started the app", appRuns())

		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitText(scenario, "Messages: 1")
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
				awaitText(scenario, "Found by a check: not allowed to post")
				assertEquals(0, notifications.activeNotifications.size)
				tap(awaitText(scenario, "Allow notifications"))
				clickInSystemWindow("Allow") { it.text?.toString() == "Allow" }
			} else {
				awaitText(scenario, "Found by a check: posted")
				tap(awaitText(scenario, "Allow notifications"))
			}
			awaitText(scenario, "Notifications: allowed")

			val posted = push("Hello").notification
			awaitText(scenario, "Hello: posted")
			assertEquals("messages", posted.channelId)
			assertEquals("Message 2", posted.extras.getString(Notification.EXTRA_TITLE))
		}
	}

	@Test
	fun aScheduledCheckWaitsInWorkManager() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(awaitText(scenario, "Check in 5 seconds"))
			awaitText(scenario, "Check scheduled")
			val checks = work.getWorkInfosByTag(CheckWorker::class.java.name).get()
			assertEquals(listOf(5_000L), checks.filter { it.state == WorkInfo.State.ENQUEUED }.map { it.initialDelayMillis })
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun aTapOnANotificationOpensTheActivityThatTheAppHasOrANewOneWithItsLink() {
		allow()
		push("First", "gpui-background://first")
		tapNotification("First")
		await("the first message's link") { "Opened with gpui-background://first" in accessibleTexts() }
		await("the tap to dismiss its notification") { notifications.activeNotifications.isEmpty() }
		val first = awaitActivity()

		// These send what a tap does, as Android does not open the shade again while it closes after a tap.
		push("Second").notification.contentIntent.send()
		// If that had opened another Activity over the first, this link would go to that one.
		push("Third", "gpui-background://third").notification.contentIntent.send()
		await("the third message's link") { "Opened with gpui-background://third" in accessibleTexts() }
		assertSame(first, awaitActivity())

		instrumentation.runOnMainSync { first.finish() }
		await("the Activity to end") { first.isDestroyed }
		push("Fourth")
		tapNotification("Fourth")
		val second = awaitActivity()
		assertNotSame(first, second)
		instrumentation.runOnMainSync { second.finish() }
	}

	@Test
	fun aWorkerThatAndroidStopsStopsTheCheck() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val check = enqueueCheck()
			awaitText(scenario, "Checking")
			work.cancelWorkById(check)
			awaitText(scenario, "Check stopped")
		}
	}

	@Test
	fun theAndroidCodeAddsToEachNotificationWhatTheAppLeavesOut() {
		allow()
		instrumentation.runOnMainSync { GpuiHost.customizeNotification = { builder, id, channel -> builder.setSubText("$channel $id") } }
		try {
			val posted = push("Customized")
			assertEquals("messages ${posted.id}", posted.notification.extras.getCharSequence(Notification.EXTRA_SUB_TEXT)?.toString())
		} finally {
			instrumentation.runOnMainSync { GpuiHost.customizeNotification = { _, _, _ -> } }
		}
	}

	@Test
	fun theAndroidCodeIsToldWhyACallFails() {
		fun failure(name: String) = assertThrows(AppCallException::class.java) { runBlocking { GpuiHost.callApp(context, name) } }.message!!
		assertEquals("the app has registered no method as `background.none`", failure("background.none"))
		assertTrue(failure("background.push").startsWith("the arguments are of another type: "))
	}

	@Test
	fun whatIsPostedInAChannelThatIsOffIsBlocked() {
		allow()
		notifications.createNotificationChannel(NotificationChannel("messages", "Messages", NotificationManager.IMPORTANCE_NONE))
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			sendPush("Unseen", null)
			awaitText(scenario, "Unseen: not allowed to post")
		}
	}

	private fun appRuns(): Boolean = File("/proc/self/task").listFiles()!!.any { File(it, "comm").readText().trim() == "gpui-timers" }

	private fun allow() {
		if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
		instrumentation.uiAutomation.grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
	}

	private fun enqueueCheck(): UUID {
		val check = OneTimeWorkRequestBuilder<CheckWorker>().build()
		work.enqueue(check).result.get()
		return check.id
	}

	private fun sendPush(text: String, link: String?) =
		context.sendBroadcast(Intent(context, PushReceiver::class.java).putExtra("text", text).putExtra("link", link))

	private fun push(text: String, link: String? = null): StatusBarNotification {
		sendPush(text, link)
		fun posted() = notifications.activeNotifications.find { it.notification.extras.getCharSequence(Notification.EXTRA_TEXT)?.toString() == text }
		await("the notification of $text") { posted() != null }
		return posted()!!
	}

	private fun tapNotification(text: String) {
		instrumentation.uiAutomation.performGlobalAction(AccessibilityService.GLOBAL_ACTION_NOTIFICATIONS)
		// A notification is described with its text on some versions of Android, and has a view with it on others.
		clickInSystemWindow("the notification $text") { text in "${it.contentDescription} ${it.text}" }
	}

	private fun clickInSystemWindow(what: String, matches: (AccessibilityNodeInfo) -> Boolean) {
		var found: AccessibilityNodeInfo? = null
		await(what) {
			found = instrumentation.uiAutomation.rootInActiveWindow
				?.takeIf { it.packageName != context.packageName }
				?.let { window -> nodes(window).firstOrNull(matches) }
				?.let { node -> generateSequence(node) { it.parent }.firstOrNull { it.isClickable } }
			found != null
		}
		check(found!!.performAction(AccessibilityNodeInfo.ACTION_CLICK)) { "$what cannot be clicked" }
	}

	private fun nodes(node: AccessibilityNodeInfo): Sequence<AccessibilityNodeInfo> = sequence {
		yield(node)
		for (index in 0 until node.childCount) node.getChild(index)?.let { yieldAll(nodes(it)) }
	}

	private fun awaitActivity(): GpuiActivity {
		await("an Activity") { runCatching { now { it } }.isSuccess }
		return now { it }
	}

	private fun awaitText(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }
}
