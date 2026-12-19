package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class NavigationDrawersTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun theModalDrawerOpensAtTheLeftEdgeOverTheWindowAndATapOnTheScrimClosesIt() = show { scenario ->
		tap(text(scenario, "Open the modal drawer"))
		awaitOpen(scenario)
		now { activity ->
			val sheet = onScreen(checkNotNull(sheet(activity, MODAL)))
			val window = onScreen(activity.findViewById(android.R.id.content))
			assertEquals("the sheet is at the window's left edge", window.left, sheet.left)
			assertTrue("the sheet is 360 dp wide, at ${sheet.width()} px", abs(sheet.width() - dp(activity, 360)) <= 1)
			assertTrue("the sheet is as tall as the window, ${sheet.height()} px of ${window.height()}", abs(sheet.height() - window.height()) <= 1)
		}
		val (x, y) = now { activity ->
			val sheet = onScreen(checkNotNull(sheet(activity, MODAL)))
			(sheet.right + onScreen(activity.findViewById(android.R.id.content)).right) / 2 to sheet.centerY()
		}
		tap(x, y)
		awaitClosed(scenario)
	}

	@Test
	fun aDragRightOnTheBoxOpensTheModalDrawerAndOneLeftOnItsSheetClosesIt() = show { scenario ->
		val box = text(scenario, "Swipe right to open")
		dragSlowly(box, now { dp(it, 240) })
		awaitOpen(scenario)
		val sheet = now { activity ->
			val sheet = onScreen(checkNotNull(sheet(activity, MODAL)))
			val x = sheet.right - dp(activity, 40)
			Text("", Rect(x, sheet.centerY(), x, sheet.centerY()))
		}
		dragSlowly(sheet, -now { dp(it, 240) })
		awaitClosed(scenario)
	}

	@Test
	fun backAndAClickOnAnItemCloseTheModalDrawer() = show { scenario ->
		tap(text(scenario, "Open the modal drawer"))
		awaitOpen(scenario)
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
		awaitClosed(scenario)

		tap(text(scenario, "Open the modal drawer"))
		awaitOpen(scenario)
		tap(Text("", now { onScreen(item(checkNotNull(sheet(it, MODAL)), "Outbox")) }))
		texts(scenario) { texts -> texts.any { it.text == "Selected: Outbox in the modal drawer, the modal drawer closed" } }
		assertFalse("the drawer is closed", now { sheet(it, MODAL) != null })
	}

	@Test
	fun theDismissibleDrawerPushesItsContentRightByItsSheetsWidth() = show { scenario ->
		val before = now { onScreen(textNode(it, "Dismissible content")).left }
		tap(text(scenario, "Open the dismissible drawer"))
		texts(scenario) { texts -> texts.any { it.text == "Close the dismissible drawer" } }
		await("the content to have moved right by the sheet's width") {
			now { activity ->
				val sheet = sheet(activity, DISMISSIBLE) ?: return@now false
				abs(onScreen(textNode(activity, "Dismissible content")).left - before - sheet.width) <= 1
			}
		}
		now { activity ->
			assertTrue("the sheet is 360 dp wide, at ${checkNotNull(sheet(activity, DISMISSIBLE)).width} px", abs(checkNotNull(sheet(activity, DISMISSIBLE)).width - dp(activity, 360)) <= 1)
		}
		tap(text(scenario, "Close the dismissible drawer"))
		await("the dismissible drawer's sheet to be hidden") { now { sheet(it, DISMISSIBLE) == null } }
		await("the content to be back") { now { onScreen(textNode(it, "Dismissible content")).left } == before }
	}

	@Test
	fun theItemsAreTabsThatTellServicesWhichIsSelected() = show { scenario ->
		// The permanent drawer can be below the screen, where a finger cannot reach it.
		now { click(item(checkNotNull(sheet(it, PERMANENT)), "Favorites"), "Favorites") }
		texts(scenario) { texts -> texts.any { it.text == "Selected: Favorites in the permanent drawer, the modal drawer closed" } }
		now { activity ->
			val sheet = checkNotNull(sheet(activity, PERMANENT))
			assertEquals("the sheet is a pane titled Navigation menu", "Navigation menu", sheet.accessibilityPaneTitle?.toString())
			val favorites = item(sheet, "Favorites").createAccessibilityNodeInfo()
			assertTrue("Favorites is selected", favorites.isSelected)
			assertEquals("Favorites is a tab", "Tab", AccessibilityNodeInfoCompat.wrap(favorites).roleDescription?.toString())
			assertFalse("Inbox is not selected", item(sheet, "Inbox").createAccessibilityNodeInfo().isSelected)
		}
	}

	// Android shows a gesture's progress to a callback from Android 14 on.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureFromTheLeftWidensAndShortensTheModalDrawersSheetAndClosesItOnceItCompletes() = byGestures { scenario ->
		choose("Navigation drawers")
		texts(scenario) { texts -> texts.any { it.text == CLOSED } }
		tap(text(scenario, "Open the modal drawer"))
		awaitOpen(scenario)
		EdgeFinger(scenario, fromRight = false).use { finger ->
			finger.moveTo(1 / 3f)
			await("the gesture to widen the sheet and shorten it") {
				now { activity -> checkNotNull(sheet(activity, MODAL)).let { it.scaleX > 1f && it.scaleY < 1f } }
			}
		}
		awaitClosed(scenario)
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	fun fromRightToLeftTheModalDrawerOpensAtTheRightEdgeAndADragLeftOpensIt() = inArabic {
		show { scenario ->
			val box = text(scenario, "Swipe right to open")
			dragSlowly(box, -now { dp(it, 240) })
			awaitOpen(scenario)
			now { activity ->
				val sheet = onScreen(checkNotNull(sheet(activity, MODAL)))
				assertEquals("the sheet is at the window's right edge", onScreen(activity.findViewById(android.R.id.content)).right, sheet.right)
			}
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			awaitClosed(scenario)
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Navigation drawers")
			texts(scenario) { texts -> texts.any { it.text == CLOSED } }
			check(scenario)
		}
	}

	private fun awaitOpen(scenario: ActivityScenario<GpuiActivity>) {
		texts(scenario) { texts -> texts.any { it.text == OPEN } }
		await("the modal drawer's sheet to be all in the window") {
			now { activity ->
				val sheet = sheet(activity, MODAL) ?: return@now false
				val window = onScreen(activity.findViewById(android.R.id.content))
				val at = onScreen(sheet)
				at.left == window.left || at.right == window.right
			}
		}
	}

	private fun awaitClosed(scenario: ActivityScenario<GpuiActivity>) {
		texts(scenario, { sheet(it, MODAL) == null }) { texts -> texts.any { it.text.endsWith(", the modal drawer closed") } }
	}

	private fun sheet(activity: GpuiActivity, heading: String): View? {
		val text = textNodeOrNull(activity, heading) ?: return null
		return generateSequence<View>(text.host) { it.parent as? View }.firstOrNull { it.accessibilityPaneTitle != null }?.takeIf { it.isShown }
	}

	private fun item(sheet: View, label: String): View {
		val host = generateSequence(sheet) { it.parent as? View }.filterIsInstance<io.github.namecallfilter.gpui.GpuiView>().first()
		val text = host.inspectNodes(io.github.namecallfilter.gpui.GpuiView.FlatInspection.KIND_TEXT).first { node ->
			node.text == label && generateSequence<View>(node.host) { it.parent as? View }.any { it === sheet }
		}
		return generateSequence<View>(text.host) { it.parent as? View }.first { it.createAccessibilityNodeInfo().isSelected || it.isClickable }
	}

	private fun dragSlowly(from: Text, dx: Int) {
		val down = SystemClock.uptimeMillis()
		val at = { moved: Int -> Text("", Rect(from.bounds).apply { offset(moved, 0) }) }
		touch(at(0), MotionEvent.ACTION_DOWN, down)
		for (step in 1..DRAG_STEPS) {
			SystemClock.sleep(25)
			touch(at(dx * step / DRAG_STEPS), MotionEvent.ACTION_MOVE, down)
		}
		SystemClock.sleep(150)
		touch(at(dx), MotionEvent.ACTION_MOVE, down)
		touch(at(dx), MotionEvent.ACTION_UP, down)
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		texts(scenario) { texts -> texts.any { it.text == label } }.first { it.text == label }

	private fun dp(activity: GpuiActivity, dp: Int): Int = (dp * activity.resources.displayMetrics.density).roundToInt()

	private companion object {
		const val MODAL = "Mail, modal"
		const val DISMISSIBLE = "Mail, dismissible"
		const val PERMANENT = "Mail, permanent"

		const val CLOSED = "Selected: Inbox in the modal drawer, the modal drawer closed"
		const val OPEN = "Selected: Inbox in the modal drawer, the modal drawer open"

		const val DRAG_STEPS = 20
	}
}
