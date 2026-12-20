package io.github.namecallfilter.gpui.examples

import android.app.UiAutomation
import android.graphics.Bitmap
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityManager
import android.view.inspector.PropertyMapper
import android.view.inspector.PropertyReader
import android.view.inspector.StaticInspectionCompanionProvider
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.lang.reflect.Proxy

@RunWith(AndroidJUnit4::class)
class CounterTest {
	@Test
	fun tappingAButtonChangesTheCount() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (addOne, reset) = startingFromZero(scenario)
			tap(addOne)
			showing(scenario, 1)
			tap(addOne)
			showing(scenario, 2)
			tap(reset)
			showing(scenario, 0)
		}
	}

	@Test
	fun tapsMadeFasterThanTheScreenIsUpdatedAreAllCounted() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (addOne) = startingFromZero(scenario)
			repeat(25) { tap(addOne) }
			showing(scenario, 25)
		}
	}

	@Test
	fun aTapWhoseFingerComesDownBeforeTheLastTapIsDoneIsCounted() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (addOne) = startingFromZero(scenario)
			val first = SystemClock.uptimeMillis()
			val second = first + 1
			// The main thread reads input before each message it runs, so it can take in the second
			// touch before what the first one's lift posted, as it does here, and the second lift after.
			scenario.onActivity { activity ->
				dispatchTouch(activity, MotionEvent.ACTION_DOWN, first, addOne)
				dispatchTouch(activity, MotionEvent.ACTION_UP, first, addOne)
				dispatchTouch(activity, MotionEvent.ACTION_DOWN, second, addOne)
			}
			showing(scenario, 1)
			scenario.onActivity { dispatchTouch(it, MotionEvent.ACTION_UP, second, addOne) }
			showing(scenario, 2)
		}
	}

	@Test
	fun tapsMadeWholeBeforeTheLastTapIsDoneAreEachCountedInTurn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (addOne) = startingFromZero(scenario)
			val first = SystemClock.uptimeMillis()
			// The second tap waits whole for the first to be done, and the third finger for the second.
			scenario.onActivity { activity ->
				for (down in first..first + 1) {
					dispatchTouch(activity, MotionEvent.ACTION_DOWN, down, addOne)
					dispatchTouch(activity, MotionEvent.ACTION_UP, down, addOne)
				}
				dispatchTouch(activity, MotionEvent.ACTION_DOWN, first + 2, addOne)
			}
			showing(scenario, 2)
			scenario.onActivity { dispatchTouch(it, MotionEvent.ACTION_UP, first + 2, addOne) }
			showing(scenario, 3)
		}
	}

	@Test
	fun aViewThatLeavesItsWindowWhileATouchWaitsTakesTheTouchesAfterItComesBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (addOne) = startingFromZero(scenario)
			val first = SystemClock.uptimeMillis()
			scenario.onActivity { activity ->
				dispatchTouch(activity, MotionEvent.ACTION_DOWN, first, addOne)
				dispatchTouch(activity, MotionEvent.ACTION_UP, first, addOne)
				dispatchTouch(activity, MotionEvent.ACTION_DOWN, first + 1, addOne)
				reattach(activity)
			}
			// Android drops the click that the first tap posted as the view leaves its window.
			tap(showing(scenario, 0).addOne)
			showing(scenario, 1)
		}
	}

	@Test
	fun aSecondFingersTapThatComesDownBeforeItsLastTapIsDoneIsCounted() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (addOne, reset) = startingFromZero(scenario)
			val down = SystemClock.uptimeMillis()
			val secondDown = MotionEvent.ACTION_POINTER_DOWN or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT)
			val secondUp = MotionEvent.ACTION_POINTER_UP or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT)
			// One finger rests on "Reset" while a second taps "Add one" twice, in the order of the test above.
			scenario.onActivity { activity ->
				dispatchTouch(activity, MotionEvent.ACTION_DOWN, down, reset)
				dispatchTouch(activity, secondDown, down, reset, addOne)
				dispatchTouch(activity, secondUp, down, reset, addOne)
				dispatchTouch(activity, secondDown, down, reset, addOne)
			}
			showing(scenario, 1)
			scenario.onActivity { dispatchTouch(it, secondUp, down, reset, addOne) }
			showing(scenario, 2)
			scenario.onActivity { dispatchTouch(it, MotionEvent.ACTION_CANCEL, down, reset) }
		}
	}

	@Test
	fun aNewActivityShowsTheCountAndItsButtonsWork() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(startingFromZero(scenario).addOne)
			showing(scenario, 1)
			scenario.recreate()
			tap(showing(scenario, 1).addOne)
			showing(scenario, 2)
		}
	}

	@Test
	fun aButtonShowsItsActiveBackgroundWhileAFingerIsOnIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (addOne) = startingFromZero(scenario)
			val color = { onActivity(scenario) { color(it, "Add one") } }
			assertEquals(0xFF5865F2.toInt(), color())

			val down = SystemClock.uptimeMillis()
			touch(addOne, MotionEvent.ACTION_DOWN, down)
			assertEquals(0xFF4752C4.toInt(), color())

			touch(addOne, MotionEvent.ACTION_UP, down)
			showing(scenario, 1)
			assertEquals(0xFF5865F2.toInt(), color())
		}
	}

	@Test
	fun thePerformanceOverlayCoversAButtonWithoutMovingItOrTakingItsTouches() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val shown = startingFromZero(scenario)
			// The overlay is in the top right of the screen, over the right end of "Add one".
			val (x, y) = onActivity(scenario) { activity ->
				val bounds = Rect().also { element(activity, "Add one").getGlobalVisibleRect(it) }
				bounds.right - (4 * activity.resources.displayMetrics.density).toInt() to bounds.centerY()
			}
			val button = screen(x, y)

			performanceOverlay(scenario, true)
			await("the overlay to cover the end of Add one") { screen(x, y) != button }
			assertEquals(shown, showing(scenario, 0))
			tap(x, y)
			val counted = showing(scenario, 1)

			performanceOverlay(scenario, false)
			await("the overlay to go") { screen(x, y) == button }
			assertEquals(counted, showing(scenario, 1))
		}
	}

	@Test
	fun aClickIsShownAsMadeByATouchAKeyboardOrAnAccessibilityService() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (addOne) = startingFromZero(scenario)

			scenario.onActivity { click(it, "Add one") }
			showing(scenario, 1, "accessibility")

			leaveTouchMode(scenario)
			scenario.onActivity { activity ->
				assertTrue("the button takes focus", element(activity, "Add one").requestFocus())
				press(activity, KeyEvent.KEYCODE_ENTER)
			}
			showing(scenario, 2, "keyboard")

			tap(addOne)
			showing(scenario, 3, "touch")
		}
	}

	@Test
	fun uiAutomatorFindsTheCountAndTheButtonsByTheirTestTags() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startingFromZero(scenario)
			val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
			val count = { count: Int -> By.res("count").hasDescendant(By.text("Count: $count")) }
			device.findObject(By.res("add-one")).click()
			assertTrue("the count goes to 1", device.wait(Until.hasObject(count(1)), 10_000))
			device.findObject(By.res("reset")).click()
			assertTrue("the count goes back to 0", device.wait(Until.hasObject(count(0)), 10_000))
		}
	}

	@Test
	fun theViewWithAButtonsTagIsTheButtonAndAShotOfItsBoundsShowsIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startingFromZero(scenario)
			val (bounds, density) = onActivity(scenario) { activity ->
				val button = activity.window.decorView.findViewWithTag<View>("add-one")
				val origin = IntArray(2).also(button::getLocationOnScreen)
				Rect(origin[0], origin[1], origin[0] + button.width, origin[1] + button.height) to button.resources.displayMetrics.density
			}
			val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
			assertEquals(bounds, device.findObject(By.res("add-one")).visibleBounds)

			val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
			val shot = Bitmap.createBitmap(screen, bounds.left, bounds.top, bounds.width(), bounds.height())
			screen.recycle()
			// The button's padding, inside its corner, shows its background.
			val corner = (4 * density).toInt()
			assertEquals(0xFF5865F2.toInt(), shot.getPixel(corner, corner))
		}
	}

	@Test
	fun layoutInspectorShowsEachViewsNodeAndTheViewOfTheAppThatRenderedIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startingFromZero(scenario)
			val (addOne, inspected) = onActivity(scenario) { activity ->
				val root = activity.window.decorView
				val nodes = viewsIn(root).map(::inspected).filter { "gpuiNode" in it }
				inspected(root.findViewWithTag("add-one")) to nodes.toList()
			}
			assertEquals("fixture_counter::Counter #add-one", addOne["gpuiName"])
			// The screen, the count container (test_tag), and the two buttons have views; the static texts are flat-drawn.
			assertEquals(4, inspected.size)
			assertEquals(4, inspected.map { it["gpuiNode"] }.toSet().size)
			val names = inspected.map { it["gpuiName"] }.sortedBy(Any?::toString)
			assertEquals(List(2) { "fixture_counter::Counter" } + listOf("fixture_counter::Counter #add-one", "fixture_counter::Counter #reset"), names)
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.S)
	@Test
	fun theScreensNodeListsTheButtonsBesideItsTextOnlyWhileAServiceIsOn() {
		val instrumentation = InstrumentationRegistry.getInstrumentation()
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startingFromZero(scenario)
			val children = {
				onActivity(scenario) { textNode(it, "Last click: touch").host.createAccessibilityNodeInfo().childCount }
			}
			// A walk in the app that resolves each child of the screen's node through its provider, as DroidSim's
			// dump-views does, would find the screen itself at each button.
			instrumentation.getUiAutomation(UiAutomation.FLAG_DONT_USE_ACCESSIBILITY)
			await("the app to hear that no service is on") {
				!onActivity(scenario) { it.getSystemService(AccessibilityManager::class.java).isEnabled }
			}
			assertEquals("the text alone", 1, children())

			instrumentation.uiAutomation
			servicesOn(scenario)
			assertEquals("the count, the two buttons and the text", 4, children())
		}
	}

	private fun inspected(view: View): Map<String, Any?> {
		val names = mutableListOf<String>()
		val properties = mutableMapOf<String, Any?>()
		val mapper = recording<PropertyMapper> { names.add(it[0] as String).let { names.size - 1 } }
		val reader = recording<PropertyReader> { properties[names[it[0] as Int]] = it[1] }
		var type: Class<*>? = view.javaClass
		while (type != null) {
			@Suppress("UNCHECKED_CAST")
			StaticInspectionCompanionProvider().provide(type as Class<View>)?.run {
				mapProperties(mapper)
				readProperties(view, reader)
			}
			type = type.superclass
		}
		return properties
	}

	private fun viewsIn(view: View): Sequence<View> = sequence {
		yield(view)
		if (view is ViewGroup) for (index in 0 until view.childCount) yieldAll(viewsIn(view.getChildAt(index)))
	}

	private inline fun <reified T> recording(crossinline call: (Array<Any?>) -> Any?): T =
		Proxy.newProxyInstance(T::class.java.classLoader, arrayOf(T::class.java)) { _, _, args -> call(args) } as T

	private fun dispatchTouch(activity: GpuiActivity, action: Int, downTime: Long, vararg texts: Text) {
		val properties = Array(texts.size) {
			MotionEvent.PointerProperties().apply {
				id = it
				toolType = MotionEvent.TOOL_TYPE_FINGER
			}
		}
		val coords = Array(texts.size) {
			MotionEvent.PointerCoords().apply {
				x = texts[it].bounds.exactCenterX()
				y = texts[it].bounds.exactCenterY()
				pressure = 1f
			}
		}
		val event = MotionEvent.obtain(
			downTime, SystemClock.uptimeMillis(), action, texts.size, properties, coords, 0, 0, 1f, 1f, 0, 0,
			InputDevice.SOURCE_TOUCHSCREEN, 0,
		)
		activity.dispatchTouchEvent(event)
		event.recycle()
	}

	private fun performanceOverlay(scenario: ActivityScenario<GpuiActivity>, shown: Boolean) {
		scenario.onActivity {
			(it.findViewById<ViewGroup>(android.R.id.content).getChildAt(0) as GpuiView).performanceOverlay = shown
		}
	}

	private fun screen(x: Int, y: Int): Int {
		val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
		return screen.getPixel(x, y).also { screen.recycle() }
	}

	private data class Buttons(val addOne: Text, val reset: Text)

	private fun startingFromZero(scenario: ActivityScenario<GpuiActivity>): Buttons {
		tap(texts(scenario) { texts -> texts.any { it.text == "Reset" } }.single { it.text == "Reset" })
		return showing(scenario, 0)
	}

	private fun showing(scenario: ActivityScenario<GpuiActivity>, count: Int, source: String = "touch"): Buttons {
		val labels = listOf("Count: $count", "Last click: $source", "Add one", "Reset")
		val shown = texts(scenario) { texts -> texts.map(Text::text).containsAll(labels) }
		return Buttons(shown.single { it.text == "Add one" }, shown.single { it.text == "Reset" })
	}
}
