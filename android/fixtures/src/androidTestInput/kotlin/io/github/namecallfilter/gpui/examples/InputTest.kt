package io.github.namecallfilter.gpui.examples

import android.app.AlertDialog
import android.content.ClipData
import android.content.ClipDescription
import android.graphics.Rect
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.text.InputType
import android.text.Spanned
import android.text.TextPaint
import android.text.method.PasswordTransformationMethod
import android.text.style.CharacterStyle
import android.text.style.MetricAffectingSpan
import android.view.Choreographer
import android.view.ContentInfo
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.inputmethod.EditorInfoCompat
import androidx.core.view.inputmethod.InputConnectionCompat
import androidx.core.view.inputmethod.InputContentInfoCompat
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sign

@RunWith(AndroidJUnit4::class)
class InputTest {
	@Test
	fun whatIsTypedReachesTheAppAndTheSendKeyAndEnterSendIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, MESSAGE)
			type(scenario, MESSAGE, "hello")
			status(scenario, "Message: hello")

			scenario.onActivity { inputs(it)[MESSAGE].onEditorAction(EditorInfo.IME_ACTION_SEND) }
			status(scenario, "Message: ", "Sent: hello") { inputs(it)[MESSAGE].text.isEmpty() }

			type(scenario, MESSAGE, "again")
			pressEnter(scenario, MESSAGE)
			// The app does not hear of its own clearing of the message as an edit.
			status(scenario, "Message: ", "Sent: hello, again", "Message edits: 2") { inputs(it)[MESSAGE].text.isEmpty() }
		}
	}

	@Test
	fun theActionKeyOfThePasswordMovesFocusOnToTheNotes() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, PASSWORD)
			scenario.onActivity {
				val password = inputs(it)[PASSWORD]
				password.onEditorAction(password.imeOptions and EditorInfo.IME_MASK_ACTION)
			}
			until(scenario, "the notes took focus") { inputs(it)[NOTES].isFocused }
		}
	}

	@Test
	fun aPasswordIsHiddenAndReachesTheApp() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, PASSWORD)
			type(scenario, PASSWORD, "secret")
			status(scenario, "Password: 6 characters") { inputs(it)[PASSWORD].transformationMethod is PasswordTransformationMethod }
		}
	}

	@Test
	fun thePasswordTakesTwelveLettersAndDigitsAtMostFromTheUser() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, PASSWORD)
			type(scenario, PASSWORD, "pass word!")
			type(scenario, PASSWORD, "1234567890")
			status(scenario, "Password: 12 characters") { inputs(it)[PASSWORD].text.toString() == "password1234" }
		}
	}

	@Test
	fun theMessageAsksTheKeyboardForSentencesAndNoLearningAndItsCustomizerSetsItsPrivateOptions() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			scenario.onActivity {
				val message = inputs(it)[MESSAGE]
				check(message.inputType == InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES) {
					"the message's input type is ${message.inputType}"
				}
				check(message.imeOptions == EditorInfo.IME_ACTION_SEND or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING) {
					"the message's IME options are ${message.imeOptions}"
				}
				check(message.privateImeOptions == "fixture.message") { "the message's private IME options are ${message.privateImeOptions}" }
			}
		}
	}

	@Test
	fun anImageThatTheKeyboardCommitsReachesTheAppAndNotTheMessage() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			scenario.onActivity {
				val editor = EditorInfo()
				val connection = checkNotNull(inputs(it)[MESSAGE].onCreateInputConnection(editor)) { "the message has no connection" }
				val types = EditorInfoCompat.getContentMimeTypes(editor)
				check(types.contentEquals(arrayOf("image/*"))) { "the keyboard is offered ${types.toList()}" }
				val image = InputContentInfoCompat(Uri.parse("content://$NO_PROVIDER/1.gif"), ClipDescription("blink", arrayOf("image/gif")), null)
				check(InputConnectionCompat.commitContent(connection, editor, image, 0, null)) { "the message refused the image" }
			}
			status(scenario, "Received: image/gif", "Message: ")
		}
	}

	// Android 11 and lower paste into a view that is not AppCompat's without its listener.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.S)
	@Test
	fun aPastedImageReachesTheAppAndThePastedTextTheMessage() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			scenario.onActivity {
				val clip = ClipData(ClipDescription("pasted", arrayOf("image/png", "text/plain")), ClipData.Item(Uri.parse("content://$NO_PROVIDER/1.png")))
				clip.addItem(ClipData.Item("hi"))
				inputs(it)[MESSAGE].performReceiveContent(ContentInfo.Builder(clip, ContentInfo.SOURCE_CLIPBOARD).build())
			}
			status(scenario, "Received: image/png", "Message: hi")
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun hidingTheKeyboardLeavesTheMessageFocused() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			scenario.onActivity { click(it, "Focus message") }
			status(scenario) { keyboardShown(inputs(it)[MESSAGE]) }

			scenario.onActivity { click(it, "Hide keyboard") }
			awaitKeyboardGone(scenario)
			check(onActivity(scenario) { inputs(it)[MESSAGE].isFocused }) { "the message lost focus" }
		}
	}

	@Test
	fun enterStartsALineInTheNotesAndStartingOverClearsThemAndHidesTheKeyboard() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, NOTES)
			type(scenario, NOTES, "a")
			pressEnter(scenario, NOTES)
			type(scenario, NOTES, "b")
			status(scenario, "Notes: 2 lines", "Sent: ") { inputs(it)[NOTES].text.toString() == "a\nb" }

			startOver(scenario)
			status(scenario) {
				val notes = inputs(it)[NOTES]
				notes.text.isEmpty() && !notes.isFocused
			}
			awaitKeyboardGone(scenario)
		}
	}

	@Test
	fun theNotesStartAtTheirTopAndTheMessageIsInTheMiddleOfItsInput() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			status(scenario) {
				val vertical = inputs(it).map { input -> input.gravity and Gravity.VERTICAL_GRAVITY_MASK }
				vertical[NOTES] == Gravity.TOP && vertical[MESSAGE] == Gravity.CENTER_VERTICAL
			}
		}
	}

	@Test
	fun eachLineOfAnInputIsAsHighAsALineOfTextAndTheTextIsInsideThePadding() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			type(scenario, MESSAGE, LONG)
			type(scenario, NOTES, "a")
			pressEnter(scenario, NOTES)
			type(scenario, NOTES, "b")
			val padding = onActivity(scenario) { (8 * it.resources.displayMetrics.density).roundToInt() }
			texts(scenario, { inputs(it).size == INPUTS && inputs(it).all { input -> input.paddingLeft == padding } }) { texts ->
				val line = texts[1].bounds.height()
				texts.size == TEXTS &&
					texts[0].text == "Message: $LONG" &&
					texts[3].text == "Notes: 2 lines" &&
					texts[STATUS].bounds.height() == line + 2 * padding &&
					texts[STATUS + 2].bounds.height() == 2 * line + 2 * padding
			}
		}
	}

	@Test
	fun theNotesGrowWithTheirLinesToFourAndScrollPastThem() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			val padding = onActivity(scenario) { (8 * it.resources.displayMetrics.density).roundToInt() }
			type(scenario, NOTES, "1\n2\n3\n4")
			texts(scenario, { inputs(it).size == INPUTS }) { texts ->
				texts.size == TEXTS &&
					texts[3].text == "Notes: 4 lines" &&
					texts[STATUS + 2].bounds.height() == 4 * texts[1].bounds.height() + 2 * padding
			}

			// The notes keep the height of four lines, and scroll to the cursor on the last.
			type(scenario, NOTES, "\n5\n6")
			texts(scenario, { inputs(it).size == INPUTS && inputs(it)[NOTES].scrollY > 0 }) { texts ->
				texts.size == TEXTS &&
					texts[3].text == "Notes: 6 lines" &&
					texts[STATUS + 2].bounds.height() == 4 * texts[1].bounds.height() + 2 * padding
			}
		}
	}

	@Test
	fun theDateIsFormattedAsItIsTypedOnceTheKeyboardIsDoneComposingAndTheAppHearsOfItSo() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, DATE)
			scenario.onActivity { inputs(it)[DATE].selectAll() }
			// An input of numbers takes only digits from the keyboard, and the mask's own characters all the same.
			type(scenario, DATE, "123")
			status(scenario, "Date: 12/3") { inputs(it)[DATE].text.toString() == "12/3" }

			// What the keyboard composes is formatted once it is done.
			scenario.onActivity { inputs(it)[DATE].onCreateInputConnection(EditorInfo())!!.setComposingText("12", 1) }
			status(scenario, "Date: 12/312") { inputs(it)[DATE].text.toString() == "12/312" }
			scenario.onActivity { inputs(it)[DATE].onCreateInputConnection(EditorInfo())!!.finishComposingText() }
			status(scenario, "Date: 12/31/2") { inputs(it)[DATE].text.toString() == "12/31/2" }

			type(scenario, DATE, "024")
			status(scenario, "Date: 12/31/2024") {
				val date = inputs(it)[DATE]
				date.text.toString() == "12/31/2024" && date.selectionStart == date.text.length
			}

			// The app hears of the format of the digits that it sets.
			scenario.onActivity { click(it, "Start over") }
			status(scenario, FIRST_DATE_STATUS, settled = ::cleared)
		}
	}

	@Test
	fun aMentionInTheMessageIsDrawnInBoldAndInItsColor() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, MESSAGE)
			type(scenario, MESSAGE, "hi @ada")
			until(scenario, "the mention was drawn in bold and in its color") {
				val message = inputs(it)[MESSAGE]
				drawn(message.text, 4).run { color == MENTION && typeface?.weight == 700 } &&
					drawn(message.text, 1).run { color == 0 && typeface == null }
			}
		}
	}

	private fun drawn(text: Spanned, at: Int): TextPaint = TextPaint().apply {
		color = 0
		for (span in text.getSpans(at, at + 1, CharacterStyle::class.java)) {
			if (span is MetricAffectingSpan) span.updateMeasureState(this)
			span.updateDrawState(this)
		}
	}

	@Test
	fun insertingPutsASmileyInThePlaceOfWhatTheUserSelectedAndTheCursorAfterIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, MESSAGE)
			type(scenario, MESSAGE, "hello")
			status(scenario, "Message: hello")

			// The host tells the app of the selection before it tells of the click.
			scenario.onActivity {
				inputs(it)[MESSAGE].setSelection(1, 3)
				click(it, "Insert :)")
			}
			status(scenario, "Message: h:)lo") {
				val message = inputs(it)[MESSAGE]
				message.text.toString() == "h:)lo" && message.selectionStart == 3 && message.selectionEnd == 3
			}
		}
	}

	@Test
	fun anInputShowsItsFocusOnlyOutOfTouchMode() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, MESSAGE)
			background(scenario, MESSAGE, INPUT)

			// The message keeps its focus as the window leaves touch mode, as for a key, and enters it again for a tap.
			leaveTouchMode(scenario)
			background(scenario, MESSAGE, FOCUSED_INPUT)
			focus(scenario, MESSAGE)
			background(scenario, MESSAGE, INPUT)
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun theAppsFocusShowsTheKeyboard() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			scenario.onActivity { click(it, "Focus message") }
			status(scenario) {
				val message = inputs(it)[MESSAGE]
				message.isFocused && keyboardShown(message)
			}
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun theMessageKeepsFocusAndTheKeyboardAsTheBoxAroundItComesToOutlineIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, MESSAGE)
			until(scenario, "the keyboard showed") { keyboardShown(inputs(it)[MESSAGE]) }
			var left = false
			scenario.onActivity { activity ->
				inputs(activity)[MESSAGE].addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
					override fun onViewAttachedToWindow(view: View) = Unit

					override fun onViewDetachedFromWindow(view: View) {
						left = true
					}
				})
			}
			type(scenario, MESSAGE, LONG)
			status(scenario, "Message: $LONG") { outlined(it) && it.currentFocus === inputs(it)[MESSAGE] && keyboardShown(inputs(it)[MESSAGE]) }
			assertFalse("the message left the window", onActivity(scenario) { left })
		}
	}

	@Test
	fun aTouchOnTheMessageIsCancelledAsTheBoxAroundItComesToOutlineIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			val actions = ArrayList<Int>()
			val bounds = onActivity(scenario) { activity ->
				val message = inputs(activity)[MESSAGE]
				message.setOnTouchListener { _, event -> actions.add(event.actionMasked).let { false } }
				Rect().also(message::getGlobalVisibleRect)
			}
			val down = SystemClock.uptimeMillis()
			touch(Text("", bounds), MotionEvent.ACTION_DOWN, down)
			type(scenario, MESSAGE, LONG)
			status(scenario, "Message: $LONG", settled = ::outlined)
			touch(Text("", bounds), MotionEvent.ACTION_UP, down)
			// Flat-drawing the outline background around the input avoids reparenting it, so the active touch is not cancelled.
			assertEquals(listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP), onActivity(scenario) { actions })
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun theAppsFocusWhileADialogHasFocusShowsTheKeyboardOnceTheDialogIsGone() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			var dialog: AlertDialog? = null
			scenario.onActivity { dialog = AlertDialog.Builder(it).setMessage("Dialog").show() }
			until(scenario, "the dialog took focus") { !it.hasWindowFocus() }

			// The input method takes the input of no view of a window that does not have focus.
			scenario.onActivity { click(it, "Focus message") }
			until(scenario, "the message took focus") { inputs(it)[MESSAGE].isFocused }
			scenario.onActivity { dialog!!.dismiss() }
			status(scenario) {
				val message = inputs(it)[MESSAGE]
				message.isFocused && keyboardShown(message)
			}
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun aNewActivityHasTheTextAndTheFocusOfTheLast() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startOver(scenario)
			focus(scenario, MESSAGE)
			type(scenario, MESSAGE, "draft")
			status(scenario, "Message: draft")

			scenario.recreate()
			status(scenario, "Message: draft") {
				val message = inputs(it)[MESSAGE]
				message.text.toString() == "draft" && message.isFocused && keyboardShown(message)
			}

			// The app hears of the submit, and clears the message, only after the host has what was
			// typed since, which stays.
			scenario.onActivity {
				inputs(it)[MESSAGE].onEditorAction(EditorInfo.IME_ACTION_SEND)
				type(it, MESSAGE, " more")
			}
			status(scenario, "Message: draft more", "Sent: draft") { inputs(it)[MESSAGE].text.toString() == "draft more" }
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun aFieldTappedLowInTheFormComesIntoSightAboveTheKeyboard() = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		withAnimators(scenario) {
			// A keyboard going down grows the form and moves the password, which is tapped where it was read to be.
			resting(scenario)
			try {
				// A message whose line of status wraps over more than the form's height, and the form scrolled to its end,
				// where the password is, above the notes.
				type(scenario, MESSAGE, "word ".repeat(600))
				until(scenario, "the form's content was twice as high as the form") { activity ->
					form(activity).run { getChildAt(0).height > 2 * height }
				}
				scenario.onActivity { form(it).run { scrollTo(0, getChildAt(0).height) } }
				// Frames as far apart as a busy device draws them, so that keyboard avoidance shrinks the form in a few large
				// steps.
				slowFrames(150) {
					focus(scenario, PASSWORD)
					var seen = ""
					until(scenario, "the password was in sight above the keyboard once the buttons had moved up with it", { seen }) { activity ->
						val window = activity.window.decorView
						val shown = Rect().also { form(activity).getGlobalVisibleRect(it) }
						val keyboard = window.height - insets(window, WindowInsetsCompat.Type.ime()).bottom
						val button = bottom(element(activity, "Start over"))
						val password = inputs(activity)[PASSWORD]
						val top = IntArray(2).also(password::getLocationInWindow)[1]
						seen = "the password is at $top to ${top + password.height} px, the form shows $shown, the keyboard's top is at " +
							"$keyboard px, and the last button's bottom is at $button px of ${restingAbove(activity)}"
						keyboardShown(window) && abs(button - restingAbove(activity)) <= 1 &&
							top >= shown.top && top + password.height <= min(shown.bottom, keyboard)
					}
				}
			} finally {
				// The other tests start over only once every text is in sight, and the message's line of status keeps the
				// notes out of it.
				scenario.onActivity { click(it, "Start over") }
				status(scenario, *START.toTypedArray(), settled = ::cleared)
			}
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun theButtonsAtTheBottomStayAboveTheKeyboardWhileItMoves() = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		withAnimators(scenario) {
			val resting = resting(scenario)
			// Where the bottom of the last button is in each frame drawn.
			val bottoms = ArrayList<Int>()
			scenario.onActivity { activity ->
				val button = element(activity, "Start over")
				activity.window.decorView.viewTreeObserver.addOnPreDrawListener {
					bottoms.add(bottom(button))
					true
				}
			}

			focus(scenario, MESSAGE)
			var above = 0
			var seen = ""
			val drawn = { onActivity(scenario) { bottoms.distinct() } }
			until(scenario, "the button was 16 dp above the keyboard", { "$seen; it was drawn at ${drawn()}; ${keyboardService()}" }) { activity ->
				val window = activity.window.decorView
				val keyboard = insets(window, WindowInsetsCompat.Type.ime()).bottom
				val shown = keyboardShown(window)
				val button = bottom(element(activity, "Start over"))
				above = restingAbove(activity)
				seen = "the window has the keyboard ${if (shown) "shown" else "hidden"} with an inset of $keyboard px, " +
					"so the button's bottom belongs at $above px of ${window.height}, and it is at $button px"
				shown && keyboard > 0 && abs(button - above) <= 1
			}
			scenario.onActivity {
				checkMovedWithTheKeyboard(bottoms, resting, above)
				bottoms.clear()
				click(it, "Start over")
			}
			awaitKeyboardGone(scenario)
			until(scenario, "the button rested again once the keyboard was gone") { activity ->
				abs(bottom(element(activity, "Start over")) - resting) <= 1
			}
			scenario.onActivity { checkMovedWithTheKeyboard(bottoms, above, resting) }
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun aViewTakenOutOfItsWindowWhileTheKeyboardGoesHasTheButtonsAboveTheBarsOnceItIsBack() = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		withAnimators(scenario) {
			resting(scenario)
			focus(scenario, MESSAGE)
			var above = 0
			until(scenario, "the button was 16 dp above the keyboard") { activity ->
				above = restingAbove(activity)
				keyboardShown(activity.window.decorView) && abs(bottom(element(activity, "Start over")) - above) <= 1
			}

			var view: View? = null
			scenario.onActivity { activity ->
				val content = activity.findViewById<ViewGroup>(android.R.id.content)
				val button = element(activity, "Start over")
				val observer = activity.window.decorView.viewTreeObserver
				observer.addOnPreDrawListener(object : ViewTreeObserver.OnPreDrawListener {
					override fun onPreDraw(): Boolean {
						if (bottom(button) > above + 1) {
							observer.removeOnPreDrawListener(this)
							view = content.getChildAt(0)
							content.post { content.removeView(view) }
						}
						return true
					}
				})
				click(activity, "Start over")
			}
			var still = 0
			until(scenario, "the keyboard went with the view out of its window") { activity ->
				val keyboard = insets(activity.window.decorView, WindowInsetsCompat.Type.ime()).bottom
				still = if (keyboard == 0) still + 1 else 0
				activity.findViewById<ViewGroup>(android.R.id.content).childCount == 0 && still > 30
			}
			awaitKeyboardGone(scenario)
			scenario.onActivity { it.findViewById<ViewGroup>(android.R.id.content).addView(view) }
			until(scenario, "the button rested 16 dp above the navigation bar") { activity ->
				val button = elementOrNull(activity, "Start over") ?: return@until false
				abs(bottom(button) - restingAbove(activity)) <= 1
			}
		}
	}

	private fun slowFrames(each: Long, block: () -> Unit) {
		val instrumentation = InstrumentationRegistry.getInstrumentation()
		var slow = true
		instrumentation.runOnMainSync {
			Choreographer.getInstance().postFrameCallback(object : Choreographer.FrameCallback {
				override fun doFrame(frameTimeNanos: Long) {
					if (!slow) return
					SystemClock.sleep(each)
					Choreographer.getInstance().postFrameCallback(this)
				}
			})
		}
		try {
			block()
		} finally {
			instrumentation.runOnMainSync { slow = false }
		}
	}

	// Let any IME request from a previously focused input finish showing before hiding it.
	private fun resting(scenario: ActivityScenario<GpuiActivity>): Int {
		until(scenario, "the keyboard was up for the input that has focus from the last activity") { activity ->
			val inputs = inputs(activity)
			if (inputs.size != INPUTS) return@until false
			inputs.none { it.isFocused } ||
				keyboardShown(activity.window.decorView) && abs(bottom(element(activity, "Start over")) - restingAbove(activity)) <= 1
		}
		startOver(scenario)
		awaitKeyboardGone(scenario)
		var resting = 0
		until(scenario, "the button rested 16 dp above the navigation bar") { activity ->
			resting = bottom(element(activity, "Start over"))
			abs(resting - restingAbove(activity)) <= 1
		}
		return resting
	}

	private fun restingAbove(activity: GpuiActivity): Int {
		val window = activity.window.decorView
		val covered = insets(window, WindowInsetsCompat.Type.ime() or WindowInsetsCompat.Type.systemBars()).bottom
		return window.height - covered - (16 * activity.resources.displayMetrics.density).roundToInt()
	}

	private fun checkMovedWithTheKeyboard(bottoms: List<Int>, from: Int, to: Int) {
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
			check(bottoms.any { it in min(from, to) + 2 until max(from, to) - 1 }) { "the button never moved with the keyboard: $bottoms" }
		}
		val way = (to - from).sign
		check(bottoms.zipWithNext().all { (before, after) -> (after - before) * way >= -1 }) { "the button went back: $bottoms" }
	}

	private fun bottom(view: View): Int = IntArray(2).also(view::getLocationInWindow)[1] + view.height

	// Skip clicking reset if already at initial state to avoid racing a no-op batch.
	private fun startOver(scenario: ActivityScenario<GpuiActivity>) {
		// The app shows the date for a moment as it was before its input masked it.
		val shown = texts(scenario, { inputs(it).size == INPUTS }) { texts ->
			texts.size == TEXTS && texts.none { it.text == UNMASKED_DATE_STATUS }
		}.take(STATUS).map { it.text }
		if (shown != START || !onActivity(scenario, ::cleared)) scenario.onActivity { click(it, "Start over") }
		status(scenario, *START.toTypedArray(), settled = ::cleared)
	}

	private fun outlined(activity: GpuiActivity): Boolean {
		val message = inputs(activity)[MESSAGE]
		val node = gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT_AND_INPUT).first { it.view === message }
		return Drawn(parentBox(activity, node)).at(0, 0) == OUTLINE
	}

	private fun cleared(activity: GpuiActivity): Boolean {
		val inputs = inputs(activity)
		return inputs.none { it.isFocused } && inputs.take(DATE).all { it.text.isEmpty() } && inputs[DATE].text.toString() == FIRST_DATE
	}

	private fun focus(scenario: ActivityScenario<GpuiActivity>, index: Int) {
		val bounds = onActivity(scenario) { activity -> Rect().also { inputs(activity)[index].getGlobalVisibleRect(it) } }
		tap(Text("", bounds))
		until(scenario, "the input $index took focus") { inputs(it)[index].isFocused }
	}

	private fun until(
		scenario: ActivityScenario<GpuiActivity>,
		what: String,
		seen: (() -> String)? = null,
		condition: (GpuiActivity) -> Boolean,
	) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!onActivity(scenario, condition)) {
			check(SystemClock.uptimeMillis() < deadline) { if (seen == null) "never $what" else "never $what: ${seen()}" }
			SystemClock.sleep(16)
		}
	}

	private fun background(scenario: ActivityScenario<GpuiActivity>, index: Int, color: Int) =
		until(scenario, "the input $index drew #${Integer.toHexString(color)}") { Drawn(inputs(it)[index]).at(1, 1) == color }

	private fun type(scenario: ActivityScenario<GpuiActivity>, index: Int, text: String) {
		scenario.onActivity { type(it, index, text) }
	}

	private fun type(activity: GpuiActivity, index: Int, text: String) {
		commit(inputs(activity)[index], text)
	}

	private fun pressEnter(scenario: ActivityScenario<GpuiActivity>, index: Int) {
		scenario.onActivity {
			check(inputs(it)[index].requestFocus()) { "the input $index took no focus" }
			press(it, KeyEvent.KEYCODE_ENTER)
		}
	}

	private fun status(scenario: ActivityScenario<GpuiActivity>, vararg lines: String, settled: (GpuiActivity) -> Boolean = { true }) {
		texts(scenario, { inputs(it).size == INPUTS && settled(it) }) { texts ->
			texts.size == TEXTS && texts.take(STATUS).map { it.text }.containsAll(lines.asList())
		}
	}

	private fun keyboardService(): String {
		val keyboard = shell("settings get secure default_input_method").trim()
		val state = shell("dumpsys input_method").lineSequence().map { it.trim() }.filter { line ->
			listOf("mInputShown=", "mDecorViewVisible=", "mInputStarted=", "mIsInputViewShown=").any { line.startsWith(it) }
		}
		return "the keyboard app $keyboard reports ${state.joinToString(" ")}"
	}

	private fun inputs(activity: GpuiActivity): List<EditText> {
		val inputs = ArrayList<EditText>()
		collectInputs(activity.findViewById(android.R.id.content), inputs)
		return inputs
	}

	private fun collectInputs(view: View, inputs: MutableList<EditText>) {
		when (view) {
			is EditText -> inputs.add(view)
			is ViewGroup -> for (index in 0 until view.childCount) collectInputs(view.getChildAt(index), inputs)
		}
	}

	private fun form(activity: GpuiActivity): NestedScrollView =
		generateSequence(inputs(activity)[NOTES].parent) { it.parent }.filterIsInstance<NestedScrollView>().first()

	private companion object {
		const val MESSAGE = 0
		const val PASSWORD = 1
		const val NOTES = 2
		const val DATE = 3
		const val INPUTS = 4

		const val INPUT = 0xff2b2d31.toInt()
		const val FOCUSED_INPUT = 0xff383a40.toInt()
		const val OUTLINE = 0xffc23b3b.toInt()
		const val MENTION = 0xff8ab4f8.toInt()

		const val STATUS = 7

		const val FIRST_DATE = "01/01/2000"
		const val FIRST_DATE_STATUS = "Date: $FIRST_DATE"
		const val UNMASKED_DATE_STATUS = "Date: 01012000"

		val START = listOf("Message: ", "Sent: ", "Password: 0 characters", "Notes: 0 lines", "Received: ", "Message edits: 0", FIRST_DATE_STATUS)

		const val LONG = "A message that is much too long to fit on one line of the narrowest of screens"

		const val TEXTS = 15

		// No app provides this authority, so the host takes an item's type from the clip.
		const val NO_PROVIDER = "io.github.namecallfilter.gpui.input.missing"
	}
}
