package io.github.namecallfilter.gpui.examples

import android.app.Activity
import android.graphics.Rect
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class FocusAndClicksTest {
	@Test
	fun theFaderIsSetWhereAFingerClicksItAndInTheMiddleByADoubleClick() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			scrollTo(scenario, FADER)
			val fader = bounds(scenario, FADER)
			val quarter = fader.width() / 4
			tap(fader.right - quarter, fader.centerY())
			shows(scenario, "Volume 75%")

			scenario.onActivity { activity ->
				val now = SystemClock.uptimeMillis()
				for (down in listOf(now, now + 100)) {
					click(activity, fader.left + quarter, fader.centerY(), down, InputDevice.SOURCE_TOUCHSCREEN)
				}
			}
			shows(scenario, "Volume 50%")

			// A service's click is made nowhere, which is the bottom left corner to the app.
			scenario.onActivity { click(tagged(it, FADER), "the fader") }
			shows(scenario, "Volume 0%")
		}
	}

	@Test
	fun aMouseTellsOfTheKeysHeldWithItAndClicksWithItsPrimaryButtonOnly() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			setMenu(scenario, open = true)
			clickWithMouse(scenario, "extra-0")
			shows(scenario, "Extras: Milk")
			clickWithMouse(scenario, "extra-1", KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON)
			shows(scenario, "Extras: Milk, Honey")

			clickWithMouse(scenario, "extra-2", button = MotionEvent.BUTTON_TERTIARY)
			clickWithMouse(scenario, "extra-2", KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON)
			shows(scenario, "Extras: Milk, Honey, Lemon")
		}
	}

	@Test
	fun theMenuClosesAsSoonAsAFingerComesDownOutsideIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val texts = setMenu(scenario, open = true)
			val extras = texts.first { it.text.startsWith(EXTRAS) }.text
			tap(texts.first { it.text == "Lemon" })
			val outside = texts(scenario) { now -> now.any { it.text.startsWith(EXTRAS) && it.text != extras } && now.any { it.text == "Milk" } }
				.first { it.text.startsWith("Volume") }

			val down = SystemClock.uptimeMillis()
			touch(outside, MotionEvent.ACTION_DOWN, down)
			closed(scenario)
			touch(outside, MotionEvent.ACTION_UP, down)
		}
	}

	@Test
	fun theMenuClosesAsAKeyboardMovesOnFromItAndTheKeyboardIsBackOnItAfterEscape() {
		val keyboard = InstrumentationRegistry.getInstrumentation()
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			setMenu(scenario, open = false)
			leaveTouchMode(scenario)
			openMenuByKeyboard(scenario)
			for (row in listOf("extra-0", "extra-1", "extra-2")) {
				keyboard.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
				focused(scenario, row)
			}
			shows(scenario, "Milk")
			keyboard.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
			closed(scenario)
			focused(scenario, FADER)

			focusRow(scenario)
			keyboard.sendKeyDownUpSync(KeyEvent.KEYCODE_ESCAPE)
			closed(scenario)
			focused(scenario, MENU)
		}
	}

	@Test
	fun theMenuTakesFocusBackThatARowGivesUpAndNotFromAViewBesideTheApp() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			setMenu(scenario, open = false)
			leaveTouchMode(scenario)
			focusRow(scenario)
			// Android focuses the first view of the window in its place.
			scenario.onActivity { checkNotNull(it.currentFocus).clearFocus() }
			closed(scenario)
			focused(scenario, MENU)

			focusRow(scenario)
			scenario.onActivity { activity ->
				val beside = EditText(activity).apply { tag = BESIDE }
				activity.addContentView(beside, ViewGroup.LayoutParams(1, 1))
				check(beside.requestFocus())
			}
			closed(scenario)
			focused(scenario, BESIDE)
		}
	}

	private fun focusRow(scenario: ActivityScenario<GpuiActivity>) {
		openMenuByKeyboard(scenario)
		InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
		focused(scenario, "extra-0")
	}

	// The app outlives an Activity, and with it what the test before left open.
	private fun setMenu(scenario: ActivityScenario<GpuiActivity>, open: Boolean): List<Text> {
		scrollTo(scenario, MENU)
		val texts = texts(scenario) { texts -> texts.any { it.text.startsWith(EXTRAS) } }
		if (texts.any { it.text == "Milk" } != open) tap(texts.first { it.text.startsWith(EXTRAS) })
		return texts(scenario) { now -> now.any { it.text == "Milk" } == open }
	}

	private fun openMenuByKeyboard(scenario: ActivityScenario<GpuiActivity>) {
		scenario.onActivity { tagged(it, MENU).requestFocus() }
		focused(scenario, MENU)
		// Focus brings only the closed menu into view, and not the rows that it opens to.
		scrollTo(scenario, MENU)
		InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_ENTER)
		shows(scenario, "Milk")
	}

	private fun shows(scenario: ActivityScenario<GpuiActivity>, text: String): List<Text> =
		texts(scenario) { texts -> texts.any { it.text == text } }

	private fun closed(scenario: ActivityScenario<GpuiActivity>) {
		texts(scenario) { texts -> texts.none { it.text == "Milk" } }
	}

	private fun focused(scenario: ActivityScenario<GpuiActivity>, tag: String) =
		await("$tag to have focus") { onActivity(scenario) { it.currentFocus?.tag == tag } }

	private fun tagged(activity: Activity, tag: String): View = activity.window.decorView.findViewWithTag(tag)

	private fun bounds(scenario: ActivityScenario<GpuiActivity>, tag: String): Rect = onActivity(scenario) { activity ->
		val view = tagged(activity, tag)
		val (x, y) = IntArray(2).also(view::getLocationInWindow)
		Rect(x, y, x + view.width, y + view.height)
	}

	private fun clickWithMouse(
		scenario: ActivityScenario<GpuiActivity>,
		tag: String,
		meta: Int = 0,
		button: Int = MotionEvent.BUTTON_PRIMARY,
	) {
		val at = bounds(scenario, tag)
		scenario.onActivity { activity ->
			click(activity, at.centerX(), at.centerY(), SystemClock.uptimeMillis(), InputDevice.SOURCE_MOUSE, meta, button)
		}
	}

	// Straight to the window, so that its times are those of the events however long a busy device takes with them.
	private fun click(activity: Activity, x: Int, y: Int, down: Long, source: Int, meta: Int = 0, button: Int = 0) {
		val mouse = source == InputDevice.SOURCE_MOUSE
		val pointer = MotionEvent.PointerProperties().apply {
			id = 0
			toolType = if (mouse) MotionEvent.TOOL_TYPE_MOUSE else MotionEvent.TOOL_TYPE_FINGER
		}
		val coords = MotionEvent.PointerCoords().apply {
			this.x = x.toFloat()
			this.y = y.toFloat()
		}
		for ((action, time, buttons) in listOf(Triple(MotionEvent.ACTION_DOWN, down, button), Triple(MotionEvent.ACTION_UP, down + 20, 0))) {
			val event =
				MotionEvent.obtain(down, time, action, 1, arrayOf(pointer), arrayOf(coords), meta, buttons, 1f, 1f, 0, 0, source, 0)
			activity.window.decorView.dispatchTouchEvent(event)
			event.recycle()
		}
	}

	private companion object {
		const val MENU = "extras"
		const val EXTRAS = "Extras: "
		const val FADER = "fader"
		const val BESIDE = "beside"
	}
}
