package io.github.namecallfilter.gpui.examples

import android.os.Build
import android.os.SystemClock
import android.view.KeyEvent
import android.view.View
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class NavigatorTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun aPopShowsTheScreenUnderTheTopAsItWas() {
		show { scenario ->
			tap(text(scenario, "Tap screen 1"))
			tap(text(scenario, "Tap screen 1"))
			text(scenario, "Screen 1 tapped 2 times")
			focus(scenario, 1)
			scenario.onActivity { type(it, "kept") }
			until(scenario, "the note on screen 1 to say kept") { note(it, 1).text.toString() == "kept" }

			tap(text(scenario, "Push screen 2"))
			awaitTop(scenario, listOf(1, 2))
			tap(text(scenario, "Pop screen 2"))
			awaitTop(scenario, listOf(1))
			text(scenario, "Screen 1 tapped 2 times")
			check(onActivity(scenario) { note(it, 1).text.toString() } == "kept") { "the note on screen 1 lost its text" }
		}
	}

	@Test
	fun backPopsTheTopScreenUntilOneIsLeft() {
		show { scenario ->
			tap(text(scenario, "Push screen 2"))
			awaitTop(scenario, listOf(1, 2))
			tap(text(scenario, "Push screen 3"))
			awaitTop(scenario, listOf(1, 2, 3))

			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			awaitTop(scenario, listOf(1, 2))
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			awaitTop(scenario, listOf(1))
		}
	}

	@Test
	fun aReplacePutsTheNextScreenInPlaceOfTheTopAndPopToTheFirstUnmountsTheScreensBetween() {
		show { scenario ->
			tap(text(scenario, "Push screen 2"))
			awaitTop(scenario, listOf(1, 2))
			tap(text(scenario, "Replace with screen 3"))
			awaitTop(scenario, listOf(1, 3))
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			awaitTop(scenario, listOf(1))

			for (next in 2..4) {
				tap(text(scenario, "Push screen $next"))
				awaitTop(scenario, (1..next).toList())
			}
			tap(text(scenario, "Pop to the first from 4"))
			awaitTop(scenario, listOf(1))
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun aNoteOnAScreenThatAnotherCoversGivesUpFocusAndTheKeyboardAndAfterAPopNothingHasFocus() {
		show { scenario ->
			focus(scenario, 1)
			until(scenario, "the keyboard to show for the note on screen 1") { keyboardShown(note(it, 1)) }

			tap(text(scenario, "Push screen 2"))
			awaitTop(scenario, listOf(1, 2))
			until(scenario, "the note on screen 1 to give up focus") { !note(it, 1).isFocused }
			awaitKeyboardGone(scenario)

			tap(text(scenario, "Pop screen 2"))
			awaitTop(scenario, listOf(1))
			val deadline = SystemClock.uptimeMillis() + 1_000
			while (SystemClock.uptimeMillis() < deadline) {
				check(onActivity(scenario) { it.currentFocus == null && !keyboardShown(note(it, 1)) }) {
					"a view took focus, or the keyboard showed, as a pop showed screen 1"
				}
				SystemClock.sleep(16)
			}
		}
	}

	@Test
	fun aPushScalesTheScreenUpAndFadesItInOverTheOneItCoversOver700MsAndAPopTakesItOut() = show { scenario ->
		withAnimators(scenario) {
			var started = SystemClock.uptimeMillis()
			tap(text(scenario, "Push screen 2"))
			val entered = midway(2, under = 1) { activity ->
				val screen = screen(activity, 2)
				screen != null && screen.scaleX == 1f && screen.alpha == 1f && !screen(activity, 1)!!.isShown
			}
			val pushed = SystemClock.uptimeMillis() - started
			check(entered.any(Seen::partway)) { "screen 2 was never seen part of the way in over screen 1: $entered" }
			check(pushed >= MOTION) { "the push took $pushed ms" }

			started = SystemClock.uptimeMillis()
			tap(text(scenario, "Pop screen 2"))
			val left = midway(2, under = 1) { activity -> screen(activity, 2) == null }
			val popped = SystemClock.uptimeMillis() - started
			check(left.any(Seen::partway)) { "screen 2 was never seen part of the way out over screen 1: $left" }
			check(popped >= MOTION) { "the pop took $popped ms" }
			awaitTop(scenario, listOf(1))
		}
	}

	// Android shows a gesture's progress to a callback from Android 14 on.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureScalesTheTopScreenDownOverTheOneUnderItAndPopsItOnceItCompletes() = byGestures { scenario ->
		withAnimators(scenario) {
			choose("Navigator")
			tap(text(scenario, "Push screen 2"))
			awaitTop(scenario, listOf(1, 2))

			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				awaitFollowed(scenario)
			}
			awaitTop(scenario, listOf(1))
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aCancelledBackGestureLeavesTheTopScreenShownAloneAndItStillTakesBack() = byGestures { scenario ->
		withAnimators(scenario) {
			choose("Navigator")
			tap(text(scenario, "Push screen 2"))
			awaitTop(scenario, listOf(1, 2))

			EdgeFinger(scenario, fromRight = true).use { finger ->
				finger.moveTo(1 / 3f)
				awaitFollowed(scenario)
				finger.moveTo(0f)
			}
			until(scenario, "screen 2 to come back alone") { activity ->
				screen(activity, 2)!!.scaleX == 1f && !screen(activity, 1)!!.isShown
			}
			awaitTop(scenario, listOf(1, 2))
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			awaitTop(scenario, listOf(1))
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Navigator")
			awaitTop(scenario, listOf(1))
			check(scenario)
		}
	}

	private fun awaitTop(scenario: ActivityScenario<GpuiActivity>, mounted: List<Int>) {
		until(scenario, "screens $mounted to be mounted with screen ${mounted.last()} shown alone") { activity ->
			(1..SCREENS).all { number ->
				val screen = screen(activity, number)
				(screen != null) == (number in mounted) && (screen?.isShown == true) == (number == mounted.last())
			}
		}
	}

	private fun awaitFollowed(scenario: ActivityScenario<GpuiActivity>) {
		until(scenario, "the gesture to scale screen 2 down over screen 1") { activity ->
			screen(activity, 2)!!.scaleX < 0.95f && screen(activity, 1)!!.isShown
		}
	}

	private fun midway(number: Int, under: Int, done: (GpuiActivity) -> Boolean): List<Seen> {
		val seen = mutableListOf<Seen>()
		await("screen $number to finish moving") {
			now { activity ->
				val screen = screen(activity, number)
				if (screen != null) {
					val current = Seen(screen.scaleX, screen.alpha, screen(activity, under)!!.isShown)
					if (seen.lastOrNull() != current) seen += current
				}
				done(activity)
			}
		}
		return seen
	}

	private data class Seen(val scale: Float, val alpha: Float, val underShown: Boolean) {
		val partway: Boolean
			get() = scale > DISMISSED_SCALE && scale < 1f && alpha > 0f && alpha < 1f && underShown
	}

	private fun focus(scenario: ActivityScenario<GpuiActivity>, number: Int) {
		tap(Text("", onActivity(scenario) { onScreen(note(it, number)) }))
		until(scenario, "the note on screen $number to take focus") { note(it, number).isFocused }
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun screen(activity: GpuiActivity, number: Int): View? = elementOrNull(activity, "Screen $number")?.parent as View?

	private fun note(activity: GpuiActivity, number: Int): EditText =
		views(activity.findViewById(android.R.id.content)).filterIsInstance<EditText>().single {
			it.hint?.toString() == "Note on screen $number"
		}

	private fun until(scenario: ActivityScenario<GpuiActivity>, what: String, condition: (GpuiActivity) -> Boolean) =
		await(what) { onActivity(scenario, condition) }

	private companion object {
		const val SCREENS = 6

		const val MOTION = 700

		const val DISMISSED_SCALE = 0.7f
	}
}
