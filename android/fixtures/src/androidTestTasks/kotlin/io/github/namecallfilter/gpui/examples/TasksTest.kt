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
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

private const val MOVED_BY = 2

private const val HINT = "Hold a task to move it"

private const val MOVE_UP = "Move up"
private const val MOVE_DOWN = "Move down"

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
			val text = onActivity(scenario) { textNode(it, top).nodeId }
			val place = onActivity(scenario) { slotOf(it, tasks[MOVED_BY]).top }
			withAnimators(scenario, SLOWER) {
				onActivity(scenario) { click(it, "Move") }

				await("$top to slide") { now { slotOf(it, top).translationY != 0f } }
				await("$top to come to its place") { now { slotOf(it, top).let { slot -> slot.translationY == 0f && slot.top == place } } }
			}
			await("the tasks to settle") { onActivity(scenario) { settled(it) } }
			assertEquals("$top keeps its views", text, onActivity(scenario) { textNode(it, top).nodeId })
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
			assertNull("${tasks[0]} has gone", onActivity(scenario) { textNodeOrNull(it, tasks[0]) })
		}
	}

	@Test
	fun aTaskThatIsHeldFollowsTheFingerAndStaysWhereItIsLetGoOfAsTheAppHasIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tasks = started(scenario)
			val top = tasks.first()
			val text = onActivity(scenario) { textNode(it, top).nodeId }
			val bounds = texts(scenario) { texts -> texts.any { it.text == tasks[4] } }
			val from = bounds.first { it.text == top }.bounds
			// A dragged row passes another once its far edge does, so the finger stops past the fourth task's middle.
			val toY = (bounds.first { it.text == tasks[3] }.bounds.exactCenterY() + bounds.first { it.text == tasks[4] }.bounds.exactCenterY()) / 2
			var held = Rect()
			drag(from, toY) { held = onActivity(scenario) { activity -> Rect().also { slotOf(activity, top).getGlobalVisibleRect(it) } } }

			assertTrue("$top follows the finger: it is at $held", held.contains(from.centerX(), toY.toInt()))
			await("the tasks to settle") { onActivity(scenario) { settled(it) && order(it).take(4) == tasks.drop(1).take(3) + top } }
			assertEquals("$top keeps its views", text, onActivity(scenario) { textNode(it, top).nodeId })

			// The app moved its own tasks as the list moved them, so "Move" moves the task now at the top.
			onActivity(scenario) { click(it, "Move") }
			val moved = listOf(tasks[2], tasks[3], tasks[1], top) + tasks.drop(4)
			await("the top task to move") { onActivity(scenario) { settled(it) && order(it).take(tasks.size) == moved.take(tasks.size) } }
		}
	}

	@Test
	fun aTaskTouchedOnItsHandleLiftsAtOnceFollowsTheFingerAndIsLaidBackDownWhereItIsLetGoOf() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tasks = started(scenario)
			val top = tasks.first()
			val bounds = texts(scenario) { texts -> texts.any { it.text == tasks[4] } }
			val handle = onActivity(scenario) { activity -> Rect().also { handleOf(activity, top).getGlobalVisibleRect(it) } }
			val toY = (bounds.first { it.text == tasks[3] }.bounds.exactCenterY() + bounds.first { it.text == tasks[4] }.bounds.exactCenterY()) / 2
			val held = Rect()
			var lifted = 0f to false
			drag(handle, toY, hold = 0) {
				scenario.onActivity { activity ->
					val slot = slotOf(activity, top)
					slot.getGlobalVisibleRect(held)
					lifted = slot.translationZ to slot.clipToOutline
				}
			}

			assertTrue("$top follows the finger: it is at $held", held.contains(handle.centerX(), toY.toInt()))
			assertTrue("$top is lifted, with its corners rounded, while it is held: $lifted", lifted.first > 0f && lifted.second)
			await("the tasks to settle") { onActivity(scenario) { settled(it) && order(it).take(4) == tasks.drop(1).take(3) + top } }
			assertEquals("$top is laid back down", 0f to false, onActivity(scenario) { slotOf(it, top).let { slot -> slot.translationZ to slot.clipToOutline } })

			// The app moved its own tasks as the list moved them, so "Move" moves the task now at the top.
			onActivity(scenario) { click(it, "Move") }
			val moved = listOf(tasks[2], tasks[3], tasks[1], top) + tasks.drop(4)
			await("the top task to move") { onActivity(scenario) { settled(it) && order(it).take(tasks.size) == moved.take(tasks.size) } }
		}
	}

	@Test
	fun servicesMoveATaskAPlaceAmongTheTasksAndTheListMovesItOnceTheAppHasIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tasks = started(scenario)
			val top = tasks.first()
			assertEquals("the top task moves only down", listOf(MOVE_DOWN), onActivity(scenario) { moves(slotOf(it, top)) })
			assertEquals(listOf(MOVE_UP, MOVE_DOWN), onActivity(scenario) { moves(slotOf(it, tasks[1])) })
			// Services focus a task itself, which can be clicked, rather than its slot.
			val task = onActivity(scenario) { activity -> element(activity, tasks[1]).also { assertSame(slotOf(activity, tasks[1]), it.parent) } }
			assertEquals(listOf(MOVE_UP, MOVE_DOWN), onActivity(scenario) { moves(task) })

			assertTrue(onActivity(scenario) { move(slotOf(it, top), MOVE_DOWN) })
			await("$top to move down a place") { onActivity(scenario) { settled(it) && order(it).take(3) == listOf(tasks[1], top, tasks[2]) } }
			assertTrue(onActivity(scenario) { move(element(it, tasks[2]), MOVE_UP) })
			await("${tasks[2]} to move up a place") { onActivity(scenario) { settled(it) && order(it).take(3) == listOf(tasks[1], tasks[2], top) } }

			// The app moved its own tasks as the list moved them, so "Move" moves the task now at the top.
			onActivity(scenario) { click(it, "Move") }
			val moved = listOf(tasks[2], top, tasks[1]) + tasks.drop(3)
			await("the top task to move") { onActivity(scenario) { settled(it) && order(it).take(tasks.size) == moved.take(tasks.size) } }
		}
	}

	@Test
	fun theHintAfterTheTasksIsNotDraggedOrMovedAndNoTaskIsDroppedOrMovedOntoIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			started(scenario)
			scenario.onActivity { list(it).scrollBy(0, 3_000_000) }
			await("the list to be at its end") { onActivity(scenario) { settled(it) && order(it).lastOrNull() == HINT } }
			val order = onActivity(scenario) { order(it) }
			val last = order[order.size - 2]
			assertEquals("the hint offers no moves", emptyList<String>(), onActivity(scenario) { moves(slotOf(it, HINT)) })
			assertEquals("the last task moves only up", listOf(MOVE_UP), onActivity(scenario) { moves(slotOf(it, last)) })

			val bounds = texts(scenario) { texts -> texts.any { it.text == HINT } }
			val task = bounds.first { it.text == last }.bounds
			val hint = bounds.first { it.text == HINT }.bounds
			var lifted = 0f
			drag(task, hint.bottom - 1f) { lifted = onActivity(scenario) { slotOf(it, last).translationY } }
			assertTrue("$last follows the finger", lifted > 0f)
			await("$last to go back") { onActivity(scenario) { settled(it) } }
			assertEquals("$last stays before the hint", order, onActivity(scenario) { order(it) })

			drag(hint, task.exactCenterY()) { lifted = onActivity(scenario) { slotOf(it, HINT).translationY } }
			assertEquals("the hint is not lifted", 0f, lifted)
			await("the rows to settle") { onActivity(scenario) { settled(it) } }
			assertEquals("the hint stays last", order, onActivity(scenario) { order(it) })
		}
	}

	// Presses the middle of `from` for `hold` ms, moves the finger to `toY`, runs `held` and lets go there.
	private fun drag(from: Rect, toY: Float, hold: Long = ViewConfiguration.getLongPressTimeout() + 300L, held: () -> Unit) {
		val x = from.exactCenterX()
		val down = SystemClock.uptimeMillis()
		fun finger(action: Int, y: Float) {
			val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
			event.source = InputDevice.SOURCE_TOUCHSCREEN
			inject(event)
			event.recycle()
		}
		finger(MotionEvent.ACTION_DOWN, from.exactCenterY())
		SystemClock.sleep(hold)
		val steps = 10
		for (step in 1..steps) {
			finger(MotionEvent.ACTION_MOVE, from.exactCenterY() + (toY - from.exactCenterY()) * step / steps)
			SystemClock.sleep(30)
		}
		held()
		finger(MotionEvent.ACTION_UP, toY)
	}

	private fun moves(view: View): List<String> =
		view.createAccessibilityNodeInfo().actionList.mapNotNull { it.label?.toString() }.filter { it == MOVE_UP || it == MOVE_DOWN }

	private fun move(view: View, label: String): Boolean {
		val action = view.createAccessibilityNodeInfo().actionList.first { it.label?.toString() == label }
		return view.performAccessibilityAction(action.id, null)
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
		var view: View = textNode(activity, task).host
		while (view.parent !== list) view = view.parent as View
		return view as ViewGroup
	}

	// The handle comes last in a task, after its text.
	private fun handleOf(activity: GpuiActivity, task: String): View {
		val slot = slotOf(activity, task)
		val last = slot.getChildAt(slot.childCount - 1)
		return if (last is ViewGroup && last.childCount > 0) last.getChildAt(last.childCount - 1) else last
	}

	private fun order(activity: GpuiActivity): List<String> {
		val texts = gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT)
		return slots(activity).sortedBy(View::getTop).mapNotNull { slot ->
			texts.firstOrNull { node ->
				generateSequence<View>(node.host) { it.parent as? View }.any { it === slot }
			}?.text
		}
	}
}
