package io.github.namecallfilter.gpui.examples

import android.app.Activity
import android.app.Instrumentation
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Vibrator
import android.provider.Settings
import android.view.accessibility.AccessibilityEvent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PrimitivesTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()
	private val app = instrumentation.targetContext

	@Test
	fun whatTheAppCopiesIsOnTheClipboardAndIsPastedWithItsMetadata() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			copy(scenario, ClipData.newPlainText(null, "before"))
			tap(scenario, "Copy")
			await("the app's text on the clipboard") {
				onActivity(scenario) { clipboard(it).primaryClip?.getItemAt(0)?.text.toString() } == "Grüße 👋"
			}
			tap(scenario, "Paste")
			awaitText(scenario, "Pasted: Grüße 👋, with metadata")
		}
	}

	@EmulatorOnly(Needs.CLIPBOARD_EXTRAS)
	@Test
	fun whatTheAppCopiesAsASecretIsMarkedSensitive() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			copy(scenario, ClipData.newPlainText(null, "before"))
			tap(scenario, "Copy secret")
			await("the app's secret on the clipboard, marked sensitive") {
				onActivity(scenario) { clipboard(it).primaryClipDescription?.extras?.getBoolean("android.content.extra.IS_SENSITIVE") } == true
			}
			tap(scenario, "Paste")
			awaitText(scenario, "Pasted: hunter2")
		}
	}

	@Test
	fun whatAnotherAppCopiedIsPastedAsItsText() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			copy(scenario, ClipData.newPlainText("label", "one").apply { addItem(ClipData.Item("two")) })
			tap(scenario, "Paste")
			awaitText(scenario, "Pasted: one\ntwo")

			copy(scenario, ClipData.newRawUri("label", Uri.parse("https://example.com")))
			tap(scenario, "Paste")
			awaitText(scenario, "Pasted: no text")
		}
	}

	@Test
	fun aPageIsOpenedInTheBrowserAndInACustomTab() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val page = started(scenario, "Open page")
			assertEquals(Intent.ACTION_VIEW, page.action)
			assertEquals("https://example.com/gpui", page.dataString)
			assertFalse("the browser shows the page itself", page.hasExtra(CUSTOM_TAB_SESSION))

			val tab = started(scenario, "Open tab")
			assertEquals(Intent.ACTION_VIEW, tab.action)
			assertEquals("https://example.com/gpui", tab.dataString)
			assertTrue("the browser is asked for a Custom Tab", tab.hasExtra(CUSTOM_TAB_SESSION))
			assertNull(tab.extras!!.getBinder(CUSTOM_TAB_SESSION))
		}
	}

	@EmulatorOnly(Needs.HARDWARE)
	@Test
	fun theDeviceVibratesForHapticFeedback() {
		assumeTrue("the device has a vibrator", app.getSystemService(Vibrator::class.java).hasVibrator())
		assumeTrue("touch feedback is on", Settings.System.getInt(app.contentResolver, Settings.System.HAPTIC_FEEDBACK_ENABLED, 0) != 0)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = vibrations()
			tap(scenario, "Confirm")
			await("a vibration") { (vibrations() - before).isNotEmpty() }
		}
	}

	@Test
	fun aToastShowsTheAppsText() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val button = awaitText(scenario, "Toast")
			val toast = instrumentation.uiAutomation.executeAndWaitForEvent(
				{ tap(button) },
				{ it.eventType == AccessibilityEvent.TYPE_NOTIFICATION_STATE_CHANGED && it.packageName == app.packageName },
				10_000,
			)
			assertEquals(listOf("Hello from Rust"), toast.text.map { it.toString() })
		}
	}

	private fun clipboard(activity: Activity) = activity.getSystemService(ClipboardManager::class.java)

	private fun copy(scenario: ActivityScenario<GpuiActivity>, clip: ClipData) = onActivity(scenario) { clipboard(it).setPrimaryClip(clip) }

	private fun started(scenario: ActivityScenario<GpuiActivity>, button: String): Intent {
		val started = CompletableFuture<Intent>()
		val monitor = object : Instrumentation.ActivityMonitor() {
			override fun onStartActivity(intent: Intent): Instrumentation.ActivityResult {
				started.complete(intent)
				return Instrumentation.ActivityResult(Activity.RESULT_CANCELED, null)
			}
		}
		instrumentation.addMonitor(monitor)
		try {
			tap(scenario, button)
			return started.get(10, TimeUnit.SECONDS)
		} finally {
			instrumentation.removeMonitor(monitor)
		}
	}

	private fun vibrations(): Set<String> {
		val service = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) "vibrator_manager" else "vibrator"
		return shell("dumpsys $service").lines().filterTo(HashSet()) { app.packageName in it }
	}

	private fun awaitText(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun tap(scenario: ActivityScenario<GpuiActivity>, button: String) = tap(awaitText(scenario, button))

	private companion object {
		const val CUSTOM_TAB_SESSION = "android.support.customtabs.extra.SESSION"
	}
}
