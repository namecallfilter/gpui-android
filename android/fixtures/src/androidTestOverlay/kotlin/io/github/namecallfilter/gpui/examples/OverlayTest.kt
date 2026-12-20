package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.graphics.Point
import android.graphics.PointF
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.Choreographer
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.WindowManager
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.widget.NestedScrollView
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToInt

@RunWith(AndroidJUnit4::class)
class OverlayTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun aModalDialogOverAFocusedFieldTakesItsFocusTouchesAndKeysAndGivesFocusBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			focus(scenario, NAME)
			val name = onActivity(scenario) { field(it, NAME).text.toString() }
			val beneath = line(scenario, "Beneath: ")

			scenario.onActivity { click(it, "Open dialog") }
			await(scenario, "Dialog: open") { activity -> dialogHasFocus(activity) }
			awaitKeyboardGone(scenario)
			awaitAccessible("services to see only the dialog") { "Close" in it && "Open dialog" !in it && beneath !in it }
			// The keys go to the dialog, which has focus, and not to the field beneath it, not even through
			// the keyboard app that served the field, which Android gives them to first.
			instrumentation.sendStringSync("x")

			// A touch that goes down outside the dialog and ends on it is no click outside it.
			val scrim = texts(scenario) { true }.first { it.text == beneath }
			val down = SystemClock.uptimeMillis()
			touch(scrim, MotionEvent.ACTION_DOWN, down)
			touch(texts(scenario) { true }.first { it.text == "Dialog" }, MotionEvent.ACTION_UP, down)
			holds(scenario, "the dialog stayed open") { activity -> elementOrNull(activity, "Dialog: open") != null }

			// The touch is on the scrim, which is outside the dialog, and reaches nothing beneath it.
			tap(scrim)
			await(scenario, "Dialog: closed", "Closed by: outside", beneath) { activity ->
				field(activity, NAME).isFocused && keyboardShown(gpuiView(activity))
			}
			assertEquals(name, onActivity(scenario) { field(it, NAME).text.toString() })
			awaitAccessible("services to see the content again") { "Open dialog" in it }
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun theDialogsFieldIsTypedInAboveTheKeyboardAndBackClosesTheDialog() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			focus(scenario, NAME)
			val note = line(scenario, "Note: ")
			scenario.onActivity { click(it, "Open dialog") }
			await(scenario, "Dialog: open") { activity -> dialogHasFocus(activity) }
			awaitKeyboardGone(scenario)

			focus(scenario, NOTE)
			until(scenario, "the note is above the keyboard") { activity ->
				val field = field(activity, NOTE)
				val at = IntArray(2).also { field.getLocationInWindow(it) }
				keyboardShown(gpuiView(activity)) && at[1] + field.height <= field.rootView.height - insets(field, WindowInsetsCompat.Type.ime()).bottom
			}
			scenario.onActivity { type(it, "Hi") }
			await(scenario, "${note}Hi")

			// Back goes to the keyboard while it is up. It is sent through Android, which hands it to
			// the app's back callbacks. A keyboard app that is hidden before it has shown its window
			// takes Back as it shows it.
			until("the keyboard app showed its window", ::keyboardAppShown)
			scenario.onActivity { activity ->
				activity.getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(gpuiView(activity).windowToken, 0)
			}
			awaitKeyboardGone(scenario)
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			await(scenario, "Dialog: closed", "Closed by: back") { activity -> field(activity, NAME).isFocused }
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun aNewActivityFocusesTheDialogThatIsOpenAndFocusStillGoesBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			focus(scenario, NAME)
			scenario.onActivity { click(it, "Open dialog") }
			await(scenario, "Dialog: open") { activity -> dialogHasFocus(activity) }

			scenario.recreate()
			await(scenario, "Dialog: open") { activity -> dialogHasFocus(activity) }
			scenario.onActivity { click(it, "Close") }
			await(scenario, "Dialog: closed", "Closed by: close") { activity -> field(activity, NAME).isFocused }
		}
	}

	@Test
	fun aWheelOverTheDialogDoesNotScrollTheRowsBeneathIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			wheel()
			until(scenario, "the wheel scrolled the rows") { rows(it).scrollY > 0 }
			scenario.onActivity { rows(it).scrollTo(0, 0) }

			scenario.onActivity { click(it, "Open dialog") }
			await(scenario, "Dialog: open")
			wheel()
			holds(scenario, "the rows did not scroll") { rows(it).scrollY == 0 }
		}
	}

	@Test
	fun aMouseOverTheDialogsScrimHoversNothingBeneathIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val beneath = line(scenario, "Beneath: ")
			hover(beneath, MotionEvent.ACTION_HOVER_ENTER)
			until(scenario, "the mouse hovered the box beneath") { element(it, beneath).isHovered }
			hover(beneath, MotionEvent.ACTION_HOVER_EXIT)
			until(scenario, "the mouse left the box beneath") { !element(it, beneath).isHovered }

			scenario.onActivity { click(it, "Open dialog") }
			await(scenario, "Dialog: open")
			hover(beneath, MotionEvent.ACTION_HOVER_ENTER)
			holds(scenario, "the box beneath the scrim is not hovered") { !element(it, beneath).isHovered }
			hover(beneath, MotionEvent.ACTION_HOVER_EXIT)
		}
	}

	@Test
	fun aTouchAWheelAndAMouseBesideTheDialogAsItGrowsReachNothingBeneathIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val beneath = line(scenario, "Beneath: ")
			val pressed = line(scenario, PRESSED_BENEATH)
			withAnimators(scenario, durationScale = SLOW) {
				scenario.onActivity { click(it, "Open dialog") }
				awaitOpening()
				mouse(MotionEvent.ACTION_SCROLL, -1f) { besideTheDialog(it, rows(it)) }
				mouse(MotionEvent.ACTION_HOVER_ENTER, 0f) { besideTheDialog(it, element(it, beneath)) }
				tapWhereTheDialogIsNotDrawn { besideTheDialog(it, element(it, beneath)) }
				await(scenario, "Dialog: closed", "Closed by: outside", beneath, pressed)
			}
			assertTrue("the rows beneath the dialog scrolled", onActivity(scenario) { rows(it).scrollY == 0 })
			assertTrue("the box beneath the dialog is hovered", onActivity(scenario) { !element(it, beneath).isHovered })
			hover(beneath, MotionEvent.ACTION_HOVER_EXIT)
		}
	}

	@Test
	fun aTouchAWheelAndAMouseOnTheBoxsOverlayAboveTheDialogAsItGrowsReachNothingOfItAndTheTouchIsOutsideTheDialog() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Box") }
			val boxOverlay = texts(scenario) { texts -> texts.any { it.text == BOX_OVERLAY } }.first { it.text == BOX_OVERLAY }
			// The app is told of a finger that goes down on the box's overlay, and Android's listeners of the mouse's.
			val reached = ArrayList<Int>()
			scenario.onActivity { activity ->
				val overlay = element(activity, BOX_OVERLAY)
				overlay.setOnHoverListener { _, event -> reached.add(event.actionMasked); false }
				overlay.setOnGenericMotionListener { _, event -> reached.add(event.actionMasked); false }
			}
			val pressed = line(scenario, "Box overlay pressed: ").removePrefix("Box overlay pressed: ").toInt() + 1
			tap(boxOverlay)
			await(scenario, "Box overlay pressed: $pressed")
			mouse(MotionEvent.ACTION_SCROLL, -1f) { middle(element(it, BOX_OVERLAY)) }
			mouse(MotionEvent.ACTION_HOVER_ENTER, 0f) { middle(element(it, BOX_OVERLAY)) }
			mouse(MotionEvent.ACTION_HOVER_EXIT, 0f) { middle(element(it, BOX_OVERLAY)) }
			check(now { MotionEvent.ACTION_SCROLL in reached && MotionEvent.ACTION_HOVER_ENTER in reached }) {
				"the box's overlay is not reached by a wheel and a mouse over it: $reached"
			}
			now { reached.clear() }

			withAnimators(scenario, durationScale = SLOW) {
				scenario.onActivity { click(it, "Open dialog") }
				awaitOpening()
				// The box's overlay was mounted before the dialog, so it is beneath it.
				mouse(MotionEvent.ACTION_SCROLL, -1f) { aboveTheDialog(it, element(it, BOX_OVERLAY)) }
				mouse(MotionEvent.ACTION_HOVER_ENTER, 0f) { aboveTheDialog(it, element(it, BOX_OVERLAY)) }
				tapWhereTheDialogIsNotDrawn { aboveTheDialog(it, element(it, BOX_OVERLAY)) }
				await(scenario, "Dialog: closed", "Closed by: outside")
			}
			assertEquals("the finger went down on the box's overlay", "Box overlay pressed: $pressed", line(scenario, "Box overlay pressed: "))
			assertTrue("the box's overlay got the mouse's events $reached", now { reached.isEmpty() })
			mouse(MotionEvent.ACTION_HOVER_EXIT, 0f) { middle(element(it, BOX_OVERLAY)) }
		}
	}

	@Test
	fun aTouchOnTheDialogAsItShrinksAwayReachesWhatIsBeneathIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val beneath = line(scenario, "Beneath: ")
			val count = beneath.removePrefix("Beneath: ").toInt()
			val pressed = line(scenario, PRESSED_BENEATH).removePrefix(PRESSED_BENEATH).toInt()
			withAnimators(scenario, durationScale = SLOW) {
				scenario.onActivity { click(it, "Open dialog") }
				await(scenario, "Dialog: open")
				scenario.onActivity { click(it, "Close") }
				await(scenario, "Dialog: closed", "Closed by: close")
				val boxText = texts(scenario) { texts -> texts.any { it.text == beneath } }.first { it.text == beneath }
				val page = onActivity(scenario) { middle(rows(it)) }
				val screen = instrumentation.uiAutomation.takeScreenshot()
				val shown = screen.getPixel(page.x.roundToInt(), page.y.roundToInt())
				screen.recycle()
				check(abs(Color.red(shown) - PAGE_RED / 2) <= 8) {
					"the dialog's scrim does not dim the rows' page as the dialog shrinks: #${Integer.toHexString(shown)}"
				}
				// The count is under the dialog's scrim or its card, as the dialog is drawn now.
				tap(boxText)
				await(scenario, "Beneath: ${count + 1}", "$PRESSED_BENEATH${pressed + 1}")
			}
		}
	}

	@Test
	fun aFingerThatGoesDownOnTheDialogAsItGrowsAndLiftsBesideItIsNotATouchOutsideIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val beneath = line(scenario, "Beneath: ")
			withAnimators(scenario, durationScale = SLOW) {
				scenario.onActivity { click(it, "Open dialog") }
				awaitOpening()
				val down = SystemClock.uptimeMillis()
				touch(finger(now { middle(element(it, "Dialog")) }), MotionEvent.ACTION_DOWN, down)
				val beside = finger(now { besideTheDialog(it, element(it, beneath)) })
				touch(beside, MotionEvent.ACTION_MOVE, down)
				touch(beside, MotionEvent.ACTION_UP, down)
				// The dialog only grows, so the finger lifted where it was not drawn.
				now { besideTheDialog(it, element(it, beneath)) }
			}
			holds(scenario, "the dialog stays open") { elementOrNull(it, "Dialog: open") != null }
			scenario.onActivity { click(it, "Close") }
			await(scenario, "Dialog: closed", "Closed by: close")
		}
	}

	@Test
	fun aFingerThatGoesDownBesideTheDialogAsItGrowsAndLiftsOnceBackHasClosedItReachesNothing() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val beneath = line(scenario, "Beneath: ")
			val pressed = line(scenario, PRESSED_BENEATH)
			withAnimators(scenario, durationScale = SLOW) {
				scenario.onActivity { click(it, "Open dialog") }
				awaitOpening()
				val at = { activity: GpuiActivity -> besideTheDialog(activity, element(activity, beneath)) }
				val finger = finger(now(at))
				val dialog = now { activity ->
					generateSequence(element(activity, "Dialog")) { it.parent as? View }.first { it.scaleX < 1f }
				}
				val down = SystemClock.uptimeMillis()
				touch(finger, MotionEvent.ACTION_DOWN, down)
				try {
					now(at)
					withAnimators(scenario) {
						instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
						await("the dialog's exit to end") { now { !dialog.isAttachedToWindow } }
					}
				} finally {
					touch(finger, MotionEvent.ACTION_UP, down)
				}
			}
			val lines = listOf("Dialog: closed", "Closed by: back", beneath, pressed)
			await(scenario, *lines.toTypedArray())
			holds(scenario, "the lift reached nothing") { activity -> lines.all { elementOrNull(activity, it) != null } }
		}
	}

	@Test
	fun theKeysThatMoveFocusMoveItOnlyInTheDialog() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			// Gboard takes a Tab that comes while an input has focus, says it handled it, and sends it back over the
			// input's connection later. The app moves focus only then, and a Tab that Gboard took for an input that focus
			// has since left is lost. The window is kept from the input method, so each Tab reaches the app as it is sent.
			scenario.onActivity { it.window.addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM) }
			scenario.onActivity { click(it, "Open dialog") }
			await(scenario, "Dialog: open") { activity -> dialogHasFocus(activity) }
			val focused = HashSet<View>()
			repeat(4) {
				instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
				instrumentation.waitForIdleSync()
				val view = onActivity(scenario) { activity -> gpuiView(activity).findFocus()?.takeIf { !inContent(activity, it) } }
				check(view != null) { "Tab moved focus out of the dialog" }
				focused.add(view)
			}
			check(focused.size > 1) { "Tab kept focus on $focused" }
		}
	}

	@Test
	fun theMenuIsUnderItsButtonInEachFrameOfAScrollThatTheRowsAnimate() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Menu") }
			await(scenario, "Menu: open")
			until(scenario, "the menu is under its button") { underItsButton(it) }

			// The rows scroll as they are drawn, after the rest of the frame's work, so what a frame drew is read once it is
			// done.
			var frames = 0
			val apart = ArrayList<Int>()
			var drawn: ViewTreeObserver.OnPreDrawListener? = null
			scenario.onActivity { activity ->
				val view = gpuiView(activity)
				val listener = ViewTreeObserver.OnPreDrawListener {
					view.post {
						frames++
						if (!underItsButton(activity)) apart.add(frames)
					}
					true
				}
				drawn = listener
				view.viewTreeObserver.addOnPreDrawListener(listener)
				rows(activity).smoothScrollBy(0, dp(activity, 40))
			}
			until(scenario, "the rows scrolled") { rows(it).scrollY == dp(it, 40) }
			val (count, wrong) = onActivity(scenario) { activity ->
				gpuiView(activity).viewTreeObserver.removeOnPreDrawListener(drawn)
				frames to apart.toList()
			}
			assertTrue("the menu was apart from its button in frames $wrong of $count", count > 2 && wrong.isEmpty())
		}
	}

	@Test
	fun theMenuFollowsItsButtonAsTheRowsScrollAndStaysItsMarginInsideTheSafeArea() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val picked = line(scenario, "Picked: ")
			scenario.onActivity { click(it, "Menu") }
			await(scenario, "Menu: open")
			until(scenario, "the menu is under its button") { underItsButton(it) }

			val before = onActivity(scenario) { onScreen(element(it, "Menu"))[1] }
			scenario.onActivity { rows(it).scrollBy(0, dp(it, 40)) }
			until(scenario, "the menu followed its button") { activity ->
				onScreen(element(activity, "Menu"))[1] < before && underItsButton(activity)
			}

			// The button is above the safe area, and the menu is kept its margin below the area's top.
			scenario.onActivity { rows(it).scrollTo(0, dp(it, 700)) }
			until(scenario, "the menu stayed inside the safe area") { activity ->
				val button = onScreen(element(activity, "Menu"))
				val menu = onScreen(element(activity, "Menu item"))
				val top = safeArea(activity).top
				button[1] + element(activity, "Menu").height < top &&
					abs(menu[1] - (top + dp(activity, MENU_MARGIN))) <= 1 && abs(menu[0] - button[0]) <= 1
			}

			// A touch on the menu, which is not modal, is the menu's.
			scenario.onActivity { rows(it).scrollTo(0, 0) }
			until(scenario, "the menu is back under its button") { underItsButton(it) }
			tap(texts(scenario) { true }.first { it.text == "Menu item" })
			await(scenario, "Menu: closed", "Picked: ${picked.removePrefix("Picked: ").toInt() + 1}")

			scenario.onActivity { click(it, "Menu") }
			await(scenario, "Menu: open")
			// Back is sent through Android, which hands it to the app's back callbacks.
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			await(scenario, "Menu: closed")
		}
	}

	@Test
	fun theMenuIsKeptItsMarginInsideTheSideOfTheSafeAreaThatItsButtonIsDrawnAgainst() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Menu") }
			await(scenario, "Menu: open")
			until(scenario, "the menu is under its button") { underItsButton(it) }
			// Drawn from the left of the safe area, the button leaves the menu no room inside the margin lined up by either
			// of its edges.
			scenario.onActivity { activity ->
				val button = element(activity, "Menu")
				button.translationX = (safeArea(activity).left - onScreen(button)[0]).toFloat()
			}
			until(scenario, "the menu is its margin inside the left of the safe area") { activity ->
				abs(onScreen(element(activity, "Menu item"))[0] - (safeArea(activity).left + dp(activity, MENU_SIDE_MARGIN))) <= 1
			}
		}
	}

	@Test
	fun theLowMenuOpensAboveItsButtonLinedUpByItsEndAndScalesAboutWhereItMeetsTheButton() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Low menu") }
			until(scenario, "the low menu is above its button, lined up by its end") { activity ->
				val button = drawn(element(activity, "Low menu"))
				val menu = drawn(elementOrNull(activity, LOW_MENU_ITEM) ?: return@until false)
				abs(menu.bottom - button.top) <= 1 && abs(menu.right - button.right) <= 1
			}

			// The menu is wider than the button, so it meets the button along the whole of the button's top.
			// The menu's overlay, which an exit of the whole menu scales, scales about the same point.
			val (pivots, middle) = onActivity(scenario) { activity ->
				val menu = element(activity, LOW_MENU_ITEM)
				val overlay = (menu.parent as View).parent as View
				val button = drawn(element(activity, "Low menu"))
				val pivots = listOf(menu, overlay).map { view ->
					val (x, y) = onScreen(view)
					PointF(x + view.pivotX, y + view.pivotY)
				}
				pivots to PointF(button.exactCenterX(), button.top.toFloat())
			}
			for (pivot in pivots) {
				assertTrue("the low menu scales about $pivots, not $middle", abs(pivot.x - middle.x) <= 1 && abs(pivot.y - middle.y) <= 1)
			}

			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			until(scenario, "back closed the low menu") { elementOrNull(it, LOW_MENU_ITEM) == null }
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun theLowMenuIsKeptItsMarginAboveTheKeyboard() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			focus(scenario, NAME)
			scenario.onActivity { click(it, "Low menu") }
			until(scenario, "the low menu is its margin above the keyboard") { activity ->
				val menu = drawn(elementOrNull(activity, LOW_MENU_ITEM) ?: return@until false)
				keyboardShown(gpuiView(activity)) && abs(menu.bottom - (safeArea(activity).bottom - dp(activity, MENU_MARGIN))) <= 1
			}
			scenario.onActivity { click(it, "Low menu") }
			until(scenario, "the low menu closed") { elementOrNull(it, LOW_MENU_ITEM) == null }
		}
	}

	@EmulatorOnly(Needs.KEYBOARD)
	@Test
	fun theLowMenuFollowsTheKeyboardInEachFrameAsItGoesWithNothingFocused() {
		assumeTrue("the keyboard moves in frames from Android 11", Build.VERSION.SDK_INT >= Build.VERSION_CODES.R)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			focus(scenario, NAME)
			scenario.onActivity { click(it, "Low menu") }
			until(scenario, "the low menu is its margin above the keyboard") { activity ->
				val menu = drawn(elementOrNull(activity, LOW_MENU_ITEM) ?: return@until false)
				abs(menu.bottom - (safeArea(activity).bottom - dp(activity, MENU_MARGIN))) <= 1
			}
			withAnimators(scenario, durationScale = KEYBOARD_SLOW) {
				// Nothing has focus as the keyboard goes, so no cursor blinks to draw frames that place the menu anew.
				val bottoms = HashSet<Int>()
				var sampling = true
				scenario.onActivity { activity ->
					val menu = element(activity, LOW_MENU_ITEM)
					Choreographer.getInstance().postFrameCallback(object : Choreographer.FrameCallback {
						override fun doFrame(frameTimeNanos: Long) {
							if (!sampling) return
							bottoms.add(drawn(menu).bottom)
							Choreographer.getInstance().postFrameCallback(this)
						}
					})
					val window = activity.window.decorView
					WindowCompat.getInsetsController(activity.window, window).hide(WindowInsetsCompat.Type.ime())
					window.findFocus()?.clearFocus()
				}
				until(scenario, "the low menu is back above its button with nothing focused") { activity ->
					val menu = drawn(element(activity, LOW_MENU_ITEM))
					activity.window.decorView.findFocus() == null && abs(menu.bottom - drawn(element(activity, "Low menu")).top) <= 1
				}
				val places = onActivity(scenario) {
					sampling = false
					bottoms.size
				}
				assertTrue("the low menu was drawn in $places places as the keyboard went", places > 5)
			}
		}
	}

	@Test
	fun theLowMenusItemLightsWhileAKeyboardFocusesTheMenuAndATapOnItClosesIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Low menu") }
			until(scenario, "the low menu opened unlit") { activity ->
				elementOrNull(activity, LOW_MENU_ITEM) != null && color(activity, LOW_MENU_ITEM) != LIT
			}
			// A keyboard takes the window out of touch mode as it focuses a view.
			val focused = onActivity(scenario) { activity ->
				((element(activity, LOW_MENU_ITEM).parent as View).parent as View).requestFocusFromTouch()
			}
			check(focused) { "the low menu took no focus" }
			until(scenario, "the low menu's item lit") { color(it, LOW_MENU_ITEM) == LIT }
			tap(texts(scenario) { true }.first { it.text == LOW_MENU_ITEM })
			until(scenario, "the tap closed the low menu") { elementOrNull(it, LOW_MENU_ITEM) == null }
		}
	}

	@Test
	fun aTouchBesideTheSnackbarReachesWhatIsBeneathItAndIsOutsideItAsItGoesDownAndOneOnItIsNeither() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val beneath = line(scenario, "Beneath: ")
			val count = beneath.removePrefix("Beneath: ").toInt()
			val outside = line(scenario, OUTSIDE_SNACKBAR)
			val outsides = outside.removePrefix(OUTSIDE_SNACKBAR).toInt()
			scenario.onActivity { click(it, "Snackbar") }
			val texts = texts(scenario) { texts -> texts.any { it.text == SNACKBAR } }
			val snackbar = texts.first { it.text == SNACKBAR }
			val box = texts.first { it.text == beneath }
			assertTrue("the snackbar is below the count, at ${snackbar.bounds} and ${box.bounds}", snackbar.bounds.top > box.bounds.bottom)

			tap(snackbar)
			holds(scenario, "nothing beneath the snackbar took the touch, which was not outside it") { activity ->
				elementOrNull(activity, beneath) != null && elementOrNull(activity, outside) != null
			}
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			await(scenario, "$OUTSIDE_SNACKBAR${outsides + 1}", beneath)
			touch(box, MotionEvent.ACTION_UP, down)
			await(scenario, "Beneath: ${count + 1}", "$OUTSIDE_SNACKBAR${outsides + 1}")
		}
	}

	@Test
	fun thePickerTakesFocusAndKeepsItFromTabYetATouchReachesWhatIsBeneathItAndBackDismissesIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			// The window is kept from the input method, so each Tab reaches the app as it is sent.
			scenario.onActivity { it.window.addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM) }
			val beneath = line(scenario, "Beneath: ")
			val count = beneath.removePrefix("Beneath: ").toInt()
			scenario.onActivity { click(it, "Picker") }
			await(scenario, PICKER_OPEN) { activity -> pickerHasFocus(activity) }

			tap(texts(scenario) { true }.first { it.text == beneath })
			await(scenario, "Beneath: ${count + 1}", PICKER_OPEN) { activity -> pickerHasFocus(activity) }
			repeat(2) {
				instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_TAB)
				instrumentation.waitForIdleSync()
				check(onActivity(scenario) { pickerHasFocus(it) }) { "Tab moved focus out of the picker" }
			}

			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			await(scenario, "Picker: closed")
		}
	}

	@Test
	fun thePickerIsAsWideAsItsButtonAndMovedAlongItAndUpOffIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Picker") }
			until(scenario, "the picker is as wide as its button, moved right along it and up off it") { activity ->
				val button = drawn(element(activity, "Picker"))
				val picker = drawn(elementOrNull(activity, PICKER_ITEM) ?: return@until false)
				abs(picker.width() - button.width()) <= 1 && abs(picker.left - (button.left + dp(activity, PICKER_ALONG))) <= 1 &&
					abs(picker.bottom - (button.top - dp(activity, PICKER_AWAY))) <= 1
			}
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			await(scenario, "Picker: closed")
		}
	}

	@Test
	fun theShieldLeavesFocusWhereItIsAndKeepsATouchFromWhatIsBeneathItWhichDismissesIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { it.window.addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM) }
			scenario.onActivity { field(it, NAME).requestFocus() }
			until(scenario, "the name took focus") { field(it, NAME).isFocused }
			val beneath = line(scenario, "Beneath: ")
			scenario.onActivity { click(it, "Shield") }
			await(scenario, SHIELD_OPEN, SHIELD)
			holds(scenario, "the name kept focus and its place in the order that Tab moves focus in") { activity ->
				val name = field(activity, NAME)
				name.isFocused && name in ArrayList<View>().also { gpuiView(activity).addFocusables(it, View.FOCUS_FORWARD) }
			}
			awaitAccessible("services to see the shield and nothing beneath it") { SHIELD in it && beneath !in it }

			tap(texts(scenario) { true }.first { it.text == beneath })
			await(scenario, "Shield: closed", beneath) { activity -> field(activity, NAME).isFocused }
		}
	}

	@Test
	fun theSnackbarIsStackedAboveTheDialogMountedAfterItByItsZIndex() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Snackbar") }
			texts(scenario) { texts -> texts.any { it.text == SNACKBAR } }
			scenario.onActivity { click(it, "Open dialog") }
			await(scenario, "Dialog: open")
			awaitAccessible("services to see the dialog and the snackbar above it") { "Close" in it && SNACKBAR in it }
			assertTrue("the snackbar is drawn above the dialog", onActivity(scenario) { stackedAbove(it, SNACKBAR, "Dialog") })

			// The snackbar is above the dialog, so a touch on it is the snackbar's and not outside the dialog.
			tap(texts(scenario) { true }.first { it.text == SNACKBAR })
			holds(scenario, "the dialog stayed open") { activity -> elementOrNull(activity, "Dialog: open") != null }
			scenario.onActivity { click(it, "Close") }
			await(scenario, "Dialog: closed", "Closed by: close")
		}
	}

	@Test
	fun raisingTheBoxsOverlayMovesItAboveTheSnackbarWithoutTakingItOutOfTheWindow() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Box") }
			scenario.onActivity { click(it, "Snackbar") }
			texts(scenario) { texts -> texts.any { it.text == BOX_OVERLAY } && texts.any { it.text == SNACKBAR } }
			assertTrue("the snackbar is drawn above the box's overlay", onActivity(scenario) { stackedAbove(it, SNACKBAR, BOX_OVERLAY) })
			val detached = AtomicInteger()
			scenario.onActivity { activity ->
				overlayOf(activity, element(activity, BOX_OVERLAY)).addOnAttachStateChangeListener(
					object : View.OnAttachStateChangeListener {
						override fun onViewAttachedToWindow(view: View) = Unit

						override fun onViewDetachedFromWindow(view: View) {
							detached.incrementAndGet()
						}
					},
				)
			}

			scenario.onActivity { click(it, "Raise box") }
			until(scenario, "the box's overlay is drawn above the snackbar") { activity -> stackedAbove(activity, BOX_OVERLAY, SNACKBAR) }
			assertEquals("times the box's overlay left the window", 0, detached.get())

			scenario.onActivity { click(it, "Lower box") }
			until(scenario, "the snackbar is drawn above the box's overlay again") { activity -> stackedAbove(activity, SNACKBAR, BOX_OVERLAY) }
			assertEquals("times the box's overlay left the window", 0, detached.get())
		}
	}

	@Test
	fun theBoxsOverlayIsShownOnlyWhileTheBoxIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			holds(scenario, "the hidden box's overlay is not shown") { activity -> elementOrNull(activity, BOX_OVERLAY) == null }

			scenario.onActivity { click(it, "Box") }
			texts(scenario) { texts -> texts.any { it.text == BOX_OVERLAY } }

			scenario.onActivity { click(it, "Box") }
			until(scenario, "the box's overlay went with the box") { activity -> elementOrNull(activity, BOX_OVERLAY) == null }
		}
	}

	@Test
	fun theDialogIsAboveTheBoxsOverlayThatWasMountedBeforeIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			scenario.onActivity { click(it, "Box") }
			texts(scenario) { texts -> texts.any { it.text == BOX_OVERLAY } }
			scenario.onActivity { click(it, "Open dialog") }
			await(scenario, "Dialog: open")
			awaitAccessible("services to see the dialog and not the box's overlay") { "Close" in it && BOX_OVERLAY !in it }

			// The box's overlay is under the scrim, which is outside the dialog.
			tap(texts(scenario) { true }.first { it.text == BOX_OVERLAY })
			await(scenario, "Dialog: closed", "Closed by: outside")
		}
	}

	@Test
	fun theListsMenuOpensAgainstEachSideOfWhereItsButtonIsDrawn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val placements = HashSet<String>()
			repeat(PLACEMENTS) {
				val placement = openListMenu(scenario)
				until(scenario, "the list's menu is placed $placement against its button") { placedAgainstItsButton(it, placement) }
				placements.add(placement)
				scenario.onActivity { click(it, "List menu") }
				await(scenario, LIST_MENU_CLOSED)
			}
			assertEquals(PLACEMENTS, placements.size)
		}
	}

	@Test
	fun theListsMenuFollowsItsRowIsShownOnlyWhileTheRowIsAndTakesBackOnceItIsBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			val placement = openListMenu(scenario)
			until(scenario, "the list's menu is placed against its button") { placedAgainstItsButton(it, placement) }

			// A list moves its rows as it scrolls, with no layout of the rest.
			val before = onActivity(scenario) { onScreen(element(it, "List menu"))[1] }
			scenario.onActivity { listView(it).scrollBy(0, dp(it, 8)) }
			until(scenario, "the list's menu followed its row") { activity ->
				onScreen(element(activity, "List menu"))[1] < before && placedAgainstItsButton(activity, placement)
			}

			// The list keeps the row's node while the row is just out of sight, in no view.
			scenario.onActivity { listView(it).scrollBy(0, dp(it, 96)) }
			until(scenario, "the list's menu went with its row") { activity ->
				elementOrNull(activity, "List menu") == null && elementOrNull(activity, "List menu item") == null
			}
			// A batch while the row is out of sight gives back to the activity.
			scenario.onActivity { click(it, "Snackbar") }
			texts(scenario) { texts -> texts.any { it.text == SNACKBAR } }

			scenario.onActivity { listView(it).scrollBy(0, -dp(it, 104)) }
			until(scenario, "the list's menu came back with its row") { placedAgainstItsButton(it, placement) }
			instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			await(scenario, LIST_MENU_CLOSED)
		}
	}

	private fun reset(scenario: ActivityScenario<GpuiActivity>) {
		// Typing takes the device out of touch mode, where a view that loses focus hands it to the first view that takes
		// it, and a field brings the keyboard up as it takes focus.
		instrumentation.setInTouchMode(true)
		val lines = texts(scenario) { texts -> texts.any { it.text.startsWith("Beneath: ") } }
		val shown = lines.map { it.text }
		// The shield keeps what is beneath it from a touch, which dismisses it.
		if (SHIELD in shown) tap(lines.first { it.text.startsWith("Beneath: ") })
		if (PICKER_OPEN in shown) scenario.onActivity { click(it, "Picker") }
		if ("Dialog: open" in shown) scenario.onActivity { click(it, "Close") }
		if ("Menu: open" in shown) scenario.onActivity { click(it, "Menu") }
		if (SNACKBAR in shown) scenario.onActivity { click(it, "Snackbar") }
		if (BOX_OVERLAY in shown) scenario.onActivity { click(it, "Box") }
		if ("Lower box" in shown) scenario.onActivity { click(it, "Lower box") }
		if (LOW_MENU_ITEM in shown) scenario.onActivity { click(it, "Low menu") }
		scenario.onActivity { listView(it).scrollBy(0, -listView(it).height * 10) }
		if (onActivity(scenario) { elementOrNull(it, LIST_MENU_CLOSED) } == null) {
			until(scenario, "the button of the list's menu is in sight") { elementOrNull(it, "List menu") != null }
			scenario.onActivity { click(it, "List menu") }
		}
		await(scenario, "Dialog: closed", "Menu: closed", LIST_MENU_CLOSED, "Picker: closed", "Shield: closed") { activity ->
			elementOrNull(activity, SNACKBAR) == null && elementOrNull(activity, BOX_OVERLAY) == null &&
				elementOrNull(activity, LOW_MENU_ITEM) == null && elementOrNull(activity, "Raise box") != null
		}
		scenario.onActivity { rows(it).scrollTo(0, 0) }
		unfocus(scenario)
	}

	private fun focus(scenario: ActivityScenario<GpuiActivity>, hint: String) {
		val bounds = onActivity(scenario) { activity -> Rect().also { field(activity, hint).getGlobalVisibleRect(it) } }
		tap(Text(hint, bounds))
		until(scenario, "$hint took focus and brought the keyboard up") { activity -> field(activity, hint).isFocused && keyboardShown(gpuiView(activity)) }
	}

	private fun inContent(activity: GpuiActivity, view: View): Boolean {
		val content = gpuiView(activity).getChildAt(0)
		var at: View? = view
		while (at != null && at !== content) at = at.parent as? View
		return at === content
	}

	private fun dialogHasFocus(activity: GpuiActivity): Boolean {
		val focused = gpuiView(activity).findFocus()
		return focused != null && focused !is EditText && !field(activity, NAME).isFocused
	}

	private fun stackedAbove(activity: GpuiActivity, upper: String, lower: String): Boolean {
		val upperOverlay = overlayOf(activity, element(activity, upper))
		val lowerOverlay = overlayOf(activity, element(activity, lower))
		val overlays = upperOverlay.parent as ViewGroup
		return overlays.indexOfChild(upperOverlay) > overlays.indexOfChild(lowerOverlay)
	}

	private fun overlayOf(activity: GpuiActivity, view: View): View {
		val gpui = gpuiView(activity)
		return generateSequence(view) { it.parent as? View }.first { (it.parent as? View)?.parent === gpui }
	}

	private fun pickerHasFocus(activity: GpuiActivity): Boolean {
		val focused = gpuiView(activity).findFocus() ?: return false
		val item = elementOrNull(activity, PICKER_ITEM) ?: return false
		return generateSequence(item) { it.parent as? View }.any { it === focused }
	}

	private fun underItsButton(activity: GpuiActivity): Boolean {
		val button = element(activity, "Menu")
		val at = onScreen(button)
		val menu = onScreen(element(activity, "Menu item"))
		return abs(menu[0] - at[0]) <= 1 && abs(menu[1] - (at[1] + button.height)) <= 1
	}

	private fun onScreen(view: View): IntArray = IntArray(2).also { view.getLocationOnScreen(it) }

	private fun safeArea(activity: GpuiActivity): Rect {
		val view = gpuiView(activity)
		val bars = insets(view, WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
		val keyboard = insets(view, WindowInsetsCompat.Type.ime()).bottom
		val window = view.rootView
		val (x, y) = onScreen(window)
		val area = Rect(x + bars.left, y + bars.top, x + window.width - bars.right, y + window.height - max(bars.bottom, keyboard))
		check(area.intersect(drawn(view))) { "the app's view is outside its window's safe area" }
		return area
	}

	private fun openListMenu(scenario: ActivityScenario<GpuiActivity>): String {
		scenario.onActivity { click(it, "List menu") }
		val line = texts(scenario) { texts -> texts.any { it.text.startsWith("List menu: ") && it.text != LIST_MENU_CLOSED } }
		return line.first { it.text.startsWith("List menu: ") }.text.removePrefix("List menu: ")
	}

	private fun placedAgainstItsButton(activity: GpuiActivity, placement: String): Boolean {
		val button = drawn(elementOrNull(activity, "List menu") ?: return false)
		val menuBox = boxOrNull(activity, "List menu item") ?: return false
		val at = IntArray(2).also(menuBox::locationOnScreen)
		val menu = Rect(at[0], at[1], at[0] + menuBox.width, at[1] + menuBox.height).apply { inset(-dp(activity, 4), -dp(activity, 4)) }
		fun near(a: Int, b: Int) = abs(a - b) <= 1
		return when (placement) {
			"bottom start" -> near(menu.top, button.bottom) && near(menu.left, button.left)
			"right center" -> near(menu.left, button.right) && near(menu.centerY(), button.centerY())
			"top end" -> near(menu.bottom, button.top) && near(menu.right, button.right)
			"left start" -> near(menu.right, button.left) && near(menu.top, button.top)
			else -> error("no placement $placement")
		}
	}

	private fun drawn(view: View): Rect = onScreen(view).let { (x, y) -> Rect(x, y, x + view.width, y + view.height) }

	private fun listView(activity: GpuiActivity): View =
		checkNotNull(find(activity.findViewById(android.R.id.content)) { it is RecyclerView })

	private fun dp(activity: GpuiActivity, dp: Int): Int = (dp * activity.resources.displayMetrics.density).roundToInt()

	private fun wheel() = mouse(MotionEvent.ACTION_SCROLL, -1f) { middle(rows(it)) }

	private fun hover(label: String, action: Int) = mouse(action, 0f) { middle(element(it, label)) }

	// Android rejects injected mouse events; dispatch directly to the window without waiting for idle.
	private fun mouse(action: Int, scroll: Float, at: (GpuiActivity) -> PointF) {
		now { activity ->
			val point = at(activity)
			val pointer = MotionEvent.PointerProperties().apply { toolType = MotionEvent.TOOL_TYPE_MOUSE }
			val coords = MotionEvent.PointerCoords().apply {
				x = point.x
				y = point.y
				setAxisValue(MotionEvent.AXIS_VSCROLL, scroll)
			}
			val time = SystemClock.uptimeMillis()
			val event = MotionEvent.obtain(time, time, action, 1, arrayOf(pointer), arrayOf(coords), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_MOUSE, 0)
			activity.window.decorView.dispatchGenericMotionEvent(event)
			event.recycle()
		}
	}

	private fun middle(view: View): PointF = Rect().also { view.getGlobalVisibleRect(it) }.let { PointF(it.exactCenterX(), it.exactCenterY()) }

	private fun besideTheDialog(activity: GpuiActivity, view: View): PointF {
		val drawnFrom = dialogDrawnFrom(activity).x
		val at = Rect().also { view.getGlobalVisibleRect(it) }
		check(at.left + 1 < drawnFrom) { "the dialog is drawn from $drawnFrom, which is not right of where $view starts, ${at.left}" }
		return PointF(at.left + 1f, at.exactCenterY())
	}

	private fun aboveTheDialog(activity: GpuiActivity, view: View): PointF {
		val drawnFrom = dialogDrawnFrom(activity).y
		val at = Rect().also { view.getGlobalVisibleRect(it) }
		check(at.top + 1 < drawnFrom) { "the dialog is drawn from $drawnFrom, which is not below where $view starts, ${at.top}" }
		return PointF(at.exactCenterX(), at.top + 1f)
	}

	private fun tapWhereTheDialogIsNotDrawn(at: (GpuiActivity) -> PointF) {
		val finger = finger(now(at))
		val down = SystemClock.uptimeMillis()
		touch(finger, MotionEvent.ACTION_DOWN, down)
		try {
			now(at)
		} finally {
			touch(finger, MotionEvent.ACTION_UP, down)
		}
	}

	private fun finger(point: PointF): Text =
		Text("", Rect(point.x.roundToInt(), point.y.roundToInt(), point.x.roundToInt(), point.y.roundToInt()))

	// Uses now() because API 29 EditText magnifier updates keep the main thread busy every frame while the dialog scales.
	private fun awaitOpening() = await("the dialog to open") { now { elementOrNull(it, "Dialog: open") != null } }

	private fun dialogDrawnFrom(activity: GpuiActivity): Point {
		val growing = generateSequence(element(activity, "Dialog")) { it.parent as? View }.firstOrNull { it.scaleX < 1f }
		val drawnFrom = IntArray(2).also { checkNotNull(growing) { "the dialog has grown" }.getLocationInWindow(it) }
		return Point(drawnFrom[0], drawnFrom[1])
	}

	private fun line(scenario: ActivityScenario<GpuiActivity>, prefix: String): String =
		texts(scenario) { texts -> texts.any { it.text.startsWith(prefix) } }.first { it.text.startsWith(prefix) }.text

	private fun await(scenario: ActivityScenario<GpuiActivity>, vararg lines: String, settled: (GpuiActivity) -> Boolean = { true }) {
		texts(scenario, settled) { texts -> lines.all { line -> texts.any { it.text == line } } }
	}

	private fun until(scenario: ActivityScenario<GpuiActivity>, what: String, condition: (GpuiActivity) -> Boolean) {
		until(what) { onActivity(scenario, condition) }
	}

	private fun until(what: String, condition: () -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!condition()) {
			check(SystemClock.uptimeMillis() < deadline) { "never $what" }
			SystemClock.sleep(16)
		}
	}

	private fun holds(scenario: ActivityScenario<GpuiActivity>, what: String, condition: (GpuiActivity) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 1_000
		while (SystemClock.uptimeMillis() < deadline) {
			check(onActivity(scenario, condition)) { "not $what" }
			SystemClock.sleep(16)
		}
	}

	private fun awaitAccessible(what: String, condition: (Set<String>) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val texts = accessibleTexts()
			if (condition(texts)) return
			check(SystemClock.uptimeMillis() < deadline) { "waited for $what, and they see $texts" }
			SystemClock.sleep(16)
		}
	}

	private fun keyboardAppShown(): Boolean = "mWindowVisible=true" in shell("dumpsys input_method")

	private fun gpuiView(activity: GpuiActivity): GpuiView = find(activity.findViewById(android.R.id.content)) { it is GpuiView } as GpuiView

	private fun rows(activity: GpuiActivity): NestedScrollView = find(activity.findViewById(android.R.id.content)) { it is NestedScrollView } as NestedScrollView

	private fun field(activity: GpuiActivity, hint: String): EditText =
		find(activity.findViewById(android.R.id.content)) { it is EditText && it.hint?.toString() == hint } as EditText

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private companion object {
		const val NAME = "Name"
		const val NOTE = "Note"
		const val SNACKBAR = "Snackbar message"
		const val BOX_OVERLAY = "Box overlay"
		const val PRESSED_BENEATH = "Pressed beneath: "
		const val OUTSIDE_SNACKBAR = "Outside the snackbar: "
		const val LIST_MENU_CLOSED = "List menu: closed"
		const val LOW_MENU_ITEM = "Low menu item"
		const val PICKER_ITEM = "Picker item"
		const val PICKER_OPEN = "Picker: open"
		const val SHIELD = "Shield over the page"
		const val SHIELD_OPEN = "Shield: open"

		const val MENU_MARGIN = 48

		const val PICKER_ALONG = 8

		const val PICKER_AWAY = 4

		const val MENU_SIDE_MARGIN = 8

		const val PLACEMENTS = 4

		const val SLOW = 20

		const val KEYBOARD_SLOW = 5

		const val PAGE_RED = 0xdd

		const val LIT = 0xffffffff.toInt()
	}
}
