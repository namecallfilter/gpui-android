package io.github.namecallfilter.gpui.examples

import android.os.Build
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.RustPanic
import java.lang.ref.WeakReference
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BridgeTest {
	@After
	fun resetBattery() {
		shell("dumpsys battery reset")
	}

	@Test
	fun aMethodOfTheAppsAndroidCodeAnswersACall() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitText(scenario, "Android API ${Build.VERSION.SDK_INT}")
		}
	}

	@Test
	fun aByteArrayReachesRustAsItsBytesAndAHostCallExceptionAsItsCode() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitText(scenario, "Signature: ${"GPUI".toByteArray().toList()}")
			awaitText(scenario, """Unlock: locked, the vault is locked, {"tries":3}""")
		}
	}

	@Test
	fun aDialogOfTheActivityAnswersACall() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			for ((button, answer) in listOf("Yes" to "Answer: yes", "No" to "Answer: no")) {
				ask(scenario)
				press(button)
				awaitText(scenario, answer)
			}
		}
	}

	@Test
	fun aCallThatWaitsOnAnActivityFailsAsTheActivityIsMadeAgainAndNothingHoldsOnToIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val asked = onActivity(scenario) { WeakReference(it) }
			ask(scenario)

			scenario.recreate()
			awaitText(scenario, "Answer: no Activity shows the app, or the one in use was destroyed")
			await("the Activity that was destroyed to be collected") {
				Runtime.getRuntime().gc()
				asked.get() == null
			}

			ask(scenario)
			press("Yes")
			awaitText(scenario, "Answer: yes")
		}
	}

	@EmulatorOnly(Needs.HARDWARE)
	@Test
	fun aCallGoesOnWhileTheActivityIsStoppedAndMadeAgain() {
		battery(42)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(scenario, "Wait")
			awaitText(scenario, "Charge: waiting")
			scenario.recreate()
			awaitText(scenario, "Charge: waiting")

			whileStopped {
				battery(85)
				await("the call to let go of the battery") { receivers() == 0 }
			}
			awaitText(scenario, "Charge: reached 85%")
		}
	}

	@EmulatorOnly(Needs.HARDWARE)
	@Test
	fun aStreamGoesOnAcrossActivitiesUntilTheAppDropsIt() {
		battery(42)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(scenario, "Watch")
			awaitText(scenario, "Battery: 42%")
			scenario.recreate()
			battery(43)
			awaitText(scenario, "Battery: 43%")
			assertEquals("the stream was opened once", 1, receivers())

			tap(scenario, "Stop watching")
			awaitText(scenario, "Battery: not watched")
			await("the stream to let go of the battery") { receivers() == 0 }
		}
	}

	@EmulatorOnly(Needs.HARDWARE)
	@Test
	fun aCallThatTheAppDropsIsCancelled() {
		battery(42)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(scenario, "Wait")
			await("the call to listen for the battery") { receivers() == 1 }
			tap(scenario, "Stop waiting")
			awaitText(scenario, "Charge: not awaited")
			await("the call to let go of the battery") { receivers() == 0 }
		}
	}

	@EmulatorOnly(Needs.ANDROID_FILES)
	@Test
	fun aPanicIsTheUncaughtExceptionOfTheThreadThatPanickedWithRustsMessageAndTheStackDownToTheThreadsStart() {
		val crashes = LinkedBlockingQueue<Throwable>()
		val reporter = Thread.getDefaultUncaughtExceptionHandler()
		// The process aborts once the handler returns, so it keeps the thread that panicked.
		Thread.setDefaultUncaughtExceptionHandler { _, crash ->
			crashes.put(crash)
			Thread.sleep(Long.MAX_VALUE)
		}
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				tap(scenario, "Panic")
				val crash = checkNotNull(crashes.poll(10, TimeUnit.SECONDS)) { "the panic was not the thread's uncaught exception" }
				val panic = crash as RustPanic
				val message = checkNotNull(panic.message)
				// The file's path has the separators of the host that built the library.
				val expected = Regex("""thread 'worker' panicked at fixtures[/\\]bridge[/\\]src[/\\]lib\.rs:\d+:\d+:\nthe worker gave up""")
				assertTrue(message, expected.matches(message))
				val stack = panic.stackTraceToString()
				assertEquals(stack, "libfixture_bridge.so", panic.stackTrace.first().className)
				assertEquals(stack, "libc.so", panic.stackTrace.last().className)
			}
		} finally {
			Thread.setDefaultUncaughtExceptionHandler(reporter)
		}
	}

	private fun battery(level: Int) {
		shell("dumpsys battery set level $level")
	}

	private fun receivers(): Int {
		var receivers = 0
		InstrumentationRegistry.getInstrumentation().runOnMainSync { receivers = BridgeApp.batteryReceivers }
		return receivers
	}

	private fun awaitText(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun tap(scenario: ActivityScenario<GpuiActivity>, button: String) = tap(awaitText(scenario, button))

	private fun ask(scenario: ActivityScenario<GpuiActivity>) {
		tap(scenario, "Ask")
		await("the dialog") { "Is it raining?" in accessibleTexts() }
	}

	private fun press(button: String) {
		val window = InstrumentationRegistry.getInstrumentation().uiAutomation.rootInActiveWindow
		val found = window.findAccessibilityNodeInfosByText(button).single { it.text.toString().equals(button, ignoreCase = true) }
		check(found.performAction(AccessibilityNodeInfo.ACTION_CLICK)) { "$button cannot be clicked" }
	}
}
