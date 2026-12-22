package io.github.namecallfilter.gpui.examples

import android.content.res.Resources
import android.graphics.Matrix
import android.graphics.Rect
import android.graphics.RectF
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.roundToInt
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class GesturesTest {
	@Test
	fun aTapIsAClickOnceNoSecondTapFollowsIt() {
		show { scenario, photo, _ ->
			tap(photo)
			val lifted = SystemClock.uptimeMillis()
			made(scenario, "Photo opened")
			val waited = SystemClock.uptimeMillis() - lifted
			assertTrue("the click was told $waited ms after the tap", waited >= ViewConfiguration.getDoubleTapTimeout() / 2)
		}
	}

	@Test
	fun twoTapsAreADoubleTapAndNoClick() {
		show { scenario, photo, _ ->
			doubleTap(photo)
			madeAndNoMore(scenario, "Photo liked")
		}
	}

	@Test
	fun twoTapsAreTwoClicksOnACardThatTakesNoDoubleTapOnceTheSecondIsDown() {
		showInPage("Slide") { scenario, slide ->
			tap(slide)
			SystemClock.sleep(BETWEEN_TAPS)
			val down = SystemClock.uptimeMillis()
			touch(slide, MotionEvent.ACTION_DOWN, down)
			made(scenario, "Slide pressed, Slide pressed")
			touch(slide, MotionEvent.ACTION_UP, down)
			madeAndNoMore(scenario, "Slide pressed, Slide pressed, Slide opened, Slide opened")
		}
	}

	@Test
	fun aThirdTapIsAClickAfterTheDoubleTap() {
		show { scenario, photo, _ ->
			doubleTap(photo)
			SystemClock.sleep(BETWEEN_TAPS)
			tap(photo)
			madeAndNoMore(scenario, "Photo liked, Photo opened")
		}
	}

	@Test
	fun aTapOnAnotherCardFollowsTheClickThatWaited() {
		show { scenario, photo, note ->
			tap(photo)
			SystemClock.sleep(BETWEEN_TAPS)
			tap(note)
			madeAndNoMore(scenario, "Photo opened, Note opened")
		}
	}

	@Test
	fun aLongPressIsToldWhileTheFingerIsDownAndMakesNoClick() {
		show { scenario, photo, _ ->
			val down = SystemClock.uptimeMillis()
			touch(photo, MotionEvent.ACTION_DOWN, down)
			made(scenario, "Photo held by Touch")
			touch(photo, MotionEvent.ACTION_UP, down)
			madeAndNoMore(scenario, "Photo held by Touch")
		}
	}

	@Test
	fun aLongPressOnAButtonThatTakesNoneIsTheCardsAndMakesNoClick() {
		show { scenario, _, _ ->
			val share = texts(scenario) { texts -> texts.any { it.text == "Share" } }.first { it.text == "Share" }
			val down = SystemClock.uptimeMillis()
			touch(share, MotionEvent.ACTION_DOWN, down)
			val (held) = made(scenario, "Photo held by Touch")
			touch(share, MotionEvent.ACTION_UP, down)
			madeAndNoMore(scenario, "Photo held by Touch")
			assertAt(scenario, share, held.text)
		}
	}

	@Test
	fun aLongPressIsWhereItsFingerIsWhileAnotherFingerIsDownElsewhere() {
		show { scenario, photo, note ->
			val down = SystemClock.uptimeMillis()
			fingers(MotionEvent.ACTION_DOWN, down, 0 to photo)
			fingers(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to photo, 1 to note)
			val (held) = made(scenario, "Photo held by Touch")
			fingers(second(MotionEvent.ACTION_POINTER_UP), down, 0 to photo, 1 to note)
			fingers(MotionEvent.ACTION_UP, down, 0 to photo)
			assertAt(scenario, photo, held.text)
		}
	}

	@Test
	fun aWindowFromRightToLeftTellsWhereAGestureWasFromItsRight() {
		show { scenario, photo, _ ->
			showFromRightToLeft(scenario)
			// The middle of the card is as far from either side.
			val left = photo.copy(bounds = Rect(photo.bounds).apply { right = left + width() / 4 })

			doubleTap(left)
			assertAt(scenario, left, made(scenario, "Photo liked")[0].text)

			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			val (held) = made(scenario, "Photo liked, Photo held by Touch")
			touch(left, MotionEvent.ACTION_UP, down)
			assertAt(scenario, left, held.text)
		}
	}

	@Test
	fun aTapAndThenALongPressAreAClickAndALongPress() {
		show { scenario, photo, _ ->
			tap(photo)
			SystemClock.sleep(BETWEEN_TAPS)
			val down = SystemClock.uptimeMillis()
			touch(photo, MotionEvent.ACTION_DOWN, down)
			made(scenario, "Photo opened, Photo held by Touch")
			touch(photo, MotionEvent.ACTION_UP, down)
			madeAndNoMore(scenario, "Photo opened, Photo held by Touch")
		}
	}

	@Test
	fun aFingerThatScrollsThePageAfterATapLeavesTheTapAClick() {
		show { scenario, photo, _ ->
			tap(photo)
			SystemClock.sleep(BETWEEN_TAPS)
			val down = SystemClock.uptimeMillis()
			touch(photo, MotionEvent.ACTION_DOWN, down)
			repeat(10) { step -> touch(up(photo, (step + 1) * 10), MotionEvent.ACTION_MOVE, down) }
			touch(up(photo, 100), MotionEvent.ACTION_UP, down)
			madeAndNoMore(scenario, "Photo opened")
			assertTrue("the page did not scroll", onActivity(scenario) { page(it).scrollY } > 0)
		}
	}

	@Test
	fun aKeyClicksAtOnceAndMakesALongPressWhileItIsHeld() {
		show { scenario, _, _ ->
			leaveTouchMode(scenario)
			onActivity(scenario) { activity ->
				described(activity, "Photo").requestFocus()
				press(activity, KeyEvent.KEYCODE_ENTER)
				press(activity, KeyEvent.KEYCODE_ENTER)
			}
			made(scenario, "Photo opened, Photo opened")
			val down = SystemClock.uptimeMillis()
			onActivity(scenario) { it.dispatchKeyEvent(KeyEvent(down, down, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ENTER, 0)) }
			made(scenario, "Photo opened, Photo opened, Photo held by Keyboard")
			onActivity(scenario) {
				it.dispatchKeyEvent(KeyEvent(down, SystemClock.uptimeMillis(), KeyEvent.ACTION_UP, KeyEvent.KEYCODE_ENTER, 0))
			}
			madeAndNoMore(scenario, "Photo opened, Photo opened, Photo held by Keyboard")
		}
	}

	@Test
	fun anAccessibilityServiceClicksAndMakesALongPress() {
		show { scenario, _, _ ->
			onActivity(scenario) { activity ->
				val photo = described(activity, "Photo")
				assertTrue(photo.createAccessibilityNodeInfo().isLongClickable)
				click(photo, "Photo")
				click(photo, "Photo")
				assertTrue(photo.performAccessibilityAction(AccessibilityNodeInfo.ACTION_LONG_CLICK, null))
				assertTrue(!described(activity, "Note").createAccessibilityNodeInfo().isLongClickable)
			}
			madeAndNoMore(scenario, "Photo opened, Photo opened, Photo held by Accessibility")
		}
	}

	@Test
	fun aFingerMovesThePuckBothWaysAtOnceAndDoesNotScrollThePage() {
		show { scenario, _, _ ->
			val before = puck(scenario)
			val finger = Finger(before.centerX(), before.centerY())
			// Straight down is the way the page scrolls.
			finger.moveBy(0f, SLOP)
			val taken = puck(scenario)
			for (step in 1..5) {
				finger.moveBy(20f * DP, 10f * DP)
				val now = puck(scenario)
				assertEquals("across at step $step", step * 20f * DP, now.left - taken.left, 1f)
				assertEquals("down at step $step", step * 10f * DP, now.top - taken.top, 1f)
			}
			assertEquals(0, onActivity(scenario) { page(it).scrollY })
			finger.rest()
			finger.lift()
			// It was nearer to the side it came from, and settles only across.
			val down = ((puck(scenario).top - field(scenario).top) / DP).roundToInt()
			assertEnded(scenario, "Puck across to 0", "Puck down to $down")
		}
	}

	@Test
	fun aFlingTakesThePuckToTheSideAndLeavesItAsFarDownAsTheFingerDid() {
		show { scenario, _, _ ->
			val before = puck(scenario)
			Finger(before.centerX(), before.centerY()).fling(8f * DP, 4f * DP, 8)
			val down = await(scenario, "Puck down to ")
			assertTrue("the puck was left $down dp down", down in 8..32)
			assertEnded(scenario, "Puck across to 240", "Puck down to $down")
			val (puck, field) = puck(scenario) to field(scenario)
			assertEquals(field.right, puck.right, 1f)
			assertEquals(down * DP, puck.top - field.top, DP)
		}
	}

	@Test
	fun aTapOnTheFieldPutsThePuckThereBothWays() {
		show { scenario, _, _ ->
			val field = field(scenario)
			tap((field.left + 120 * DP).roundToInt(), (field.top + 80 * DP).roundToInt())
			assertEnded(scenario, "Puck across to 120", "Puck down to 80")
			val puck = puck(scenario)
			assertEquals(120 * DP, puck.left - field.left, DP)
			assertEquals(80 * DP, puck.top - field.top, DP)
		}
	}

	@Test
	fun aValueThatTheAppTakesOverLeavesTheOtherWithTheFinger() {
		show { scenario, _, _ ->
			val field = field(scenario)
			val before = puck(scenario)
			val finger = Finger(before.centerX(), before.centerY())
			finger.moveBy(SLOP, 0f)
			val taken = puck(scenario)
			finger.moveBy(20 * DP, 20 * DP)
			onActivity(scenario) { click(it, "Center") }
			made(scenario, "Puck across stopped")
			finger.moveBy(20 * DP, 20 * DP)
			val now = puck(scenario)
			assertEquals("the app put it halfway across", 120 * DP, now.left - field.left, 1f)
			assertEquals("the finger moved it on down", 40 * DP, now.top - taken.top, 1f)
			finger.rest()
			finger.lift()
			madeAndNoMore(scenario, "Puck across stopped, Puck down to ${((now.top - field.top) / DP).roundToInt()}")
		}
	}

	@Test
	fun aFlungStripCoastsOnPastWhereTheFingerLeftItAndComesToRestShortOfItsEnd() {
		show { scenario, _, _ ->
			val track = drawn(scenario, "Track")
			// 48 dp in 128 ms, about 375 dp a second, which coasts about 90 dp on.
			Finger(track.centerX(), track.centerY()).fling(-6f * DP, 0f, 8)
			val rest = await(scenario, "Strip to ")
			assertTrue("the strip came to rest $rest dp along", rest in 68 until STRIP)
			assertEquals(rest * DP, track.left - drawn(scenario, "Strip").left, DP)
		}
	}

	@Test
	fun aStripFlungHardStopsAtTheEndOfItsTrack() {
		show { scenario, _, _ ->
			val track = drawn(scenario, "Track")
			Finger(track.centerX(), track.centerY()).fling(-24f * DP, 0f, 6)
			assertEnded(scenario, "Strip to $STRIP")
			assertEquals(track.right, drawn(scenario, "Strip").right, 1f)
		}
	}

	@Test
	fun aStripLeftAtRestStaysWhereTheFingerLeftIt() {
		show { scenario, _, _ ->
			val track = drawn(scenario, "Track")
			val finger = Finger(track.centerX(), track.centerY())
			finger.moveBy(-SLOP, 0f)
			repeat(3) { finger.moveBy(-20 * DP, 0f) }
			finger.rest()
			val left = track.left - drawn(scenario, "Strip").left
			finger.lift()
			madeAndNoMore(scenario, "Strip to ${(left / DP).roundToInt()}")
			assertEquals(left, track.left - drawn(scenario, "Strip").left, 1f)
		}
	}

	@Test
	fun aStripCoastsOnOverFramesUntilACommandStopsIt() {
		show { scenario, _, _ ->
			withAnimators(scenario, durationScale = 5) {
				val track = drawn(scenario, "Track")
				Finger(track.centerX(), track.centerY()).fling(-6f * DP, 0f, 8)
				// The finger moved it 48 dp at most, and at five times its time the coast takes seconds to come near its end.
				await("the strip to coast on past where the finger left it") {
					track.left - drawn(scenario, "Strip").left > 52 * DP
				}
				val line = texts(scenario) { it.isNotEmpty() }[0].text
				assertEquals("the strip still coasts", "No gesture yet", line)
				onActivity(scenario) { click(it, line) }
				madeAndNoMore(scenario, "Strip stopped")
				assertEquals(track.left, drawn(scenario, "Strip").left, 1f)
			}
		}
	}

	@Test
	fun whatIsUnderEachOfTwoFingersOnTheMapStaysThereAndThePageDoesNotScroll() {
		show { scenario, _, _ -> pinchTheMap(scenario) }
	}

	@Test
	fun whatIsUnderEachOfTwoFingersStaysThereInAWindowFromRightToLeft() {
		show { scenario, _, _ ->
			showFromRightToLeft(scenario)
			pinchTheMap(scenario)
			assertTrue("the map is moved to the left", onActivity(scenario) { described(it, "Map").translationX } < 0)
			assertTrue("the app is told it is moved along", await(scenario, "Map across to ") > 0)
		}
	}

	@Test
	fun theLastOfTwoFingersMovesTheMapOnAndAnotherPinchesItFromThere() {
		show { scenario, _, _ ->
			val fingers = pinchedMap(scenario)
			val scale = onActivity(scenario) { described(it, "Map").scaleX }
			fingers.liftFirst()
			val heldByOne = Held(scenario, "Map", fingers::at)
			fingers.moveBy(secondX = 30, secondY = -40)
			heldByOne.assertStays("one finger moved it")
			assertEquals(scale, onActivity(scenario) { described(it, "Map").scaleX }, 0f)
			fingers.putFirstBack()
			val heldByBoth = Held(scenario, "Map", fingers::at)
			fingers.moveBy(firstX = -20, firstY = -30, secondX = 20)
			heldByBoth.assertStays("the finger that came back pinched it")
			assertTrue("it grew", onActivity(scenario) { described(it, "Map").scaleX } > scale)
			fingers.lift()
			texts(scenario) { it.isNotEmpty() && MAP_ENDED.matches(it[0].text) }
		}
	}

	@Test
	fun twoFingersScaleAndTurnTheDialAboutItsMiddle() {
		show { scenario, _, _ ->
			val before = drawn(scenario, "Dial")
			val fingers = Fingers(before.centerX(), before.centerY() - 30 * DP, before.centerX(), before.centerY() + 30 * DP)
			fingers.moveBy(firstY = -10, secondY = 10)
			val (scale, rotation) = onActivity(scenario) { described(it, "Dial").run { scaleX to rotation } }
			assertEquals("it has not moved as the pinch starts", 1f to 0f, scale to rotation)
			// From 80 dp apart to 128 dp, at a right angle to where they were.
			fingers.moveBy(firstX = 64, firstY = 40, secondX = -64, secondY = -40)
			onActivity(scenario) {
				val dial = described(it, "Dial")
				assertEquals(1.6f, dial.scaleX, 0.02f)
				assertEquals(1.6f, dial.scaleY, 0.02f)
				assertEquals(90f, dial.rotation, 0.5f)
				assertEquals(0, page(it).scrollY)
			}
			val now = drawn(scenario, "Dial")
			assertEquals(before.centerX(), now.centerX(), 1f)
			assertEquals(before.centerY(), now.centerY(), 1f)
			fingers.lift()
			madeAndNoMore(scenario, "Dial scaled to 2, Dial turned to 90")
		}
	}

	@Test
	fun twoFingersThatMoveSideBySideOnTheDialScrollThePage() {
		show { scenario, _, _ ->
			val dial = drawn(scenario, "Dial")
			val fingers = Fingers(dial.centerX() - 30 * DP, dial.centerY(), dial.centerX() + 30 * DP, dial.centerY())
			repeat(5) { fingers.moveBy(firstY = -20, secondY = -20) }
			val scrolled = onActivity(scenario) { page(it).scrollY }
			assertTrue("the page did not scroll", scrolled > 0)
			fingers.moveBy(firstX = -20, secondX = 20)
			assertEquals("the page keeps the touch", 1f, onActivity(scenario) { described(it, "Dial").scaleX }, 0f)
			fingers.lift()
			madeAndNoMore(scenario, "No gesture yet")
		}
	}

	@Test
	fun aSecondFingerPinchesTheMapThatTheFirstDrags() {
		show { scenario, _, _ ->
			val map = drawn(scenario, "Map")
			val fingers = Fingers(map.centerX(), map.centerY() - 30 * DP, map.centerX(), map.centerY() + 30 * DP, both = false)
			fingers.moveBy(firstX = 20)
			val dragged = onActivity(scenario) { described(it, "Map").translationX }
			fingers.moveBy(firstX = -10)
			assertEquals("the finger drags the map", -10 * DP, onActivity(scenario) { described(it, "Map").translationX } - dragged, 1f)
			fingers.putSecondDown()
			fingers.moveBy(firstY = -10, secondY = 10)
			made(scenario, "Map across stopped, Map down stopped")
			val held = Held(scenario, "Map", fingers::at)
			fingers.moveBy(firstX = 10, firstY = -20, secondX = 30, secondY = 20)
			held.assertStays("both fingers moved it")
			fingers.lift()
			texts(scenario) {
				it.isNotEmpty() && MAP_ENDED.matches(it[0].text.removePrefix("Map across stopped, Map down stopped, "))
			}
		}
	}

	@Test
	fun aScaleThatTheAppTakesOverLeavesTheRestOfTheMapWithTheFingers() {
		show { scenario, _, _ ->
			val fingers = pinchedMap(scenario)
			onActivity(scenario) { click(it, "Fit") }
			made(scenario, "Map scaled stopped")
			val held = Held(scenario, "Map", fingers::middle)
			fingers.moveBy(firstX = -30, firstY = -10, secondX = 10, secondY = 50)
			held.assertStays("they moved apart")
			assertEquals("the app put it back to its size", 1f, onActivity(scenario) { described(it, "Map").scaleX }, 0f)
			fingers.lift()
			val ends = Regex("Map scaled stopped, Map turned to -?\\d+, Map across to -?\\d+, Map down to -?\\d+")
			texts(scenario) { it.isNotEmpty() && ends.matches(it[0].text) }
		}
	}

	@Test
	fun aPinchEndsWhenTheMapNoLongerDeclaresIt() {
		show { scenario, _, _ ->
			val fingers = pinchedMap(scenario)
			onActivity(scenario) { click(it, "Lock") }
			texts(scenario) { it.isNotEmpty() && MAP_ENDED.matches(it[0].text) }
			val left = onActivity(scenario) { transform(it, "Map") }
			fingers.moveBy(firstX = -20, secondX = 20)
			assertEquals(left, onActivity(scenario) { transform(it, "Map") })
			fingers.lift()
			SystemClock.sleep(100)
			texts(scenario) { it.isNotEmpty() && MAP_ENDED.matches(it[0].text) }
		}
	}

	@Test
	fun twoFingersOnThePadThatClaimsThemAreEachToldOfAndDoNotScrollThePage() {
		show { scenario, _, _ ->
			onActivity(scenario) { page(it).scrollTo(0, described(it, "Pad").top) }
			val scrolled = onActivity(scenario) { page(it).scrollY }
			val pad = drawn(scenario, "Pad")
			val fingers = Fingers(pad.centerX() - 30 * DP, pad.bottom - 20 * DP, pad.centerX() + 30 * DP, pad.bottom - 20 * DP)
			repeat(5) { fingers.moveBy(firstY = -20, secondY = -20) }
			assertEquals("the page keeps still", scrolled, onActivity(scenario) { page(it).scrollY })
			fingers.lift()
			val (line) = texts(scenario) { it.isNotEmpty() && it[0].text.startsWith("Pad ") }
			val (held, moved) = checkNotNull(PAD.matchEntire(line.text)) { "the pad kept the touch: ${line.text}" }.destructured
			assertEquals(2, held.toInt())
			// The fingers moved by whole pixels.
			assertEquals(100f, moved.toFloat(), 2f)
		}
	}

	@Test
	fun aMoveTellsEverySampleOfEachPointerSinceTheLastOneInOrderWithItsTimeAndTheKeysThatAreDown() {
		show { scenario, _, _ ->
			onActivity(scenario) { page(it).scrollTo(0, described(it, "Pad").top) }
			val pad = drawn(scenario, "Pad")
			val down = SystemClock.uptimeMillis()
			// Handed to the window itself, as one that is injected can reach it in parts. The second pointer is 5 dp above the
			// first, and presses and leans more.
			fun send(action: Int, pointers: Int, vararg samples: Triple<Int, Float, Int>) = onActivity(scenario) {
				val window = IntArray(2).also(it.window.decorView::getLocationOnScreen)
				val properties = Array(pointers) { index ->
					MotionEvent.PointerProperties().apply {
						id = index
						toolType = MotionEvent.TOOL_TYPE_STYLUS
					}
				}
				val sensed = samples.map { (up, pressure, after) ->
					down + after to Array(pointers) { index ->
						val coords = MotionEvent.PointerCoords()
						coords.x = pad.centerX() - window[0]
						coords.y = pad.bottom - (20 + up + 5 * index) * DP - window[1]
						coords.pressure = pressure + 0.1f * index
						coords.setAxisValue(MotionEvent.AXIS_TILT, 0.3f + 0.2f * index)
						coords
					}
				}
				val (first, coords) = sensed.first()
				val event = MotionEvent.obtain(
					down, first, action, pointers, properties, coords, KeyEvent.META_SHIFT_ON, 0, 1f, 1f, 0, 0,
					InputDevice.SOURCE_STYLUS, 0,
				)
				for ((time, at) in sensed.drop(1)) event.addBatch(time, at, KeyEvent.META_SHIFT_ON)
				it.dispatchTouchEvent(event)
				event.recycle()
			}
			val second = 1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT
			send(MotionEvent.ACTION_DOWN, 1, Triple(0, 1f, 0))
			send(MotionEvent.ACTION_POINTER_DOWN or second, 2, Triple(0, 1f, 2))
			send(MotionEvent.ACTION_MOVE, 2, Triple(10, 0.2f, 4), Triple(30, 0.4f, 8), Triple(60, 0.6f, 12))
			// Its first sample is from before the last move, as after one that Android foretold.
			send(MotionEvent.ACTION_MOVE, 2, Triple(65, 0.7f, 10), Triple(70, 0.8f, 20))
			send(MotionEvent.ACTION_POINTER_UP or second, 2, Triple(70, 0.8f, 22))
			send(MotionEvent.ACTION_UP, 1, Triple(70, 0.8f, 24))
			made(
				scenario,
				listOf(
					"Pad sensed 0: 10 by 0.2 at 0.3 after 4; 30 by 0.4 at 0.3 after 8; 60 by 0.6 at 0.3 after 12",
					"Pad sensed 1: 15 by 0.3 at 0.5 after 4; 35 by 0.5 at 0.5 after 8; 65 by 0.7 at 0.5 after 12",
					"Pad sensed 0: 65 by 0.7 at 0.3 after 12; 70 by 0.8 at 0.3 after 20",
					"Pad sensed 1: 70 by 0.8 at 0.5 after 12; 75 by 0.9 at 0.5 after 20",
					"Pad held 2 fingers and moved 70 up",
				).joinToString(", "),
			)
		}
	}

	@Test
	fun aPadThatClaimsATouchOnceItIsHeldThenHasItAndThePageKeepsStill() {
		showHeldPad { scenario, pad ->
			val finger = Finger(pad.centerX(), pad.bottom - 20 * DP)
			made(scenario, "Held pad has the touch")
			val scrolled = onActivity(scenario) { page(it).scrollY }
			repeat(5) { finger.moveBy(0f, -20 * DP) }
			assertEquals("the page keeps still", scrolled, onActivity(scenario) { page(it).scrollY })
			finger.lift()
			madeAndNoMore(scenario, "Held pad has the touch, Held pad held 1 fingers and moved 100 up")
		}
	}

	@Test
	fun aFingerThatMovesOnAPadBeforeItsHoldScrollsThePage() {
		showHeldPad { scenario, pad ->
			val scrolled = onActivity(scenario) { page(it).scrollY }
			val finger = Finger(pad.centerX(), pad.bottom - 20 * DP)
			repeat(5) { finger.moveBy(0f, -20 * DP) }
			made(scenario, "Held pad lost the touch")
			SystemClock.sleep(ViewConfiguration.getLongPressTimeout().toLong())
			finger.lift()
			madeAndNoMore(scenario, "Held pad lost the touch")
			assertTrue("the page did not scroll", onActivity(scenario) { page(it).scrollY } > scrolled)
		}
	}

	@Test
	fun aDoubleTapReachesAFilmThroughControlsThatTakeNoTouchThere() {
		showFilm { scenario, film ->
			doubleTap(film)
			madeAndNoMore(scenario, "Film liked")
		}
	}

	@Test
	fun aControlOverAFilmEndsTheWaitForASecondTapOnTheFilmAsAFingerComesDownOnIt() {
		for ((label, made) in listOf("Play" to "Film opened, Film played", "Shade" to "Film opened")) {
			showFilm { scenario, film ->
				val control = middle(scenario, label)
				val inward = if (label == "Play") 1 else -1
				tap(control.copy(bounds = Rect(control.bounds).apply { offset((inward * 48 * DP).toInt(), 0) }))
				SystemClock.sleep(BETWEEN_TAPS)
				val down = SystemClock.uptimeMillis()
				touch(control, MotionEvent.ACTION_DOWN, down)
				made(scenario, "Film opened")
				touch(control, MotionEvent.ACTION_UP, down)
				madeAndNoMore(scenario, made)
			}
		}
	}

	@Test
	fun aLongPressOnAFilmUnderControlsIsWhereItsFingerIsWhileAnotherFingerIsOnAControl() {
		showFilm { scenario, film ->
			val shade = middle(scenario, "Shade")
			val down = SystemClock.uptimeMillis()
			fingers(MotionEvent.ACTION_DOWN, down, 0 to film)
			fingers(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to film, 1 to shade)
			val (held) = made(scenario, "Film held by Touch")
			fingers(second(MotionEvent.ACTION_POINTER_UP), down, 0 to film, 1 to shade)
			fingers(MotionEvent.ACTION_UP, down, 0 to film)
			assertAt(scenario, film, held.text)
		}
	}

	@Test
	fun aDragAndAPinchReachAFilmThroughControlsThatTakeNoTouchThere() {
		showFilm { scenario, film ->
			val (x, y) = film.bounds.exactCenterX() to film.bounds.exactCenterY()
			val finger = Finger(x, y)
			repeat(3) { finger.moveBy(SLOP, 0f) }
			finger.rest()
			finger.lift()
			val across = await(scenario, "Film across to ")
			assertTrue("the film was dragged $across across", across > 0)

			val fingers = Fingers(x, y - 20 * DP, x, y + 20 * DP)
			fingers.moveBy(firstY = -10, secondY = 10)
			fingers.moveBy(firstY = -30, secondY = 30)
			fingers.lift()
			assertEnded(scenario, "Film across to $across", "Film scaled to 2")
		}
	}

	@Test
	fun aMouseOverControlsThatTakeNoTouchThereIsOnTheFilmUnderThem() {
		showFilm { scenario, film ->
			val (x, y) = film.bounds.centerX() to film.bounds.centerY()
			hover(scenario, MotionEvent.ACTION_HOVER_ENTER, x, y)
			assertEnded(scenario, "Film hovered", "Film moved over", "Film pointed at")
			hover(scenario, MotionEvent.ACTION_HOVER_EXIT, x, y)
		}
	}

	private fun showHeldPad(test: (ActivityScenario<GpuiActivity>, RectF) -> Unit) {
		show { scenario, _, _ ->
			onActivity(scenario) { page(it).scrollTo(0, described(it, "Held pad").top) }
			test(scenario, drawn(scenario, "Held pad"))
		}
	}

	private fun showFilm(test: (ActivityScenario<GpuiActivity>, Text) -> Unit) = showInPage("Film", test)

	private fun showInPage(label: String, test: (ActivityScenario<GpuiActivity>, Text) -> Unit) {
		show { scenario, _, _ ->
			onActivity(scenario) {
				val view = described(it, label)
				val bounds = Rect(0, 0, view.width, view.height)
				page(it).offsetDescendantRectToMyCoords(view, bounds)
				page(it).scrollTo(0, bounds.top)
			}
			test(scenario, middle(scenario, label))
		}
	}

	private fun middle(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
		Text(label, Rect().also(drawn(scenario, label)::roundOut))

	private fun pinchTheMap(scenario: ActivityScenario<GpuiActivity>) {
		val fingers = pinchedMap(scenario)
		val held = Held(scenario, "Map", fingers::at)
		fingers.moveBy(firstX = -10, firstY = -20, secondX = 5, secondY = 20)
		held.assertStays("they moved apart")
		fingers.moveBy(firstX = 40, secondX = -40)
		held.assertStays("they turned")
		fingers.moveBy(firstX = -30, firstY = 20, secondX = -30, secondY = 20)
		held.assertStays("they moved side by side")
		assertEquals(0, onActivity(scenario) { page(it).scrollY })
		fingers.lift()
		texts(scenario) { it.isNotEmpty() && MAP_ENDED.matches(it[0].text) }
	}

	private fun pinchedMap(scenario: ActivityScenario<GpuiActivity>): Fingers {
		val map = drawn(scenario, "Map")
		val fingers = Fingers(map.centerX() - 10 * DP, map.centerY() - 20 * DP, map.centerX() + 20 * DP, map.centerY() + 30 * DP)
		fingers.moveBy(firstY = -10, secondY = 10)
		fingers.moveBy(firstX = -15, firstY = -5, secondX = 5, secondY = 5)
		return fingers
	}

	private inner class Held(
		private val scenario: ActivityScenario<GpuiActivity>,
		private val label: String,
		private val fingers: () -> FloatArray,
	) {
		private val points = fingers().also { at ->
			val fromScreen = Matrix()
			assertTrue(toScreen(scenario, label).invert(fromScreen))
			fromScreen.mapPoints(at)
		}

		fun assertStays(after: String) {
			val now = points.copyOf().also(toScreen(scenario, label)::mapPoints)
			assertArrayEquals("what the fingers hold once $after", fingers(), now, 1.5f)
		}
	}

	private fun show(test: (ActivityScenario<GpuiActivity>, Text, Text) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val line = texts(scenario) { it.isNotEmpty() }[0].text
			onActivity(scenario) {
				click(it, line)
				page(it).scrollTo(0, 0)
			}
			val texts = texts(scenario) { it.size == 10 && it[0].text == "No gesture yet" }
			await("the puck to be at its corner") { puck(scenario).left == field(scenario).left }
			test(scenario, texts.first { it.text == "Photo" }, texts.first { it.text == "Note" })
		}
	}

	private fun assertAt(scenario: ActivityScenario<GpuiActivity>, text: Text, line: String) {
		val (x, y) = AT.findAll(line).last().destructured
		val (app, rtl, density) = onActivity(scenario) { activity ->
			val app = app(activity)
			val (left, top) = IntArray(2).also(app::getLocationOnScreen)
			Triple(
				Rect(left, top, left + app.width, top + app.height),
				app.layoutDirection == View.LAYOUT_DIRECTION_RTL,
				activity.resources.displayMetrics.density,
			)
		}
		val across = if (rtl) app.right - text.bounds.exactCenterX() else text.bounds.exactCenterX() - app.left
		assertEquals(across / density, x.toFloat(), 1f)
		assertEquals((text.bounds.exactCenterY() - app.top) / density, y.toFloat(), 1f)
	}

	private fun app(activity: GpuiActivity): View = activity.findViewById<ViewGroup>(android.R.id.content).getChildAt(0)

	private fun page(activity: GpuiActivity): NestedScrollView =
		generateSequence(described(activity, "Note").parent) { it.parent }.firstNotNullOf { it as? NestedScrollView }

	private fun puck(scenario: ActivityScenario<GpuiActivity>): RectF = drawn(scenario, "Puck")

	private fun field(scenario: ActivityScenario<GpuiActivity>): RectF = drawn(scenario, "Field")

	private fun drawn(scenario: ActivityScenario<GpuiActivity>, label: String): RectF {
		val toScreen = toScreen(scenario, label)
		return onActivity(scenario) {
			val view = described(it, label)
			RectF(0f, 0f, view.width.toFloat(), view.height.toFloat()).also(toScreen::mapRect)
		}
	}

	private fun toScreen(scenario: ActivityScenario<GpuiActivity>, label: String): Matrix =
		onActivity(scenario) { Matrix().also(described(it, label)::transformMatrixToGlobal) }

	private fun transform(activity: GpuiActivity, label: String): List<Float> =
		described(activity, label).run { listOf(scaleX, scaleY, rotation, translationX, translationY) }

	private fun showFromRightToLeft(scenario: ActivityScenario<GpuiActivity>) {
		onActivity(scenario) { app(it).layoutDirection = View.LAYOUT_DIRECTION_RTL }
		await("the app to be shown from right to left") {
			onActivity(scenario) { describedOrNull(it, "Photo")?.layoutDirection == View.LAYOUT_DIRECTION_RTL }
		}
	}

	private fun assertEnded(scenario: ActivityScenario<GpuiActivity>, vararg ends: String) {
		val expected = ends.sorted()
		texts(scenario) { it.isNotEmpty() && it[0].text.split(", ").sorted() == expected }
	}

	private fun await(scenario: ActivityScenario<GpuiActivity>, what: String): Int {
		val number = Regex("${Regex.escape(what)}(\\d+)")
		val (line) = texts(scenario) { it.isNotEmpty() && number.containsMatchIn(it[0].text) }
		return number.find(line.text)!!.groupValues[1].toInt()
	}

	private fun doubleTap(text: Text) {
		tap(text)
		SystemClock.sleep(BETWEEN_TAPS)
		tap(text)
	}

	private fun up(text: Text, dp: Int): Text {
		val px = (dp * DP).toInt()
		return text.copy(bounds = Rect(text.bounds).apply { offset(0, -px) })
	}

	private fun made(scenario: ActivityScenario<GpuiActivity>, gestures: String): List<Text> =
		texts(scenario) { it.isNotEmpty() && it[0].text.replace(AT, "") == gestures }

	private fun madeAndNoMore(scenario: ActivityScenario<GpuiActivity>, gestures: String) {
		made(scenario, gestures)
		SystemClock.sleep(2L * ViewConfiguration.getDoubleTapTimeout())
		assertEquals(gestures, texts(scenario) { it.isNotEmpty() }[0].text.replace(AT, ""))
	}
}

