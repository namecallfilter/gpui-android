package io.github.namecallfilter.gpui.examples

import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiHost
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class WasmTest {
	private val context = InstrumentationRegistry.getInstrumentation().targetContext
	private val dev = File(context.filesDir, "gpui/dev.wasm")

	@After
	fun removeTheDevModule() {
		dev.delete()
	}

	@Test
	fun theModuleInTheAppsAssetsShowsTheAppLaysItOutAndCallsItsHost() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val shown = texts(scenario) { texts ->
				listOf("Timer: fired", "Tick: 3").all { line -> texts.any { it.text == line } } &&
					texts.any { it.text.startsWith("Greeting: Hello ") }
			}
			val count = shown.single { it.text.startsWith("Count: ") }
			val addOne = shown.single { it.text == "Add one" }
			assertTrue("$addOne is below $count", addOne.bounds.top >= count.bounds.bottom)
		}
	}

	@Test
	fun aNewBuildOfTheModuleWrittenWhileTheAppRunsKeepsTheCountThatTheAppKept() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val greeting = awaitStarting(scenario, "Greeting: Hello ").text
			val count = awaitStarting(scenario, "Count: ").text.removePrefix("Count: ").toInt()
			repeat(2) { tap(awaitText(scenario, "Add one")) }
			awaitText(scenario, "Count: ${count + 2}")

			val part = File(dev.parentFile, "dev.wasm.part")
			dev.parentFile!!.mkdirs()
			context.assets.open("fixture_wasm.wasm").use { module -> part.outputStream().use { module.copyTo(it) } }
			check(part.renameTo(dev)) { "$part cannot be renamed" }

			val greetings = greeting.removePrefix("Greeting: Hello ").toInt()
			texts(scenario) { texts ->
				texts.any { it.text == "Greeting: Hello ${greetings + 1}" } && texts.any { it.text == "Count: ${count + 2}" }
			}
		}
	}

	@Test
	fun aModuleThatTheAppLoadsItselfKeepsTheCountThatTheAppKept() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val greeting = awaitStarting(scenario, "Greeting: Hello ").text
			val count = awaitStarting(scenario, "Count: ").text.removePrefix("Count: ").toInt()
			tap(awaitText(scenario, "Add one"))
			awaitText(scenario, "Count: ${count + 1}")

			val module = File(context.cacheDir, "loaded.wasm")
			context.assets.open("fixture_wasm.wasm").use { input -> module.outputStream().use { input.copyTo(it) } }
			runBlocking { GpuiHost.loadWasmModule(context, module) }

			val greetings = greeting.removePrefix("Greeting: Hello ").toInt()
			texts(scenario) { texts ->
				texts.any { it.text == "Greeting: Hello ${greetings + 1}" } && texts.any { it.text == "Count: ${count + 1}" }
			}
		}
	}

	private fun awaitText(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun awaitStarting(scenario: ActivityScenario<GpuiActivity>, prefix: String): Text =
		texts(scenario) { texts -> texts.any { it.text.startsWith(prefix) } }.first { it.text.startsWith(prefix) }
}
