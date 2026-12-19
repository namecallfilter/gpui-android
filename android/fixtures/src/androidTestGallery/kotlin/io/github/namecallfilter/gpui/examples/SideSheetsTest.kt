package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class SideSheetsTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun theModalSheetOpensAtTheRightEdgeOverTheWindowAndATapOnTheScrimClosesIt() = show { scenario ->
		tap(text(scenario, "Open the modal side sheet"))
		awaitOpen(scenario)
		now { activity ->
			val view = checkNotNull(sheet(activity, MODAL))
			val sheet = onScreen(view)
			val window = onScreen(activity.findViewById(android.R.id.content))
			assertEquals("the sheet is at the window's right edge", window.right, sheet.right)
			assertTrue("the sheet is 256 dp wide, at ${sheet.width()} px", abs(sheet.width() - dp(activity, 256)) <= 1)
			assertTrue("the sheet is as tall as the window, ${sheet.height()} px of ${window.height()}", abs(sheet.height() - window.height()) <= 1)
			assertEquals("the sheet is a pane titled Side Sheet", "Side Sheet", view.accessibilityPaneTitle?.toString())
		}
		val (x, y) = now { activity ->
			val sheet = onScreen(checkNotNull(sheet(activity, MODAL)))
			(onScreen(activity.findViewById(android.R.id.content)).left + sheet.left) / 2 to sheet.centerY()
		}
		tap(x, y)
		awaitClosed(scenario)
	}

	@Test
	fun aDragRightOnTheModalSheetClosesIt() = show { scenario ->
		tap(text(scenario, "Open the modal side sheet"))
		awaitOpen(scenario)
		val sheet = now { activity ->
			val sheet = onScreen(checkNotNull(sheet(activity, MODAL)))
			val x = sheet.left + dp(activity, 40)
			Text("", Rect(x, sheet.centerY(), x, sheet.centerY()))
		}
		dragSlowly(sheet, now { dp(it, 200) })
		awaitClosed(scenario)
	}

	@Test
	fun backTheCloseButtonAndApplyCloseTheModalSheet() = show { scenario ->
		tap(text(scenario, "Open the modal side sheet"))
		awaitOpen(scenario)
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
		awaitClosed(scenario)

		tap(text(scenario, "Open the modal side sheet"))
		awaitOpen(scenario)
		tap(Text("", now { onScreen(described(it, "Close")) }))
		awaitClosed(scenario)

		tap(text(scenario, "Open the modal side sheet"))
		awaitOpen(scenario)
		tap(text(scenario, "Apply"))
		awaitClosed(scenario)
	}

	@Test
	fun theStandardSheetNarrowsTheContentBesideItByItsWidth() = show { scenario ->
		val before = now { onScreen(textNode(it, "Main content")).centerX() }
		tap(text(scenario, "Open the standard side sheet"))
		texts(scenario) { texts -> texts.any { it.text == "The modal side sheet closed, the standard side sheet open" } }
		await("the content to have moved left by half the sheet's width") {
			now { activity ->
				val sheet = sheet(activity, STANDARD) ?: return@now false
				abs(before - onScreen(textNode(activity, "Main content")).centerX() - sheet.width / 2) <= 1
			}
		}
		now { activity ->
			val view = checkNotNull(sheet(activity, STANDARD))
			assertTrue("the sheet is 256 dp wide, at ${view.width} px", abs(view.width - dp(activity, 256)) <= 1)
			assertEquals("the sheet is a pane titled Side Sheet", "Side Sheet", view.accessibilityPaneTitle?.toString())
		}
		tap(text(scenario, "Close the standard side sheet"))
		await("the standard side sheet to be hidden") { now { sheet(it, STANDARD) == null } }
		await("the content to be back") { now { onScreen(textNode(it, "Main content")).centerX() } == before }
	}

	// Android shows a gesture's progress to a callback from Android 14 on.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureFromTheRightWidensAndShortensTheModalSheetAndClosesItOnceItCompletes() = byGestures { scenario ->
		choose("Side sheets")
		texts(scenario) { texts -> texts.any { it.text == CLOSED } }
		tap(text(scenario, "Open the modal side sheet"))
		awaitOpen(scenario)
		EdgeFinger(scenario, fromRight = true).use { finger ->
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
	fun fromRightToLeftTheModalSheetOpensAtTheLeftEdge() = inArabic {
		show { scenario ->
			tap(text(scenario, "Open the modal side sheet"))
			awaitOpen(scenario)
			now { activity ->
				val sheet = onScreen(checkNotNull(sheet(activity, MODAL)))
				assertEquals("the sheet is at the window's left edge", onScreen(activity.findViewById(android.R.id.content)).left, sheet.left)
			}
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			awaitClosed(scenario)
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Side sheets")
			texts(scenario) { texts -> texts.any { it.text == CLOSED } }
			check(scenario)
		}
	}

	private fun awaitOpen(scenario: ActivityScenario<GpuiActivity>) {
		texts(scenario) { texts -> texts.any { it.text == "The modal side sheet open, the standard side sheet closed" } }
		await("the modal side sheet to be all in the window") {
			now { activity ->
				val sheet = sheet(activity, MODAL) ?: return@now false
				val window = onScreen(activity.findViewById(android.R.id.content))
				val at = onScreen(sheet)
				at.left == window.left || at.right == window.right
			}
		}
	}

	private fun awaitClosed(scenario: ActivityScenario<GpuiActivity>) {
		texts(scenario, { sheet(it, MODAL) == null }) { texts -> texts.any { it.text == CLOSED } }
	}

	private fun sheet(activity: GpuiActivity, heading: String): View? {
		val text = textNodeOrNull(activity, heading) ?: return null
		return generateSequence<View>(text.host) { it.parent as? View }.firstOrNull { it.accessibilityPaneTitle != null }?.takeIf { it.isShown }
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
		const val MODAL = "Filters"
		const val STANDARD = "Details"

		const val CLOSED = "The modal side sheet closed, the standard side sheet closed"

		const val DRAG_STEPS = 20
	}
}
