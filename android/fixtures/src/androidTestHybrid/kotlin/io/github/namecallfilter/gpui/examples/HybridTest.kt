package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.FrameLayout
import android.widget.LinearLayout
import androidx.compose.ui.platform.ComposeView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import java.lang.ref.WeakReference
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class HybridTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()
	private val device = UiDevice.getInstance(instrumentation)

	@Test
	fun theComposeViewIsAsHighAsItsContentAndTakesTouches() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val tap = device.wait(Until.findObject(By.text(HybridApp.TAP)), 10_000)
			assertNotNull("Compose shows its button", tap)
			val before = laidOut(scenario)
			assertTrue("the Compose view has its content's height, and the text is $GAP dp under it: $before", before.compose.height() > 0 && before.spaced)

			tap.click()
			assertNotNull("Compose counts the tap", device.wait(Until.findObject(By.text(HybridApp.tapped(1))), 10_000))
			assertNotNull("Compose adds a line", device.wait(Until.findObject(By.text("Line 1")), 10_000))
			await("the Compose view to grow by its new line, and the text under it to follow") {
				val after = laidOut(scenario)
				after.compose.height() > before.compose.height() && after.spaced
			}
		}
	}

	@Test
	fun theComposeViewKeepsItsViewAsTheAppMovesItIntoAnotherParentAndBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.map(Text::text) == listOf(ABOVE, BELOW, MOVE) }
			val compose = onActivity(scenario) { find(content(it), ComposeView::class.java)!! }
			var slot = onActivity(scenario) { compose.parent }
			fun move(where: String) {
				onActivity(scenario) { click(it, MOVE) }
				await("the Compose view to move $where") {
					onActivity(scenario) { compose.parent !== slot && compose.isAttachedToWindow }
				}
				slot = onActivity(scenario) { compose.parent }
				assertSame("the Compose view is not made anew", compose, onActivity(scenario) { find(content(it), ComposeView::class.java) })
			}
			move("into the box under the texts")
			move("back between the texts")
			await("the Compose view to be laid out between the texts again") { laidOut(scenario).spaced }
		}
	}

	@Test
	fun aSecondViewInTheActivityTakesTheAppAndGivesItBackAsItLeavesWithoutBeingKept() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.map(Text::text) == listOf(ABOVE, BELOW, MOVE) }
			var second = WeakReference<GpuiView>(null)
			scenario.onActivity { activity ->
				val view = GpuiView(activity)
				second = WeakReference(view)
				activity.addContentView(view, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
			}
			await("the second view to take the app from the first") {
				onActivity(scenario) { val (first, other) = views(it); shows(other) && !shows(first) }
			}

			scenario.onActivity { content(it).removeViewAt(1) }
			await("the first view to take the app back") { onActivity(scenario) { views(it).single().let(::shows) } }
			texts(scenario) { texts -> texts.map(Text::text) == listOf(ABOVE, BELOW, MOVE) }
			await("the second view to be let go of") {
				Runtime.getRuntime().gc()
				System.runFinalization()
				second.get() == null
			}
		}
	}

	@Test
	fun viewsOfTwoMoreWindowsWorkBesideTheFirstAndEachLeavesWithoutTheOthers() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.map(Text::text) == listOf(ABOVE, BELOW, MOVE) }
			val (row, panes) = onActivity(scenario) { activity ->
				val row = LinearLayout(activity)
				activity.addContentView(row, FrameLayout.LayoutParams(MATCH_PARENT, content(activity).height / 3, Gravity.BOTTOM))
				row to mapOf("left" to 1f, "right" to 2f).mapValues { (name, share) ->
					GpuiView(activity, name).also { row.addView(it, LinearLayout.LayoutParams(0, MATCH_PARENT, share)) }
				}
			}
			// The app outlives the activities of earlier tests, and has counted their taps.
			val taps = HashMap(taps(texts(scenario) { taps(it).keys == panes.keys }))
			scenario.onActivity {
				for ((name, pane) in panes) assertEquals("the width of $name", pane.width, pane.getChildAt(0).width)
				assertTrue("the panes have widths of their own", panes.getValue("left").width < panes.getValue("right").width)
			}

			fun tapOn(name: String, shown: Set<String>) {
				tap(texts(scenario) { taps(it) == taps.filterKeys(shown::contains) }.single { it.text.startsWith(name) })
				taps[name] = taps.getValue(name) + 1
				texts(scenario) { taps(it) == taps.filterKeys(shown::contains) }
			}
			for ((stays, leaves) in listOf("left" to "right", "right" to "left")) {
				val root = onActivity(scenario) { panes.getValue(stays).getChildAt(0) }
				tapOn(leaves, panes.keys)
				scenario.onActivity { row.removeView(panes.getValue(leaves)) }
				tapOn(stays, setOf(stays))
				scenario.onActivity { row.addView(panes.getValue(leaves)) }
				tapOn(leaves, panes.keys)
				assertSame("what $stays shows is not made anew", root, onActivity(scenario) { panes.getValue(stays).getChildAt(0) })
			}

			device.findObject(By.text(HybridApp.TAP)).click()
			assertNotNull("Compose counts the tap", device.wait(Until.findObject(By.text(HybridApp.tapped(1))), 10_000))
			await("the first window to be laid out again beside the others") { laidOut(scenario).spaced }
		}
	}

	private fun taps(texts: List<Text>): Map<String, Int> =
		texts.mapNotNull { PANE.matchEntire(it.text)?.destructured }.associate { (name, taps) -> name to taps.toInt() }

	private data class LaidOut(val compose: Rect, val below: Rect, val spaced: Boolean)

	private fun laidOut(scenario: ActivityScenario<GpuiActivity>): LaidOut {
		val below = texts(scenario) { texts -> texts.any { it.text == BELOW } }.single { it.text == BELOW }.bounds
		val compose = onActivity(scenario) { activity ->
			Rect().also { find(content(activity), ComposeView::class.java)!!.getGlobalVisibleRect(it) }
		}
		val density = instrumentation.targetContext.resources.displayMetrics.density
		return LaidOut(compose, below, abs(below.top - compose.bottom - GAP * density) <= 1)
	}

	private fun content(activity: GpuiActivity): ViewGroup = activity.findViewById(android.R.id.content)

	private fun views(activity: GpuiActivity): List<GpuiView> =
		(0 until content(activity).childCount).map { content(activity).getChildAt(it) as GpuiView }

	private fun shows(view: GpuiView) = view.childCount > 1

	private fun <T : View> find(view: View, kind: Class<T>): T? {
		if (kind.isInstance(view)) return kind.cast(view)
		if (view !is ViewGroup) return null
		return (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), kind) }
	}

	private companion object {
		const val ABOVE = "Above the Compose view"
		const val BELOW = "Below the Compose view"
		const val GAP = 16
		const val MOVE = "Move the Compose view"
		val PANE = Regex("(left|right): (\\d+) taps")
	}
}
