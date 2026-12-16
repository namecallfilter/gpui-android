package io.github.namecallfilter.gpui.examples

import android.animation.ValueAnimator
import android.graphics.Rect
import android.os.Build
import android.os.Looper
import android.os.SystemClock
import android.util.Printer
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.animation.AnimationUtils
import androidx.annotation.RequiresApi
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleCallback
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ValuesTest {
	private lateinit var scale: String

	private lateinit var batterySaver: BatterySaver

	@Before
	fun rememberAnimations() {
		scale = shell("settings get global animator_duration_scale").trim()
		batterySaver = BatterySaver()
	}

	@After
	fun restoreAnimations() {
		batterySaver.restore()
		shell(if (scale == "null") "settings delete global animator_duration_scale" else "settings put global animator_duration_scale $scale")
	}

	@Test
	fun aSlideMovesThePanelOnFramesWhileTheAppThreadIsBlockedAndTheAppHearsItCompleted() {
		show { scenario ->
			animations(scenario, on = true)
			val slides = slides(scenario)
			onActivity(scenario) { click(it, "Slide in") }
			// The app renders the slide only once the host has applied the batch before it, such as the one that turning
			// animations on sends, so the app thread is blocked once the slide is on its way.
			await("the panel is on its way in") { panel, _ -> panel.visibility == View.VISIBLE && panel.translationX < panel.width }
			val clicked = SystemClock.uptimeMillis()
			// The app sleeps for two seconds, which the slide takes too.
			now { click(it, "Block") }
			val width = now { element(it, "Panel").width.toFloat() }
			val shown = ArrayList<Float>()
			val across = ArrayList<Float>()
			while (SystemClock.uptimeMillis() < clicked + 1_000) {
				SystemClock.sleep(200)
				now {
					shown += element(it, "Panel").translationX
					across += barAcross(it)
				}
			}
			assertTrue("the app thread is blocked, so the app hears of no end", now { elementOrNull(it, "Slides: $slides") != null })
			assertTrue("the panel is drawn on its way in: $shown of $width", shown.all { it > 0f && it < width })
			assertTrue("the panel gets ever further in: $shown", shown.zipWithNext().all { (earlier, later) -> later < earlier })
			// Frames on a busy emulator can be further apart than the readings.
			assertTrue("the bar is laid out on its way across: $across", across.all { it > 0f && it < 1f })
			assertTrue("the bar grows: $across", across.zipWithNext().all { (earlier, later) -> later >= earlier } && across.last() > across.first())

			texts(scenario) { texts -> texts.any { it.text == "Slides: ${slides + 1}, completed at 1.00" } }
			await("the panel is in") { panel, scrim -> panel.translationX == 0f && scrim.alpha == 0.5f }
			assertEquals("the bar is all the way across", 1f, onActivity(scenario, ::barAcross), 0.005f)
		}
	}

	@Test
	fun aSetStopsASlideWhereThePanelIsAndTheAppHearsItWasInterrupted() {
		show { scenario ->
			animations(scenario, on = true)
			val slides = slides(scenario)
			onActivity(scenario) { click(it, "Slide in") }
			await("the panel is on its way in") { panel, _ ->
				panel.visibility == View.VISIBLE && panel.translationX < panel.width * 0.75f
			}
			now { click(it, "Half") }

			val prefix = "Slides: ${slides + 1}, interrupted at "
			val line = texts(scenario) { texts -> texts.any { it.text.startsWith(prefix) } }.first { it.text.startsWith(prefix) }.text
			val at = line.removePrefix(prefix).toFloat()
			assertTrue("the slide stopped on its way in: $line", at > 0.2f && at < 1f)
			await("the set has the panel half in") { panel, _ -> abs(panel.translationX - panel.width * 0.5f) < 0.5f }
		}
	}

	@Test
	fun withAnimationsTurnedOffASlideCompletesAtOnce() {
		show { scenario ->
			animations(scenario, on = false)
			val slides = slides(scenario)
			onActivity(scenario) { click(it, "Slide in") }
			texts(scenario) { texts -> texts.any { it.text == "Slides: ${slides + 1}, completed at 1.00" } }
			await("the panel is in") { panel, scrim -> panel.translationX == 0f && scrim.alpha == 0.5f }
		}
	}

	// Android forwards NaN duration scale to animators (making them instant); verify host matches.
	@EmulatorOnly(Needs.DEVICE_SETTINGS)
	@Test
	fun atADurationScaleOfNaNASlideCompletesAtOnce() {
		show { scenario ->
			// From animators off, their turning on is the process hearing of NaN.
			animations(scenario, on = false)
			shell("settings put global animator_duration_scale NaN")
			awaitAnimators(scenario, on = true)
			val slides = slides(scenario)
			now { click(it, "Slide in") }
			until("the app hears that the slide completed") {
				line(it.findViewById(android.R.id.content), "Slides: ") == "Slides: ${slides + 1}, completed at 1.00"
			}
			await("the panel is in") { panel, scrim -> panel.translationX == 0f && scrim.alpha == 0.5f }
		}
	}

	@Test
	fun aHostThatGoesWhileThePanelSlidesBringsItInAndTheAppHearsItCompleted() = show { scenario ->
		// Slowed, the slide still runs as the old host goes, which brings it in then.
		withAnimators(scenario, durationScale = SLOW.toInt()) {
			val slides = slides(scenario)
			onActivity(scenario) { click(it, "Slide in") }
			await("the panel is on its way in") { panel, _ ->
				panel.visibility == View.VISIBLE && panel.translationX > panel.width * 0.25f
			}
			// No read here waits for the main thread to be idle, which would wait out the slide, as the bar that follows the
			// value is laid out on each of its frames. The new host's frames are read as they are drawn.
			val old = now { it }
			val drawn = ArrayList<Float>()
			val watch = ActivityLifecycleCallback { activity, stage ->
				if (stage == Stage.RESUMED && activity !== old) {
					activity.window.decorView.viewTreeObserver.addOnPreDrawListener {
						elementOrNull(activity as GpuiActivity, "Panel")?.takeIf { it.visibility == View.VISIBLE }?.let {
							drawn += it.translationX
						}
						true
					}
				}
			}
			ActivityLifecycleMonitorRegistry.getInstance().addLifecycleCallback(watch)
			try {
				scenario.recreate()
				until("the new host draws the panel") { drawn.isNotEmpty() }
				assertEquals("the new host draws the panel in from its first frame", listOf(0f), now { drawn.distinct() })
				texts(scenario) { texts -> texts.any { it.text == "Slides: ${slides + 1}, completed at 1.00" } }
			} finally {
				ActivityLifecycleMonitorRegistry.getInstance().removeLifecycleCallback(watch)
			}
		}
	}

	@Test
	fun theScrimThatDarkensFromAQuarterInIsAThirdOfTheWayToItsDarkestWithThePanelHalfIn() {
		// Not `show`, which waits on the spinner's turn, drawn through stops as the scrim is, so that a host that draws
		// between stops wrong fails here and not in that wait.
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			onActivity(scenario) { click(it, "Half") }
			// The host draws every prop that follows the value in the pass that shows the panel.
			until("the panel is shown") { element(it, "Panel").visibility == View.VISIBLE }
			// Half is a third of the way from a quarter in, where the scrim starts to darken, to all the way in.
			assertEquals("the scrim is a third of the way to its darkest", 0.5f / 3, onActivity(scenario) { element(it, "Scrim").alpha }, 0.01f)
		}
	}

	@Test
	fun aSetMovesEachPropThatFollowsTheValueWithNoRender() {
		show { scenario ->
			val renders = renders(scenario)
			assertEquals("the bar is laid out with no width while the panel is out", 0f, onActivity(scenario, ::barAcross), 0f)
			assertEquals(
				"the text and the first icon are red and the second icon blue while the panel is out",
				listOf(RED, RED, BLUE),
				onActivity(scenario, ::tints),
			)
			onActivity(scenario) { click(it, "Half") }
			await("the panel is half in") { panel, _ ->
				panel.visibility == View.VISIBLE && abs(panel.translationX - panel.width * 0.5f) < 0.5f
			}
			until("the bar is half across the stage") { abs(barAcross(it) - 0.5f) < 0.01f }

			val drawn = onActivity(scenario) { listOf(Drawn(element(it, "Panel")).at(100, 100)) + tints(it) }
			assertTrue(
				"the panel, the text and the icons are drawn halfway between red and blue, not ${drawn.map { it?.let(Integer::toHexString) }}",
				drawn.all { color -> color != null && CHANNELS.all { abs(color.channel(it) - (RED.channel(it) + BLUE.channel(it)) / 2) <= 1 } },
			)
			assertEquals("the app rendered nothing for the set", renders, renders(scenario))
		}
	}

	@Test
	fun anActivityMadeAgainAtTheSameSizeCostsTheAppNoRender() {
		show { scenario ->
			// While animations are off, the hidden spinner stands at a whole turn, where a new host starts it too, so the new
			// host tells the app no number it has not heard.
			animations(scenario, on = false)
			texts(scenario) { texts -> texts.any { it.text == "Turned: 1.00" } }
			// Each count is read once the screen shows the render for a click, which the app makes only after any render
			// for the host events before it. While "Right" presses the box, "Further" and "Nearer" change only their label.
			onActivity(scenario) { click(it, "Further") }
			texts(scenario) { texts -> texts.any { it.text == "Nearer" } }
			val renders = renders(scenario)
			scenario.recreate()
			texts(scenario) { texts -> texts.any { it.text == "Nearer" } }
			onActivity(scenario) { click(it, "Nearer") }
			texts(scenario) { texts -> texts.any { it.text == "Further" } }
			assertEquals("the app rendered for the click and not for the new host", renders + 1, renders(scenario))
		}
	}

	@Test
	fun aPanelThatItsValueHidesTakesNoBackAndIsHiddenFromAccessibilityServices() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val panel = element(activity, "Panel")
				assertEquals("the panel is hidden while it is out", View.INVISIBLE, panel.visibility)
				assertFalse("accessibility services are not shown the panel", panel.createAccessibilityNodeInfo().isVisibleToUser)
				click(activity, "Open")
			}
			await("the panel is in, over a scrim at a half") { panel, scrim ->
				panel.visibility == View.VISIBLE && panel.translationX == 0f && scrim.alpha == 0.5f
			}
			assertTrue(
				"accessibility services are shown the panel",
				onActivity(scenario) { element(it, "Panel").createAccessibilityNodeInfo().isVisibleToUser },
			)

			// Back is sent through Android, which hands it to the app's back callbacks.
			InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
			await("back closed the panel") { panel, scrim -> panel.visibility == View.INVISIBLE && scrim.alpha == 0f }
			assertEquals("back went to the panel, not to the Activity", Lifecycle.State.RESUMED, scenario.state)
		}
	}

	@Test
	fun aSpinnerTurnsWhileTheAppThreadIsBlocked() {
		// The spinner turns on every frame, so the test reads the activity [now].
		show { scenario ->
			animations(scenario, on = true)
			now { click(it, "Spin") }
			val turned = now(::turned)
			until("the app told of a turn") { turned(it) != turned }

			now { click(it, "Block") }
			// The app takes the click, and then sleeps for two seconds.
			SystemClock.sleep(300)
			val before = now { element(it, "Spinner").rotation }
			val blocked = now(::turned)
			SystemClock.sleep(300)
			assertEquals("the app thread is blocked, so the app is told of no turn", blocked, now(::turned))
			assertNotEquals("the spinner turns on", before, now { element(it, "Spinner").rotation })
			until("the app told of a turn once it is not blocked") { turned(it) != blocked }
		}
	}

	@Test
	fun aHiddenSpinnerAndAValueThatStandsStillAskForNoFrames() {
		show { scenario ->
			animations(scenario, on = true)
			// The line reads the hidden spinner's value, so the app observes a value that stands still.
			val still = messages(scenario)
			onActivity(scenario) { click(it, "Spin") }
			texts(scenario) { texts -> texts.any { it.text == "Stop" } }
			val spinning = messages(scenario)
			assertTrue("the main thread handled $still messages in a second with the spinner hidden", still < 10)
			assertTrue("the main thread handled only $spinning messages in a second with the spinner turning", spinning > 30)
		}
	}

	@Test
	fun aSpinnerStandsStillWhileTheActivityIsStoppedAndGoesOnFromThereOnceItStartsAgain() {
		show { scenario ->
			animations(scenario, on = true)
			onActivity(scenario) { click(it, "Spin") }
			until("the spinner turns") { elementOrNull(it, "Stop") != null }
			// Were the loop's time to pass while the activity is stopped, the spinner would go on from as far further round as
			// the activity was stopped for. The two stops are half a turn apart, so that this is more than the frames since it
			// stood turn it for at least one of them.
			for (stop in listOf(1_250L, 1_750L)) {
				val first = whileStopped {
					val standing = onActivity(scenario) { element(it, "Spinner").rotation }
					SystemClock.sleep(stop)
					assertEquals("the spinner stands still", standing, onActivity(scenario) { element(it, "Spinner").rotation })
					onActivity(scenario) { firstTurn(it, standing) }
				}
				awaitGoesOnFromWhereItStood(first)
			}
		}
	}

	@Test
	fun aSpinnerStandsStillWhileItIsHiddenAndGoesOnFromThereOnceItIsShown() {
		show { scenario ->
			animations(scenario, on = true)
			onActivity(scenario) { click(it, "Spin") }
			until("the spinner turns") { elementOrNull(it, "Stop") != null }
			// As with a stopped activity, the two waits are half a turn apart.
			for (hidden in listOf(1_250L, 1_750L)) {
				now { click(it, "Stop") }
				texts(scenario) { texts -> texts.any { it.text == "Spin" } }
				val stood = onActivity(scenario) { element(it, "Spinner").rotation }
				SystemClock.sleep(hidden)
				awaitGoesOnFromWhereItStood(onActivity(scenario) { activity -> firstTurn(activity, stood).also { click(activity, "Spin") } })
			}
		}
	}

	@Test
	fun aNewHostStartsTheHiddenSpinnerAtNoTurnWhateverTheAppLastHeard() {
		show { scenario ->
			animations(scenario, on = false)
			awaitStandsAtAWholeTurn(scenario)
			animations(scenario, on = true)
			scenario.recreate()
			texts(scenario) { texts -> texts.any { it.text == "Turned: 0.00" } }
			assertEquals("the spinner stands at no turn", 0f, onActivity(scenario) { element(it, "Spinner").rotation }, 0f)
		}
	}

	// Repeats 5x because pre-API 33 processes can observe the setting before WindowManager updates animators.
	@Test
	fun aSpinnerStandsAtAWholeTurnWhileAnimationsAreOffAndTurnsWhileTheyAreOn() {
		show { scenario ->
			// The host that the test reads starts the spinner's value while animations are off, so it is made anew once the
			// process has heard that they are.
			animations(scenario, on = false)
			scenario.recreate()
			texts(scenario) { texts -> texts.any { it.text == "Spin" } }
			onActivity(scenario) { click(it, "Spin") }
			texts(scenario) { texts -> texts.any { it.text == "Stop" } }
			repeat(5) {
				awaitStandsAtAWholeTurn(scenario)
				animations(scenario, on = true)
				awaitTurns()
				animations(scenario, on = false)
			}
			awaitStandsAtAWholeTurn(scenario)
		}
	}

	// Starts spinner while battery saver is on so idle waits don't hang on an active frame loop.
	@EmulatorOnly(Needs.HARDWARE)
	@Test
	fun aSpinnerStandsAtAWholeTurnInBatterySaverAndTurnsAgainOnceItIsOff() {
		show { scenario ->
			animations(scenario, on = true)
			batterySaver.set(scenario, on = true)
			onActivity(scenario) { click(it, "Spin") }
			texts(scenario) { texts -> texts.any { it.text == "Stop" } }
			awaitStandsAtAWholeTurn(scenario)

			batterySaver.set(scenario, on = false)
			awaitTurns()
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun aSpinnerTurnsAsManyTimesAsSlowlyAsTheDurationScaleSays() {
		show { scenario ->
			animations(scenario, on = true)
			onActivity(scenario) { click(it, "Spin") }
			texts(scenario) { texts -> texts.any { it.text == "Stop" } }
			scale(scenario, SLOW)
			val start = SystemClock.uptimeMillis()
			val from = onActivity(scenario) { element(it, "Spinner").rotation }
			SystemClock.sleep(500)
			val to = onActivity(scenario) { element(it, "Spinner").rotation }
			val took = SystemClock.uptimeMillis() - start
			// A turn a second, ten times as slowly, is 36 degrees a second. The spinner is read as the last frame showed
			// it, which an emulator that stalls can leave half a second behind.
			val turned = (to - from + 360) % 360
			assertTrue("the spinner turned $turned degrees in $took ms", turned > 0 && turned < (took + 500) * 0.036f)
		}
	}

	@Test
	fun aHeldButtonSqueezesTheBoxAndLetsItOutWhileTheAppThreadIsBlocked() {
		show { scenario ->
			val left = texts(scenario) { true }.first { it.text == "Left" }
			val resting = now(::apart)
			val clicked = SystemClock.uptimeMillis()
			onActivity(scenario) { click(it, "Block") }
			// The app takes the click, and then sleeps.
			SystemClock.sleep(300)
			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			awaitSqueezed(0.5f, "Left is held")
			assertEquals("the box is laid out further from the buttons", resting + PUSH, now(::apart), 1f)
			assertEquals("Right is faded", 0.5f, onActivity(scenario) { element(it, "Right").alpha }, 0.01f)
			touch(left, MotionEvent.ACTION_UP, down)
			awaitSqueezed(1f, "Left is lifted")
			assertEquals("the box is laid out where it was", resting, now(::apart), 1f)
			assertTrue("the press ended while the app thread was blocked", SystemClock.uptimeMillis() - clicked < 2_000)
		}
	}

	@Test
	fun aLetGoBoxComesToRestOnFramesAndNotWithAJump() {
		show { scenario ->
			animations(scenario, on = true)
			val left = texts(scenario) { true }.first { it.text == "Left" }
			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			awaitSqueezed(0.5f, "Left is held")
			val drawn = now(::squeezes)
			touch(left, MotionEvent.ACTION_UP, down)
			awaitSqueezed(1f, "Left is lifted")
			// The last tenth of the way out takes the spring about 0.2 s.
			val scales = now { drawn.toList() }
			assertTrue("the box is drawn on the last of its way out, at $scales", scales.any { it > 0.95f && it < 0.995f })
		}
	}

	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun aButtonLetGoWhileTheBoxMovesInHasItGoOnInAtTheSpeedItHad() {
		show { scenario ->
			animations(scenario, on = true)
			scale(scenario, SLOW)
			val left = texts(scenario) { true }.first { it.text == "Left" }
			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			// The press's spring has the box a little under halfway in and still going fast, ten times as slowly as it
			// would at a scale of 1. Let go, the box goes on in for about half a second before the other spring turns it.
			SystemClock.sleep(500)
			touch(left, MotionEvent.ACTION_UP, down)
			val lifted = now { element(it, "Squeezed").scaleX }
			SystemClock.sleep(150)
			val after = now { element(it, "Squeezed").scaleX }
			assertTrue("the box went from $lifted of its width to $after", after < lifted)
		}
	}

	@Test
	fun theBoxStaysSqueezedWhileEitherButtonIsHeld() {
		show { scenario ->
			val texts = texts(scenario) { true }
			val left = 0 to texts.first { it.text == "Left" }
			val right = 1 to texts.first { it.text == "Right" }
			val down = SystemClock.uptimeMillis()
			fingers(MotionEvent.ACTION_DOWN, down, left)
			fingers(second(MotionEvent.ACTION_POINTER_DOWN), down, left, right)
			awaitSqueezed(0.5f, "both are held")
			fingers(MotionEvent.ACTION_POINTER_UP, down, left, right)
			// The box would be most of the way back out by now if Left's lift let it go.
			SystemClock.sleep(300)
			assertEquals("Right is still held", 0.5f, onActivity(scenario) { element(it, "Squeezed").scaleX }, 0.01f)
			fingers(MotionEvent.ACTION_UP, down, right)
			awaitSqueezed(1f, "neither is held")
		}
	}

	@Test
	fun aButtonThatStopsPressingOrGoesWhileItIsHeldLetsTheBoxOut() {
		show { scenario ->
			for ((stop, undo) in listOf("Unhook" to "Hook", "Hide" to "Show")) {
				val right = texts(scenario) { texts -> texts.any { it.text == "Right" } }.first { it.text == "Right" }
				val down = SystemClock.uptimeMillis()
				touch(right, MotionEvent.ACTION_DOWN, down)
				awaitSqueezed(0.5f, "Right is held")
				onActivity(scenario) { click(it, stop) }
				awaitSqueezed(1f, "Right is held after \"$stop\"")
				touch(right, MotionEvent.ACTION_CANCEL, down)
				onActivity(scenario) { click(it, undo) }
			}
		}
	}

	@Test
	fun aButtonHeldInItsBoxBesideItThatGoesLetsTheBoxOut() {
		show { scenario ->
			// The row passes a touch beside Right, in the box Right takes touches in, on to Right, so Right is not the
			// row's touch target, and taking Right away cancels no touch on it.
			val beside = onActivity(scenario) {
				val right = Rect().also { bounds -> element(it, "Right").getGlobalVisibleRect(bounds) }
				val x = right.left - Math.round(4 * it.resources.displayMetrics.density)
				val y = right.centerY()
				Text("", Rect(x, y, x, y))
			}
			val down = SystemClock.uptimeMillis()
			touch(beside, MotionEvent.ACTION_DOWN, down)
			awaitSqueezed(0.5f, "Right is held beside it")
			onActivity(scenario) { click(it, "Hide") }
			awaitSqueezed(1f, "Right is held beside it after \"Hide\"")
			touch(beside, MotionEvent.ACTION_CANCEL, down)
			onActivity(scenario) { click(it, "Show") }
		}
	}

	@Test
	fun aHeldButtonThatStopsAndStartsPressingMovesTheBoxAndKeepsItsOtherProps() {
		show { scenario ->
			animations(scenario, on = false)
			val right = texts(scenario) { true }.first { it.text == "Right" }
			val resting = now(::apart)
			val down = SystemClock.uptimeMillis()
			touch(right, MotionEvent.ACTION_DOWN, down)
			awaitSqueezed(0.5f, "Right is held")
			// The box goes back out at once, while the props that round Right's corners, and the box's own margin, are yet
			// to be read.
			onActivity(scenario) { click(it, "Unhook") }
			awaitSqueezed(1f, "Right is held after \"Unhook\"")
			until("the box is laid out where its own margin puts it") { abs(apart(it) - (resting + PUSH / 2)) < 1f }
			awaitShown(scenario, WHITE, 1, 1) { element(it, "Right") }
			awaitShown(scenario, RED, 1, 1) { element(it, "Squeezed") }
			onActivity(scenario) { click(it, "Hook") }
			awaitSqueezed(0.5f, "Right is held after \"Hook\"")
			until("the box is laid out where the pressed value puts it") { abs(apart(it) - (resting + PUSH)) < 1f }
			touch(right, MotionEvent.ACTION_CANCEL, down)
			awaitSqueezed(1f, "Right is let go")
		}
	}

	@Test
	fun aButtonAndABoxThatTheValueNoLongerMovesKeepTheirOwnPropsAsTheValueMoves() {
		show { scenario ->
			val left = texts(scenario) { true }.first { it.text == "Left" }
			val resting = now(::apart)
			onActivity(scenario) { click(it, "Unhook") }
			until("the box is laid out where its own margin puts it") { abs(apart(it) - (resting + PUSH / 2)) < 1f }
			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			awaitSqueezed(0.5f, "Left is held after \"Unhook\"")
			assertEquals("the box is laid out where its own margin puts it", resting + PUSH / 2, now(::apart), 1f)
			assertEquals("Right is drawn at its own opacity", 1f, onActivity(scenario) { element(it, "Right").alpha }, 0f)
			touch(left, MotionEvent.ACTION_UP, down)
			awaitSqueezed(1f, "Left is lifted")
		}
	}

	@Test
	fun aMarginBoundWhileItsTransitionRunsFollowsTheValueAndNotTheTransition() {
		show { scenario ->
			animations(scenario, on = true)
			val resting = now(::apart)
			onActivity(scenario) { click(it, "Unhook") }
			val left = texts(scenario) { texts -> texts.any { it.text == "Hook" } }.first { it.text == "Left" }
			// "Further" moves the box by the margin's transition, of two seconds, and "Hook" binds the margin while it runs,
			// with no wait for the main thread to be idle, which the box laid out on each frame keeps a slow device from being.
			// Were the transition to run on, it would take the box to 0, where the value holds it at rest, or on to its own
			// margin, so the value is held to put the box where neither does.
			now { click(it, "Further") }
			until("the box moves further") { elementOrNull(it, "Nearer") != null }
			now { click(it, "Hook") }
			until("the margin is hooked") { elementOrNull(it, "Unhook") != null }
			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			SystemClock.sleep(2_500)
			val held = now(::apart)
			touch(left, MotionEvent.ACTION_UP, down)
			assertEquals("the box is laid out where the pressed value puts it", resting + PUSH, held, 1f)
		}
	}

	@Test
	fun aBarThatGrowsWithThePressNoLongerGrowsWithThePanel() {
		show { scenario ->
			onActivity(scenario) { click(it, "Follow press") }
			texts(scenario) { texts -> texts.any { it.text == "Follow panel" } }
			onActivity(scenario) { click(it, "Open") }
			await("the panel is in") { panel, _ -> panel.visibility == View.VISIBLE && panel.translationX == 0f }
			// The bar would be laid out across the stage by now if the panel's value still moved it.
			SystemClock.sleep(300)
			assertEquals("the bar is laid out with no width while nothing is pressed", 0f, now(::barAcross), 0f)
			val left = texts(scenario) { true }.first { it.text == "Left" }
			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			until("the bar is across the stage while Left is held") { abs(barAcross(it) - 1f) < 0.01f }
			touch(left, MotionEvent.ACTION_UP, down)
		}
	}

	@Test
	fun withAnimationsOffAHeldButtonSqueezesTheBoxAtOnceAndTheAppIsTold() {
		show { scenario ->
			animations(scenario, on = false)
			val left = texts(scenario) { true }.first { it.text == "Left" }
			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			awaitSqueezed(0.5f, "Left is held")
			texts(scenario) { texts -> texts.any { it.text == "Pressed: 1.00" } }
			touch(left, MotionEvent.ACTION_UP, down)
			awaitSqueezed(1f, "Left is lifted")
			texts(scenario) { texts -> texts.any { it.text == "Pressed: 0.00" } }
		}
	}

	@Test
	fun aHostThatAttachesWhileAButtonIsHeldHasTheBoxOut() {
		show { scenario ->
			animations(scenario, on = true)
			val left = texts(scenario) { true }.first { it.text == "Left" }
			val down = SystemClock.uptimeMillis()
			touch(left, MotionEvent.ACTION_DOWN, down)
			awaitSqueezed(0.5f, "Left is held")
			texts(scenario) { texts -> texts.any { it.text == "Pressed: 1.00" } }
			// The activity loses focus as it goes, which lifts Left, and the app is told of the box on its way out until
			// the host detaches.
			scenario.recreate()
			awaitSqueezed(1f, "nothing is held on the new host")
			texts(scenario) { texts -> texts.any { it.text == "Pressed: 0.00" } }
			touch(left, MotionEvent.ACTION_CANCEL, down)
		}
	}

	// Keeps animations off during ActivityScenario launch/close so idle waits don't hang on the spinner.
	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			reset(scenario)
			awaitTold(scenario)
			try {
				check(scenario)
			} finally {
				animations(scenario, on = false)
			}
		}
	}

	private fun reset(scenario: ActivityScenario<GpuiActivity>) {
		val texts = texts(scenario) { texts -> texts.any { it.text == "Close" } }
		onActivity(scenario) {
			click(it, "Close")
			for (other in listOf("Stop", "Hook", "Nearer", "Show", "Follow panel")) {
				if (texts.any { text -> text.text == other }) click(it, other)
			}
		}
		texts(scenario) { texts ->
			listOf("Unhook", "Further", "Hide", "Follow press").all { shown -> texts.any { it.text == shown } }
		}
		await("the panel is out") { panel, scrim -> panel.visibility == View.INVISIBLE && scrim.alpha == 0f }
		texts(scenario) { texts -> texts.any { it.text == "Spin" } }
	}

	private fun awaitTold(scenario: ActivityScenario<GpuiActivity>) {
		val standsAt = onActivity(scenario) { element(it, "Spinner").rotation / 360f }
		texts(scenario) { texts ->
			texts.any { it.text.startsWith("Turned: ") && abs(it.text.removePrefix("Turned: ").toFloat() - standsAt) < 0.006f }
		}
	}

	private fun awaitStandsAtAWholeTurn(scenario: ActivityScenario<GpuiActivity>) {
		texts(scenario) { texts -> texts.any { it.text == "Turned: 1.00" } }
		assertEquals("the spinner stands at a whole turn", 360f, onActivity(scenario) { element(it, "Spinner").rotation }, 0f)
		SystemClock.sleep(300)
		assertEquals("the spinner stands still", 360f, onActivity(scenario) { element(it, "Spinner").rotation }, 0f)
	}

	@RequiresApi(Build.VERSION_CODES.TIRAMISU)
	private fun scale(scenario: ActivityScenario<GpuiActivity>, scale: Float) {
		shell("settings put global animator_duration_scale $scale")
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (ValueAnimator.getDurationScale() != scale) {
			check(SystemClock.uptimeMillis() < deadline) { "the scale is still ${ValueAnimator.getDurationScale()}" }
			SystemClock.sleep(16)
		}
	}

	private fun awaitTurns() = until("the spinner turns") { turned(it) != "Turned: 1.00" }

	private fun slidesLine(scenario: ActivityScenario<GpuiActivity>): String =
		texts(scenario) { true }.first { it.text.startsWith("Slides: ") }.text

	private fun slides(scenario: ActivityScenario<GpuiActivity>): Int =
		slidesLine(scenario).removePrefix("Slides: ").substringBefore(',').toInt()

	private fun turned(activity: GpuiActivity): String = checkNotNull(line(activity.findViewById(android.R.id.content), "Turned: "))

	private fun line(view: View, start: String): String? = when (view) {
		is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { line(view.getChildAt(it), start) }
		else -> view.createAccessibilityNodeInfo().text?.toString()?.takeIf { it.startsWith(start) }
	}

	private fun messages(scenario: ActivityScenario<GpuiActivity>): Int {
		SystemClock.sleep(500)
		var messages = 0
		// The looper prints a line as it starts each message and another as it finishes it.
		val count = Printer { if (it.startsWith(">>>>> Dispatching")) messages++ }
		onActivity(scenario) { Looper.myLooper()!!.setMessageLogging(count) }
		SystemClock.sleep(1000)
		return onActivity(scenario) {
			Looper.myLooper()!!.setMessageLogging(null)
			messages
		}
	}

	private fun await(what: String, shows: (panel: View, scrim: View) -> Boolean) =
		until(what) { shows(element(it, "Panel"), element(it, "Scrim")) }

	private fun awaitSqueezed(scale: Float, what: String) =
		until("the box is at $scale of its width as $what") { activity ->
			elementOrNull(activity, "Squeezed")?.let { abs(it.scaleX - scale) < 0.01f } ?: false
		}

	private fun until(what: String, shows: (GpuiActivity) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!now(shows)) {
			check(SystemClock.uptimeMillis() < deadline) { "never shown: $what" }
			SystemClock.sleep(16)
		}
	}

	private fun barAcross(activity: GpuiActivity): Float {
		val bar = element(activity, "Bar")
		return bar.width.toFloat() / (bar.parent as View).width
	}

	private fun apart(activity: GpuiActivity): Float {
		val box = element(activity, "Squeezed")
		val row = box.parent as ViewGroup
		val beside = row.getChildAt(row.indexOfChild(box) - 1)
		return (box.left - beside.right) / activity.resources.displayMetrics.density
	}

	private fun tints(activity: GpuiActivity): List<Int?> =
		listOf(Drawn(textView(activity, "Tinted")).opaque()) +
			listOf("Bluing", "Reddening").map { Drawn(neighbor(activity, it, 1)).at(TINT / 2, TINT / 2) }

	private class Turn {
		var went = Float.NaN

		var frames = Float.NaN
	}

	private fun firstTurn(activity: GpuiActivity, from: Float): Turn = Turn().also { turn ->
		var since = AnimationUtils.currentAnimationTimeMillis()
		activity.window.decorView.viewTreeObserver.addOnPreDrawListener {
			// In a frame, the clock is at the frame's time, which the loop runs to.
			val now = AnimationUtils.currentAnimationTimeMillis()
			val rotation = element(activity, "Spinner").rotation
			if (turn.went.isNaN() && rotation == from) {
				since = now
			} else if (turn.went.isNaN()) {
				turn.went = (rotation - from + 360f) % 360f
				turn.frames = 360f * (now - since) / TURN
			}
			true
		}
	}

	private fun awaitGoesOnFromWhereItStood(turn: Turn) {
		until("the spinner turns again") { !turn.went.isNaN() }
		assertTrue("the spinner went on ${turn.went} degrees round where its frames turn it ${turn.frames}", turn.went <= turn.frames + 1f)
	}

	private fun squeezes(activity: GpuiActivity): List<Float> = ArrayList<Float>().also { scales ->
		activity.window.decorView.viewTreeObserver.addOnPreDrawListener {
			scales += element(activity, "Squeezed").scaleX
			true
		}
	}

	private fun renders(scenario: ActivityScenario<GpuiActivity>): Int =
		texts(scenario) { true }.first { it.text.startsWith("Renders: ") }.text.removePrefix("Renders: ").toInt()

	private fun Int.channel(shift: Int): Int = (this shr shift) and 0xff

	private companion object {
		val CHANNELS = listOf(16, 8, 0)

		val RED = 0xffc03030.toInt()
		val BLUE = 0xff3b6ea5.toInt()
		val WHITE = 0xffffffff.toInt()

		const val SLOW = 10f

		const val TURN = 1_000f

		const val PUSH = 16f

		const val TINT = 32
	}
}
