package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.Build
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.ceil

@RunWith(AndroidJUnit4::class)
class SearchBarsTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun aTapOnTheFieldExpandsTheSearchBarWithTheFruitsUnderTheFieldAndAboveTheKeyboardAndTellsScreenReadersOfThem() {
		show { scenario ->
			val node = onActivity(scenario) { field(it).createAccessibilityNodeInfo() }
			assertEquals("Search, Search fruits", node.hintText?.toString())
			assertEquals(null, stateDescription(node))
			expand(scenario)
			await("the results to be under the field and its divider and to end above the keyboard") {
				onActivity(scenario) { activity ->
					val divider = ceil(activity.resources.displayMetrics.density).toInt()
					val window = activity.window.decorView
					val keyboardTop = window.height - insets(window, WindowInsetsCompat.Type.ime()).bottom
					val shown = Rect()
					onScreen(element(activity, "Apple")).top - onScreen(field(activity)).bottom in divider..divider + 1 &&
						FRUITS.mapNotNull { textNodeOrNull(activity, it) }.all { !it.globalVisibleRect(shown) || shown.bottom <= keyboardTop }
				}
			}
			assertEquals("Suggestions below", stateDescription(onActivity(scenario) { field(it).createAccessibilityNodeInfo() }))
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun typingKeepsTheFruitsWithItAndATapOnOnePutsItInTheFieldAndCollapsesTheSearchBar() {
		show { scenario ->
			expand(scenario)
			onActivity(scenario) { commit(field(it), "ap") }
			texts(scenario) { texts -> FRUITS.all { fruit -> texts.any { it.text == fruit } == (fruit in MATCHES) } }
			tap(texts(scenario) { true }.first { it.text == "Grape" })
			collapsed(scenario, "Grape")
			assertEquals("Grape", onActivity(scenario) { field(it).text.toString() })
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun aTapOnTheFieldKeepsTheSearchBarExpandedAndATapBesideItCollapsesIt() {
		show { scenario ->
			expand(scenario)
			tap(Text("", onActivity(scenario) { onScreen(field(it)) }))
			holds(scenario, "the search bar expanded") { activity ->
				field(activity).isFocused && textNodeOrNull(activity, "Search bar: expanded") != null
			}
			val (x, y) = onActivity(scenario) { activity ->
				val bar = onScreen(field(activity).parent as View)
				val content = onScreen(activity.findViewById<View>(android.R.id.content))
				assertTrue("there is room beside the bar: $bar in $content", content.right - bar.right > 8)
				(bar.right + content.right) / 2 to bar.centerY()
			}
			tap(x, y)
			collapsed(scenario, "nothing")
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun theSearchKeySearchesForWhatIsTypedAndCollapsesTheSearchBar() {
		show { scenario ->
			expand(scenario)
			onActivity(scenario) { activity ->
				commit(field(activity), "man")
				field(activity).onEditorAction(EditorInfo.IME_ACTION_SEARCH)
			}
			collapsed(scenario, "man")
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun backHidesTheKeyboardAndThenCollapsesTheSearchBar() {
		show { scenario ->
			expand(scenario)
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			awaitKeyboardGone(scenario)
			texts(scenario) { texts -> texts.any { it.text == "Search bar: expanded" } }
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			collapsed(scenario, "nothing")
		}
	}

	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun theMagnifyingGlassIsAtTheRightOfTheFieldInAnAppShownFromRightToLeft() = inArabic {
		show { scenario ->
			val (icon, bar) = onActivity(scenario) { activity ->
				val bar = field(activity).parent as ViewGroup
				val icon = gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_SVG).first { it.host === bar }
				onScreen(icon) to onScreen(bar)
			}
			assertTrue("the magnifying glass is at the bar's right: $icon in $bar", icon.centerX() > bar.centerX())
			assertEquals("شريط بحث, Search fruits", onActivity(scenario) { field(it).createAccessibilityNodeInfo().hintText?.toString() })
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Search bars")
			texts(scenario) { texts -> texts.any { it.text == "Search bar: collapsed" } && texts.none { it.text in FRUITS } }
			check(scenario)
		}
	}

	private fun expand(scenario: ActivityScenario<GpuiActivity>) {
		tap(Text("", onActivity(scenario) { onScreen(field(it)) }))
		texts(scenario) { texts -> texts.any { it.text == "Search bar: expanded" } && texts.any { it.text == FRUITS.first() } }
		await("the field to keep focus and the keyboard") { onActivity(scenario) { field(it).let { field -> field.isFocused && keyboardShown(field) } } }
	}

	private fun collapsed(scenario: ActivityScenario<GpuiActivity>, searched: String) {
		texts(scenario) { texts ->
			texts.any { it.text == "Search bar: collapsed" } && texts.any { it.text == "Searched: $searched" } && texts.none { it.text in FRUITS - searched }
		}
		await("the field to lose focus") { onActivity(scenario) { !field(it).isFocused } }
		awaitKeyboardGone(scenario)
	}

	private fun field(activity: GpuiActivity): EditText =
		views(activity.findViewById(android.R.id.content)).filterIsInstance<EditText>().single()

	private companion object {
		val FRUITS = listOf("Apple", "Apricot", "Banana", "Cherry", "Grape", "Mango", "Orange", "Pear")

		val MATCHES = setOf("Apple", "Apricot", "Grape")
	}
}
