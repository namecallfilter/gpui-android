package io.github.namecallfilter.gpui.examples

import android.graphics.Point
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class DesktopTest {
	// Tab and the arrows move focus in Android's routing of a key, so they are sent through Android.
	private val keyboard = InstrumentationRegistry.getInstrumentation()

	@Test
	fun tabGoesThroughTheStopsInTheOrderOfTheirIndexesAndShiftTabTheOtherWay() = unfocused { scenario ->
		for (label in ORDER + "To") {
			keyboard.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
			focused(scenario, label)
		}
		for (label in ORDER.reversed()) {
			press(KeyEvent.KEYCODE_TAB, SHIFT)
			focused(scenario, label)
		}
	}

	@Test
	fun aShortcutNeedsNothingFocusedAndItsKeysAreNotAndroids() = unfocused { scenario ->
		val shortcuts = shortcutsLeftToAndroid(scenario)
		press(KeyEvent.KEYCODE_K, CTRL)
		press(KeyEvent.KEYCODE_D, CTRL)
		says(scenario, "Discarded")
		// Before Android 13, an Enter that leaves touch mode only focuses the first stop, even with Ctrl held, and no view
		// is given it.
		if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
			press(KeyEvent.KEYCODE_ENTER, CTRL)
			focused(scenario, "To")
		}
		press(KeyEvent.KEYCODE_ENTER, CTRL)
		says(scenario, "Sent")
		// Android is left the first key once the second is not the next of the shortcut, and then the second.
		press(KeyEvent.KEYCODE_K, CTRL)
		press(KeyEvent.KEYCODE_B, CTRL)
		await("Android to be left both keys") { onActivity(scenario) { shortcuts.size == 2 } }
		assertEquals(listOf(KeyEvent.KEYCODE_K, KeyEvent.KEYCODE_B), shortcuts)
	}

	@Test
	fun aKeyThatIsBoundForADraftIsTypedInTheNote() = unfocused { scenario ->
		repeat(ORDER.indexOf("Draft 3") + 1) { keyboard.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB) }
		focused(scenario, "Draft 3")
		keyboard.sendKeyDownUpSync(KeyEvent.KEYCODE_X)
		says(scenario, "Archived Draft 3")
		typesInNote(scenario)
	}

	@Test
	fun androidStillHasTheKeysThatTheAppListensTo() = unfocused { scenario ->
		scenario.onActivity { click(it, "Say keys") }
		says(scenario, "Saying keys")
		val shortcuts = shortcutsLeftToAndroid(scenario)
		press(KeyEvent.KEYCODE_B, CTRL)
		says(scenario, "Key ctrl-b")
		await("Android to be left the key") { onActivity(scenario) { shortcuts == listOf(KeyEvent.KEYCODE_B) } }
		for (label in ORDER + "To") {
			keyboard.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
			focused(scenario, label)
		}
		says(scenario, "Key tab")
		press(KeyEvent.KEYCODE_TAB, SHIFT)
		focused(scenario, "Discard")
		says(scenario, "Key shift-tab")
		typesInNote(scenario)
		says(scenario, "Key y")
		scenario.onActivity { click(it, "Say keys") }
		says(scenario, "Not saying keys")
	}

	@Test
	fun aMouseLightensWhatItHoversOverAndShowsTheHelpOverItsButton() = unfocused { scenario ->
		val help = middleOf(scenario, "Help")
		hover(scenario, MotionEvent.ACTION_HOVER_ENTER, help.x, help.y)
		hovered(scenario, "Help")
		says(scenario, HELP)
		val send = middleOf(scenario, "Send")
		hover(scenario, MotionEvent.ACTION_HOVER_MOVE, send.x, send.y)
		hovered(scenario, "Send")
		await("the help to go") { onActivity(scenario) { textViewOrNull(it, HELP) == null } }
		hover(scenario, MotionEvent.ACTION_HOVER_EXIT, send.x, send.y)
		await("Send to be drawn as it is") { onActivity(scenario) { color(it, "Send") == PLAIN } }
	}

	@Test
	fun aMousePointerHasTheIconOfTheInnermostElementUnderItThatSetsOne() = unfocused { scenario ->
		assertIcon(scenario, PointerIcon.TYPE_HAND, middleOf(scenario, "Draft 1"))
		assertIcon(scenario, PointerIcon.TYPE_TEXT, middleOf(scenario, "Subject"))
		val pastDraft = middleOf(scenario, "Draft 1").apply { x += onActivity(scenario) { element(it, "Draft 1").width } }
		assertIcon(scenario, PointerIcon.TYPE_GRAB, pastDraft)
		val note = onActivity(scenario) { middleOf(it, checkNotNull(note(it.window.decorView))) }
		assertIcon(scenario, PointerIcon.TYPE_CROSSHAIR, note)
	}

	@Test
	fun aStylusHoversAsAMouseDoes() = unfocused { scenario ->
		val help = middleOf(scenario, "Help")
		hover(scenario, MotionEvent.ACTION_HOVER_ENTER, help.x, help.y, MotionEvent.TOOL_TYPE_STYLUS)
		hovered(scenario, "Help")
		says(scenario, HELP)
		hover(scenario, MotionEvent.ACTION_HOVER_EXIT, help.x, help.y, MotionEvent.TOOL_TYPE_STYLUS)
		await("the help to go") { onActivity(scenario) { textViewOrNull(it, HELP) == null } }
	}

	@Test
	fun theArrowsGoToTheNearestStopAndPassOverWhatIsNone() = unfocused { scenario ->
		val moves = listOf(
			// The first key leaves touch mode, and gives the focus to the first stop.
			KeyEvent.KEYCODE_DPAD_DOWN to "To",
			KeyEvent.KEYCODE_DPAD_RIGHT to "Subject",
			KeyEvent.KEYCODE_DPAD_LEFT to "To",
			KeyEvent.KEYCODE_DPAD_DOWN to "File 1",
			KeyEvent.KEYCODE_DPAD_DOWN to "File 2",
			KeyEvent.KEYCODE_DPAD_DOWN to "Draft 1",
			KeyEvent.KEYCODE_DPAD_DOWN to "Draft 3",
			KeyEvent.KEYCODE_DPAD_UP to "Draft 1",
			KeyEvent.KEYCODE_DPAD_UP to "File 2",
			KeyEvent.KEYCODE_DPAD_UP to "File 1",
			KeyEvent.KEYCODE_DPAD_UP to "To",
			KeyEvent.KEYCODE_DPAD_UP to "Send",
			KeyEvent.KEYCODE_DPAD_RIGHT to "Discard",
			// The button for help is to the right of this one.
			KeyEvent.KEYCODE_DPAD_RIGHT to "Discard",
		)
		for ((key, label) in moves) {
			keyboard.sendKeyDownUpSync(key)
			focused(scenario, label)
		}
	}

	@Test
	fun theAppMovesFocusToTheNextStopAndTheOneBefore() = unfocused { scenario ->
		keyboard.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
		focused(scenario, "To")
		scenario.onActivity { click(it, "Previous stop") }
		focused(scenario, "Discard")
		scenario.onActivity { click(it, "Next stop") }
		focused(scenario, "To")
	}

	private fun unfocused(test: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(texts(scenario) { texts -> texts.any { it.text == "Previous stop" } }.first { it.text == "To" })
			scenario.onActivity { it.currentFocus?.clearFocus() }
			focused(scenario, null)
			test(scenario)
			scenario.onActivity { it.currentFocus?.clearFocus() }
		}
	}

	private fun middleOf(scenario: ActivityScenario<GpuiActivity>, label: String): Point =
		onActivity(scenario) { middleOf(it, element(it, label)) }

	private fun middleOf(activity: GpuiActivity, view: View): Point {
		val at = Rect().also(view::getGlobalVisibleRect)
		val window = IntArray(2).also(activity.window.decorView::getLocationOnScreen)
		return Point(at.centerX() + window[0], at.centerY() + window[1])
	}

	private fun assertIcon(scenario: ActivityScenario<GpuiActivity>, type: Int, at: Point) = scenario.onActivity {
		val window = IntArray(2).also(it.window.decorView::getLocationOnScreen)
		val time = SystemClock.uptimeMillis()
		val event = MotionEvent.obtain(
			time,
			time,
			MotionEvent.ACTION_HOVER_MOVE,
			(at.x - window[0]).toFloat(),
			(at.y - window[1]).toFloat(),
			0,
		)
		event.source = InputDevice.SOURCE_MOUSE
		val shown = it.window.decorView.onResolvePointerIcon(event, 0)
		event.recycle()
		assertEquals(PointerIcon.getSystemIcon(it, type), shown)
	}

	private fun hovered(scenario: ActivityScenario<GpuiActivity>, label: String) =
		await("$label to be hovered over") { onActivity(scenario) { color(it, label) == HOVERED } }

	private fun press(code: Int, meta: Int) {
		val down = SystemClock.uptimeMillis()
		for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
			keyboard.sendKeySync(KeyEvent(down, SystemClock.uptimeMillis(), action, code, 0, meta))
		}
	}

	private fun typesInNote(scenario: ActivityScenario<GpuiActivity>) {
		val note = onActivity(scenario) { checkNotNull(note(it.window.decorView)) }
		scenario.onActivity {
			note.text.clear()
			note.requestFocusFromTouch()
			type(it, "xaxxy")
		}
		await("the note to have what was typed") { onActivity(scenario) { note.text.toString() == "xaxxy" } }
	}

	private fun note(view: View): EditText? = when (view) {
		is EditText -> view
		is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { note(view.getChildAt(it)) }
		else -> null
	}

	private fun says(scenario: ActivityScenario<GpuiActivity>, status: String) {
		texts(scenario) { texts -> texts.any { it.text == status } }
	}

	private fun shortcutsLeftToAndroid(scenario: ActivityScenario<GpuiActivity>): List<Int> {
		val shortcuts = ArrayList<Int>()
		scenario.onActivity { activity ->
			val callback = activity.window.callback
			activity.window.callback = object : Window.Callback by callback {
				override fun dispatchKeyShortcutEvent(event: KeyEvent): Boolean {
					shortcuts += event.keyCode
					return callback.dispatchKeyShortcutEvent(event)
				}
			}
		}
		return shortcuts
	}

	private fun focused(scenario: ActivityScenario<GpuiActivity>, label: String?) = await("$label to have focus") {
		onActivity(scenario) { activity ->
			val focused = activity.currentFocus
			if (label == null) return@onActivity focused == null
			val text = gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT)
				.firstOrNull { it.host === focused }?.text
				?: (focused as? ViewGroup)?.getChildAt(0)?.createAccessibilityNodeInfo()?.text?.toString()
			text == label && color(activity, label) == FOCUSED
		}
	}

	private companion object {
		const val FOCUSED = 0xff6d6f78.toInt()
		const val HOVERED = 0xff52555d.toInt()
		const val PLAIN = 0xff3b3d44.toInt()
		const val HELP = "Ctrl+Enter sends, Ctrl+K Ctrl+D discards, X archives a draft"
		const val SHIFT = KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON
		const val CTRL = KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON
		val ORDER = listOf("To", "Subject", "File 1", "File 2", "Draft 1", "Draft 3", "Draft 4", "Draft 5", "Send", "Discard")
	}
}
