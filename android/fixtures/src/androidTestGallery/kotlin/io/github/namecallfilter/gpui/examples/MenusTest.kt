package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.KeyEvent
import android.view.View
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class MenusTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun aMenuOpensInItsContainerColorBelowItsButtonLinedUpByItsStart() {
		inBaseline(::show) { scenario ->
			open(scenario, "Show menu", "Add")
			awaitShown(scenario, SURFACE_CONTAINER, 12, 2) { menu(it, "Add") }
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (true) {
				val (left, top) = onActivity(scenario) { activity ->
					val menu = onScreen(menu(activity, "Add"))
					val anchor = onScreen(anchor(activity, "Show menu"))
					menu.left - anchor.left to menu.top - anchor.bottom
				}
				if (abs(left) <= 1 && abs(top) <= 1) break
				check(SystemClock.uptimeMillis() < deadline) {
					"the menu is $left pixels right of its button's start and $top below its bottom"
				}
				SystemClock.sleep(50)
			}
		}
	}

	@Test
	fun anItemWhoseTextIsTooLongIs280DpWideAndWrapsIt() {
		show { scenario ->
			open(scenario, "Show menu", LINK)
			val (width, lines) = onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				val text = textView(activity, LINK)
				item(activity, LINK).width / density to text.height / density
			}
			assertEquals(280f, width, 1f)
			assertTrue("the text is $lines dp tall, which is less than two lines", lines >= 40)
		}
	}

	@Test
	fun anItemPicksAndClosesTheMenuAndADisabledOneDoesNothing() {
		show { scenario ->
			open(scenario, "Show menu", "Add")
			val enabled = onActivity(scenario) { activity ->
				ITEMS.associateWith { item(activity, it).createAccessibilityNodeInfo().isEnabled }
			}
			assertEquals(ITEMS.associateWith { it != "Archive" }, enabled)
			tap(text(scenario, "Archive"))
			tap(text(scenario, "Remove"))
			texts(scenario) { texts -> texts.any { it.text == "Picked: Remove" } && texts.none { it.text in ITEMS } }
		}
	}

	@Test
	fun aTapOutsideTheMenuOrBackAsksTheAppToCloseIt() {
		show { scenario ->
			open(scenario, "Show menu", "Add")
			val (x, y) = onActivity(scenario) { activity ->
				val menu = onScreen(menu(activity, "Add"))
				val content = onScreen(activity.findViewById(android.R.id.content))
				(menu.right + content.right) / 2 to menu.centerY()
			}
			tap(x, y)
			closed(scenario, "menu by a tap outside")

			open(scenario, "Show menu", "Add")
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			closed(scenario, "menu by back")
		}
	}

	@EmulatorOnly(Needs.SYSTEM_BARS)
	@Test
	fun aLongMenuIsKeptInsideTheSafeAreaAndScrollsToItsLastItem() {
		show { scenario ->
			open(scenario, "Show long menu", "Item 1")
			val (menu, safe) = onActivity(scenario) { activity ->
				val content = activity.findViewById<View>(android.R.id.content)
				val insets = insets(content, WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
				val area = onScreen(content)
				area.top += insets.top
				area.bottom -= insets.bottom
				onScreen(menu(activity, "Item 1")) to area
			}
			assertTrue("the menu $menu is inside the safe area $safe", menu.top >= safe.top && menu.bottom <= safe.bottom)
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (texts(scenario) { true }.none { it.text == "Item $LONG_ITEMS" }) {
				check(SystemClock.uptimeMillis() < deadline) { "the menu never scrolls to its last item" }
				val items = texts(scenario) { true }.filter { it.text.startsWith("Item ") }
				fling(items[items.size - 2], items.first())
			}
			// A touch while the column still flings stops the fling, and is no tap.
			val top = { onActivity(scenario) { onScreen(element(it, "Item $LONG_ITEMS")).top } }
			while (true) {
				val before = top()
				SystemClock.sleep(100)
				if (top() == before) break
				check(SystemClock.uptimeMillis() < deadline) { "the menu never stops scrolling" }
			}
			tap(text(scenario, "Item $LONG_ITEMS"))
			texts(scenario) { texts -> texts.any { it.text == "Picked: Item $LONG_ITEMS" } && texts.none { it.text == "Item 1" } }
		}
	}

	@Test
	fun aMenuOpenedFromADialogTakesATapOutsideItAndBackBeforeTheDialog() {
		show { scenario ->
			open(scenario, "Show dialog with menu", DIALOG)
			open(scenario, "Options", "Rename")
			tap(text(scenario, DIALOG))
			texts(scenario) { texts ->
				texts.any { it.text == "Closed: menu by a tap outside" } && texts.none { it.text == "Rename" } &&
					texts.any { it.text == DIALOG }
			}

			open(scenario, "Options", "Rename")
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			texts(scenario) { texts ->
				texts.any { it.text == "Closed: menu by back" } && texts.none { it.text == "Rename" } && texts.any { it.text == DIALOG }
			}
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			texts(scenario) { texts -> texts.any { it.text == "Closed: dialog by back" } && texts.none { it.text == DIALOG } }
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Menus")
			texts(scenario) { texts -> texts.any { it.text == "Closed: nothing yet" } }
			check(scenario)
		}
	}

	private fun open(scenario: ActivityScenario<GpuiActivity>, button: String, text: String) {
		tap(text(scenario, button))
		texts(scenario) { texts -> texts.any { it.text == text } }
		await("the entrance of what shows $text to end") { onActivity(scenario) { entered(element(it, text)) } }
	}

	private fun closed(scenario: ActivityScenario<GpuiActivity>, what: String) {
		texts(scenario) { texts -> texts.any { it.text == "Closed: $what" } && texts.none { it.text in ITEMS } }
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun item(activity: GpuiActivity, item: String): View = element(activity, item)

	private fun menu(activity: GpuiActivity, item: String): View =
		generateSequence(item(activity, item)) { it.parent as? View }.elementAt(3)

	private fun anchor(activity: GpuiActivity, button: String): View =
		generateSequence(element(activity, button)) { it.parent as? View }.elementAt(2)

	private companion object {
		const val DIALOG = "What to do with the file?"

		const val LONG_ITEMS = 30

		const val LINK = "Copy a link that anyone who has it can open"

		val ITEMS = setOf("Add", "Remove", "Sort", "Archive", LINK)

		const val SURFACE_CONTAINER = 0xfff3edf7.toInt()
	}
}
