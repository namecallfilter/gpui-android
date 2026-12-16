package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

private const val MOVED_BY = 2

private const val SLOWER = 10

@RunWith(AndroidJUnit4::class)
class TasksTest {
	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun aRemovedTaskFadesWhereItWasHiddenFromServicesAndThenGoes() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tasks = started(scenario)
			val top = tasks.first()
			val slot = onActivity(scenario) { slotOf(it, top) }
			withAnimators(scenario, SLOWER) {
				onActivity(scenario) { click(it, "Remove") }

				await("$top to fade") { now { slot.alpha < 1f } }
				assertSame("$top is drawn as it fades", slot, now { slotOf(it, top) })
				assertEquals("$top fades where it was", 0, now { slot.top })
				assertFalse("services are not told of $top as it fades", top in asAScreenReader { accessibleTexts() })

				await("$top to go") { now { textViewOrNull(it, top) == null } }
			}
			await("the tasks to settle") { onActivity(scenario) { settled(it) } }
			assertEquals("the tasks below move up in its place", tasks.drop(1), onActivity(scenario) { order(it) }.take(tasks.size - 1))
		}
	}

	@Test
	fun aMovedTaskKeepsItsViewsAndSlidesToItsPlace() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tasks = started(scenario)
			val top = tasks.first()
			val text = onActivity(scenario) { textView(it, top) }
			val place = onActivity(scenario) { slotOf(it, tasks[MOVED_BY]).top }
			withAnimators(scenario, SLOWER) {
				onActivity(scenario) { click(it, "Move") }

				await("$top to slide") { now { slotOf(it, top).translationY != 0f } }
				await("$top to come to its place") { now { slotOf(it, top).let { slot -> slot.translationY == 0f && slot.top == place } } }
			}
			await("the tasks to settle") { onActivity(scenario) { settled(it) } }
			assertSame("$top keeps its views", text, onActivity(scenario) { textView(it, top) })
			val moved = tasks.drop(1).take(MOVED_BY) + top + tasks.drop(MOVED_BY + 1)
			assertEquals("the tasks it passes move up a place", moved, onActivity(scenario) { order(it) }.take(tasks.size))
		}
	}

	@Test
	fun changesMadeWhileTheListAnimatesSettleInTheirOrder() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tasks = started(scenario)
			withAnimators(scenario, SLOWER) {
				// The clicks come one after another, each while the list animates the changes before it.
				for (change in listOf("Add", "Move", "Remove", "Add", "Move")) now { click(it, change) }

				// The first task that "Add" adds is moved, the top task removed, and the second added task moved after it.
				await("the changes to settle") {
					now { activity -> !(list(activity) as RecyclerView).isAnimating && order(activity).let { it.size > 3 && it[0] == tasks[1] && it[3] == tasks[2] } }
				}
			}
			await("the tasks to settle") { onActivity(scenario) { settled(it) } }
			val order = onActivity(scenario) { order(it) }
			val added = order[1].removePrefix("Task ").toInt()
			assertFalse("${order[1]} was added", order[1] in tasks)
			assertEquals(
				"the tasks are in the order the changes leave them",
				(listOf(tasks[1], "Task $added", "Task ${added + 1}") + tasks.drop(2)).take(tasks.size),
				order.take(tasks.size),
			)
			assertNull("${tasks[0]} has gone", onActivity(scenario) { textViewOrNull(it, tasks[0]) })
		}
	}

	@Test
	fun aTaskThatIsHeldFollowsTheFingerAndStaysWhereItIsLetGoOfAsTheAppHasIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tasks = started(scenario)
			val top = tasks.first()
			val text = onActivity(scenario) { textView(it, top) }
			val bounds = texts(scenario) { texts -> texts.any { it.text == tasks[4] } }
			val from = bounds.first { it.text == top }.bounds
			// A dragged row passes another once its far edge does, so the finger stops past the fourth task's middle.
			val toY = (bounds.first { it.text == tasks[3] }.bounds.exactCenterY() + bounds.first { it.text == tasks[4] }.bounds.exactCenterY()) / 2
			val x = from.exactCenterX()

			val down = SystemClock.uptimeMillis()
			fun finger(action: Int, y: Float) {
				val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
				event.source = InputDevice.SOURCE_TOUCHSCREEN
				inject(event)
				event.recycle()
			}
			finger(MotionEvent.ACTION_DOWN, from.exactCenterY())
			SystemClock.sleep(ViewConfiguration.getLongPressTimeout() + 300L)
			val steps = 10
			for (step in 1..steps) {
				finger(MotionEvent.ACTION_MOVE, from.exactCenterY() + (toY - from.exactCenterY()) * step / steps)
				SystemClock.sleep(30)
			}
			val held = onActivity(scenario) { activity -> Rect().also { slotOf(activity, top).getGlobalVisibleRect(it) } }
			finger(MotionEvent.ACTION_UP, toY)

			assertTrue("$top follows the finger: it is at $held", held.contains(x.toInt(), toY.toInt()))
			await("the tasks to settle") { onActivity(scenario) { settled(it) && order(it).take(4) == tasks.drop(1).take(3) + top } }
			assertSame("$top keeps its views", text, onActivity(scenario) { textView(it, top) })

			// The app moved its own tasks as the list moved them, so "Move" moves the task now at the top.
			onActivity(scenario) { click(it, "Move") }
			val moved = listOf(tasks[2], tasks[3], tasks[1], top) + tasks.drop(4)
			await("the top task to move") { onActivity(scenario) { settled(it) && order(it).take(tasks.size) == moved.take(tasks.size) } }
		}
	}

	private fun started(scenario: ActivityScenario<GpuiActivity>): List<String> {
		await("the tasks to be shown") { onActivity(scenario) { rowsShown(it) } }
		scenario.onActivity { list(it).scrollBy(0, -3_000_000) }
		await("the list to be at its top") { onActivity(scenario) { settled(it) && slots(it).minOf(View::getTop) == 0 } }
		return onActivity(scenario) { order(it) }
	}

	private fun settled(activity: GpuiActivity) =
		!(list(activity) as RecyclerView).isAnimating && rowsShown(activity) && slots(activity).all { it.alpha == 1f && it.translationY == 0f }

	private fun slotOf(activity: GpuiActivity, task: String): ViewGroup {
		val list = list(activity)
		var view = textView(activity, task)
		while (view.parent !== list) view = view.parent as View
		return view as ViewGroup
	}

	private fun order(activity: GpuiActivity): List<String> = slots(activity).sortedBy(View::getTop).mapNotNull(::taskIn)

	private fun taskIn(view: View): String? =
		if (view is ViewGroup) {
			(0 until view.childCount).firstNotNullOfOrNull { taskIn(view.getChildAt(it)) }
		} else {
			view.createAccessibilityNodeInfo().text?.toString()
		}
}
