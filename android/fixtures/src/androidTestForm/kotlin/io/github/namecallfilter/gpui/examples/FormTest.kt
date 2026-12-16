package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import androidx.core.view.WindowInsetsCompat
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@EmulatorOnly(Needs.KEYBOARD)
@RunWith(AndroidJUnit4::class)
class FormTest {
	@Test
	fun aFieldLowInAFormAtItsStartKeepsTheFocusAboveTheKeyboard() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			unfocus(scenario)
			scrolled(scenario) { list(it).scrollBy(0, -TOP) }
			tapLowestField(scenario)
		}
	}

	@Test
	fun aFieldLowInAScrolledFormKeepsTheFocusAboveTheKeyboard() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			unfocus(scenario)
			scrolled(scenario) { list(it).scrollBy(0, -TOP) }
			scrolled(scenario) { list(it).run { scrollBy(0, getChildAt(0).height * 3 / 2) } }
			tapLowestField(scenario)
		}
	}

	@Test
	fun theEntryOfAFieldAtTheTopOfALogAtItsLastEntryStaysWholeInSightWithTheFocusAsTheKeyboardComes() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			unfocus(scenario)
			logAtItsEnd(scenario)
			// A log kept at its last entry would push the entry's top out once it is shorter than this.
			val (field, pushesOut) = onActivity(scenario) { activity ->
				val log = log(activity)
				val entry = entries(log).first { it.top >= 0 }
				checkNotNull(field(entry)) to (log.height - entry.top)
			}
			tap(Text("", onActivity(scenario) { Rect().also(field::getGlobalVisibleRect) }))
			var seen = ""
			var height = 0
			held(scenario, { "the field's entry did not stay whole in the log with the focus for $HOLD ms: $seen" }) { activity ->
				val window = activity.window.decorView
				val keyboardTop = window.height - insets(window, WindowInsetsCompat.Type.ime()).bottom
				val log = log(activity)
				val shown = Rect().also { log.getGlobalVisibleRect(it) }
				val entry = entryOf(log, field)
				val focused = activity.currentFocus === field
				height = log.height
				seen = "the entry is at ${entry?.top} to ${entry?.bottom} px in the log, which is ${log.height} px high and " +
					"shows $shown, the field ${if (focused) "has" else "does not have"} the focus, and the keyboard's top is " +
					"at $keyboardTop px"
				keyboardShown(window) && shown.bottom <= keyboardTop && focused &&
					entry != null && entry.top >= 0 && entry.bottom <= log.height
			}
			check(height < pushesOut) { "the keyboard left the log too high for its last entry to push this one out: $seen" }
		}
	}

	@Test
	fun anEntryAddedWhileAFieldInTheLogHasTheFocusComesInSightAtTheLogsEnd() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			unfocus(scenario)
			logAtItsEnd(scenario)
			val field = onActivity(scenario) { checkNotNull(field(entries(log(it)).last())) }
			tap(Text("", onActivity(scenario) { Rect().also(field::getGlobalVisibleRect) }))
			held(scenario, { "the field did not keep the focus at the end of the log above the keyboard for $HOLD ms" }) { activity ->
				val window = activity.window.decorView
				val log = log(activity)
				val shown = Rect().also { log.getGlobalVisibleRect(it) }
				keyboardShown(window) && activity.currentFocus === field &&
					shown.bottom <= window.height - insets(window, WindowInsetsCompat.Type.ime()).bottom &&
					entryOf(log, field)?.bottom == log.height
			}
			val added = onActivity(scenario) { (log(it) as RecyclerView).adapter!!.itemCount }
			scenario.onActivity { click(it, "Add") }
			texts(scenario, { activity ->
				val log = log(activity) as RecyclerView
				log.adapter!!.itemCount == added + 1 && !log.isLayoutRequested && entries(log).all { it.childCount > 0 }
			}) { true }
			val (bottom, height, focused) = onActivity(scenario) { activity ->
				val log = log(activity)
				Triple(elementOrNull(activity, "Entry $added")?.let { entryOf(log, it)?.bottom }, log.height, activity.currentFocus === field)
			}
			assertEquals("the added entry ends where the log does", height, bottom)
			assertTrue("the field keeps the focus", focused)
		}
	}

	private fun scrolled(scenario: ActivityScenario<GpuiActivity>, scroll: (GpuiActivity) -> Unit) {
		texts(scenario, ::rowsShown) { true }
		scenario.onActivity(scroll)
		texts(scenario, { rowsShown(it) && !list(it).isLayoutRequested }) { true }
	}

	private fun logAtItsEnd(scenario: ActivityScenario<GpuiActivity>) {
		texts(scenario, { given(it) && entries(log(it)).all { entry -> entry.childCount > 0 } }) { true }
		scenario.onActivity { log(it).scrollBy(0, TOP) }
		texts(scenario, { activity ->
			val log = log(activity)
			val entries = entries(log)
			!log.isLayoutRequested && entries.all { it.childCount > 0 } && entries.last().bottom == log.height
		}) { true }
	}

	private fun tapLowestField(scenario: ActivityScenario<GpuiActivity>) {
		val (field, bounds) = onActivity(scenario) { activity ->
			val list = list(activity)
			val field = checkNotNull(field(slots(activity).last { it.bottom <= list.height }))
			field to Rect().also { field.getGlobalVisibleRect(it) }
		}
		tap(Text("", bounds))
		var seen = ""
		var keyboardTop = 0
		held(scenario, { "the field did not keep the focus in sight above the keyboard for $HOLD ms: $seen" }) { activity ->
			val window = activity.window.decorView
			keyboardTop = window.height - insets(window, WindowInsetsCompat.Type.ime()).bottom
			val shown = Rect().also { list(activity).getGlobalVisibleRect(it) }
			val at = IntArray(2).also(field::getLocationInWindow)[1]
			val focused = activity.currentFocus === field
			seen = "the field is at $at to ${at + field.height} px and ${if (focused) "has" else "does not have"} " +
				"the focus, the form shows $shown, and the keyboard's top is at $keyboardTop px"
			keyboardShown(window) && shown.bottom <= keyboardTop &&
				focused && at >= shown.top && at + field.height <= shown.bottom
		}
		check(bounds.bottom > keyboardTop) { "the keyboard came up below the field, which was at ${bounds.top} to ${bounds.bottom} px: $seen" }
	}

	private fun held(scenario: ActivityScenario<GpuiActivity>, what: () -> String, kept: (GpuiActivity) -> Boolean) {
		var keptSince = 0L
		until(scenario, what) { activity ->
			val now = SystemClock.uptimeMillis()
			keptSince = if (!kept(activity)) 0L else if (keptSince == 0L) now else keptSince
			keptSince != 0L && now - keptSince >= HOLD
		}
	}

	private fun until(scenario: ActivityScenario<GpuiActivity>, what: () -> String, condition: (GpuiActivity) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!onActivity(scenario, condition)) {
			check(SystemClock.uptimeMillis() < deadline) { what() }
			SystemClock.sleep(16)
		}
	}

	private fun log(activity: GpuiActivity): ViewGroup {
		val form = list(activity)
		val root = form.parent as ViewGroup
		return root.getChildAt(root.indexOfChild(form) - 1) as ViewGroup
	}

	private fun entries(log: ViewGroup): List<ViewGroup> = (0 until log.childCount).map { log.getChildAt(it) as ViewGroup }

	private fun entryOf(log: ViewGroup, view: View): View? = generateSequence(view) { it.parent as? View }.firstOrNull { it.parent === log }

	private fun field(view: View): View? = when {
		view.javaClass.simpleName == "TextInputView" -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { field(view.getChildAt(it)) }
		else -> null
	}

	private companion object {
		const val TOP = 1_000_000

		const val HOLD = 500L
	}
}
