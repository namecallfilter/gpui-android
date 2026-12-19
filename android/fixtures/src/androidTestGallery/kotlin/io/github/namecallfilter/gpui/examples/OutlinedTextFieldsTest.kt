package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor

@RunWith(AndroidJUnit4::class)
class OutlinedTextFieldsTest {
	@Test
	fun theLabelIsMinimizedIntoAGapInTheOutlineWhichThickensInThePrimaryColorWhileTheFieldIsFocused() {
		inBaseline(::show) { scenario ->
			awaitLook(scenario, "Name", minimized = false, accent = ON_SURFACE_VARIANT, outline = OUTLINE, width = 1)

			focus(scenario, "Name")
			awaitLook(scenario, "Name", minimized = true, accent = PRIMARY, outline = PRIMARY, width = 2)

			commit(scenario, "Name", "Ada")
			focus(scenario, "Search")
			awaitLook(scenario, "Name", minimized = true, accent = ON_SURFACE_VARIANT, outline = OUTLINE, width = 1)

			onActivity(scenario) { input(it, "Name").setText("") }
			awaitLook(scenario, "Name", minimized = false, accent = ON_SURFACE_VARIANT, outline = OUTLINE, width = 1)
		}
	}

	@Test
	fun aMinimizedLabelLeavesTheLeadingIconForTheStartOfThePadding() {
		inBaseline(::show) { scenario ->
			assertEquals(ICON_BOX + PADDING - ICON_INSET, onActivity(scenario) { start(it, "Search") }, 0.5f)
			focus(scenario, "Search")
			awaitLook(scenario, "Search", minimized = true, accent = PRIMARY, outline = PRIMARY, width = 2)
		}
	}

	@Test
	fun anErrorColorsTheOutlineAndADisabledFieldsOutlineIsFaded() {
		inBaseline(::show) { scenario ->
			commit(scenario, "Username", "a b")
			awaitLook(scenario, "Username", minimized = true, accent = ERROR, outline = ERROR, width = 1)

			val shown = onActivity(scenario) { Drawn(outline(it, "Disabled")).at(FAR, 0) }
			assertTrue(
				"the disabled outline is onSurface at 12%: #${Integer.toHexString(shown)}",
				abs(Color.alpha(shown) - Color.alpha(DISABLED_OUTLINE)) <= 1 &&
					(0 until 24 step 8).all { abs((shown shr it and 0xff) - (DISABLED_OUTLINE shr it and 0xff)) <= 8 },
			)
		}
	}

	@Test
	fun theUpperHalfOfAMinimizedLabelShowsAboveTheContainer() {
		show { scenario ->
			await("the upper half of the disabled field's label to show above its container") { inkAbove(scenario, "Disabled") > 0 }
		}
	}

