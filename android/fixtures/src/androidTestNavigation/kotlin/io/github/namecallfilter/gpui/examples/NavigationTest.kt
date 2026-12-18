package io.github.namecallfilter.gpui.examples

import android.content.Intent
import android.graphics.Rect
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.core.widget.NestedScrollView
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class NavigationTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()
	private val context = instrumentation.targetContext

	@Test
	fun aLinkOpensTheScreenItNamesInItsTabWithTheScreensUnderItThatBackGoesThrough() {
		ActivityScenario.launch(GpuiActivity::class.java).use(::reset)
		// A link that starts the activity.
		ActivityScenario.launch<GpuiActivity>(link("contacts/3")).use { scenario ->
			awaitTop(scenario, "Contact 3")
			back()
			awaitTop(scenario, "People")
			// Back at the first screen of another tab than the first shows the first tab.
			back()
			awaitTop(scenario, "Messages")

			// A link that comes to the activity.
			open("inbox/7/reply")
			awaitTop(scenario, "Reply to message 7")
			back()
			awaitTop(scenario, "Message 7")
			back()
			awaitTop(scenario, "Messages")
		}
	}

	// Android shows a gesture's progress to a callback from Android 14 on.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureMovesTheScreenThatALinkOpenedOutOverTheScreenUnderIt() = byGestures { scenario ->
		reset(scenario)
		withAnimators(scenario) {
			open("inbox/7")
			awaitTop(scenario, "Message 7")
			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				awaitMovedOut(scenario, "Message 7", over = "Messages")
			}
			awaitTop(scenario, "Messages")
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureMovesAnotherTabThanTheFirstOutOverTheFirstAndACancelledOneMovesItBack() = byGestures { scenario ->
		reset(scenario)
		withAnimators(scenario) {
			open("notes")
			awaitTop(scenario, "Your notes")
			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				awaitMovedOut(scenario, "Your notes", over = "Messages")
				finger.moveTo(0f)
			}
			awaitTop(scenario, "Your notes")

			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				awaitMovedOut(scenario, "Your notes", over = "Messages")
			}
			awaitTop(scenario, "Messages")
		}
	}

	@Test
	fun backAtTheFirstScreenOfTheFirstTabLeavesTheApp() = launch { scenario ->
		back()
		await("the activity to leave the front") { !scenario.state.isAtLeast(Lifecycle.State.RESUMED) }
	}

	@Test
	fun eachTabKeepsItsScreensAsTheyWereScrolledAndWhatTheirFieldsHoldWhileAnotherIsShown() = launch { scenario ->
		scenario.onActivity { rows(it).scrollTo(0, 0) }
		instrumentation.waitForIdleSync()
		scenario.onActivity { rows(it).scrollTo(0, ROWS_SCROLLED) }
		val scrolled = onActivity(scenario) { rows(it).scrollY }
		check(scrolled > 0) { "the inbox did not scroll" }
		val row = texts(scenario) { texts -> texts.any { it.text.startsWith("Open message") } }
			.filter { it.text.startsWith("Open message") }
			.let { rows -> rows[rows.size / 2] }
		val message = row.text.removePrefix("Open message ")
		tap(row)
		awaitTop(scenario, "Message $message")

		tap(tab(scenario, "Notes"))
		awaitTop(scenario, "Your notes")
		val typed = "kept ${SystemClock.uptimeMillis() % 1000}"
		val note = field(scenario, "Note")
		scenario.onActivity { note(it).setText("") }
		tap(onScreen(scenario, note))
		until(scenario, "the note to take focus") { note(it).isFocused }
		scenario.onActivity { type(it, typed) }
		until(scenario, "the note to hold \"$typed\"") { note(it).text.toString() == typed }

		tap(tab(scenario, "Inbox"))
		awaitTop(scenario, "Message $message")
		awaitKeyboardGone(scenario)
		back()
		awaitTop(scenario, "Messages")
		assertEquals("the inbox kept how far it was scrolled", scrolled, onActivity(scenario) { rows(it).scrollY })

		tap(tab(scenario, "Notes"))
		awaitTop(scenario, "Your notes")
		assertEquals(typed, onActivity(scenario) { note(it).text.toString() })
	}

	@Test
	fun aReplyReturnsItsTextToTheMessageThatOpenedIt() = launch { scenario ->
		open("inbox/3")
		awaitTop(scenario, "Message 3")
		awaitShown(scenario, "No reply yet")

		tap(shownText(scenario, "Reply"))
		awaitTop(scenario, "Reply to message 3")
		val reply = field(scenario, "Reply")
		tap(onScreen(scenario, reply))
		until(scenario, "the reply to take focus") { reply(it).isFocused }
		scenario.onActivity { type(it, "on my way") }
		until(scenario, "the reply to hold its text") { reply(it).text.toString() == "on my way" }

		tap(shownText(scenario, "Send"))
		awaitTop(scenario, "Message 3")
		awaitShown(scenario, "Replied: on my way")
	}

	@Test
	fun theActivitySavesTheSelectedTabAndTheStackOfEachTabAsTheAppKeepsThem() = launch { scenario ->
		open("inbox/7/reply")
		awaitTop(scenario, "Reply to message 7")
		open("contacts/2")
		awaitTop(scenario, "Contact 2")
		awaitSaved(scenario, """{"tab":1,"stacks":[["Inbox",{"Message":7},{"Reply":7}],["Contacts",{"Contact":2}],["Notes"]]}""")
	}

	private fun launch(test: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			test(scenario)
		}
	}

	private fun reset(scenario: ActivityScenario<GpuiActivity>) {
		open("contacts/1")
		awaitTop(scenario, "Contact 1")
		for ((tab, title) in listOf("notes" to "Your notes", "contacts" to "People", "inbox" to "Messages")) {
			open(tab)
			awaitTop(scenario, title)
		}
	}

	private fun link(path: String) = Intent(Intent.ACTION_VIEW, Uri.parse("gpui-navigation://$path")).setPackage(context.packageName)

	private fun open(path: String) = context.startActivity(link(path).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

	private fun back() = instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)

	private fun awaitTop(scenario: ActivityScenario<GpuiActivity>, title: String) {
		var titles = emptyList<String>()
		until(scenario, "\"$title\" to be the only screen shown, where $titles are") { activity ->
			titles = textViews(activity).filter { it.isShown }.mapNotNull(::textOf).filter(TITLE::matches)
			titles == listOf(title) && around(activity, title).all { it.scaleX == 1f && it.alpha == 1f }
		}
	}

	private fun awaitMovedOut(scenario: ActivityScenario<GpuiActivity>, title: String, over: String) =
		until(scenario, "the gesture to scale \"$title\" down over \"$over\"") { activity ->
			around(activity, title).any { it.scaleX < 0.95f } && shown(activity, over)
		}

	private fun awaitShown(scenario: ActivityScenario<GpuiActivity>, text: String) =
		until(scenario, "\"$text\" to be shown") { shown(it, text) }

	private fun awaitSaved(scenario: ActivityScenario<GpuiActivity>, state: String) {
		var saved: String? = null
		until(scenario, "the activity to save $state, where it saves $saved") { activity ->
			val bundle = Bundle()
			instrumentation.callActivityOnSaveInstanceState(activity, bundle)
			saved = bundle.getString("io.github.namecallfilter.gpui.SAVED_STATE")
			saved == state
		}
	}

	private fun shownText(scenario: ActivityScenario<GpuiActivity>, text: String): Text {
		awaitShown(scenario, text)
		return onActivity(scenario) { activity ->
			val view = textViews(activity).first { it.isShown && textOf(it) == text }
			Text(text, Rect().also { view.getGlobalVisibleRect(it) })
		}
	}

	private fun tab(scenario: ActivityScenario<GpuiActivity>, name: String): Text = shownText(scenario, name)

	private fun onScreen(scenario: ActivityScenario<GpuiActivity>, view: (GpuiActivity) -> View): Text =
		onActivity(scenario) { activity -> Text("", Rect().also { view(activity).getGlobalVisibleRect(it) }) }

	private fun field(scenario: ActivityScenario<GpuiActivity>, hint: String): (GpuiActivity) -> EditText {
		val find = { activity: GpuiActivity ->
			views(activity.findViewById(android.R.id.content)).filterIsInstance<EditText>().single { it.hint?.toString() == hint }
		}
		until(scenario, "the field \"$hint\" to be shown") { find(it).isShown }
		return find
	}

	private fun shown(activity: GpuiActivity, text: String): Boolean = textViews(activity).any { it.isShown && textOf(it) == text }

	// The title and the views around it, each of which can scale or fade it: its screen, and the tab of its screen.
	private fun around(activity: GpuiActivity, title: String): Sequence<View> =
		generateSequence(textViews(activity).single { textOf(it) == title }) { it.parent as? View }

	private fun rows(activity: GpuiActivity): NestedScrollView =
		generateSequence(textViews(activity).single { textOf(it) == "Open message 1" }.parent) { it.parent }
			.filterIsInstance<NestedScrollView>()
			.first()

	private fun textViews(activity: GpuiActivity): List<View> =
		views(activity.findViewById(android.R.id.content)).filter { it !is ViewGroup && it !is EditText && textOf(it) != null }

	private fun textOf(view: View): String? = view.createAccessibilityNodeInfo().text?.toString()

	private fun views(view: View): List<View> =
		if (view is ViewGroup) (0 until view.childCount).flatMap { views(view.getChildAt(it)) } + view else listOf(view)

	private fun until(scenario: ActivityScenario<GpuiActivity>, what: String, condition: (GpuiActivity) -> Boolean) =
		await(what) { onActivity(scenario, condition) }

	private companion object {
		val TITLE = Regex("""Messages|People|Your notes|Message \d+|Reply to message \d+|Contact \d+""")

		const val ROWS_SCROLLED = 600
	}
}
