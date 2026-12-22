package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import android.widget.EditText
import android.widget.TextView
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PromptsTest {
	@Test
	fun aPromptIsADialogThatANewActivityShowsAgainAndThatAButtonOrBackAnswers() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			sign(scenario)
			askToClear(scenario)
			awaitDialog(scenario, shown = true)
			scenario.recreate()
			awaitDialog(scenario, shown = true)

			InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			awaitDialog(scenario, shown = false)
			toTheSignature(scenario)
			texts(scenario) { texts -> texts.any { it.text.startsWith(SIGNED) } }

			askToClear(scenario)
			awaitDialog(scenario, shown = true)
			scenario.onActivity { checkNotNull(dialog()).findViewById<View>(android.R.id.button1).performClick() }
			awaitDialog(scenario, shown = false)
			texts(scenario) { texts -> texts.any { it.text == UNSIGNED } }
		}
	}

	@Test
	fun aPromptOfTheAppsOwnIsOverTheWholeWindowAndTakesItsTouchesAndBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			sign(scenario)
			switchPrompts(scenario)
			try {
				askToClear(scenario)
				val asked = texts(scenario) { texts -> texts.any { it.text == QUESTION } }
				await("services to see only the prompt") { accessibleTexts().run { QUESTION in this && none { it.startsWith(SIGNED) } } }
				scenario.onActivity { assertEquals("the dialog", null, dialog()) }
				// The pad is beneath the prompt, and would take the touch as another point of the signature.
				val signed = asked.first { it.text.startsWith(SIGNED) }
				tap(signed)
				scenario.recreate()
				texts(scenario) { texts -> texts.any { it.text == QUESTION } }

				InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
				toTheSignature(scenario)
				texts(scenario) { texts -> texts.none { it.text == QUESTION } && texts.any { it.text == signed.text } }

				askToClear(scenario)
				val answers = texts(scenario) { texts -> texts.any { it.text == QUESTION } }
				val question = answers.first { it.text == QUESTION }
				tap(answers.first { it.text == CLEAR && it.bounds.top >= question.bounds.bottom })
				texts(scenario) { texts -> texts.none { it.text == QUESTION } && texts.any { it.text == UNSIGNED } }
			} finally {
				switchPrompts(scenario)
			}
		}
	}

	@Test
	fun aPromptOfTheAppsOwnTakesFocusFromTheFieldBeneathItUntilItIsAnswered() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			sign(scenario)
			switchPrompts(scenario)
			try {
				val name = onActivity(scenario) { activity ->
					Rect().also { checkNotNull(find(content(activity)) { it is EditText && it.hint == "Your name" }).getGlobalVisibleRect(it) }
				}
				tap(name.centerX(), name.centerY())
				await("the field to have focus") { onActivity(scenario) { it.currentFocus is EditText } }
				askToClear(scenario)
				texts(scenario) { texts -> texts.any { it.text == QUESTION } }
				await("the prompt to have focus") { onActivity(scenario) { it.currentFocus.run { this != null && this !is EditText } } }

				scenario.onActivity { click(it, CANCEL) }
				await("the field to have focus again") { onActivity(scenario) { it.currentFocus is EditText } }
			} finally {
				unfocus(scenario)
				switchPrompts(scenario)
			}
		}
	}

	private fun sign(scenario: ActivityScenario<GpuiActivity>) {
		toTheSignature(scenario)
		tap(texts(scenario) { texts -> texts.any { it.text.startsWith("Sign") } }.first { it.text.startsWith("Sign") })
		texts(scenario) { texts -> texts.any { it.text.startsWith(SIGNED) } && texts.any { it.text == CLEAR } }
		toTheSignature(scenario)
	}

	// The switch of the prompts is directly above it.
	private fun toTheSignature(scenario: ActivityScenario<GpuiActivity>) = await("the signature to be in view") {
		onActivity(scenario) { activity ->
			val page = find(content(activity)) { it is NestedScrollView } as? NestedScrollView ?: return@onActivity false
			val switch = page.findViewWithTag<View>(OWN_PROMPTS)?.takeIf { it.isLaidOut } ?: return@onActivity false
			val at = Rect().also { page.offsetDescendantRectToMyCoords(switch, it) }
			page.scrollTo(0, at.top)
			true
		}
	}

	private fun askToClear(scenario: ActivityScenario<GpuiActivity>) = scenario.onActivity { click(it, CLEAR) }

	private fun switchPrompts(scenario: ActivityScenario<GpuiActivity>) = scenario.onActivity { activity ->
		click(content(activity).findViewWithTag(OWN_PROMPTS), "the switch of the prompts")
	}

	private fun awaitDialog(scenario: ActivityScenario<GpuiActivity>, shown: Boolean) =
		await("the dialog to be shown: $shown") { onActivity(scenario) { (dialog()?.hasWindowFocus() ?: false) == shown } }

	private fun dialog(): View? = WindowInspector.getGlobalWindowViews().find { window ->
		find(window) { it is TextView && it.text.toString() == QUESTION } != null
	}

	private fun content(activity: GpuiActivity): View = activity.findViewById(android.R.id.content)

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private companion object {
		const val OWN_PROMPTS = "own-prompts"
		const val QUESTION = "Clear your signature?"
		const val CLEAR = "Clear"
		const val CANCEL = "Cancel"
		const val SIGNED = "Signed in"
		const val UNSIGNED = "Sign here"
	}
}
