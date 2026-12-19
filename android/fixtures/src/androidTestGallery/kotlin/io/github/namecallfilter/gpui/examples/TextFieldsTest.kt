package io.github.namecallfilter.gpui.examples

import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.text.method.PasswordTransformationMethod
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class TextFieldsTest {
	@Test
	fun uiAutomatorSetsTextAndFindsHiddenSupportingTextAndLabelsWhileScreenReadersHideThem() {
		show { scenario ->
			val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
			val username = device.wait(Until.findObject(By.hint("Username, Letters and digits only")), 5_000)
			assertNotNull("Username field is shown", username)
			username!!.text = "a b"
			await("Username to tell its error after UiObject2.setText") {
				val info = node(scenario, "Username")
				info.text?.toString() == "a b" && info.isContentInvalid && info.error?.toString() == "Letters and digits only"
			}

			assertNotNull(
				"UiAutomator finds flat accessibility-hidden supporting text",
				device.wait(Until.findObject(By.text("Letters and digits only")), 5_000),
			)
			assertNotNull(
				"UiAutomator finds materialized NO_HIDE_DESCENDANTS label text",
				device.wait(Until.findObject(By.text("Username")), 5_000),
			)

			val root = checkNotNull(InstrumentationRegistry.getInstrumentation().uiAutomation.rootInActiveWindow)
			val supportingNodes = findByText(root, "Letters and digits only")
			assertTrue(
				"UiAutomator marks flat supporting text as unimportant: $supportingNodes",
				supportingNodes.any { !it.isImportantForAccessibility },
			)
			val labelNodes = findByText(root, "Username")
			assertTrue(
				"UiAutomator marks NO_HIDE_DESCENDANTS label text as unimportant: $labelNodes",
				labelNodes.any { !it.isImportantForAccessibility },
			)

			onActivity(scenario) { activity ->
				val supporting = textNode(activity, "Letters and digits only")
				assertNull("supporting text stays flat-drawn", supporting.view)
				assertNull("supporting text is hidden from screen readers", supporting.accessibilityNodeInfo())
				val provider = supporting.host.accessibilityNodeProvider
				val foundByService = provider?.findAccessibilityNodeInfosByText(
					"Letters and digits only",
					AccessibilityNodeProvider.HOST_VIEW_ID,
				).orEmpty()
				assertTrue("supporting text is omitted from screen-reader search: $foundByService", foundByService.isEmpty())

				val label = textNode(activity, "Username")
				val labelInfo = label.accessibilityNodeInfo()
				assertTrue("label text is hidden from screen readers", labelInfo == null || !labelInfo.isImportantForAccessibility)
				assertNull("NO_HIDE_DESCENDANTS label host hides its provider from screen readers", label.host.accessibilityNodeProvider)

				@Suppress("DEPRECATION")
				val event = AccessibilityEvent.obtain(AccessibilityEvent.TYPE_VIEW_FOCUSED)
				supporting.host.dispatchPopulateAccessibilityEvent(event)
				assertFalse("supporting text is not spoken in host events", event.text.any { it.toString() == "Letters and digits only" })
			}
		}
	}
	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun eachFieldIsOneNodeThatTellsItsLabelPlaceholderSupportingTextAndError() {
		show { scenario ->
			assertEquals("Name", node(scenario, "Name").hintText)
			assertEquals("Username, Letters and digits only", node(scenario, "Username").hintText)

			focus(scenario, "Email")
			await("Email to tell its label and placeholder") { node(scenario, "Email").hintText == "Email, name@example.com" }

			commit(scenario, "Username", "a b")
			await("Username to tell its error") {
				val node = node(scenario, "Username")
				node.tooltipText == "Username" && node.error == "Letters and digits only" && node.isContentInvalid
			}

			commit(scenario, "PIN", "12")
			await("PIN to tell that it is not valid") {
				val node = node(scenario, "PIN")
				node.tooltipText == "PIN" && node.isContentInvalid
			}
			assertEquals("PIN, with no supporting text, tells the host's own error", "Invalid input", node(scenario, "PIN").error?.toString())

			onActivity(scenario) { activity ->
				for (text in LABELS + SUPPORTING) {
					val info = textNode(activity, text).accessibilityNodeInfo()
					assertTrue("$text's drawn text is hidden from services", info == null || !info.isImportantForAccessibility)
				}
			}
			asAScreenReader {
				await("a screen reader to read Username's text") { "a b" in accessibleTexts() }
				val read = accessibleTexts()
				for (text in LABELS + SUPPORTING) assertFalse("a screen reader finds no node of its own for $text in $read", text in read)
			}
		}
	}

	@Test
	fun theLabelFloatsAboveTheTextInThePrimaryColorAndTheIndicatorThickensWhileTheFieldIsFocused() {
		inBaseline(::show) { scenario ->
			awaitLook(scenario, "Name", floated = false, accent = ON_SURFACE_VARIANT, indicator = 1)

			focus(scenario, "Name")
			awaitLook(scenario, "Name", floated = true, accent = PRIMARY, indicator = 2)

			commit(scenario, "Name", "Ada")
			focus(scenario, "Email")
			awaitLook(scenario, "Name", floated = true, accent = ON_SURFACE_VARIANT, indicator = 1)

			onActivity(scenario) { input(it, "Name").setText("") }
			awaitLook(scenario, "Name", floated = false, accent = ON_SURFACE_VARIANT, indicator = 1)
		}
	}

	@Test
	fun anErrorColorsTheLabelIndicatorCursorAndSupportingTextAndADisabledFieldIsFaded() {
		inBaseline(::show) { scenario ->
			commit(scenario, "Username", "a b")
			awaitLook(scenario, "Username", floated = true, accent = ERROR, indicator = 1)
			await("the supporting text to take the error color") { onActivity(scenario) { Drawn(supporting(it)).opaque() } == ERROR }
			// The error changes no other color of the input, so the cursor's color reaches the host alone.
			await("the cursor to take the error color") { onActivity(scenario) { cursor(input(it, "Username")) } == ERROR }

			onActivity(scenario) { activity ->
				assertFalse("the disabled field's input takes no touch or focus", input(activity, "Disabled").isEnabled)
				val shown = Drawn(indicator(activity, "Disabled")).at(0, 0)
				assertTrue("the disabled indicator is onSurface at 38%: #${Integer.toHexString(shown)}", near(shown, DISABLED))
				assertEquals("selected text is on primary at 40%, in error too", SELECTION, input(activity, "Username").highlightColor)
			}
		}
	}

	@Test
	fun thePlaceholderShowsOnlyWhileTheLabelIsAboveTheTextAndAlwaysInAFieldWithNoLabel() {
		inBaseline(::show) { scenario ->
			await("the search to show its placeholder in onSurfaceVariant") {
				onActivity(scenario) { search(it).hint.toString() == "Search" && search(it).currentHintTextColor == ON_SURFACE_VARIANT }
			}
			assertEquals("", onActivity(scenario) { input(it, "Email").hint.toString() })
			focus(scenario, "Email")
			await("Email to show its placeholder in onSurfaceVariant") {
				onActivity(scenario) { input(it, "Email").hint.toString() == "name@example.com" && input(it, "Email").currentHintTextColor == ON_SURFACE_VARIANT }
			}
			focus(scenario, "Name")
			await("Email to hide its placeholder once it loses focus") { onActivity(scenario) { input(it, "Email").hint.toString() == "" } }
		}
	}

	@Test
	fun theSearchShowsAClearButtonWhileItHasTextThatEmptiesIt() {
		show { scenario ->
			assertNull(onActivity(scenario) { clear(it) })
			onActivity(scenario) { commit(search(it), "cats") }
			await("the clear button to show") { onActivity(scenario) { clear(it) } != null }
			tap(onScreen(scenario, "Clear search"))
			await("the search to empty and its clear button to go") {
				onActivity(scenario) { search(it).text.isEmpty() && clear(it) == null }
			}
		}
	}

	@Test
	fun aTapOnTheSearchsIconFocusesTheSearch() {
		show { scenario ->
			assertFalse(onActivity(scenario) { search(it).isFocused })
			val (x, y) = onActivity(scenario) { activity ->
				val container = onScreen(search(activity).parent as View)
				container.left + (ICON_BOX / 2 * activity.resources.displayMetrics.density).toInt() to container.centerY()
			}
			tap(x, y)
			await("the search to take focus") { onActivity(scenario) { search(it).isFocused } }
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun showingAndHidingAFocusedPasswordKeepsItsTextCursorAndKeyboard() {
		show { scenario ->
			focus(scenario, "Password")
			commit(scenario, "Password", "secret")
			onActivity(scenario) { input(it, "Password").setSelection(2) }
			await("the keyboard to show") { onActivity(scenario) { keyboardShown(input(it, "Password")) } }
			for ((button, hidden) in listOf("Show password" to false, "Hide password" to true)) {
				tap(onScreen(scenario, button))
				await("the password to be ${if (hidden) "hidden" else "shown"}") {
					onActivity(scenario) { (input(it, "Password").transformationMethod is PasswordTransformationMethod) == hidden }
				}
				onActivity(scenario) { activity ->
					val input = input(activity, "Password")
					assertEquals("secret", input.text.toString())
					assertEquals(2, input.selectionStart)
					assertEquals(2, input.selectionEnd)
					assertTrue("the password keeps focus", input.isFocused)
					assertTrue("the keyboard stays", keyboardShown(input))
				}
			}
		}
	}

	@Test
	fun theLabelShrinksThroughTheScalesBetweenAsItFloats() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			focus(scenario, "Name")
			val scales = ArrayList<Float>()
			await("the label to float") {
				val scale = now { label(it, "Name").scaleX }
				scales += scale
				abs(scale - FLOATED_SCALE) < 0.001f
			}
			// The spring overshoots the floated scale before it settles.
			assertTrue("the label shrinks through $scales", scales.any { it < 0.99f && abs(it - FLOATED_SCALE) > 0.001f })
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Text fields")
			texts(scenario) { texts -> LABELS.all { label -> texts.any { it.text == label } } }
			check(scenario)
		}
	}

	private fun label(activity: GpuiActivity, label: String): View = element(activity, label)

	private fun placed(activity: GpuiActivity, label: String): View = label(activity, label).parent as View

	private fun container(activity: GpuiActivity, label: String): ViewGroup = placed(activity, label).parent as ViewGroup

	private fun input(activity: GpuiActivity, label: String): EditText =
		views(container(activity, label)).filterIsInstance<EditText>().single()

	private fun indicator(activity: GpuiActivity, label: String): GpuiView.FlatInspection {
		val container = container(activity, label)
		return gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_CONTAINER).last { it.host === container }
	}

	private fun cursor(input: EditText): Int? {
		val bitmap = Bitmap.createBitmap(64, 64, Bitmap.Config.ARGB_8888)
		checkNotNull(input.textCursorDrawable).apply { setBounds(0, 0, 64, 64) }.draw(Canvas(bitmap))
		return Drawn(bitmap, input.resources.displayMetrics.density).opaque()
	}

	private fun supporting(activity: GpuiActivity): GpuiView.FlatInspection = textNode(activity, SUPPORTING.single())

	private fun text(element: View): View = (element as ViewGroup).getChildAt(0)

	private fun search(activity: GpuiActivity): EditText =
		views(activity.findViewById(android.R.id.content)).filterIsInstance<EditText>().single { it.hint?.toString() == "Search" }

	private fun clear(activity: GpuiActivity): View? =
		views(activity.findViewById(android.R.id.content)).firstOrNull { it.contentDescription?.toString() == "Clear search" }

	private fun node(scenario: ActivityScenario<GpuiActivity>, label: String) =
		onActivity(scenario) { input(it, label).createAccessibilityNodeInfo() }

	private fun findByText(node: AccessibilityNodeInfo, text: String, found: MutableList<AccessibilityNodeInfo> = ArrayList()): List<AccessibilityNodeInfo> {
		if (node.text?.toString() == text) found.add(node)
		for (index in 0 until node.childCount) node.getChild(index)?.let { findByText(it, text, found) }
		return found
	}

	private fun focus(scenario: ActivityScenario<GpuiActivity>, label: String) {
		tap(Text("", onActivity(scenario) { onScreen(input(it, label)) }))
		await("$label to take focus") { now { input(it, label).isFocused } }
	}

	private fun commit(scenario: ActivityScenario<GpuiActivity>, label: String, text: String) =
		onActivity(scenario) { commit(input(it, label), text) }

	private fun awaitLook(scenario: ActivityScenario<GpuiActivity>, label: String, floated: Boolean, accent: Int, indicator: Int) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val (looks, look) = onActivity(scenario) { activity ->
				val drawn = label(activity, label)
				val rise = placed(activity, label).translationY
				val bar = indicator(activity, label)
				val density = activity.resources.displayMetrics.density
				val color = Drawn(text(drawn)).opaque()
				val barColor = Drawn(bar).at(0, 0)
				val (scale, x, y) = if (floated) Triple(FLOATED_SCALE, -(1 - FLOATED_SCALE) / 2 * drawn.width, -drawn.height / 2f) else Triple(1f, 0f, 0f)
				val looks = abs(drawn.scaleX - scale) < 0.001f &&
					abs(drawn.translationX - x) <= 1 &&
					abs(rise - y) <= 1 &&
					color == accent &&
					abs(bar.height - indicator * density) < density / 2 &&
					barColor == accent
				looks to "scale ${drawn.scaleX}, moved ${drawn.translationX}, $rise at ${drawn.width}x${drawn.height}, " +
					"text #${color?.let(Integer::toHexString)}, indicator ${bar.height} px #${Integer.toHexString(barColor)}"
			}
			if (looks) return
			check(SystemClock.uptimeMillis() < deadline) {
				"$label's label is not ${if (floated) "floated" else "at rest"} in #${Integer.toHexString(accent)} over a $indicator dp indicator: $look"
			}
			SystemClock.sleep(50)
		}
	}

	private fun near(shown: Int, expected: Int): Boolean = (0 until 32 step 8).all { abs((shown shr it and 0xff) - (expected shr it and 0xff)) <= 2 }

	private companion object {
		val LABELS = listOf("Name", "Email", "Username", "PIN", "Password", "Disabled", "Read only")

		val SUPPORTING = listOf("Letters and digits only")

		const val ICON_BOX = 48

		const val FLOATED_SCALE = 0.75f

		const val PRIMARY = 0xff6750a4.toInt()

		const val ON_SURFACE_VARIANT = 0xff49454f.toInt()

		const val SELECTION = 0x666750a4

		const val ERROR = 0xffb3261e.toInt()

		const val DISABLED = 0x611d1b20

		// Scale duration so slow emulator frames (100–300 ms apart) still observe mid-animation state.
		const val SLOW = 10
	}
}