private class Finger(private var x: Float, private var y: Float) {
	private val down = SystemClock.uptimeMillis()

	init {
		send(MotionEvent.ACTION_DOWN, down)
	}

	// 25 ms spacing avoids Android's 20 ms touch-resampling window.
	fun moveBy(dx: Float, dy: Float) {
		SystemClock.sleep(25)
		move(dx, dy, SystemClock.uptimeMillis())
	}

	private fun move(dx: Float, dy: Float, time: Long) {
		x += dx
		y += dy
		send(MotionEvent.ACTION_MOVE, time)
	}

	// Synthetic 16 ms timestamps preserve fling velocity even if delivery stalls.
	fun fling(dx: Float, dy: Float, steps: Int) {
		val start = SystemClock.uptimeMillis()
		repeat(steps) { move(dx, dy, start + 16L * it) }
		send(MotionEvent.ACTION_UP, start + 16L * steps)
	}

	fun rest() {
		SystemClock.sleep(150)
		moveBy(0f, 0f)
	}

	fun lift() = send(MotionEvent.ACTION_UP, SystemClock.uptimeMillis())

	private fun send(action: Int, time: Long) {
		val event = MotionEvent.obtain(down, time, action, x, y, 0)
		event.source = InputDevice.SOURCE_TOUCHSCREEN
		inject(event)
		event.recycle()
	}
}

