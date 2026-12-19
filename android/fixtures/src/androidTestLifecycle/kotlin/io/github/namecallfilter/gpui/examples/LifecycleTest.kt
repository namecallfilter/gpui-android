package io.github.namecallfilter.gpui.examples

import android.accessibilityservice.AccessibilityService
import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.os.SystemClock
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.core.widget.NestedScrollView
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class LifecycleTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun anActivityMadeAfterAndroidDestroyedTheLastFindsWhatItShowedWhereItWas() {
		val note = "kept ${SystemClock.uptimeMillis() % 1000}"
		val (counts, before) = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val counts = counts(texts(scenario) { it.size > NOTE && it[STATUS].text.startsWith("Resumed:") }[STATUS].text)
			scenario.onActivity { activity ->
				items(activity).scrollTo(0, ITEMS_SCROLLED)
				list(activity).scrollBy(0, ROWS_SCROLLED)
			}
			instrumentation.waitForIdleSync()
			scenario.onActivity { activity ->
				input(activity).requestFocus()
				type(activity, note)
			}
			// The app hears of the scrolls before the keys that type the note.
			texts(scenario, ::rowsShown) { it.size > NOTE && it[NOTE].text == "Note: $note" }
			val before = onActivity(scenario, ::shown)

			// ActivityScenario launches no activity while "Don't keep activities" is on.
			alwaysFinish(true)
			try {
				instrumentation.uiAutomation.performGlobalAction(AccessibilityService.GLOBAL_ACTION_HOME)
				await({ "the activity to be destroyed, where it is ${scenario.state}" }) { scenario.state == Lifecycle.State.DESTROYED }
			} finally {
				alwaysFinish(false)
			}
			counts to before
		}

		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (resumes, pauses) = counts
			val status = "Resumed: resumed ${resumes + 1} times, paused ${pauses + 1} times"
			texts(scenario, ::rowsShown) { it.size > NOTE && it[STATUS].text == status && it[NOTE].text == "Note: $note" }
			await({ "the activity to show $before, where it shows ${onActivity(scenario, ::shown)}" }) {
				onActivity(scenario, ::shown) == before
			}
		}
	}

	@Test
	fun theAppHearsOfEachPauseAndResumeOfTheActivityThatShowsItAndOfNoOther() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (resumes, pauses) = counts(texts(scenario) { it.size > NOTE && it[STATUS].text.startsWith("Resumed:") }[STATUS].text)

			// An activity of the app's own process, which the flavor's manifest declares, is
			// resumed in front of this one and paused and destroyed when it finishes.
			val intent = Intent(instrumentation.targetContext, Activity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
			val other = instrumentation.startActivitySync(intent)
			instrumentation.runOnMainSync { other.finish() }
			await({ "the other activity to be destroyed" }) { other in inStage(Stage.DESTROYED) }
			awaitStatus(scenario, "Resumed: resumed ${resumes + 1} times, paused ${pauses + 1} times")

			// STARTED puts an activity of the test's process in front, which pauses this one.
			scenario.moveToState(Lifecycle.State.STARTED)
			awaitStatus(scenario, "Paused: resumed ${resumes + 1} times, paused ${pauses + 2} times")
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun theAppHearsWhenItsActivityIsStoppedAndStartedAndWhenAndroidAsksItToFreeMemory() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val shown = texts(scenario) { it.size > TRIM && it[STATUS].text.startsWith("Resumed:") }
			val (starts, stops) = Regex("""started (\d+) times, stopped (\d+) times""").find(shown[STARTS].text)!!.destructured
			assertEquals("Last memory trim: none", shown[TRIM].text)

			// CREATED puts an activity of the test's process in front that covers this one, which stops it.
			scenario.moveToState(Lifecycle.State.CREATED)
			scenario.moveToState(Lifecycle.State.RESUMED)
			val started = "Started: started ${starts.toInt() + 1} times, stopped ${stops.toInt() + 1} times"
			texts(scenario) { it.size > TRIM && it[STARTS].text == started }

			shell("am send-trim-memory ${instrumentation.targetContext.applicationInfo.processName} RUNNING_LOW")
			texts(scenario) { it.size > TRIM && it[TRIM].text == "Last memory trim: RunningLow" }
		}
	}

	@Test
	fun anActivitySavesTheNoteAsTheAppKeepsItForTheProcessThatAndroidStartsAgain() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = texts(scenario) { it.size > NOTE }[NOTE].text
			val typed = "saved ${SystemClock.uptimeMillis() % 1000}"
			scenario.onActivity { activity ->
				input(activity).requestFocus()
				type(activity, typed)
			}
			val note = texts(scenario) { it.size > NOTE && typed in it[NOTE].text }[NOTE].text
			awaitSaved(scenario, note.removePrefix("Note: "))

			// The other tests find the note as it was.
			scenario.onActivity { activity -> repeat(typed.length) { press(activity, KeyEvent.KEYCODE_DEL) } }
			texts(scenario) { it.size > NOTE && it[NOTE].text == before }
			awaitSaved(scenario, before.removePrefix("Note: "))
		}
	}

	@Test
	fun aWindowThatTheAppRemovesAndOpensAgainStartsOverInItsView() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { it.size > NOTE }
			val scrolled = onActivity(scenario) { activity -> items(activity).also { it.scrollTo(0, ITEMS_SCROLLED) } }
			scenario.onActivity { activity -> click(activity, START_OVER) }
			await({ "the items to be shown again from their start" }) {
				onActivity(scenario) { activity ->
					val items = search(activity.findViewById(android.R.id.content), NestedScrollView::class.java)
					items != null && items !== scrolled && items.scrollY == 0
				}
			}
		}
	}

	private fun awaitSaved(scenario: ActivityScenario<GpuiActivity>, note: String) {
		await({ "the activity to save \"$note\", where it saves \"${onActivity(scenario, ::saved)}\"" }) {
			onActivity(scenario, ::saved) == note
		}
	}

	private fun saved(activity: GpuiActivity): String? {
		val state = Bundle()
		instrumentation.callActivityOnSaveInstanceState(activity, state)
		return state.getString("io.github.namecallfilter.gpui.SAVED_STATE")
	}

	@Test
	fun aKeyboardCanFocusTheListWhoseRowsTakeNoFocusAndScrollIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::rowsShown) { it.size > NOTE }
			val first = onActivity(scenario) { text(it, slots(it).first()) }
			scenario.onActivity { activity ->
				assertTrue("the list takes focus", list(activity).requestFocus())
				press(activity, KeyEvent.KEYCODE_PAGE_DOWN)
			}
			await({ "the list to scroll down from \"$first\"" }) {
				onActivity(scenario) { rowsShown(it) && text(it, slots(it).first()) != first }
			}
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun aViewAttachedAgainWhileItsActivityIsPausedTellsTheAppNothingUntilItIsResumed() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (resumes, pauses) = counts(texts(scenario) { it.size > NOTE && it[STATUS].text.startsWith("Resumed:") }[STATUS].text)
			scenario.moveToState(Lifecycle.State.STARTED)
			val paused = "Paused: resumed $resumes times, paused ${pauses + 1} times"
			awaitStatus(scenario, paused)

			// An activity that Android makes while another is in front of it is resumed and then paused,
			// so only a view that attaches again stays paused from attaching to the next resume.
			scenario.onActivity { activity ->
				reattach(activity)
			}
			instrumentation.waitForIdleSync()
			awaitStatus(scenario, paused, ::given)
			scenario.onActivity { list(it).scrollBy(0, ROWS_SCROLLED) }
			instrumentation.waitForIdleSync()
			// The rows come in a batch that the app makes after it heard what the view told it as it attached.
			awaitStatus(scenario, paused, ::rowsShown)

			scenario.moveToState(Lifecycle.State.RESUMED)
			awaitStatus(scenario, "Resumed: resumed ${resumes + 1} times, paused ${pauses + 1} times")
		}
	}

	private fun awaitStatus(scenario: ActivityScenario<GpuiActivity>, status: String, settled: (GpuiActivity) -> Boolean = { true }) {
		await({ "the app to say \"$status\", where it says \"${onActivity(scenario) { text(it, it.findViewById(android.R.id.content)) }}\"" }) {
			onActivity(scenario) { settled(it) && text(it, it.findViewById(android.R.id.content)) == status }
		}
	}

	private fun inStage(stage: Stage): List<Activity> {
		var activities = emptyList<Activity>()
		instrumentation.runOnMainSync { activities = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(stage).toList() }
		return activities
	}

	private data class Shown(val itemsScrolled: Int, val firstRow: String?, val firstRowTop: Int, val focused: String?)

	private fun shown(activity: GpuiActivity): Shown {
		val first = slots(activity).first()
		val focused = activity.currentFocus as? EditText
		return Shown(items(activity).scrollY, text(activity, first), first.top, focused?.text?.toString())
	}

	private fun counts(status: String): Pair<Int, Int> {
		val (resumes, pauses) = Regex("""resumed (\d+) times, paused (\d+) times""").find(status)!!.destructured
		return resumes.toInt() to pauses.toInt()
	}

	private fun items(activity: GpuiActivity): NestedScrollView = find(activity.findViewById(android.R.id.content), NestedScrollView::class.java)

	private fun input(activity: GpuiActivity): EditText = find(activity.findViewById(android.R.id.content), EditText::class.java)

	private fun <T : View> find(view: View, kind: Class<T>): T =
		checkNotNull(search(view, kind)) { "the activity shows no ${kind.simpleName}" }

	private fun <T : View> search(view: View, kind: Class<T>): T? {
		if (kind.isInstance(view)) return kind.cast(view)
		if (view !is ViewGroup) return null
		return (0 until view.childCount).firstNotNullOfOrNull { search(view.getChildAt(it), kind) }
	}

	private fun text(activity: GpuiActivity, view: View): String? =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT)
			.firstOrNull { isWithin(it.host, view) }?.text

	private fun isWithin(view: View, ancestor: View): Boolean {
		var cur: View? = view
		while (cur != null) {
			if (cur === ancestor) return true
			cur = cur.parent as? View
		}
		return false
	}

	// Uses IActivityManager rather than `settings put always_finish_activities`, which only takes effect after reboot.
	private fun alwaysFinish(always: Boolean) {
		val automation = instrumentation.uiAutomation
		automation.adoptShellPermissionIdentity("android.permission.SET_ALWAYS_FINISH")
		try {
			val service = Class.forName("android.app.ActivityManager").getMethod("getService").invoke(null)
			val manager = Class.forName("android.app.IActivityManager")
			manager.getMethod("setAlwaysFinish", Boolean::class.javaPrimitiveType).invoke(service, always)
		} finally {
			automation.dropShellPermissionIdentity()
		}
	}

	private fun await(what: () -> String, done: () -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!done()) {
			check(SystemClock.uptimeMillis() < deadline) { "waited ten seconds for ${what()}" }
			SystemClock.sleep(16)
		}
	}

	private companion object {
		const val STATUS = 0
		const val NOTE = 1
		const val STARTS = 2
		const val TRIM = 3

		const val ITEMS_SCROLLED = 301
		const val ROWS_SCROLLED = 3001
		const val START_OVER = "Start over"
	}
}
