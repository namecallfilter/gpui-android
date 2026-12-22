package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.widget.EdgeEffect
import androidx.core.view.ViewCompat
import androidx.core.view.ViewConfigurationCompat
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.recyclerview.widget.RecyclerView
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.withSign
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class DragTest {
	private lateinit var scale: String

	@Before
	fun rememberAnimations() {
		scale = shell("settings get global animator_duration_scale").trim()
	}

	@After
	fun restoreAnimations() {
		shell(if (scale == "null") "settings delete global animator_duration_scale" else "settings put global animator_duration_scale $scale")
	}

	@Test
	fun theSheetFollowsTheFingerOneToOneWhileTheAppThreadIsBlocked() {
		show { scenario ->
			val ends = ends(scenario)
			val handle = text(scenario, "Sheet")
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			// The app takes the click, and then sleeps for three seconds.
			SystemClock.sleep(300)

			val finger = Finger(handle)
			// The sheet moves once the finger has moved past touch slop, and from there as far as the finger does, though
			// the sheet moves under it.
			finger.moveBy(0f, -SLOP)
			val start = sheetY(scenario)
			val from = finger.y
			repeat(6) {
				finger.moveBy(0f, -24f * DP)
				assertEquals("the sheet is as far up as the finger", start - (from - finger.y), sheetY(scenario), 0.5f)
			}
			assertTrue("the sheet followed while the app thread was blocked", SystemClock.uptimeMillis() - clicked < 3_000)
			finger.rest()
			finger.lift()

			// The finger left the sheet more than half open.
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
			until(scenario, "the sheet is open") { sheetY(it) == 0f }
		}
	}

	@Test
	fun aSheetTellsWhereItSettlesAsTheFingerLetsGoBeforeItGetsThere() {
		show { scenario ->
			animations(scenario, on = true)
			onActivity(scenario) { click(it, "Slow") }
			text(scenario, "Fast")
			val ends = ends(scenario)
			val releases = releases(scenario)
			val finger = Finger(text(scenario, "Sheet"))
			finger.moveBy(0f, -SLOP)
			finger.moveBy(0f, -160f * DP)
			finger.rest()
			finger.lift()

			awaitReleased(scenario, releases + 1, "Sheet to 1 at 1.00")
			// The sheet glides the rest of the way open over four seconds.
			assertEquals("the sheet has yet to settle", ends, ends(scenario))
			assertTrue("the sheet is still on its way", sheetY(scenario) > 0f)
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	fun aSheetWhoseTouchTheSystemCancelsSettlesWithNoSpeedAndTellsThatNoFingerLetItGo() {
		show { scenario ->
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Sheet"))
			finger.moveBy(0f, -SLOP)
			finger.moveBy(0f, -travel(scenario) * 0.4f)
			finger.cancel()
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00", cancelled = true)
		}
	}

	@Test
	fun aSheetLetGoAtRestSettlesOnTheNearestSnapPointThoughItIsPastItsPositionalThreshold() {
		show { scenario ->
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Sheet"))
			finger.moveBy(0f, -SLOP)
			finger.moveBy(0f, -80f * DP)
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
			until(scenario, "the sheet is closed") { sheetY(it) == closed(it) }
		}
	}

	@Test
	fun aSheetLetGoMovingSettlesOnTheSideItMovesTowardOnceMoved56DpOrFlungAt125DpASecond() {
		show { scenario ->
			var ends = ends(scenario)
			fun letGo(dp: Float, dpPerSecond: Float, settled: String) {
				val finger = Finger(text(scenario, "Sheet"))
				finger.moveBy(0f, -SLOP)
				finger.drift(-dpPerSecond, dp)
				ends += 1
				awaitEnded(scenario, ends, settled)
			}
			letGo(40f, 40f, "Sheet settled on 0 at 0.00")
			letGo(20f, 100f, "Sheet settled on 0 at 0.00")
			letGo(60f, 40f, "Sheet settled on 1 at 1.00")
			letGo(20f, 160f, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	fun aFingerOnTheListThatLetsGoMovingSlowerThan125DpASecondClosesTheOpenSheetOnlyOnceItMovedIt56Dp() {
		show { scenario ->
			val flings = ViewConfiguration.get(InstrumentationRegistry.getInstrumentation().targetContext).scaledMinimumFlingVelocity / DP
			assertTrue("the list flings, and tells the sheet of it, at 80 dp a second and not at 40: $flings", flings > 40f && flings <= 80f)
			for (dpPerSecond in listOf(40f, 80f)) {
				for ((dp, settled) in listOf(30f to "Sheet settled on 1 at 1.00", 60f to "Sheet settled on 0 at 0.00")) {
					open(scenario)
					val ends = ends(scenario)
					val finger = Finger(text(scenario, "Item 1"))
					finger.moveBy(0f, SLOP)
					finger.drift(dpPerSecond, dp)
					awaitEnded(scenario, ends + 1, settled)
				}
			}
		}
	}

	@Test
	fun aSheetDrawnAtHalfItsSizeFollowsTheFingerOnTheScreenAndSettlesFromItsSpeedThere() {
		show { scenario ->
			shrink(scenario)
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Sheet"))
			finger.moveBy(0f, SLOP)
			val from = finger.y
			val open = sheetY(scenario)
			repeat(2) {
				finger.moveBy(0f, 8f * DP)
				// The sheet moves twice as far as the finger in its own pixels, which are drawn at half their size.
				assertEquals("the sheet is as far down as the finger", open + (finger.y - from) / SHRUNK, sheetY(scenario), 0.5f)
			}
			finger.rest()
			// 80 dp a second on the screen is 160 in the sheet, past its threshold of 125, after 48 dp, short of 56.
			finger.drift(80f, 8f)
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
		}
	}

	@Test
	fun aSheetDrawnAtHalfItsSizeThatItsListMovesSettlesFromTheFingersSpeedInTheSheet() {
		show { scenario ->
			val flings = ViewConfiguration.get(InstrumentationRegistry.getInstrumentation().targetContext).scaledMinimumFlingVelocity / DP
			assertTrue("the list flings, and tells the sheet of it, at 80 dp a second on the screen: $flings", flings <= 80f)
			shrink(scenario)
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			// 80 dp a second on the screen is 160 in the sheet, past its threshold of 125, short of 56 dp in the sheet.
			finger.drift(80f, 16f)
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
		}
	}

	@Test
	fun aSheetDrawnAtHalfItsSizeThatItsListMovesFollowsTheFingerOnTheScreen() {
		show { scenario ->
			shrink(scenario)
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			val from = finger.y
			val start = sheetY(scenario)
			for (dp in listOf(16f, 16f, 16f, -8f, -8f)) {
				finger.moveBy(0f, dp * DP)
				assertEquals("the sheet is as far down as the finger", start + (finger.y - from) / SHRUNK, sheetY(scenario), 1.5f)
			}
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	fun aListDrawnAtHalfItsSizeThatOpensTheSheetFlingsAtTheFingersSpeedInTheList() {
		show { scenario ->
			shrink(scenario)
			open(scenario)
			val flung = onActivity(scenario) { activity ->
				IntArray(1).also { flung ->
					items(activity).onFlingListener = object : RecyclerView.OnFlingListener() {
						override fun onFling(velocityX: Int, velocityY: Int): Boolean {
							flung[0] = velocityY
							return true
						}
					}
				}
			}
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 28f * DP)
			finger.rest()
			// The sheet opens on the last step but one, so it still moves the list in the 100 ms that Android takes the speed
			// from, all of them at the one speed.
			finger.drift(-320f, 48f)
			until("the list flings") { flung[0] != 0 }
			val speed = 320f * DP / SHRUNK
			assertEquals("the list flings at the finger's speed", speed, flung[0].toFloat(), speed * 0.05f)
		}
	}

	@Test
	fun rowsDrawnAtHalfTheirSizePullTheHeaderOutAsFarAsTheFingerOnTheScreen() {
		show { scenario ->
			shrink(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Row 1"))
			finger.moveBy(0f, SLOP)
			val from = finger.y
			val start = headerShown(scenario)
			for (dp in listOf(8f, 8f, 8f, -8f, -8f)) {
				finger.moveBy(0f, dp * DP)
				assertEquals("the rows are as far down as the finger", start + (finger.y - from) / SHRUNK, headerShown(scenario), 1.5f)
			}
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Header settled on 0 at 0.00")
		}
	}

	@Test
	fun aVolumeSliderDrawnAtHalfItsSizeIsFullAsFarAsTheFingerOnTheScreen() {
		show { scenario ->
			shrink(scenario)
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			val finger = Finger(track.left + track.width() * 0.22f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			assertEquals("once the finger moves past slop, the slider is full as far as the finger", finger.x, onActivity(scenario) { filled(volume(it)) }, 1.5f)
			repeat(3) {
				finger.moveBy(track.width() * 0.15f, 0f)
				assertEquals("the slider is full as far as the finger", finger.x, onActivity(scenario) { filled(volume(it)) }, 1.5f)
			}
			finger.rest()
			finger.lift()

			val tenth = ((finger.x - track.left) / track.width() * 10).roundToInt()
			awaitEnded(scenario, ends + 1, "Volume settled on $tenth at ${"%.2f".format(tenth / 10f)}")
		}
	}

	@Test
	fun aFlungSheetSettlesOnTheNextSnapPointOnTheFramesAfterTheLift() {
		show { scenario ->
			animations(scenario, on = true)
			val ends = ends(scenario)
			val handle = text(scenario, "Sheet")
			// The finger leaves the sheet nearer closed than open, moving up fast. Its events go straight to the activity,
			// which reads the sheet as the finger lifts: a settle with animations off jumps then, and this one waits for
			// the next frame, which the emulator can draw so late that the settle is over by then.
			val letGo = onActivity(scenario) { activity ->
				flingUp(activity, handle)
				sheetY(activity)
			}
			val closed = onActivity(scenario, ::closed)
			assertEquals("the sheet is where the finger left it until a frame moves it", closed - 48f * DP, letGo, 0.5f)

			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
			assertEquals("the sheet is open", 0f, sheetY(scenario))
		}
	}

	@Test
	fun aFlungSheetGoesOnTheWayItWasFlungFromWhereTheFingerLeftIt() = show { scenario ->
		// Slowed, the settle's first frames fall well apart from where the finger left the sheet.
		withAnimators(scenario, durationScale = SLOW) {
			val ends = ends(scenario)
			val handle = text(scenario, "Sheet")
			val frames = ArrayList<Float>()
			val letGo = onActivity(scenario) { activity ->
				flingUp(activity, handle)
				activity.window.decorView.viewTreeObserver.addOnPreDrawListener {
					frames.add(sheetY(activity))
					true
				}
				sheetY(activity)
			}
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
			val shown = onActivity(scenario) { frames.toList() }
			assertTrue("the sheet goes only up from where it was let go, at $letGo: $shown", shown.all { it <= letGo })
		}
	}

	@Test
	fun anOpenSheetLetGoRightAfterTheFingerTakesItStaysOpen() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val handle = text(scenario, "Sheet")
			// The finger lifts with no move after the one that takes the sheet, and half a second after it by the events'
			// times, so with no speed.
			onActivity(scenario) { activity ->
				val down = SystemClock.uptimeMillis()
				val at = Point(handle.bounds.exactCenterX(), handle.bounds.exactCenterY())
				activity.dispatchTouchEvent(event(MotionEvent.ACTION_DOWN, down, down, 0 to at))
				at.y -= SLOP
				activity.dispatchTouchEvent(event(MotionEvent.ACTION_MOVE, down, down + 16L, 0 to at))
				activity.dispatchTouchEvent(event(MotionEvent.ACTION_UP, down, down + 516L, 0 to at))
			}
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
			assertEquals("the sheet is open", 0f, sheetY(scenario))
		}
	}

	@Test
	fun aCommandEndsADragOfTheSheetWhichStaysWhereTheCommandPutsIt() {
		show { scenario ->
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Sheet"))
			finger.moveBy(0f, -SLOP)
			finger.moveBy(0f, -80f * DP)
			onActivity(scenario) { click(it, "Open") }

			val prefix = "Ended ${ends + 1}: Sheet cancelled at "
			val line = texts(scenario) { texts -> texts.any { it.text.startsWith(prefix) } }.first { it.text.startsWith(prefix) }
			val at = line.text.removePrefix(prefix).toFloat()
			assertEquals("the command ended the drag where the finger had moved the sheet", 80f * DP / travel(scenario), at, 0.01f)
			until(scenario, "the command opened the sheet") { sheetY(it) == 0f }

			finger.moveBy(0f, 40f * DP)
			finger.lift()
			SystemClock.sleep(300)
			assertEquals("the finger moves the sheet no more", 0f, sheetY(scenario))
			assertEquals("and its lift ends no drag", ends + 1, ends(scenario))
		}
	}

	@Test
	fun aCommandThatTakesTheSheetFromItsSettleEndsTheDragCancelled() = show { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Sheet"))
			finger.moveBy(0f, -SLOP)
			finger.moveBy(0f, -80f * DP)
			finger.lift()
			// Slowed, the sheet still settles as the command takes it, which a click that waited for the main thread to be
			// idle could wait out.
			now { click(it, "Open") }

			val ended = "Ended ${ends + 1}: "
			val line = texts(scenario) { texts -> texts.any { it.text.startsWith(ended) } }.first { it.text.startsWith(ended) }.text
			assertTrue("the command ended the settle as cancelled: $line", line.startsWith("${ended}Sheet cancelled at "))
		}
	}

	@Test
	fun aCommandEndsTheListsMoveOfTheSheetWhichStaysWhereTheCommandPutsIt() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 60f * DP)
			assertTrue("the list closes the sheet", sheetY(scenario) > 50f * DP)
			onActivity(scenario) { click(it, "Open") }

			texts(scenario) { texts -> texts.any { it.text.startsWith("Ended ${ends + 1}: Sheet cancelled at ") } }
			until(scenario, "the command opened the sheet") { sheetY(it) == 0f }
			finger.moveBy(0f, 40f * DP)
			assertEquals("the list moves the sheet no more", 0f, sheetY(scenario))
			finger.rest()
			finger.lift()
			SystemClock.sleep(300)
			assertEquals("and its lift ends no drag", ends + 1, ends(scenario))
		}
	}

	@Test
	fun aSecondFingerNeitherMovesNorEndsTheDrag() {
		show { scenario ->
			val ends = ends(scenario)
			val handle = text(scenario, "Sheet")
			val down = SystemClock.uptimeMillis()
			val first = Point(handle.bounds.exactCenterX(), handle.bounds.exactCenterY())
			val other = Point(first.x - 80f * DP, first.y - 230f * DP)
			send(MotionEvent.ACTION_DOWN, down, 0 to first)
			first.y -= SLOP + 40f * DP
			send(MotionEvent.ACTION_MOVE, down, 0 to first)
			val held = sheetY(scenario)

			send(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to first, 1 to other)
			other.y += 115f * DP
			send(MotionEvent.ACTION_MOVE, down, 0 to first, 1 to other)
			send(second(MotionEvent.ACTION_POINTER_UP), down, 0 to first, 1 to other)
			assertEquals("the second finger does not move the sheet", held, sheetY(scenario))
			SystemClock.sleep(300)
			assertEquals("its lift ends no drag", ends, ends(scenario))

			first.y -= 40f * DP
			send(MotionEvent.ACTION_MOVE, down, 0 to first)
			assertEquals("the first finger still moves the sheet", held - 40f * DP, sheetY(scenario), 0.5f)
			send(MotionEvent.ACTION_UP, down, 0 to first)
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
		}
	}

	@Test
	fun theLevelSliderHasNoSnapPointsSoItStaysWhereItIsFlungAndTheAppHearsAtOnce() {
		show { scenario ->
			animations(scenario, on = true)
			open(scenario)
			val ends = ends(scenario)
			val track = bounds(scenario) { level(it).parent as View }
			val finger = Finger(track.left + 10f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			finger.moveBy(track.width() / 4f, 0f)
			assertEquals("the note stays put", 0f, onActivity(scenario) { element(it, "Note").translationX })
			finger.fling(track.width() / 8f, 0f, 2)
			val letGo = onActivity(scenario) { level(it).translationX }
			assertTrue("the slider is about half full: $letGo of ${track.width()}", letGo < -track.width() / 4f && letGo > -track.width() * 3f / 4f)

			val drawn = ArrayList<Float>()
			repeat(20) {
				SystemClock.sleep(16)
				drawn += onActivity(scenario) { level(it).translationX }
			}
			assertTrue("the slider stays where the finger left it, at $letGo: $drawn", drawn.all { it == letGo })
			awaitEnded(scenario, ends + 1, "Level settled at ${"%.2f".format(1f + letGo / track.width())}")
			assertEquals("the note stays put", 0f, onActivity(scenario) { element(it, "Note").translationX })
			assertEquals("the sheet stays open", 0f, sheetY(scenario))
		}
	}

	@Test
	fun aFingerThatTakesTheLevelFromTheGlideHasTheAppToldOfEachLevelOnce() {
		show { scenario ->
			animations(scenario, on = true)
			open(scenario)
			val ends = ends(scenario)
			val track = bounds(scenario) { level(it).parent as View }
			onActivity(scenario) { click(it, "Glide") }
			until("the level glides") { now { level(it).translationX > -level(it).width * 0.9f } }
			val finger = Finger(track.exactCenterX(), track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			finger.rest()
			val held = onActivity(scenario) { 1f + level(it).translationX / level(it).width }
			assertTrue("the finger took the level on its way: $held", held > 0.1f && held < 0.9f)
			texts(scenario) { texts ->
				texts.any { it.text.startsWith("Level: ") && abs(it.text.removePrefix("Level: ").substringBefore(',').toFloat() - held) < 0.006f }
			}
			SystemClock.sleep(300)
			val told = line(scenario, "Level: ")
			assertEquals("the app was told the level the finger holds once", "told again 0", told.substringAfter(", "))

			finger.lift()
			// The app rounds the number the level settles on as it rounds the one it was told, where the level read from
			// the drawn bar can round the other way.
			awaitEnded(scenario, ends + 1, "Level settled at ${told.removePrefix("Level: ").substringBefore(',')}")
			assertEquals("the app was told the level the finger left once", "told again 0", line(scenario, "Level: ").substringAfter(", "))
		}
	}

	@Test
	fun theNoteAndTheLevelSliderTakeAMoveSidewaysAndTheSheetOneUpOrDown() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)

			val note = Finger(text(scenario, "Note"))
			note.moveBy(SLOP, 0f)
			note.moveBy(100f, 0f)
			assertEquals("the note moves with the finger", 100f, onActivity(scenario) { element(it, "Note").translationX }, 0.5f)
			assertEquals("the sheet stays open", 0f, sheetY(scenario))
			note.rest()
			note.lift()
			awaitEnded(scenario, ends + 1, "Note settled on 0 at 0.00")

			for ((what, at) in listOf("the note" to text(scenario, "Note").bounds, "the slider" to bounds(scenario) { level(it).parent as View })) {
				val finger = Finger(at.exactCenterX(), at.exactCenterY())
				finger.moveBy(0f, SLOP)
				finger.moveBy(0f, 100f)
				assertEquals("a move down on $what moves the sheet", 100f, sheetY(scenario), 0.5f)
				assertEquals("and not the note", 0f, onActivity(scenario) { element(it, "Note").translationX })
				finger.rest()
				finger.lift()
				until(scenario, "the sheet is open again") { sheetY(it) == 0f }
			}
		}
	}

	@Test
	fun aTapOnARowIsAClickThoughTheRowsComeToScrollWhileTheFingerIsDown() {
		show { scenario ->
			val earlier = Finger(text(scenario, "Row 2"))
			onActivity(scenario) { click(it, "Few") }
			until(scenario, "the rows no longer scroll") { !rows(it).canScrollVertically(1) }
			earlier.lift()
			texts(scenario) { texts -> texts.any { it.text == "Clicked: Row 2" } }

			val finger = Finger(text(scenario, "Row 3"))
			onActivity(scenario) { click(it, "Reset") }
			until(scenario, "the rows scroll again") { rows(it).canScrollVertically(1) }
			texts(scenario) { texts -> texts.any { it.text == "Clicked: nothing" } }
			finger.moveBy(0f, 1f)
			finger.lift()
			texts(scenario) { texts -> texts.any { it.text == "Clicked: Row 3" } }
		}
	}

	@Test
	fun aSecondFingerScrollsTheRowsThatComeToScrollAfterTheFirstLifts() {
		show { scenario ->
			few(scenario)
			val down = SystemClock.uptimeMillis()
			val first = text(scenario, "Row 1").bounds.let { Point(it.exactCenterX(), it.exactCenterY()) }
			val other = text(scenario, "Row 3").bounds.let { Point(it.exactCenterX(), it.exactCenterY()) }
			send(MotionEvent.ACTION_DOWN, down, 0 to first)
			send(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to first, 1 to other)
			send(MotionEvent.ACTION_POINTER_UP, down, 0 to first, 1 to other)
			onActivity(scenario) { click(it, "Reset") }
			until(scenario, "the rows scroll again") { rows(it).canScrollVertically(1) }
			texts(scenario) { texts -> texts.any { it.text == "Clicked: nothing" } }

			other.y -= SLOP + 40f * DP
			send(MotionEvent.ACTION_MOVE, down, 1 to other)
			other.y -= 40f * DP
			send(MotionEvent.ACTION_MOVE, down, 1 to other)
			assertTrue("the second finger scrolls the rows", onActivity(scenario) { rows(it).scrollY } > 0)
			send(MotionEvent.ACTION_UP, down, 1 to other)
			SystemClock.sleep(300)
			assertEquals("the second finger clicks no row", "Clicked: nothing", line(scenario, "Clicked: "))
		}
	}

	@Test
	fun aRowFollowsTheFingerWhileTheAppThreadIsBlockedAndOneSwipedPastHalfwayIsDismissedWithNoClick() {
		show { scenario ->
			val ends = ends(scenario)
			val row = text(scenario, "Row 2")
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			SystemClock.sleep(300)

			val finger = Finger(row)
			finger.moveBy(SLOP, 0f)
			val width = onActivity(scenario) { element(it, "Row 2").width.toFloat() }
			repeat(6) {
				finger.moveBy(width / 10f, 0f)
				val moved = (it + 1) * width / 10f
				assertEquals("the row moves with the finger", moved, onActivity(scenario) { element(it, "Row 2").translationX }, 0.5f)
			}
			assertTrue("the row followed while the app thread was blocked", SystemClock.uptimeMillis() - clicked < 3_000)
			finger.rest()
			finger.lift()

			awaitEnded(scenario, ends + 1, "Row 2 settled on 2 at 1.00")
			texts(scenario) { texts -> texts.none { it.text == "Row 2" } }
			assertEquals("the swipe made no click", "Clicked: nothing", line(scenario, "Clicked: "))

			tap(text(scenario, "Row 3"))
			texts(scenario) { texts -> texts.any { it.text == "Clicked: Row 3" } }
		}
	}

	@Test
	fun theAppHearsAFingerLiftFromARowItTappedButNotFromOneItSwiped() {
		show { scenario ->
			val ends = ends(scenario)
			tap(text(scenario, "Row 1"))
			texts(scenario) { texts -> texts.any { it.text == "Lifted: Row 1" } }

			val finger = Finger(text(scenario, "Row 2"))
			finger.moveBy(SLOP, 0f)
			finger.moveBy(40f * DP, 0f)
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Row 2 settled on 1 at 0.00")
			assertEquals("the drag took the touch from the app", "Lifted: Row 1", line(scenario, "Lifted: "))
		}
	}

	@Test
	fun aRowThatStopsDraggingTheValueTheFingerHoldsLetsItGo() {
		show { scenario ->
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Row 2"))
			finger.moveBy(SLOP, 0f)
			finger.moveBy(100f, 0f)
			assertEquals("the row moves with the finger", 100f, onActivity(scenario) { element(it, "Row 2").translationX }, 0.5f)

			// "Reset" gives each row a new value, which the app drops the old one for.
			onActivity(scenario) { click(it, "Reset") }
			until(scenario, "Row 2 is back in place") { element(it, "Row 2").translationX == 0f }
			finger.moveBy(100f, 0f)
			finger.lift()
			SystemClock.sleep(300)
			assertEquals("the finger moves the row no more", 0f, onActivity(scenario) { element(it, "Row 2").translationX })
			assertEquals("the app hears no end of the value it dropped", ends, ends(scenario))
			assertEquals("the swipe made no click", "Clicked: nothing", line(scenario, "Clicked: "))
		}
	}

	@Test
	fun aRowThatGoesWhileTheFingerHoldsItLetsItGo() {
		show { scenario ->
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Row 4"))
			finger.moveBy(SLOP, 0f)
			finger.moveBy(100f, 0f)
			assertEquals("the row moves with the finger", 100f, onActivity(scenario) { element(it, "Row 4").translationX }, 0.5f)

			// "Few" takes Row 4 away, and the app drops the value it swipes.
			few(scenario)
			finger.moveBy(100f, 0f)
			finger.lift()
			SystemClock.sleep(300)
			assertEquals("the app hears no end of the value it dropped", ends, ends(scenario))
			assertEquals("the swipe made no click", "Clicked: nothing", line(scenario, "Clicked: "))
		}
	}

	@Test
	fun aHostThatGoesWhileTheSheetIsHeldSettlesItAndTheNextHostShowsItThere() {
		show { scenario ->
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Sheet"))
			finger.moveBy(0f, -SLOP)
			finger.moveBy(0f, -travel(scenario) * 0.7f)
			// The host lets go of the sheet as it goes, nearer open than closed, and settles it before the app hears it
			// is gone.
			scenario.recreate()
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00", cancelled = true)
			until(scenario, "the new host shows the sheet open") { sheetY(it) == 0f }
			finger.cancel()
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun aNewFontScaleWhileTheSheetIsHeldSettlesItAndTheHostShowsItThere() {
		restoringFontScale {
			show { scenario ->
				val ends = ends(scenario)
				val finger = Finger(text(scenario, "Sheet"))
				finger.moveBy(0f, -SLOP)
				finger.moveBy(0f, -travel(scenario) * 0.7f)
				// The activity takes a new font scale itself, so the host goes and comes back with no cancel of the touch.
				shell("settings put system font_scale 1.15")
				awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00", cancelled = true)
				until(scenario, "the host shows the sheet open") { sheetY(it) == 0f }
				finger.cancel()
			}
		}
	}

	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun aNewFontScaleWhileTheListHoldsTheSheetSettlesItAndTheNextHostShowsItThere() {
		restoringFontScale {
			show { scenario ->
				open(scenario)
				val ends = ends(scenario)
				val finger = Finger(text(scenario, "Item 1"))
				finger.moveBy(0f, SLOP)
				finger.moveBy(0f, travel(scenario) * 0.7f)
				val held = sheetY(scenario)
				assertTrue("the list holds the sheet nearer closed than open, at $held", held > travel(scenario) / 2 && held < travel(scenario))
				val host = onActivity(scenario) { element(it, "Sheet") }
				shell("settings put system font_scale 1.15")
				until(scenario, "the next host shows the sheet") { activity -> elementOrNull(activity, "Sheet").let { it != null && it !== host } }
				// The app hears where the drag ended before it hears that the host is gone, and makes the value again there.
				assertEquals("the host settled the sheet as it went", "Ended ${ends + 1}: Sheet settled on 0 at 0.00", line(scenario, "Ended "))
				assertEquals("and the next host shows it closed", onActivity(scenario, ::closed), sheetY(scenario))
				finger.cancel()
			}
		}
	}

	@Test
	fun aMoveUpOnARowScrollsTheRowsAndNoDragTakesIt() {
		show { scenario ->
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Row 2"))
			repeat(10) { finger.moveBy(0f, -12f * DP) }
			val scrolled = onActivity(scenario) { activity ->
				generateSequence(element(activity, "Row 2")) { it.parent as? View }.first { it is NestedScrollView }.scrollY
			}
			assertTrue("the rows scrolled up, by $scrolled", scrolled > 50f * DP)
			// Further across than the finger has moved up, which a drag would take if the rows had not taken the touch.
			finger.moveBy(150f * DP, 0f)
			finger.moveBy(20f * DP, 0f)
			assertEquals("the row stays in place across once the rows took the touch", 0f, onActivity(scenario) { element(it, "Row 2").translationX })
			finger.rest()
			finger.lift()
			SystemClock.sleep(300)
			assertEquals("no drag ended", ends, ends(scenario))
			assertEquals("the scroll made no click", "Clicked: nothing", line(scenario, "Clicked: "))
		}
	}

	@Test
	fun aSwipeThatWaitsForATapToSettleFlingsFromItsEventTimesAndMakesNoClick() {
		show { scenario ->
			val ends = ends(scenario)
			val tapped = text(scenario, "Row 1")
			val swiped = text(scenario, "Row 2")
			// The swipe comes down as the tap lifts, before the tap's click is reported, so the host's view holds the
			// swipe's events until then and replays them all at once. They are made in the past, sixteen milliseconds
			// apart, so the swipe's speed is in their times alone: it is let go near where it started, flung right.
			onActivity(scenario) { activity ->
				val start = SystemClock.uptimeMillis() - 1_000
				val tap = Point(tapped.bounds.exactCenterX(), tapped.bounds.exactCenterY())
				val at = Point(swiped.bounds.exactCenterX(), swiped.bounds.exactCenterY())
				activity.dispatchTouchEvent(event(MotionEvent.ACTION_DOWN, start, start, 0 to tap))
				activity.dispatchTouchEvent(event(MotionEvent.ACTION_UP, start, start + 16, 0 to tap))
				val down = start + 32
				activity.dispatchTouchEvent(event(MotionEvent.ACTION_DOWN, down, down, 0 to at))
				for (step in 1..4) {
					at.x += SLOP
					activity.dispatchTouchEvent(event(MotionEvent.ACTION_MOVE, down, down + step * 16L, 0 to at))
				}
				activity.dispatchTouchEvent(event(MotionEvent.ACTION_UP, down, down + 5 * 16L, 0 to at))
			}

			texts(scenario) { texts -> texts.any { it.text == "Clicked: Row 1" } }
			awaitEnded(scenario, ends + 1, "Row 2 settled on 2 at 1.00")
			assertEquals("the swipe made no click", "Clicked: Row 1", line(scenario, "Clicked: "))
		}
	}

	@Test
	fun aTapOnTheVolumeSliderPutsTheVolumeWhereTheFingerIsAndSettlesItOnTheNearestTenth() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			Finger(track.left + track.width() * 0.32f, track.exactCenterY()).lift()
			awaitEnded(scenario, ends + 1, "Volume settled on 3 at 0.30")
			until(scenario, "the slider is three tenths full") { abs(filled(volume(it)) - (track.left + track.width() * 0.3f)) < 1f }
			texts(scenario) { texts -> texts.any { it.text == "Volume: 0.30" } }
		}
	}

	@Test
	fun aFingerPastTheEndOfTheVolumeSliderHoldsItFull() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			val finger = Finger(track.left + track.width() * 0.8f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			finger.moveBy(track.width() * 0.3f, 0f)
			until(scenario, "the slider is full and no more") { abs(filled(volume(it)) - track.right) < 1f }
			texts(scenario) { texts -> texts.any { it.text == "Volume: 1.00" } }
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Volume settled on 10 at 1.00")
		}
	}

	@Test
	fun aTapOnTheVolumeSliderThatMovesWithinTheSlopPutsTheVolumeWhereTheFingerLifts() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			val slop = ViewConfiguration.get(InstrumentationRegistry.getInstrumentation().targetContext).scaledTouchSlop
			// The finger comes down nearer three tenths and lifts nearer four, short of the slop.
			val finger = Finger(track.left + track.width() * 0.35f - 0.4f * slop, track.exactCenterY())
			finger.moveBy(0.8f * slop, 0f)
			finger.lift()
			awaitEnded(scenario, ends + 1, "Volume settled on 4 at 0.40")
		}
	}

	@Test
	fun aTapOnTheZoomSliderPutsTheZoomWhereTheFingerIsAndSettlesItOnTheNearestTenth() {
		show { scenario ->
			val track = bounds(scenario) { zoom(it).parent as View }
			val volume = bounds(scenario) { volume(it).parent as View }
			Finger(track.exactCenterX(), track.top + track.height() * 0.32f).lift()
			// The volume's tap comes after the zoom's and settles as far, so the zoom has settled once the volume has.
			Finger(volume.left + volume.width() * 0.52f, volume.exactCenterY()).lift()
			texts(scenario) { texts -> texts.any { it.text == "Volume: 0.50" } }
			assertEquals("the zoom's tap put the zoom on the nearest tenth", "Zoom: 0.30", line(scenario, "Zoom: "))
			until(scenario, "the slider is three tenths full") { abs(filledDown(zoom(it)) - (track.top + track.height() * 0.3f)) < 1f }
		}
	}

	@Test
	fun aTouchOnTheVolumeSliderThatIsCancelledSetsNothing() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			Finger(track.left + track.width() * 0.32f, track.exactCenterY()).cancel()
			SystemClock.sleep(300)
			assertEquals("no drag ended", ends, ends(scenario))
			assertEquals("Volume: 0.00", line(scenario, "Volume: "))
		}
	}

	@Test
	fun aDragOnTheVolumeSliderPutsItUnderTheFingerAndFollowsItWhileTheAppThreadIsBlocked() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			// The app takes the click, and then sleeps for three seconds.
			SystemClock.sleep(300)

			val finger = Finger(track.left + track.width() * 0.22f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			assertEquals("once the finger moves past slop, the slider is full as far as the finger", finger.x, onActivity(scenario) { filled(volume(it)) }, 1f)
			repeat(3) {
				finger.moveBy(track.width() * 0.15f, 0f)
				assertEquals("the slider is full as far as the finger", finger.x, onActivity(scenario) { filled(volume(it)) }, 1f)
			}
			assertTrue("the slider followed while the app thread was blocked", SystemClock.uptimeMillis() - clicked < 3_000)
			finger.rest()
			finger.lift()

			val tenth = ((finger.x - track.left) / track.width() * 10).roundToInt()
			awaitEnded(scenario, ends + 1, "Volume settled on $tenth at ${"%.2f".format(tenth / 10f)}")
		}
	}

	@Test
	fun theAppHearsTheVolumeAsTheFingerMovesIt() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			val finger = Finger(track.left + track.width() * 0.1f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			repeat(3) {
				finger.moveBy(track.width() * 0.2f, 0f)
				val at = (finger.x - track.left) / track.width()
				texts(scenario) { texts -> texts.any { it.text.startsWith("Volume: ") && abs(it.text.removePrefix("Volume: ").toFloat() - at) < 0.01f } }
			}
			finger.rest()
			finger.lift()
			texts(scenario) { texts -> texts.any { it.text.startsWith("Ended ${ends + 1}: Volume settled on ") } }
		}
	}

	@Test
	fun theAppHearsTheVolumesDragStartOnceAsTheFingerTakesItAndSeesItDraggingUntilItSettles() {
		show { scenario ->
			val starts = line(scenario, "Started ").removePrefix("Started ").substringBefore(':').toInt()
			val ends = ends(scenario)
			assertEquals("Dragging: nothing", line(scenario, "Dragging: "))
			val track = bounds(scenario) { volume(it).parent as View }
			val finger = Finger(track.left + track.width() * 0.2f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			texts(scenario) { texts -> texts.any { it.text == "Started ${starts + 1}: Volume" } && texts.any { it.text == "Dragging: Volume" } }
			repeat(2) { finger.moveBy(track.width() * 0.2f, 0f) }
			assertEquals("a drag starts once however far the finger moves", "Started ${starts + 1}: Volume", line(scenario, "Started "))
			assertEquals("Dragging: Volume", line(scenario, "Dragging: "))
			finger.rest()
			finger.lift()
			texts(scenario) { texts -> texts.any { it.text.startsWith("Ended ${ends + 1}: Volume settled on ") } && texts.any { it.text == "Dragging: nothing" } }
			assertEquals("Started ${starts + 1}: Volume", line(scenario, "Started "))
		}
	}

	@Test
	fun aVolumeFlungAsTheFingerLiftsSettlesOnTheTenthNearestToWhereItWasLetGo() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			val finger = Finger(track.left + track.width() * 0.2f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			finger.moveBy(track.left + track.width() * 0.37f - finger.x, 0f)
			// Let go at 0.41, moving right fast enough to fling, which would take a drag that follows movement on to 0.5.
			finger.fling(track.width() * 0.02f, 0f, 2)
			awaitEnded(scenario, ends + 1, "Volume settled on 4 at 0.40")
		}
	}

	@Test
	fun aFingerThatMovesUpOrDownOnTheVolumeSliderAndLiftsWhereItCameDownSetsNothing() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			val finger = Finger(track.exactCenterX(), track.exactCenterY())
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, -SLOP)
			finger.lift()
			SystemClock.sleep(300)
			assertEquals("no drag ended", ends, ends(scenario))
			assertEquals("Volume: 0.00", line(scenario, "Volume: "))
		}
	}

	@Test
	fun aFingerThatLiftsFromTheVolumeSliderAfterASecondCameDownSetsNothing() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { volume(it).parent as View }
			val down = SystemClock.uptimeMillis()
			val first = Point(track.exactCenterX(), track.exactCenterY())
			val other = Point(track.exactCenterX(), track.top - 40f * DP)
			send(MotionEvent.ACTION_DOWN, down, 0 to first)
			send(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to first, 1 to other)
			send(second(MotionEvent.ACTION_POINTER_UP), down, 0 to first, 1 to other)
			send(MotionEvent.ACTION_UP, down, 0 to first)
			SystemClock.sleep(300)
			assertEquals("no drag ended", ends, ends(scenario))
			assertEquals("Volume: 0.00", line(scenario, "Volume: "))
		}
	}

	@Test
	fun aFingerOnASliderDimsItsFillFromItsPressUntilTheDragItStartsEnds() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { brightness(it).parent as View }
			fun alpha() = onActivity(scenario) { brightness(it).alpha }
			val finger = Finger(track.left + track.width() * 0.3f, track.exactCenterY())
			until(scenario, "the finger's press dims the fill") { abs(brightness(it).alpha - PRESSED_OPACITY) < 0.01f }
			// The drag takes the touch from the slider, which is no longer pressed, as it starts.
			finger.moveBy(SLOP, 0f)
			assertEquals("the drag that the finger starts keeps the fill dimmed", PRESSED_OPACITY, alpha(), 0.01f)
			repeat(3) {
				finger.moveBy(track.width() * 0.12f, 0f)
				assertEquals("the fill stays dimmed while the finger drags it", PRESSED_OPACITY, alpha(), 0.01f)
			}
			finger.rest()
			finger.lift()
			until(scenario, "the drag's end brightens the fill") { brightness(it).alpha == 1f }
			texts(scenario) { texts -> texts.any { it.text.startsWith("Ended ${ends + 1}: Brightness settled on ") } }
		}
	}

	@Test
	fun aDragThatStopsAndStartsPressingWhileAFingerRunsItBrightensAndDimsTheFill() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { brightness(it).parent as View }
			fun dimmed(activity: GpuiActivity) = abs(brightness(activity).alpha - PRESSED_OPACITY) < 0.01f
			val finger = Finger(track.left + track.width() * 0.3f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			until(scenario, "the drag dims the fill", ::dimmed)
			onActivity(scenario) { click(it, "Undim") }
			until(scenario, "the drag that no longer presses the fill's value brightens it") { brightness(it).alpha == 1f }
			onActivity(scenario) { click(it, "Dim") }
			until(scenario, "the drag that presses the fill's value again dims it", ::dimmed)
			finger.moveBy(track.width() * 0.12f, 0f)
			finger.rest()
			finger.lift()
			until(scenario, "the drag's end brightens the fill") { brightness(it).alpha == 1f }
			texts(scenario) { texts -> texts.any { it.text.startsWith("Ended ${ends + 1}: Brightness settled on ") } }
		}
	}

	@Test
	fun aResetThatTakesTheValueFromTheFingersDragBrightensTheFillWhileTheFingerIsDown() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { brightness(it).parent as View }
			val finger = Finger(track.left + track.width() * 0.3f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			until(scenario, "the drag dims the fill") { abs(brightness(it).alpha - PRESSED_OPACITY) < 0.01f }
			onActivity(scenario) { click(it, "Reset") }
			texts(scenario) { texts -> texts.any { it.text.startsWith("Ended ${ends + 1}: Brightness cancelled at ") } }
			until(scenario, "the drag that lost its value brightens the fill") { brightness(it).alpha == 1f }
			finger.lift()
		}
	}

	@Test
	fun aTapOnTheBrightnessSliderPutsItOnTheQuarterNearestTheFinger() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { brightness(it).parent as View }
			Finger(track.left + track.width() * 0.6f, track.exactCenterY()).lift()
			awaitEnded(scenario, ends + 1, "Brightness settled on 2 at 0.50")
			until(scenario, "the slider is half full") { abs(filled(brightness(it)) - track.exactCenterX()) < 1f }
			texts(scenario) { texts -> texts.any { it.text == "Brightness: 0.50" } }
		}
	}

	@Test
	fun aDragOnTheBrightnessSliderMovesItInQuartersWhileTheAppThreadIsBlocked() {
		show { scenario ->
			val ends = ends(scenario)
			val track = bounds(scenario) { brightness(it).parent as View }
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			// The app takes the click, and then sleeps for three seconds.
			SystemClock.sleep(300)

			val finger = Finger(track.left + track.width() * 0.3f, track.exactCenterY())
			fun quarter() = ((finger.x - track.left) / track.width() * 4).roundToInt()
			fun step() = track.left + track.width() * quarter() / 4f
			fun filledTo() = onActivity(scenario) { filled(brightness(it)) }
			// The finger stops at about 0.33, 0.45, 0.57, 0.69, 0.81 and 0.93 of the track, each well away from halfway between
			// two quarters.
			finger.moveBy(SLOP, 0f)
			assertEquals("once the finger moves past slop, the slider is full to the quarter nearest the finger", step(), filledTo(), 1f)
			repeat(5) {
				finger.moveBy(track.width() * 0.12f, 0f)
				assertEquals("the slider is full to the quarter nearest the finger", step(), filledTo(), 1f)
			}
			assertTrue("the slider followed while the app thread was blocked", SystemClock.uptimeMillis() - clicked < 3_000)
			finger.rest()
			finger.lift()

			awaitEnded(scenario, ends + 1, "Brightness settled on ${quarter()} at ${"%.2f".format(quarter() / 4f)}")
		}
	}

	@Test
	fun aFingerOnTheListScrollsItOnceTheSheetIsOpenAndScrollsItBackBeforeItClosesTheSheet() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, -SLOP)
			val start = listScrolled(scenario)
			finger.moveBy(0f, -40f * DP)
			assertEquals("the list scrolls in the open sheet", start + 40f * DP, listScrolled(scenario), 1.5f)
			assertEquals("and the sheet stays open", 0f, sheetY(scenario))

			finger.moveBy(0f, 70f * DP)
			assertEquals("a move down scrolls the list back to its top first", 0f, listScrolled(scenario))
			val closed = 30f * DP - start
			assertEquals("and closes the sheet with the rest", closed, sheetY(scenario), 1.5f)

			finger.moveBy(0f, -50f * DP)
			assertEquals("a move up opens the sheet first", 0f, sheetY(scenario))
			assertEquals("and scrolls the list with the rest", 50f * DP - closed, listScrolled(scenario), 1.5f)
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	fun aWheelOverTheListLeavesTheSheetToAFingerThatMayDragItAndMovesItOnceNoneMay() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Sheet"))
			wheel(scenario, CLOSED * 0.6f)
			assertEquals("the wheel leaves the sheet open under the finger", 0f, sheetY(scenario))
			finger.lift()

			wheel(scenario, CLOSED * 0.6f)
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
		}
	}

	@Test
	fun aWheelOverThePinnedSheetsListScrollsTheListAloneEitherWay() {
		show { scenario ->
			onActivity(scenario) { click(it, "Pin") }
			texts(scenario) { texts -> texts.any { it.text == "Unpin" } }
			open(scenario)
			val ends = ends(scenario)
			wheel(scenario, -CLOSED * 0.6f)
			val scrolled = listScrolled(scenario)
			assertTrue("the wheel scrolls the list toward its end, by $scrolled", scrolled > 0f)
			wheel(scenario, CLOSED * 0.6f)
			assertEquals("and back to its top", 0f, listScrolled(scenario))
			assertEquals("the sheet stays open", 0f, sheetY(scenario))
			SystemClock.sleep(300)
			assertEquals("no drag ended", ends, ends(scenario))
		}
	}

	@Test
	fun aFingerOnTheListThatFlingsTheSheetAwayFromOpenSettlesItAndDoesNotFlingTheList() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 120f * DP)
			assertTrue("the sheet closes as the finger moves down", sheetY(scenario) > 100f * DP)
			finger.fling(0f, -16f * DP, 3)
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
			assertEquals("the list did not fling", 0f, listScrolled(scenario))
		}
	}

	@Test
	fun aFingerOnTheListThatFlingsTheOpenSheetDownClosesItThoughItMovedItLessThan56Dp() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 16f * DP)
			val held = sheetY(scenario)
			assertTrue("the list holds the sheet less than 26 dp from open, at $held", held > 0f && held < 26f * DP)
			finger.fling(0f, 10f * DP, 3)

			val ended = "Ended ${ends + 1}: "
			val line = texts(scenario) { texts -> texts.any { it.text.startsWith(ended) } }.first { it.text.startsWith(ended) }.text
			assertEquals("the fling closed the sheet", "${ended}Sheet settled on 0 at 0.00", line)
		}
	}

	@Test
	fun aFlingThatScrollsTheListBackToItsTopClosesTheSheetWithWhatIsLeft() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val scroll = Finger(text(scenario, "Item 2"))
			scroll.moveBy(0f, -SLOP)
			repeat(10) { scroll.moveBy(0f, -30f * DP) }
			scroll.rest()
			scroll.lift()
			val scrolled = listScrolled(scenario)
			assertTrue("the list scrolled, by $scrolled", scrolled > 250f * DP)
			assertEquals("and the sheet is open", 0f, sheetY(scenario))

			// The finger moves less than the list scrolled, so the list's fling and not the finger takes it to its top.
			val fling = Finger(listBounds(scenario).exactCenterX(), listBounds(scenario).exactCenterY())
			fling.fling(0f, 40f * DP, 5)
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
			assertEquals("the list is at its top", 0f, listScrolled(scenario))
		}
	}

	@Test
	fun aListWhoseFlingIsStoppedLetsItsNextTouchSettleTheSheet() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val list = listBounds(scenario)
			val stopped = onActivity(scenario) { stopsItsFling(items(it)) }
			Finger(list.exactCenterX(), list.exactCenterY()).fling(0f, -20f * DP, 5)
			until(scenario, "the list's fling is stopped while it goes on") { stopped[0] }

			// The touch scrolls the list back to its top first.
			val finger = Finger(list.exactCenterX(), list.exactCenterY())
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, listScrolled(scenario) + 60f * DP)
			assertTrue("the touch closes the sheet", sheetY(scenario) > 50f * DP)
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	fun aFingerOnTheSheetsHandleMovesItWhileItsListFlingsAndAfter() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val list = listBounds(scenario)
			val handle = text(scenario, "Sheet")
			val flingEnded = onActivity(scenario) { flingEnd(items(it)) }
			// A fling that lasts long enough for a finger to come down while it goes on, on an emulator that is slow to
			// deliver touches while the list flings.
			Finger(list.exactCenterX(), list.exactCenterY()).fling(0f, -80f * DP, 5)

			// Reading the screen waits for the main thread to have nothing to do, which it has only once the fling ends,
			// so the finger takes the sheet before anything reads it.
			val finger = Finger(handle)
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 60f * DP)
			val moved = SystemClock.uptimeMillis()
			assertEquals("the sheet follows the finger", 60f * DP, sheetY(scenario), 1.5f)
			until(scenario, "the list's fling ends") { flingEnded[0] != 0L }
			assertTrue("the list flung while the finger moved the sheet", flingEnded[0] > moved)
			finger.moveBy(0f, 20f * DP)
			assertEquals("and goes on following it once the fling ends", 80f * DP, sheetY(scenario), 1.5f)
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	fun aFingerOnTheVolumeSliderKeepsItsDragAsTheListsFlingEndsAndLetsTheSheetGo() {
		show { scenario ->
			val track = bounds(scenario) { volume(it).parent as View }
			open(scenario)
			val ends = ends(scenario)
			val flingEnded = onActivity(scenario) { flingEnd(items(it)) }
			// The list moves the sheet before it flings, so the sheet is the list's to let go as the fling ends.
			val scroll = Finger(text(scenario, "Item 1"))
			scroll.moveBy(0f, SLOP)
			scroll.moveBy(0f, 30f * DP)
			scroll.fling(0f, -80f * DP, 5)

			val finger = Finger(track.left + track.width() * 0.2f, track.exactCenterY())
			finger.moveBy(SLOP, 0f)
			val took = SystemClock.uptimeMillis()
			assertEquals("the slider is full as far as the finger", finger.x, onActivity(scenario) { filled(volume(it)) }, 1f)
			until(scenario, "the list's fling ends") { flingEnded[0] != 0L }
			assertTrue("the list flung while the finger took the slider", flingEnded[0] > took)
			finger.moveBy(track.width() * 0.3f, 0f)
			assertEquals("the slider still follows the finger", finger.x, onActivity(scenario) { filled(volume(it)) }, 1f)
			finger.rest()
			finger.lift()

			val tenth = ((finger.x - track.left) / track.width() * 10).roundToInt()
			awaitEnded(scenario, ends + 2, "Volume settled on $tenth at ${"%.2f".format(tenth / 10f)}")
		}
	}

	@Test
	fun theListAndSoTheSheetFollowTheLastFingerToComeDownOnIt() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val list = listBounds(scenario)
			val down = SystemClock.uptimeMillis()
			val first = Point(list.exactCenterX(), list.top + 16f * DP)
			val other = Point(list.exactCenterX(), list.top + 64f * DP)
			send(MotionEvent.ACTION_DOWN, down, 0 to first)
			first.y += SLOP + 40f * DP
			send(MotionEvent.ACTION_MOVE, down, 0 to first)
			val held = sheetY(scenario)
			assertTrue("the first finger closes the sheet, to $held", held > 30f * DP)

			send(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to first, 1 to other)
			other.y += 30f * DP
			send(MotionEvent.ACTION_MOVE, down, 0 to first, 1 to other)
			assertEquals("the second finger moves the sheet", held + 30f * DP, sheetY(scenario), 1.5f)
			first.y += 20f * DP
			send(MotionEvent.ACTION_MOVE, down, 0 to first, 1 to other)
			assertEquals("and the first no longer does", held + 30f * DP, sheetY(scenario), 1.5f)

			send(second(MotionEvent.ACTION_POINTER_UP), down, 0 to first, 1 to other)
			first.y += 20f * DP
			send(MotionEvent.ACTION_MOVE, down, 0 to first)
			assertEquals("once the second lifts, the first moves it again", held + 50f * DP, sheetY(scenario), 1.5f)
			send(MotionEvent.ACTION_UP, down, 0 to first)
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	fun theSheetThatTheListMovesSettlesAtTheSpeedOfTheLastFingerToLiftFromIt() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val list = listBounds(scenario)
			val down = SystemClock.uptimeMillis()
			val first = Point(list.exactCenterX(), list.top + 16f * DP)
			val other = Point(list.exactCenterX(), list.top + 64f * DP)
			send(MotionEvent.ACTION_DOWN, down, 0 to first)
			first.y += SLOP
			send(MotionEvent.ACTION_MOVE, down, 0 to first)
			send(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to first, 1 to other)
			// The list follows the second finger, so the first lifts moving up fast and moves nothing.
			first.y -= 30f * DP
			send(MotionEvent.ACTION_MOVE, down, 0 to first, 1 to other)
			send(MotionEvent.ACTION_POINTER_UP, down, 0 to first, 1 to other)
			drift(down, 40f, 60f, 1 to other)
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
		}
	}

	@Test
	fun aFingerThatLiftsFastAwayFromOpenWhileTheListScrollsBackLeavesTheSheetOpen() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 40f * DP)
			assertTrue("the list closes the sheet", sheetY(scenario) > 30f * DP)
			finger.moveBy(0f, -140f * DP)
			until(scenario, "the list opens the sheet again and scrolls") { sheetY(it) == 0f && items(it).computeVerticalScrollOffset() > 0 }
			// The list scrolls back toward its top and does not reach it, so the sheet stays open, where the list scrolls.
			finger.drift(150f, 24f)
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	fun aSecondFingerThatLiftsFastFromTheListFlingsTheSheetWhileTheFirstRestsOnTheScrim() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val list = listBounds(scenario)
			val sheet = bounds(scenario) { element(it, "Sheet") }
			val down = SystemClock.uptimeMillis()
			// The scrim above the open sheet takes the first finger, which no drag takes.
			val resting = Point(sheet.exactCenterX(), sheet.top - 40f * DP)
			val other = Point(list.exactCenterX(), list.top + 16f * DP)
			send(MotionEvent.ACTION_DOWN, down, 0 to resting)
			send(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to resting, 1 to other)
			other.y += SLOP
			send(MotionEvent.ACTION_MOVE, down, 0 to resting, 1 to other)
			// 24 dp at 400 dp a second: short of 56 dp, past 125 dp a second.
			var time = SystemClock.uptimeMillis()
			repeat(3) {
				other.y += 8f * DP
				time += 20
				inject(event(MotionEvent.ACTION_MOVE, down, time, 0 to resting, 1 to other))
			}
			inject(event(second(MotionEvent.ACTION_POINTER_UP), down, time + 20, 0 to resting, 1 to other))
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
			send(MotionEvent.ACTION_CANCEL, down, 0 to resting)
		}
	}

	@Test
	fun aListThatEndsItsNestedScrollBetweenEventsLetsTheSheetGoWithNoSpeedThoughAFingerJustLiftedFast() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val list = listBounds(scenario)
			val down = SystemClock.uptimeMillis()
			val first = Point(list.exactCenterX(), list.top + 16f * DP)
			val other = Point(list.exactCenterX(), list.top + 64f * DP)
			send(MotionEvent.ACTION_DOWN, down, 0 to first)
			first.y += SLOP
			send(MotionEvent.ACTION_MOVE, down, 0 to first)
			send(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to first, 1 to other)
			// The list follows the second finger, so the first lifts moving down fast and moves nothing.
			var time = SystemClock.uptimeMillis()
			repeat(3) {
				first.y += 10f * DP
				time += 16
				send(event(MotionEvent.ACTION_MOVE, down, time, 0 to first, 1 to other))
			}
			send(event(MotionEvent.ACTION_POINTER_UP, down, time + 16, 0 to first, 1 to other))
			assertTrue("the list holds the sheet away from open", sheetY(scenario) > 0f)
			// Content ends its nested scrolls between events as it leaves its window.
			scenario.onActivity { items(it).stopNestedScroll(ViewCompat.TYPE_TOUCH) }
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00", cancelled = true)
			send(MotionEvent.ACTION_CANCEL, down, 1 to other)
		}
	}

	@Test
	fun aSheetWhoseDragGoesWhileItsListMovesItSettlesAsALiftAtRestWould() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 60f * DP)
			assertTrue("the list closes the sheet", sheetY(scenario) > 50f * DP)
			onActivity(scenario) { click(it, "Lock") }
			texts(scenario) { texts -> texts.any { it.text == "Unlock" } }
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00", cancelled = true)

			until(scenario, "the sheet is open") { sheetY(it) == 0f }
			finger.moveBy(0f, 40f * DP)
			assertEquals("the list moves the sheet no more", 0f, sheetY(scenario))
			finger.rest()
			finger.lift()
			SystemClock.sleep(300)
			assertEquals("and its lift ends no drag", ends + 1, ends(scenario))
		}
	}

	@Test
	fun aFingerThatLiftsFromTheListWhileAnotherIsOnTheScrimSettlesTheSheetAtItsSpeed() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val list = listBounds(scenario)
			// The scrim takes the touch of a finger on it, so the list sees a touch of its own that ends as its finger lifts.
			val scrim = onActivity(scenario) { activity ->
				val area = Rect().also { (rows(activity).parent as View).getGlobalVisibleRect(it) }
				val sheet = Rect().also { element(activity, "Sheet").getGlobalVisibleRect(it) }
				Point(area.exactCenterX(), (area.top + sheet.top) / 2f)
			}
			val down = SystemClock.uptimeMillis()
			val finger = Point(list.exactCenterX(), list.top + 16f * DP)
			send(MotionEvent.ACTION_DOWN, down, 0 to finger)
			finger.y += SLOP
			send(MotionEvent.ACTION_MOVE, down, 0 to finger)
			send(second(MotionEvent.ACTION_POINTER_DOWN), down, 0 to finger, 1 to scrim)
			drift(down, 40f, 60f, 0 to finger, 1 to scrim)
			awaitEnded(scenario, ends + 1, "Sheet settled on 0 at 0.00")
			// Cancelled, the finger on the scrim does not click it.
			send(MotionEvent.ACTION_CANCEL, down, 1 to scrim)
		}
	}

	@Test
	fun theListShowsNoStretchAtItsTopWhereTheSheetTakesTheMove() {
		show { scenario ->
			open(scenario)
			val pulls = onActivity(scenario) { activity -> Pulls().also { items(activity).edgeEffectFactory = it } }
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 60f * DP)
			assertTrue("the sheet closes", sheetY(scenario) > 50f * DP)
			assertTrue("and the list does not stretch at its top", !pulls.pulled[RecyclerView.EdgeEffectFactory.DIRECTION_TOP])
			finger.rest()
			finger.lift()
		}
	}

	@Test
	fun aListThatFitsTakesTheTouchAndStretchesAtItsEndWhileTheSheetIsOpen() {
		show { scenario ->
			few(scenario)
			open(scenario)
			val ends = ends(scenario)
			val ended = line(scenario, "Ended ")
			val pulls = onActivity(scenario) { activity -> Pulls().also { items(activity).edgeEffectFactory = it } }
			val up = Finger(text(scenario, "Item 1"))
			up.moveBy(0f, -SLOP)
			up.moveBy(0f, -40f * DP)
			assertEquals("the list takes the touch", RecyclerView.SCROLL_STATE_DRAGGING, onActivity(scenario) { items(it).scrollState })
			assertTrue("and stretches at its end", pulls.pulled[RecyclerView.EdgeEffectFactory.DIRECTION_BOTTOM])
			assertEquals("where the open sheet does not take the move", 0f, sheetY(scenario))
			up.moveBy(120f * DP, 0f)
			assertEquals("and keeps the touch as the finger moves sideways", 0f, onActivity(scenario) { element(it, "Item 1").translationX })
			up.rest()
			up.lift()
			// A finger that comes down while the list's end is still stretched catches the stretch, and lets it go as it moves
			// down before the sheet moves.
			until(scenario, "the list's end is back from its stretch") { pulls.released }
			assertEquals("the app heard of no drag's end as the list's drag ended", ended, line(scenario, "Ended "))

			val down = Finger(text(scenario, "Item 1"))
			down.moveBy(0f, SLOP)
			val start = sheetY(scenario)
			down.moveBy(0f, 60f * DP)
			assertEquals("a move down closes the sheet", start + 60f * DP, sheetY(scenario), 1.5f)
			down.rest()
			val heard = line(scenario, "Ended ")
			assertEquals("the app heard of no drag's end before the finger on the sheet lifts, with the sheet ${sheetY(scenario)} px down", ended, heard)
			down.lift()
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.S)
	fun aFlingTowardTheStartOfAListThatFitsMovesTheOpenSheetWithWhatTheListDoesNotTake() = show { scenario ->
		// The list's end stretches from Android 12 on and only with animations on, and the stretch then takes the
		// finger's move back down, so only the list's fling reaches the sheet. Animations run slowed, so the sheet
		// settles back slowly from where the fling leaves it, and a frame draws it near there even where frames come
		// far apart.
		withAnimators(scenario, durationScale = SLOW) {
			few(scenario)
			open(scenario)
			val ends = ends(scenario)
			val deepest = onActivity(scenario, ::deepest)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(0f, -SLOP)
			finger.moveBy(0f, -40f * DP)
			// Android's velocity tracker forgets the moves before one that comes over 40 ms after them, so the finger lifts at
			// the speed of the moves after this pause alone: 9 dp each 16 ms, toward the list's start. The sheet then moves
			// less than halfway closed, past which it would settle closed.
			SystemClock.sleep(50)
			finger.fling(0f, 9f * DP, 3)
			awaitEnded(scenario, ends + 1, "Sheet settled on 1 at 1.00")
			assertTrue(
				"the list's fling moved the sheet further down than the finger moved, by ${deepest[0]} px at most",
				deepest[0] > 3 * 9f * DP,
			)
		}
	}

	@Test
	fun anItemSwipesSidewaysInTheSheetsList() {
		show { scenario ->
			open(scenario)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Item 1"))
			finger.moveBy(SLOP, 0f)
			finger.moveBy(100f * DP, 0f)
			assertEquals("the item moves with the finger", 100f * DP, onActivity(scenario) { element(it, "Item 1").translationX }, 0.5f)
			assertEquals("and the sheet stays open", 0f, sheetY(scenario))
			assertEquals("and the list in place", 0f, listScrolled(scenario))
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Item 1 settled on 0 at 0.00")
		}
	}

	@Test
	fun aPullDownAtTheRowsTopShowsTheHeaderWithTheRowsUnstretchedAndAPushUpHidesItBeforeTheyScroll() {
		show { scenario ->
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Row 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 48f * DP)
			assertEquals("the rows move down with the finger", 48f * DP, headerShown(scenario), 1.5f)
			SystemClock.sleep(400)
			val borders = borders(scenario)
			assertTrue("the rows show borders: $borders", borders.size >= 4)
			val gaps = borders.zipWithNext { above, below -> below - above }
			assertTrue("the rows are drawn 64 dp apart, unstretched: $gaps", gaps.all { abs(it - 64f * DP) <= 1.5f })

			finger.moveBy(0f, -60f * DP)
			assertEquals("a push up hides the header first", 0f, headerShown(scenario))
			assertEquals("and scrolls the rows with the rest", 12f * DP, onActivity(scenario) { rows(it).scrollY.toFloat() }, 1.5f)
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Header settled on 0 at 0.00")
		}
	}

	@Test
	fun theRowsStretchAtTheirTopOnceTheHeaderIsAllTheWayOutAndAtTheirEndOnceItIsHidden() {
		show { scenario ->
			// Android draws no stretch while animators are off, and before Android 12 none at all.
			animations(scenario, on = true)
			val ends = ends(scenario)
			val shown = HEADER * DP
			val pull = Finger(text(scenario, "Row 1"))
			pull.moveBy(0f, SLOP)
			pull.moveBy(0f, HEADER * DP + 120f * DP)
			assertEquals("the header is all the way out", shown, headerShown(scenario), 1.5f)
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
				SystemClock.sleep(400)
				val top = borders(scenario)
				assertTrue("the rows stretch at their top with the rest of the pull: $top", stretched(top))
			}
			pull.rest()
			pull.lift()
			awaitEnded(scenario, ends + 1, "Header settled on 1 at 1.00")

			scenario.onActivity { rows(it).run { scrollTo(0, getChildAt(0).height) } }
			val area = bounds(scenario, ::rows)
			val push = Finger(area.exactCenterX(), area.exactCenterY())
			push.moveBy(0f, -SLOP)
			push.moveBy(0f, -HEADER * DP - 120f * DP)
			assertEquals("a push up hides the header first", 0f, headerShown(scenario))
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
				SystemClock.sleep(400)
				val end = borders(scenario)
				assertTrue("the rows stretch at their end with the rest of the push: $end", stretched(end))
			}
			push.rest()
			push.lift()
			awaitEnded(scenario, ends + 2, "Header settled on 0 at 0.00")
		}
	}

	@Test
	fun aFastLiftUpFromRowsStretchedAtTheirTopHidesTheHeaderThoughTheStretchTakesTheirFling() {
		show { scenario ->
			// Android draws no stretch while animators are off. Before Android 12, with none at all, the rows' fling hides
			// the header instead.
			animations(scenario, on = true)
			val ends = ends(scenario)
			val finger = Finger(text(scenario, "Row 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, HEADER * DP + 120f * DP)
			finger.rest()
			// Far too short to pass the stretch, the rows' fling goes into it, so they neither fling nor tell the header.
			finger.fling(0f, -2f * DP, 3)
			awaitEnded(scenario, ends + 1, "Header settled on 0 at 0.00")
		}
	}

	@Test
	fun aFlingOfTheRowsThatReachesTheirTopPullsTheHeaderOutWithWhatIsLeft() {
		show { scenario ->
			val ends = ends(scenario)
			scenario.onActivity { rows(it).scrollTo(0, (200f * DP).roundToInt()) }

			// The finger moves less than the rows scrolled, so the rows' fling and not the finger takes them to their top.
			val area = bounds(scenario, ::rows)
			Finger(area.exactCenterX(), area.exactCenterY()).fling(0f, 24f * DP, 5)
			awaitEnded(scenario, ends + 1, "Header settled on 1 at 1.00")
			assertEquals("the rows are at their top", 0, onActivity(scenario) { rows(it).scrollY })
		}
	}

	@Test
	fun aSlowPushUpAcrossTouchSlopHidesTheHeaderAsFarAsTheFingerMovesPastIt() {
		show { scenario ->
			val ends = ends(scenario)
			val pull = Finger(text(scenario, "Row 1"))
			pull.moveBy(0f, SLOP)
			pull.moveBy(0f, 70f * DP)
			pull.rest()
			pull.lift()
			awaitEnded(scenario, ends + 1, "Header settled on 1 at 1.00")
			val shown = onActivity(scenario) { HEADER * it.resources.displayMetrics.density }
			assertEquals(shown, headerShown(scenario))

			// The line is no element's but the rows', so the rows' own touch handling has the touch from the start, and
			// sends nested pre-scrolls once the finger has moved past touch slop.
			val push = Finger(text(scenario, "Pull down to refresh"))
			val steps = 40
			repeat(steps) { push.moveBy(0f, -DP) }
			val past = steps * DP - onActivity(scenario) { ViewConfiguration.get(it).scaledTouchSlop }
			assertEquals("the header hides as far as the finger moved past touch slop", shown - past, headerShown(scenario), 2f * DP)
			push.rest()
			push.lift()
			awaitEnded(scenario, ends + 2, "Header settled on 1 at 1.00")
		}
	}

	@Test
	fun rowsThatFitLeaveTheTouchToTheHeadersDrag() {
		show { scenario ->
			few(scenario)
			val ends = ends(scenario)
			val refreshes = line(scenario, "Refreshes: ").removePrefix("Refreshes: ").toInt()
			val finger = Finger(text(scenario, "Row 1"))
			finger.moveBy(0f, SLOP)
			finger.moveBy(0f, 60f * DP)
			assertEquals("the header's drag moves the rows down with the finger", 60f * DP, headerShown(scenario), 1.5f)
			finger.rest()
			finger.lift()
			awaitEnded(scenario, ends + 1, "Header settled on 1 at 1.00")
			texts(scenario) { texts -> texts.any { it.text == "Refreshes: ${refreshes + 1}" } }
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Reset" } }
			val resets = line(scenario, "Resets: ").removePrefix("Resets: ").toInt()
			onActivity(scenario) { click(it, "Reset") }
			// The reset's commands come with the render that counts it. One that came after a drag started would end it.
			texts(scenario) { texts -> texts.any { it.text == "Resets: ${resets + 1}" } && texts.any { it.text == "Clicked: nothing" } && texts.any { it.text == "Row 1" } }
			until(scenario, "the sheet is closed") { sheetY(it) == closed(it) }
			check(scenario)
		}
	}

	private fun open(scenario: ActivityScenario<GpuiActivity>) {
		onActivity(scenario) { click(it, "Open") }
		until(scenario, "the sheet is open") { sheetY(it) == 0f }
		texts(scenario) { texts -> texts.any { it.text == "Note" } }
	}

	private fun restoringFontScale(test: () -> Unit) {
		val fontScale = shell("settings get system font_scale").trim()
		try {
			test()
		} finally {
			shell(if (fontScale == "null") "settings delete system font_scale" else "settings put system font_scale $fontScale")
			// The next test's activity would otherwise take the change as it starts.
			val restored = fontScale.toFloatOrNull() ?: 1f
			until("the font scale is back") {
				InstrumentationRegistry.getInstrumentation().targetContext.resources.configuration.fontScale == restored
			}
		}
	}

	private fun text(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun line(scenario: ActivityScenario<GpuiActivity>, prefix: String): String = texts(scenario) { true }.first { it.text.startsWith(prefix) }.text

	private fun ends(scenario: ActivityScenario<GpuiActivity>): Int = count(scenario, "Ended ")

	private fun releases(scenario: ActivityScenario<GpuiActivity>): Int = count(scenario, "Released ")

	private fun count(scenario: ActivityScenario<GpuiActivity>, prefix: String): Int =
		line(scenario, prefix).removePrefix(prefix).substringBefore(':').toInt()

	private fun awaitEnded(scenario: ActivityScenario<GpuiActivity>, count: Int, ended: String, cancelled: Boolean = false) {
		awaitLine(scenario, "Ended ", "Ended $count: $ended")
		if (ended.substringBefore(' ') !in RELEASED || " settled " !in ended) return
		val told = line(scenario, "Released ").substringAfter(": ")
		val released = ended.replace(" settled on ", " to ").replace(" settled at ", " at ") + if (cancelled) ", cancelled" else ""
		assertEquals("the value told where it settles as it was let go", released, told)
	}

	private fun awaitReleased(scenario: ActivityScenario<GpuiActivity>, count: Int, released: String) =
		awaitLine(scenario, "Released ", "Released $count: $released")

	private fun awaitLine(scenario: ActivityScenario<GpuiActivity>, prefix: String, awaited: String) {
		val shown = LinkedHashSet<String>()
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val line = texts(scenario) { true }.firstOrNull { it.text.startsWith(prefix) }?.text
			if (line == awaited) return
			line?.let(shown::add)
			check(SystemClock.uptimeMillis() < deadline) { "the app showed $shown where it should show \"$awaited\"" }
			SystemClock.sleep(16)
		}
	}

	private fun bounds(scenario: ActivityScenario<GpuiActivity>, find: (GpuiActivity) -> View): Rect =
		onActivity(scenario) { Rect().also { bounds -> find(it).getGlobalVisibleRect(bounds) } }

	private fun sheetY(scenario: ActivityScenario<GpuiActivity>): Float = onActivity(scenario, ::sheetY)

	private fun sheetY(activity: GpuiActivity): Float = element(activity, "Sheet").translationY

	private fun deepest(activity: GpuiActivity): FloatArray = FloatArray(1).also { deepest ->
		activity.window.decorView.viewTreeObserver.addOnPreDrawListener {
			deepest[0] = max(deepest[0], sheetY(activity))
			true
		}
	}

	private fun closed(activity: GpuiActivity): Float = CLOSED * activity.resources.displayMetrics.density

	private fun travel(scenario: ActivityScenario<GpuiActivity>): Float = onActivity(scenario, ::closed)

	private fun flingUp(activity: GpuiActivity, handle: Text) {
		val down = SystemClock.uptimeMillis()
		val at = Point(handle.bounds.exactCenterX(), handle.bounds.exactCenterY())
		activity.dispatchTouchEvent(event(MotionEvent.ACTION_DOWN, down, down, 0 to at))
		for (step in 1..4) {
			at.y -= if (step == 1) SLOP else 16f * DP
			activity.dispatchTouchEvent(event(MotionEvent.ACTION_MOVE, down, down + step * 16L, 0 to at))
		}
		activity.dispatchTouchEvent(event(MotionEvent.ACTION_UP, down, down + 5 * 16L, 0 to at))
	}

	private fun level(activity: GpuiActivity): View = element(activity, "Level")

	private fun volume(activity: GpuiActivity): View = element(activity, "Volume")

	private fun brightness(activity: GpuiActivity): View = element(activity, "Brightness")

	private fun zoom(activity: GpuiActivity): View = element(activity, "Zoom")

	private fun filled(fill: View): Float {
		val track = Rect().also { (fill.parent as View).getGlobalVisibleRect(it) }
		return track.left + track.width() * (fill.width + fill.translationX) / fill.width
	}

	private fun filledDown(fill: View): Float {
		val track = Rect().also { (fill.parent as View).getGlobalVisibleRect(it) }
		return track.top + track.height() * (fill.height + fill.translationY) / fill.height
	}

	private fun shrink(scenario: ActivityScenario<GpuiActivity>) {
		onActivity(scenario) { click(it, "Shrink") }
		until(scenario, "the screen is drawn at half its size") { activity ->
			generateSequence(element(activity, "Sheet")) { it.parent as? View }.any { it.scaleY == SHRUNK }
		}
	}

	private fun few(scenario: ActivityScenario<GpuiActivity>) {
		onActivity(scenario) { click(it, "Few") }
		texts(scenario) { texts -> texts.none { it.text == "Row 4" } }
		until(scenario, "the sheet's list has one item") { items(it).adapter?.itemCount == 1 }
	}

	private fun stopsItsFling(list: RecyclerView): BooleanArray = BooleanArray(1).also { stopped ->
		list.addOnScrollListener(object : RecyclerView.OnScrollListener() {
			override fun onScrollStateChanged(view: RecyclerView, state: Int) {
				if (state != RecyclerView.SCROLL_STATE_SETTLING || stopped[0]) return
				view.post {
					stopped[0] = view.scrollState == RecyclerView.SCROLL_STATE_SETTLING
					view.stopScroll()
				}
			}
		})
	}

	private fun flingEnd(list: RecyclerView): LongArray = LongArray(1).also { ended ->
		list.addOnScrollListener(object : RecyclerView.OnScrollListener() {
			var flung = false

			override fun onScrollStateChanged(view: RecyclerView, state: Int) {
				if (state == RecyclerView.SCROLL_STATE_SETTLING) flung = true
				if (state == RecyclerView.SCROLL_STATE_IDLE && flung && ended[0] == 0L) ended[0] = SystemClock.uptimeMillis()
			}
		})
	}

	private fun items(activity: GpuiActivity): RecyclerView = checkNotNull(first(activity.findViewById(android.R.id.content), RecyclerView::class.java))

	private fun listScrolled(scenario: ActivityScenario<GpuiActivity>): Float =
		onActivity(scenario) { items(it).computeVerticalScrollOffset().toFloat() }

	private fun listBounds(scenario: ActivityScenario<GpuiActivity>): Rect = bounds(scenario, ::items)

	// Android rejects injected mouse events, so dispatch directly to the window after main-thread idle.
	private fun wheel(scenario: ActivityScenario<GpuiActivity>, dp: Float) {
		onActivity(scenario) { activity ->
			val list = Rect().also { items(activity).getGlobalVisibleRect(it) }
			val step = ViewConfigurationCompat.getScaledVerticalScrollFactor(ViewConfiguration.get(activity), activity)
			val pointer = MotionEvent.PointerProperties().apply { toolType = MotionEvent.TOOL_TYPE_MOUSE }
			val coords = MotionEvent.PointerCoords().apply {
				x = list.exactCenterX()
				y = list.exactCenterY()
				setAxisValue(MotionEvent.AXIS_VSCROLL, ceil(abs(dp) * DP / step).withSign(dp))
			}
			val time = SystemClock.uptimeMillis()
			val event = MotionEvent.obtain(time, time, MotionEvent.ACTION_SCROLL, 1, arrayOf(pointer), arrayOf(coords), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_MOUSE, 0)
			activity.window.decorView.dispatchGenericMotionEvent(event)
			event.recycle()
		}
	}

	private fun rows(activity: GpuiActivity): NestedScrollView = checkNotNull(first(activity.findViewById(android.R.id.content), NestedScrollView::class.java))

	private fun headerShown(scenario: ActivityScenario<GpuiActivity>): Float = onActivity(scenario) { rows(it).translationY }

	private fun borders(scenario: ActivityScenario<GpuiActivity>): List<Float> {
		val (column, top, bottom) = onActivity(scenario) { activity ->
			val area = Rect().also { (rows(activity).parent as View).getGlobalVisibleRect(it) }
			Triple(area.right - (8f * DP).roundToInt(), area.top, area.bottom - (PEEK * DP).roundToInt())
		}
		val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
		val white = (top until bottom).map { 2 * Color.red(screen.getPixel(column, it)) >= ROW_GRAY + 255 }
		screen.recycle()
		val borders = ArrayList<Float>()
		var start = -1
		for ((index, isWhite) in white.withIndex()) {
			if (isWhite && start < 0) start = index
			if (!isWhite && start >= 0) {
				// A run of white that a gray row comes before and after is a border.
				if (start > 0 && index - start <= 2f * DP) borders += (top + start).toFloat()
				start = -1
			}
		}
		return borders
	}

	private fun stretched(borders: List<Float>): Boolean =
		borders.size >= 2 && borders.last() - borders.first() - (borders.size - 1) * 64f * DP > 2f

	private class Pulls : RecyclerView.EdgeEffectFactory() {
		val pulled = BooleanArray(4)
		private val effects = mutableListOf<EdgeEffect>()

		val released: Boolean get() = effects.all { it.isFinished }

		override fun createEdgeEffect(view: RecyclerView, direction: Int): EdgeEffect = object : EdgeEffect(view.context) {
			override fun onPull(deltaDistance: Float, displacement: Float) {
				if (deltaDistance != 0f) pulled[direction] = true
				super.onPull(deltaDistance, displacement)
			}

			override fun onPullDistance(deltaDistance: Float, displacement: Float): Float {
				if (deltaDistance != 0f) pulled[direction] = true
				return super.onPullDistance(deltaDistance, displacement)
			}
		}.also { effects.add(it) }
	}

	private fun until(scenario: ActivityScenario<GpuiActivity>, what: String, shows: (GpuiActivity) -> Boolean) =
		until(what) { onActivity(scenario, shows) }

	private fun until(what: String, shown: () -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!shown()) {
			check(SystemClock.uptimeMillis() < deadline) { "never shown: $what" }
			SystemClock.sleep(16)
		}
	}

	private class Point(var x: Float, var y: Float)

	private class Finger(x: Float, y: Float) {
		constructor(text: Text) : this(text.bounds.exactCenterX(), text.bounds.exactCenterY())

		private val at = Point(x, y)
		private val down = SystemClock.uptimeMillis()

		val x get() = at.x
		val y get() = at.y

		init {
			send(MotionEvent.ACTION_DOWN, down, 0 to at)
		}

		fun moveBy(dx: Float, dy: Float) {
			at.x += dx
			at.y += dy
			send(MotionEvent.ACTION_MOVE, down, 0 to at)
		}

		// Synthetic 16 ms timestamps preserve fling velocity even if delivery stalls on a slow device.
		fun fling(dx: Float, dy: Float, steps: Int) {
			var time = SystemClock.uptimeMillis()
			repeat(steps) {
				at.x += dx
				at.y += dy
				time += 16
				send(event(MotionEvent.ACTION_MOVE, down, time, 0 to at))
			}
			send(event(MotionEvent.ACTION_UP, down, time + 16, 0 to at))
		}

		fun drift(dpPerSecond: Float, dp: Float) = drift(down, dpPerSecond, dp, 0 to at)

		fun rest() {
			SystemClock.sleep(150)
			send(MotionEvent.ACTION_MOVE, down, 0 to at)
		}

		fun lift() = send(MotionEvent.ACTION_UP, down, 0 to at)

		fun cancel() = send(MotionEvent.ACTION_CANCEL, down, 0 to at)
	}

	private companion object {
		// The values whose releases the screen shows.
		val RELEASED = listOf("Sheet", "Note", "Level", "Volume", "Brightness", "Zoom")

		val SLOP = ViewConfiguration.get(InstrumentationRegistry.getInstrumentation().targetContext).scaledTouchSlop * 1.5f

		val DP = InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics.density

		const val CLOSED = 256f

		const val PEEK = 64f

		const val SHRUNK = 0.5f

		// Slow settle so slow emulator frames (100–300 ms apart) still observe near-peak overshoot.
		const val SLOW = 10

		const val HEADER = 96f

		const val ROW_GRAY = 0xdd

		const val PRESSED_OPACITY = 0.6f

		const val DRIFT_STEP = 25L

		fun <V : View> first(view: View, type: Class<V>): V? =
			if (type.isInstance(view)) type.cast(view)
			else (view as? ViewGroup)?.let { group -> (0 until group.childCount).firstNotNullOfOrNull { first(group.getChildAt(it), type) } }

		// 25 ms spacing avoids Android's 20 ms touch-resampling window.
		fun send(action: Int, downTime: Long, vararg fingers: Pair<Int, Point>) {
			SystemClock.sleep(25)
			send(event(action, downTime, SystemClock.uptimeMillis(), *fingers))
		}

		fun drift(downTime: Long, dpPerSecond: Float, dp: Float, vararg fingers: Pair<Int, Point>) {
			val step = dpPerSecond * DRIFT_STEP / 1000
			var time = SystemClock.uptimeMillis()
			fun next(action: Int) {
				time += DRIFT_STEP
				SystemClock.sleep(maxOf(0L, time - SystemClock.uptimeMillis()))
				send(event(action, downTime, time, *fingers))
			}
			repeat((dp / abs(step)).roundToInt()) {
				fingers[0].second.y += step * DP
				next(MotionEvent.ACTION_MOVE)
			}
			// The first finger is at index 0, so a lift of it while others are down is the bare pointer up.
			next(if (fingers.size == 1) MotionEvent.ACTION_UP else MotionEvent.ACTION_POINTER_UP)
		}

		fun send(event: MotionEvent) {
			inject(event)
			event.recycle()
		}

		fun event(action: Int, downTime: Long, eventTime: Long, vararg fingers: Pair<Int, Point>): MotionEvent {
			val properties = Array(fingers.size) { index ->
				MotionEvent.PointerProperties().also {
					it.id = fingers[index].first
					it.toolType = MotionEvent.TOOL_TYPE_FINGER
				}
			}
			val coords = Array(fingers.size) { index ->
				MotionEvent.PointerCoords().also {
					it.x = fingers[index].second.x
					it.y = fingers[index].second.y
					it.pressure = 1f
					it.size = 1f
				}
			}
			return MotionEvent.obtain(downTime, eventTime, action, fingers.size, properties, coords, 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0)
		}
	}
}