private class Fingers(firstX: Float, firstY: Float, secondX: Float, secondY: Float, both: Boolean = true) {
	private val down = SystemClock.uptimeMillis()
	private var first = text(firstX, firstY)
	private var second = text(secondX, secondY)
	private val fingers = sortedSetOf(0)

	init {
		send(MotionEvent.ACTION_DOWN)
		if (both) putSecondDown()
	}

	fun putSecondDown() {
		fingers.add(1)
		send(second(MotionEvent.ACTION_POINTER_DOWN))
	}

	fun putFirstBack() {
		fingers.add(0)
		send(MotionEvent.ACTION_POINTER_DOWN)
	}

	fun liftFirst() {
		send(MotionEvent.ACTION_POINTER_UP)
		fingers.remove(0)
	}

	fun moveBy(firstX: Int = 0, firstY: Int = 0, secondX: Int = 0, secondY: Int = 0) {
		SystemClock.sleep(25)
		first.bounds.offset((firstX * DP).roundToInt(), (firstY * DP).roundToInt())
		second.bounds.offset((secondX * DP).roundToInt(), (secondY * DP).roundToInt())
		send(MotionEvent.ACTION_MOVE)
	}

	fun lift() {
		send(second(MotionEvent.ACTION_POINTER_UP))
		fingers.remove(1)
		send(MotionEvent.ACTION_UP)
	}

