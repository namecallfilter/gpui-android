package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class ExposedDropdownMenusTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun eachArrowIsAButtonThatTellsWhetherItsMenuIsOpenAndTheDisabledOneTakesNoTouch() {
		show { scenario ->
			val arrows = onActivity(scenario) { activity -> arrows(activity).map { it.createAccessibilityNodeInfo() } }
			assertEquals(List(3) { "android.widget.Button" }, arrows.map { it.className.toString() })
			assertEquals(List(3) { "Collapsed" }, arrows.map(::stateDescription))
			assertEquals(listOf(true, true, false), arrows.map { it.isEnabled })
			assertFalse("the disabled field's input takes no touch or focus", onActivity(scenario) { inputs(it)[SIZE].isEnabled })

			openFlavor(scenario)
			assertEquals("Expanded", onActivity(scenario) { stateDescription(arrows(it)[FLAVOR].createAccessibilityNodeInfo()) })
		}
	}

	@Test
	fun aTapOnTheReadOnlyFieldOpensAMenuAsWideAsTheFieldUnderItAndAnItemFillsTheField() {
		show { scenario ->
			openFlavor(scenario)
			await("the menu to be as wide as the field, under it") {
				onActivity(scenario) { activity ->
					val field = onScreen(arrows(activity)[FLAVOR])
					val menu = onScreen(menu(activity, "Chocolate"))
					abs(menu.left - field.left) <= 1 && abs(menu.right - field.right) <= 1 && abs(menu.top - field.bottom) <= 1
				}
			}
			tap(text(scenario, "Chocolate"))
			texts(scenario) { texts -> texts.any { it.text == "Flavor menu: closed" } && texts.none { it.text in FLAVORS - "Vanilla" - "Chocolate" } }
			assertEquals("Chocolate", onActivity(scenario) { inputs(it)[FLAVOR].text.toString() })
		}
	}

	@Test
	fun aTapOutsideTheReadOnlyFieldsMenuOrBackClosesIt() {
		show { scenario ->
			openFlavor(scenario)
			val (x, y) = onActivity(scenario) { activity ->
				val menu = onScreen(menu(activity, "Chocolate"))
				val content = onScreen(activity.findViewById(android.R.id.content))
				menu.centerX() to (menu.bottom + content.bottom) / 2
			}
			tap(x, y)
			texts(scenario) { texts -> texts.any { it.text == "Flavor menu: closed" } && texts.none { it.text == "Chocolate" } }

			openFlavor(scenario)
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			texts(scenario) { texts -> texts.any { it.text == "Flavor menu: closed" } && texts.none { it.text == "Chocolate" } }
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun typingInTheEditableFieldOpensTheFruitsThatHoldWhatIsTypedAndKeepsItsKeyboard() {
		show { scenario ->
			typeFruit(scenario, "an")
			await("the fruit's field to keep focus and the keyboard") {
				onActivity(scenario) { activity -> inputs(activity)[FRUIT].let { it.isFocused && keyboardShown(it) } }
			}
			tap(text(scenario, "Mango"))
			texts(scenario) { texts -> texts.any { it.text == "Fruit menu: closed" } && texts.none { it.text == "Banana" } }
			assertEquals("Mango", onActivity(scenario) { inputs(it)[FRUIT].text.toString() })
		}
	}

	@Test
	fun aTapOnTheEditableFieldsArrowWhileItsMenuIsOpenClosesItForGood() {
		show { scenario ->
			typeFruit(scenario, "an")
			val arrow = Text("", onActivity(scenario) { onScreen(arrows(it)[FRUIT]) })
			val down = SystemClock.uptimeMillis()
			touch(arrow, MotionEvent.ACTION_DOWN, down)
			// The finger stays down as long as a person's tap does, so the app draws what the touch going down outside the
			// menu did before the arrow is clicked.
			SystemClock.sleep(HELD)
			touch(arrow, MotionEvent.ACTION_UP, down)
			texts(scenario) { texts -> texts.any { it.text == "Fruit menu: closed" } && texts.none { it.text == "Banana" } }
			holds(scenario, "the fruit's menu closed") { textViewOrNull(it, "Fruit menu: closed") != null }
		}
	}

	@Test
	fun aTouchOutsideTheEditableFieldsMenuClosesItAndGoesOnToWhatItTouches() {
		show { scenario ->
			typeFruit(scenario, "an")
			tap(Text("", onActivity(scenario) { onScreen(inputs(it)[FLAVOR]) }))
			texts(scenario) { texts ->
				texts.any { it.text == "Fruit menu: closed" } && texts.any { it.text == "Flavor menu: open" } && texts.none { it.text == "Banana" }
			}
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Exposed dropdown menus")
			texts(scenario) { texts -> texts.any { it.text == "Flavor menu: closed" } }
			check(scenario)
		}
	}

	private fun openFlavor(scenario: ActivityScenario<GpuiActivity>) {
		tap(Text("", onActivity(scenario) { onScreen(inputs(it)[FLAVOR]) }))
		texts(scenario) { texts -> texts.any { it.text == "Flavor menu: open" } && texts.any { it.text == "Chocolate" } }
		await("the flavor's menu to enter") { onActivity(scenario) { entered(element(it, "Chocolate")) } }
	}

	private fun typeFruit(scenario: ActivityScenario<GpuiActivity>, typed: String) {
		tap(Text("", onActivity(scenario) { onScreen(inputs(it)[FRUIT]) }))
		await("the fruit's field to take focus") { now { inputs(it)[FRUIT].isFocused } }
		onActivity(scenario) { commit(inputs(it)[FRUIT], typed) }
		val matches = FRUITS.filter { typed in it.lowercase() }
		texts(scenario) { texts ->
			texts.any { it.text == "Fruit menu: open" } &&
				matches.all { fruit -> texts.any { it.text == fruit } } &&
				texts.none { it.text in FRUITS - matches.toSet() }
		}
		await("the fruit's menu to enter") { onActivity(scenario) { entered(element(it, matches.first())) } }
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun inputs(activity: GpuiActivity): List<EditText> =
		views(activity.findViewById(android.R.id.content)).filterIsInstance<EditText>().sortedBy { onScreen(it).top }

	private fun arrows(activity: GpuiActivity): List<View> =
		views(activity.findViewById(android.R.id.content)).filter { it.contentDescription?.toString() == TOGGLE }.sortedBy { onScreen(it).top }

	private fun menu(activity: GpuiActivity, item: String): View =
		generateSequence(element(activity, item)) { it.parent as? View }.elementAt(3)

	private fun holds(scenario: ActivityScenario<GpuiActivity>, what: String, condition: (GpuiActivity) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 1_000
		while (SystemClock.uptimeMillis() < deadline) {
			check(onActivity(scenario, condition)) { "not $what" }
			SystemClock.sleep(16)
		}
	}

	private companion object {
		const val TOGGLE = "Toggle dropdown menu"

		const val HELD = 500L

		const val FLAVOR = 0
		const val FRUIT = 1
		const val SIZE = 2

		val FLAVORS = setOf("Vanilla", "Chocolate", "Strawberry", "Mint")

		val FRUITS = listOf("Apple", "Banana", "Cherry", "Mango", "Orange", "Pear")
	}
}