	@Test
	fun theGapOpensWithTheLabelAsItIsMinimized() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			focus(scenario, "Name")
			val gaps = ArrayList<Gap>()
			await("the gap to open around the label") {
				val gap = now { gap(it, "Name") }
				gaps += gap
				gap == Gap.OPEN
			}
			assertTrue("the gap opens through lengths between: $gaps", Gap.OPENING in gaps)
		}
	}

	@Test
	fun theGapAroundALabelMinimizedFromTheStartOpensAtOnce() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			// The disabled field's label is minimized from the start, so the set is made anew once animators are on.
			choose("Outlined text fields")
			texts(scenario) { texts -> LABELS.all { label -> texts.any { it.text == label } } }
			val gaps = ArrayList<Gap>()
			await("the disabled field's gap to open") {
				val gap = now { gap(it, "Disabled") }
				gaps += gap
				gap == Gap.OPEN
			}
			assertFalse("the gap opens in one frame: $gaps", Gap.OPENING in gaps)
		}
	}

	@Test
	fun uiAutomatorSetsTextAndFindsSupportingText() {
		show { scenario ->
			val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
			val username = device.wait(Until.findObject(By.hint("Username, Letters and digits only")), 5_000)
			assertNotNull("Outlined Username field is shown", username)
			username!!.text = "a b"
			await("Outlined Username to tell its error after UiObject2.setText") {
				val info = node(scenario, "Username")
				info.text?.toString() == "a b" && info.isContentInvalid && info.error?.toString() == "Letters and digits only"
			}
			assertNotNull(
				"UiAutomator finds outlined supporting text",
				device.wait(Until.findObject(By.text("Letters and digits only")), 5_000),
			)
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun eachFieldIsOneNodeThatTellsItsLabelAndSupportingText() {
		show { scenario ->
			assertEquals("Name", node(scenario, "Name").hintText)
			assertEquals("Username, Letters and digits only", node(scenario, "Username").hintText)
			asAScreenReader {
				await("a screen reader to read the disabled field's text") { "Unavailable" in accessibleTexts() }
				val read = accessibleTexts()
				for (text in LABELS + SUPPORTING) assertFalse("a screen reader finds no node of its own for $text in $read", text in read)
			}
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Outlined text fields")
			texts(scenario) { texts -> LABELS.all { label -> texts.any { it.text == label } } }
			check(scenario)
		}
	}

	private fun label(activity: GpuiActivity, label: String): View = element(activity, label)

	private fun placed(activity: GpuiActivity, label: String): View = label(activity, label).parent as View

	private fun outline(activity: GpuiActivity, label: String): View {
		val input = input(activity, label)
		return (input.parent as ViewGroup).run { getChildAt(indexOfChild(input) - 1) }
	}

	private fun input(activity: GpuiActivity, label: String): EditText {
		val placed = placed(activity, label)
		val parent = placed.parent as ViewGroup
		return (0 until parent.indexOfChild(placed)).map(parent::getChildAt).filterIsInstance<EditText>().last()
	}

	private fun text(element: View): View = (element as ViewGroup).getChildAt(0)

	private fun start(activity: GpuiActivity, label: String): Float {
		val drawn = label(activity, label)
		val placed = placed(activity, label)
		val left = placed.left - outline(activity, label).left + placed.translationX + drawn.left + drawn.translationX + drawn.width * (1 - drawn.scaleX) / 2
		return left / activity.resources.displayMetrics.density
	}

	private fun middle(activity: GpuiActivity, label: String): Float {
		val placed = placed(activity, label)
		return (placed.top - outline(activity, label).top + placed.translationY + placed.height / 2f) / activity.resources.displayMetrics.density
	}

	private fun gapEnd(activity: GpuiActivity, label: String): Float =
		PADDING + label(activity, label).width / activity.resources.displayMetrics.density * MINIMIZED_SCALE + GAP_PADDING

	private fun gap(activity: GpuiActivity, label: String): Gap {
		val drawn = Drawn(outline(activity, label))
		val end = gapEnd(activity, label)
		val cut = { x: Int -> Color.alpha(drawn.at(x, 0)) == 0 }
		return Gap(cut(GAP_START + 2), cut(floor(end).toInt() - 2))
	}

	private fun inkAbove(scenario: ActivityScenario<GpuiActivity>, label: String): Int {
		val (columns, rows, far) = onActivity(scenario) { activity ->
			val density = activity.resources.displayMetrics.density
			val (left, top) = IntArray(2).also { outline(activity, label).getLocationOnScreen(it) }
			val dp = { x: Float -> left + (x * density).toInt() }
			Triple(dp(PADDING) until dp(gapEnd(activity, label) - GAP_PADDING), top - (ABOVE * density).toInt() until top, dp(FAR.toFloat()))
		}
		val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
		try {
			return rows.sumOf { y -> columns.count { x -> screen.getPixel(x, y) != screen.getPixel(far, y) } }
		} finally {
			screen.recycle()
		}
	}

	private fun node(scenario: ActivityScenario<GpuiActivity>, label: String) =
		onActivity(scenario) { input(it, label).createAccessibilityNodeInfo() }

	private fun focus(scenario: ActivityScenario<GpuiActivity>, label: String) {
		tap(Text("", onActivity(scenario) { onScreen(input(it, label)) }))
		await("$label to take focus") { now { input(it, label).isFocused } }
	}

	private fun commit(scenario: ActivityScenario<GpuiActivity>, label: String, text: String) =
		onActivity(scenario) { commit(input(it, label), text) }

	private fun awaitLook(scenario: ActivityScenario<GpuiActivity>, label: String, minimized: Boolean, accent: Int, outline: Int, width: Int) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val (looks, look) = onActivity(scenario) { activity ->
				val drawn = label(activity, label)
				val placed = placed(activity, label)
				val density = activity.resources.displayMetrics.density
				val color = Drawn(text(drawn)).opaque()
				val container = outline(activity, label)
				val outlined = Drawn(container)
				val end = gapEnd(activity, label)
				val (start, middle) = start(activity, label) to middle(activity, label)
				val rest = (placed.top - container.top + placed.height / 2f) / density
				val placedRight = if (minimized) {
					abs(drawn.scaleX - MINIMIZED_SCALE) < 0.001f && abs(start - PADDING) <= 1 / density && abs(middle) <= 1 / density
				} else {
					drawn.scaleX == 1f && abs(start - (placed.left - container.left) / density) <= 1 / density && abs(middle - rest) <= 1 / density
				}
				val edge = outlined.at(GAP_START - 4 to 0, ceil(end).toInt() to 0, FAR to 0)
				val inner = outlined.at(FAR, 1)
				val gap = gap(activity, label)
				val looks = placedRight &&
					color == accent &&
					edge.all { it == outline } &&
					inner == (if (width == 2) outline else Color.TRANSPARENT) &&
					gap == (if (minimized) Gap.OPEN else Gap.CLOSED)
				looks to "scale ${drawn.scaleX}, start $start dp, middle $middle dp, text #${color?.let(Integer::toHexString)}, " +
					"edge ${edge.map(Integer::toHexString)}, inner #${Integer.toHexString(inner)}, $gap"
			}
			if (looks) return
			check(SystemClock.uptimeMillis() < deadline) {
				"$label is not ${if (minimized) "minimized" else "at rest"} in #${Integer.toHexString(accent)} " +
					"in a $width dp outline of #${Integer.toHexString(outline)}: $look"
			}
			SystemClock.sleep(50)
		}
	}

	private data class Gap(val start: Boolean, val end: Boolean) {
		companion object {
			val CLOSED = Gap(false, false)
			val OPENING = Gap(true, false)
			val OPEN = Gap(true, true)
		}
	}

	private companion object {
		val LABELS = listOf("Name", "Search", "Username", "Disabled")

		val SUPPORTING = listOf("Letters and digits only")

		const val PADDING = 16f

		const val GAP_PADDING = 4f

		const val GAP_START = 12

		const val ICON_BOX = 48f

		const val ICON_INSET = 12f

		const val ABOVE = 3f

		const val FAR = 200

		const val MINIMIZED_SCALE = 0.75f

		const val PRIMARY = 0xff6750a4.toInt()

		const val ON_SURFACE_VARIANT = 0xff49454f.toInt()

		const val OUTLINE = 0xff79747e.toInt()

		const val ERROR = 0xffb3261e.toInt()

		const val DISABLED_OUTLINE = 0x1f1d1b20

		// Scale duration so slow emulator frames (100–300 ms apart) still observe mid-animation state.
		const val SLOW = 10
	}
}