	fun at(): FloatArray =
		fingers.flatMap { finger(it).bounds.run { listOf(left.toFloat(), top.toFloat()) } }.toFloatArray()

	fun middle(): FloatArray {
		val (firstX, firstY, secondX, secondY) = at()
		return floatArrayOf((firstX + secondX) / 2, (firstY + secondY) / 2)
	}

	private fun finger(id: Int) = if (id == 0) first else second

	private fun text(x: Float, y: Float) = Text("", Rect(x.roundToInt(), y.roundToInt(), x.roundToInt(), y.roundToInt()))

	private fun send(action: Int) = fingers(action, down, *fingers.map { it to finger(it) }.toTypedArray())
}

private val PAD = Regex("Pad held (\\d+) fingers and moved (-?\\d+) up")

private val MAP_ENDED = Regex("Map scaled to \\d, Map turned to -?\\d+, Map across to -?\\d+, Map down to -?\\d+")

private val DP = Resources.getSystem().displayMetrics.density

private const val STRIP = 400

private val SLOP = ViewConfiguration.get(InstrumentationRegistry.getInstrumentation().targetContext).scaledTouchSlop * 1.5f

private val AT = Regex(" at (\\d+) (\\d+)")

// Longer than Android's double-tap bounce filter (40 ms), shorter than double-tap timeout.
private const val BETWEEN_TAPS = 60L
