package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.animation.AnimationUtils
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class TransitionTest {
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
	fun aTweenMovesAndRecolorsItsBoxOnFramesWhileTheAppThreadIsBlocked() {
		show(animations = true) { scenario, frames ->
			val (from, to) = ends(scenario)
			val woken = woken(scenario)
			val clicked = SystemClock.uptimeMillis()
			now { click(it, "Move and block") }
			texts(scenario) { texts -> texts.any { it.text == "Woken: ${woken + 1}" } }

			val blocked = now { frames.filter { it.woken == woken } }
			val between = blocked.filter { it.time > clicked + 200 && it.tweenedX.isBetween(from, to) }
			assertTrue("the box is drawn on its way while the app is blocked: $blocked", between.size >= 5)
			assertTrue(
				"the box gets ever closer to where it goes: $between",
				between.zipWithNext().all { (earlier, later) -> abs(to - later.tweenedX) <= abs(to - earlier.tweenedX) },
			)
			assertTrue("the box gets there while the app is blocked: $blocked", blocked.any { abs(it.tweenedX - to) < 0.5f })
			val (fromColor, toColor) = colors(from)
			assertTrue(
				"the box is drawn in colors between red and blue while the app is blocked: $between",
				between.any { it.tweenedColor.isColorBetween(fromColor, toColor) },
			)
		}
	}

	@Test
	fun aTweenRecolorsTheTextAndTheInputThatTakeTheirColorFromItsElement() {
		show(animations = true) { scenario, frames ->
			val (from, to) = colors(ends(scenario).first)
			val start = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.tintedColor == to && it.inputColor == to }

			val shown = now { frames.drop(start) }
			assertTrue("the text is drawn in colors between red and blue on its way: $shown", shown.any { it.tintedColor?.isColorBetween(from, to) == true })
			assertTrue("the input is in colors between red and blue on its way: $shown", shown.any { it.inputColor.isColorBetween(from, to) })
		}
	}

	@Test
	fun anIconsTweenRecolorsItFromTheColorItIsDrawnIn() {
		show(animations = true) { scenario, frames ->
			val (from, to) = colors(ends(scenario).first)
			val start = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.iconColor == to }

			val shown = now { frames.drop(start) }
			assertTrue("the icon is drawn in colors between red and blue on its way: $shown", shown.any { it.iconColor?.isColorBetween(from, to) == true })
		}
	}

	@Test
	fun aTweenMovesItsBoxAlongItsEasing() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val start = now { frames.size }
			val clicked = now {
				click(it, "Move")
				AnimationUtils.currentAnimationTimeMillis()
			}
			awaitFrame(frames) { abs(it.tweenedX - MOVED) < 0.5f }

			val shown = now { frames.drop(start) }
			val moving = shown.indexOfFirst { it.tweenedX > 0f }
			assertTrue("the box moves from where it was: $shown", moving >= 0)
			val began = if (moving > 0) shown[moving - 1].time else clicked
			val halfway = shown.filter { it.time - began in TWEEN * 2 / 5..TWEEN * 3 / 5 }
			assertTrue("frames are drawn around halfway: $shown", halfway.isNotEmpty())
			assertTrue(
				"the box is behind a steady pace around halfway: $halfway",
				halfway.all { it.tweenedX / MOVED < (it.time - began).toFloat() / TWEEN - 0.1f },
			)
		}
	}

	@Test
	fun aPressedBoxTurnsToHowItLooksPressedOnFramesWhileTheAppThreadIsBlocked() {
		show(animations = true) { scenario, frames ->
			val own = ownColor(says(scenario, "Recolored"))
			val pressed = pressedColor(says(scenario, "Repressed"))
			val woken = woken(scenario)
			val moved = !says(scenario, "Moved")
			val box = texts(scenario) { true }.first { it.text == "Pressed" }
			now { click(it, "Move and block") }
			// The app's thread is blocked a moment after the render that the click asks for is sent.
			awaitFrame(frames) { it.moved == moved }
			SystemClock.sleep(300)
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				texts(scenario) { texts -> texts.any { it.text == "Woken: ${woken + 1}" } }
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}

			val blocked = now { frames.filter { it.woken == woken && it.time > down } }
			assertTrue(
				"the box is drawn on its way to its pressed color while the app is blocked: $blocked",
				blocked.count { it.pressedColor.isColorBetween(own, pressed) } >= 5,
			)
			assertTrue(
				"the box is drawn growing while the app is blocked: $blocked",
				blocked.any { it.pressedScale > 1f && it.pressedScale < PRESSED_SCALE },
			)
			assertTrue(
				"the box gets to how it looks pressed while the app is blocked: $blocked",
				blocked.any { it.pressedColor == pressed && it.pressedScale == PRESSED_SCALE },
			)
		}
	}

	@Test
	fun aChangeToHowAHeldBoxLooksPressedMovesItFromHowItDidToHowItDoes() {
		show(animations = true) { scenario, frames ->
			val own = ownColor(says(scenario, "Recolored"))
			val repressed = says(scenario, "Repressed")
			val from = pressedColor(repressed)
			val to = pressedColor(!repressed)
			val box = texts(scenario) { true }.first { it.text == "Pressed" }
			now { click(it, "Repress in a while") }
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitFrame(frames) { it.repressed != repressed && it.pressedColor == to }
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}
			awaitFrame(frames) { it.pressedColor == own && it.pressedScale == 1f }

			val changed = now { frames.filter { it.time > down }.dropWhile { it.repressed == repressed } }
			val held = changed.take(changed.indexOfFirst { it.pressedColor == to } + 1)
			assertTrue("the box goes from its old pressed color to its new one: $held", held.all { it.pressedColor.isColorFrom(from, to) })
			assertTrue("the box is drawn on its way: $held", held.count { it.pressedColor.isColorBetween(from, to) } >= 5)
			assertTrue("the box stays as big as it is pressed: $held", held.all { it.pressedScale == PRESSED_SCALE })
		}
	}

	@Test
	fun aChangeToHowAGrowingBoxLooksPressedLeavesItGrowingOnItsTween() {
		show(animations = true) { scenario, frames ->
			val repressed = says(scenario, "Repressed")
			val box = texts(scenario) { true }.first { it.text == "Pressed" }
			now { click(it, "Repress in a while") }
			// The change is made about half a tween after the box is pressed.
			SystemClock.sleep(CHANGE_DELAY - TWEEN / 2)
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitFrame(frames) { it.repressed != repressed && it.pressedScale == PRESSED_SCALE }
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}

			val held = now { frames.filter { it.time >= down } }
			val started = held.first { it.pressedScale > 1f }.time
			val changed = held.first { it.repressed != repressed }.time - started
			val grown = held.first { it.pressedScale == PRESSED_SCALE }.time - started
			assertTrue("the change is made while the box grows: after $changed ms of $grown", changed in 1 until grown)
			assertTrue("the box grows for a tween: $grown ms", grown <= TWEEN + TWEEN / 4)
		}
	}

	@Test
	fun aChangeToAHeldBoxsOwnColorShowsOnceTheBoxIsLetGo() {
		show(animations = true) { scenario, frames ->
			val pressed = pressedColor(says(scenario, "Repressed"))
			val recolored = says(scenario, "Recolored")
			val to = ownColor(!recolored)
			val box = texts(scenario) { true }.first { it.text == "Pressed" }
			now { click(it, "Recolor in a while") }
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			val released: Long
			try {
				awaitFrame(frames) { it.recolored != recolored }
				// Long enough for a tween to the new color to be seen, if one were started.
				SystemClock.sleep(TWEEN)
			} finally {
				released = SystemClock.uptimeMillis()
				touch(box, MotionEvent.ACTION_UP, down)
			}
			awaitFrame(frames) { it.pressedColor == to && it.pressedScale == 1f }

			val changed = now { frames.filter { it.time > down }.dropWhile { it.recolored == recolored } }
			val held = changed.filter { it.time < released }
			assertTrue("the box keeps its pressed color while it is held: $held", held.all { it.pressedColor == pressed })
			val back = changed.filter { it.time > released }
			assertTrue("the box goes from its pressed color to its new own one: $back", back.all { it.pressedColor.isColorFrom(pressed, to) })
			assertTrue("the box is drawn on its way: $back", back.count { it.pressedColor.isColorBetween(pressed, to) } >= 5)
		}
	}

	@Test
	fun aChangeWhileTheBoxMovesStartsFromWhereTheBoxIs() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val start = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.tweenedX > MOVED * 0.2f }
			now { click(it, "Move") }
			awaitFrame(frames) { !it.moved && it.tweenedX == 0f }

			val shown = now { frames.drop(start) }
			val back = shown.drop(turn(shown))
			val turned = back.first().tweenedX
			assertTrue("the box is turned back before it gets where it was going: $shown", turned < MOVED - 0.5f)
			assertTrue("the box goes back from where it was turned: $back", back.all { it.tweenedX <= turned + 0.5f })
			assertTrue("the box is drawn on its way back: $back", back.count { it.tweenedX.isBetween(0f, turned) } >= 5)
		}
	}

	@Test
	fun aSpringTurnedBackOnItsWayKeepsGoingTheWayItWasGoingAtFirst() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val start = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.moved && it.sprungX > 1f }
			now { click(it, "Move") }
			awaitFrame(frames) { !it.moved }
			val turned = now { frames.drop(start).let { it[turn(it)].sprungX } }
			awaitFrame(frames) { it.sprungX < turned - 1f }

			val shown = now { frames.drop(start) }
			val turn = turn(shown)
			assertTrue("the box was on its way out when it was turned back: $shown", turned > shown[turn - 1].sprungX)
			assertTrue(
				"the box goes on past where it was turned back before it comes back: $shown",
				shown.drop(turn + 1).maxOf { it.sprungX } > turned + 0.1f,
			)
		}
	}

	@Test
	fun aSpringOvershootsWhereItMovesTheBoxButKeepsItsOpacityAtMostOne() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val start = now { frames.size }
			now { click(it, "Move") }
			// The spring has overshot and is on its way back.
			awaitFrame(frames) { it.sprungX < MOVED + 10 && frames.drop(start).any { frame -> frame.sprungX > MOVED + 20 } }

			val shown = now { frames.drop(start) }
			assertTrue("the opacity never goes above 1: $shown", shown.all { it.sprungAlpha <= 1f })
			val farthest = shown.maxBy { it.sprungX }
			assertEquals("the opacity stays at 1 where its spring overshoots: $shown", 1f, farthest.sprungAlpha)
		}
	}

	@Test
	fun withAnimationsTurnedOffEachChangeIsDrawnAtOnce() {
		show(animations = false) { scenario, frames ->
			val (from, to) = ends(scenario)
			val start = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { abs(it.tweenedX - to) < 0.5f }

			val shown = now { frames.drop(start) }
			assertTrue(
				"each frame draws the boxes where they were or where they go: $shown",
				shown.all { frame -> listOf(frame.tweenedX, frame.sprungX).all { abs(it - from) < 0.5f || abs(it - to) < 0.5f } },
			)
			val (fromColor, toColor) = colors(from)
			assertTrue("each frame draws the box red or blue: $shown", shown.all { it.tweenedColor == fromColor || it.tweenedColor == toColor })
		}
	}

	@Test
	fun aBackgroundTakenAwayOrGivenBackFadesInItsOwnColor() {
		show(animations = true) { scenario, frames ->
			val to = if (says(scenario, "Moved")) RED else Color.TRANSPARENT
			val start = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.fadedColor == to }

			val fading = now { frames.drop(start) }
			assertTrue("the box is drawn on its way: $fading", fading.count { Color.alpha(it.fadedColor) in 1..254 } >= 5)
			assertTrue(
				"the box stays red as it fades: $fading",
				fading.filter { Color.alpha(it.fadedColor) >= 64 }.all { frame -> CHANNELS.all { abs(frame.fadedColor.channel(it) - RED.channel(it)) <= 4 } },
			)
		}
	}

	@Test
	fun aBoxPressedWhileItsOwnColorMovesGoesBackToWhereThatColorWasGoing() {
		show(animations = true) { scenario, frames ->
			val recolored = says(scenario, "Recolored")
			val to = ownColor(!recolored)
			val pressed = pressedColor(says(scenario, "Repressed"))
			val box = texts(scenario) { true }.first { it.text == "Pressed" }
			now { click(it, "Recolor in a while") }
			awaitFrame(frames) { it.recolored != recolored }
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitFrame(frames) { it.pressedColor == pressed }
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}

			val pressedAt = now { frames.first { it.time > down }.pressedColor }
			assertTrue("the box is pressed on its way to its new color: $pressedAt", pressedAt != to)
			awaitFrame(frames) { it.pressedColor == to && it.pressedScale == 1f }
		}
	}

	@Test
	fun aChangeToALetGoBoxsOwnColorShows() {
		show(animations = true) { scenario, frames ->
			val recolored = says(scenario, "Recolored")
			val own = ownColor(recolored)
			val to = ownColor(!recolored)
			val pressed = pressedColor(says(scenario, "Repressed"))
			val box = texts(scenario) { true }.first { it.text == "Pressed" }
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitFrame(frames) { it.pressedColor == pressed }
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}
			awaitFrame(frames) { it.pressedColor == own && it.pressedScale == 1f }

			now { click(it, "Recolor in a while") }
			awaitFrame(frames) { it.recolored != recolored && it.pressedColor == to }
		}
	}

	@Test
	fun aGapAtTheEndOfAnEdgeTakesTheArcOfItsCornerButNotTheOtherEdge() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val gap = now { outlined(element(it, "Outlined").parent as View, element(it, "Bordered")).gapPoints }
			assertEquals("the gap leaves no ink in its edge or the corner's arc, and the other ink: $gap", listOf(GRAY, GRAY, BLUE, BLUE), gap)
		}
	}

	@Test
	fun aSpringMovesABordersWidthsAndItsGapOnTheirWayButNotBelow0() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val start = now { frames.size }
			now { click(it, "Move") }
			// The spring has overshot and is on its way back.
			awaitFrame(frames) { it.sprungX < MOVED + 10 && frames.drop(start).any { frame -> frame.sprungX > MOVED + 20 } }
			val back = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.sprungX > -10 && frames.drop(back).any { frame -> frame.sprungX < -20 } }

			val out = now { frames.subList(start, back).map { it.outlined } }
			val returned = now { frames.drop(back).map { it.outlined } }
			assertTrue("the outline is drawn narrowing: $out", out.any { it.borderWidth in 1 until BORDER })
			assertTrue("the outline draws nothing outside the box: $out", out.all { frame -> frame.outside.all { it == GRAY } })
			assertTrue("the gap is drawn sliding back: $returned", returned.any { it.gapEnd in GAP + 1 until GAP_START + GAP })
			assertTrue("the outline is drawn wider than it goes, where the spring overshoots: $returned", returned.any { it.borderWidth > BORDER })
			assertTrue("the gap never ends before its length from the edge's end: $returned", returned.all { it.gapEnd >= GAP - 1 })
		}
	}

	@Test
	fun aSpringFromRestMovesABordersWidthsAndItsGapFromWhereTheyAreDrawn() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val start = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.moved && it.sprungX == MOVED }
			val back = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { !it.moved && it.sprungX == 0f }

			val out = now { frames.subList(start, back).map { it.outlined } }
			val returned = now { frames.drop(back).map { it.outlined }.filter { it.borderWidth > 0 } }
			assertTrue("the outline is drawn narrowing: $out", out.any { it.borderWidth in 1 until BORDER })
			assertTrue("the outline is drawn no wider than it was: $out", out.all { it.borderWidth <= BORDER })
			assertTrue("the gap is drawn sliding back: $returned", returned.any { it.gapEnd in GAP + 1 until GAP_START + GAP })
			assertTrue(
				"the gap is drawn no further along than it was: $returned",
				returned.all { it.gapEnd in GAP - 1..GAP_START + GAP + 1 },
			)
		}
	}

	@Test
	fun aBorderThatTakesRoomPushesWhatIsInItInAsItsWidthsMove() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val start = now { frames.size }
			now { click(it, "Move") }
			// The spring that the border would move on has overshot and is on its way back.
			awaitFrame(frames) { it.sprungX < MOVED + 10 && frames.drop(start).any { frame -> frame.sprungX > MOVED + 20 } }
			val back = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.sprungX > -10 && frames.drop(back).any { frame -> frame.sprungX < -20 } }

			val taken = now { frames.subList(start, back).filter { it.moved }.map { it.outlined } }
			assertTrue("the border is drawn narrowing: $taken", taken.any { it.borderedWidth in 1 until BORDER })
			assertTrue("the white fills the box at once: $taken", taken.all { it.borderedInside == BORDERED })
			val given = now { frames.drop(back).filter { !it.moved }.map { it.outlined } }
			assertTrue("the border is drawn widening: $given", given.any { it.borderedWidth in 1 until BORDER })
			assertTrue("the white is laid out against the border as it is drawn: $given", given.all { it.borderedInset - it.borderedWidth <= 1 })
			assertTrue(
				"the white is laid out against the top border as it is drawn: $given",
				given.all { it.borderedTopInset - it.borderedTopWidth <= 1 },
			)
			assertTrue(
				"the white is pushed in past where the border goes, where the spring overshoots: $given",
				given.any { it.borderedInside < BORDERED - 2 * BORDER },
			)
			assertEquals("the border is given back: $given", BORDERED - 2 * BORDER, given.last().borderedInside)
		}
	}

	@Test
	fun aBorderThatKeepsTakingRoomPushesWhatIsInItInOnEachFrameAsItWidens() {
		show(animations = true) { scenario, frames ->
			settle(scenario, frames)
			val start = now { frames.size }
			now { click(it, "Move") }
			awaitFrame(frames) { it.sprungX < MOVED + 10 && frames.drop(start).any { frame -> frame.sprungX > MOVED + 20 } }

			val widened = now { frames.drop(start).filter { it.moved }.map { it.outlined } }
			assertTrue("the border is drawn widening: $widened", widened.any { it.framedWidth in BORDER + 1 until 2 * BORDER })
			assertTrue(
				"the white is laid out against the left edge as it is drawn: $widened",
				widened.all { it.framedInset - it.framedWidth <= 1 },
			)
			assertTrue(
				"the white is laid out against the top edge as it is drawn: $widened",
				widened.all { it.framedTopInset - it.framedTopWidth <= 1 },
			)
		}
	}

	@Test
	fun aBoxLooksPressedWhileItIsOnceTheViewIsAttachedAgain() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { it.size == TEXTS }
			animations(scenario, on = true)
			val pressed = pressedColor(says(scenario, "Repressed"))
			now { reattach(it) }
			val box = texts(scenario) { it.size == TEXTS }.first { it.text == "Pressed" }
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitShown(scenario, pressed, 20, 20) { element(it, "Pressed") }
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}
		}
	}

	@Test
	fun aBoxThatMovesWhenTheViewIsAttachedAgainIsDrawnWhereItWasGoing() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { it.size == TEXTS }
			animations(scenario, on = true)
			if (!says(scenario, "Moved")) now { click(it, "Move") }
			awaitTweenedX { abs(it - MOVED) < 0.5f }
			now { click(it, "Move") }
			awaitTweenedX { it > 0f && it < MOVED - 1f }
			now { reattach(it) }

			val box = texts(scenario) { it.size == TEXTS }.first { it.text == "Pressed" }
			val drawn = ArrayList<Float>()
			now { activity ->
				val tweened = element(activity, "Tweened")
				tweened.viewTreeObserver.addOnPreDrawListener {
					drawn.add(tweened.translationX)
					true
				}
			}
			val down = SystemClock.uptimeMillis()
			touch(box, MotionEvent.ACTION_DOWN, down)
			try {
				awaitShown(scenario, pressedColor(says(scenario, "Repressed")), 20, 20) { element(it, "Pressed") }
			} finally {
				touch(box, MotionEvent.ACTION_UP, down)
			}
			val shown = now { drawn.toList() }
			assertTrue("frames are drawn while the box is pressed: $shown", shown.isNotEmpty())
			assertTrue("the box is drawn where it was going in each frame: $shown", shown.all { it == 0f })
		}
	}

	private data class Shown(
		val time: Long,
		val tweenedX: Float,
		val tweenedColor: Int,
		val sprungX: Float,
		val sprungAlpha: Float,
		val pressedColor: Int,
		val pressedScale: Float,
		val fadedColor: Int,
		val moved: Boolean,
		val woken: Int,
		val recolored: Boolean,
		val repressed: Boolean,
		val tintedColor: Int?,
		val inputColor: Int,
		val iconColor: Int?,
		val outlined: Outlined,
	)

	private data class Outlined(
		val borderWidth: Int,
		val gapEnd: Int,
		val gapPoints: List<Int>,
		val outside: List<Int>,
		val borderedWidth: Int,
		val borderedInset: Int,
		val borderedTopWidth: Int,
		val borderedTopInset: Int,
		val borderedInside: Int,
		val framedWidth: Int,
		val framedInset: Int,
		val framedTopWidth: Int,
		val framedTopInset: Int,
	)

	private fun show(animations: Boolean, check: (ActivityScenario<GpuiActivity>, MutableList<Shown>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { it.size == TEXTS }
			animations(scenario, animations)
			val frames = ArrayList<Shown>()
			now { activity ->
				val tweened = element(activity, "Tweened")
				val sprung = element(activity, "Sprung")
				val pressed = element(activity, "Pressed")
				val faded = element(activity, "Faded")
				val tinted = textView(activity, "Tinted")
				val icon = described(activity, "Icon")
				val outlinedStage = element(activity, "Outlined").parent as View
				val borderedInside = element(activity, "Bordered")
				val content = activity.findViewById<View>(android.R.id.content)
				val input = find(content) { it is EditText } as EditText
				val moved = find(content) { it.text()?.startsWith("Moved: ") == true }!!
				val woken = find(content) { it.text()?.startsWith("Woken: ") == true }!!
				val recolored = find(content) { it.text()?.startsWith("Recolored: ") == true }!!
				val repressed = find(content) { it.text()?.startsWith("Repressed: ") == true }!!
				val density = tweened.resources.displayMetrics.density
				tweened.viewTreeObserver.addOnPreDrawListener {
					frames.add(
						Shown(
							time = AnimationUtils.currentAnimationTimeMillis(),
							tweenedX = tweened.translationX / density,
							tweenedColor = Drawn(tweened).at(20, 20),
							sprungX = sprung.translationX / density,
							sprungAlpha = sprung.alpha,
							pressedColor = Drawn(pressed).at(20, 20),
							pressedScale = pressed.scaleX,
							fadedColor = Drawn(faded).at(20, 20),
							moved = moved.text() == "Moved: yes",
							woken = woken.text()!!.removePrefix("Woken: ").toInt(),
							recolored = recolored.text() == "Recolored: yes",
							repressed = repressed.text() == "Repressed: yes",
							tintedColor = Drawn(tinted).opaque(),
							inputColor = input.currentTextColor,
							iconColor = Drawn(icon).opaque(),
							outlined = outlined(outlinedStage, borderedInside),
						),
					)
					true
				}
			}
			check(scenario, frames)
		}
	}

	private fun outlined(stage: View, inside: View): Outlined {
		val drawn = Drawn(stage)
		fun at(x: Int, y: Int) = drawn.at(INSET + x, INSET + y)
		return Outlined(
			borderWidth = (0 until 6).takeWhile { at(OUTLINED_WIDTH / 2, OUTLINED_HEIGHT - 1 - it) != GRAY }.size,
			gapEnd = (0 until OUTLINED_WIDTH - CORNER).lastOrNull { at(it, 0) == GRAY }?.plus(1) ?: 0,
			gapPoints = GAP_POINTS.map { (x, y) -> at(x, y) },
			outside = OUTSIDE.map { (x, y) -> at(x, y) },
			borderedWidth = (0 until 8).takeWhile { at(BORDERED_X + it, OUTLINED_HEIGHT / 2) == BLUE }.size,
			borderedInset = (0 until 8).takeWhile { at(BORDERED_X + it, OUTLINED_HEIGHT / 2) != WHITE }.size,
			borderedTopWidth = (0 until 8).takeWhile { at(BORDERED_X + BORDERED / 2, it) == BLUE }.size,
			borderedTopInset = (0 until 8).takeWhile { at(BORDERED_X + BORDERED / 2, it) != WHITE }.size,
			borderedInside = (inside.width / inside.resources.displayMetrics.density).roundToInt(),
			framedWidth = (0 until 12).takeWhile { at(FRAMED_X + it, OUTLINED_HEIGHT / 2) == BLUE }.size,
			framedInset = (0 until 12).takeWhile { at(FRAMED_X + it, OUTLINED_HEIGHT / 2) != WHITE }.size,
			framedTopWidth = (0 until 12).takeWhile { at(FRAMED_X + BORDERED / 2, it) == BLUE }.size,
			framedTopInset = (0 until 12).takeWhile { at(FRAMED_X + BORDERED / 2, it) != WHITE }.size,
		)
	}

	private fun ends(scenario: ActivityScenario<GpuiActivity>): Pair<Float, Float> {
		val moved = texts(scenario) { true }.any { it.text == "Moved: yes" }
		return if (moved) MOVED to 0f else 0f to MOVED
	}

	private fun settle(scenario: ActivityScenario<GpuiActivity>, frames: List<Shown>) {
		if (ends(scenario).first == 0f) return
		now { click(it, "Move") }
		awaitFrame(frames) { it.tweenedX == 0f && it.sprungX == 0f }
	}

	private fun turn(shown: List<Shown>): Int {
		val out = shown.indexOfFirst { it.moved }
		check(out >= 0) { "no frame showed the boxes moved: $shown" }
		val back = shown.drop(out).indexOfFirst { !it.moved }
		check(back >= 0) { "no frame showed the boxes sent back: $shown" }
		return out + back
	}

	private fun colors(from: Float): Pair<Int, Int> = if (from == 0f) RED to BLUE else BLUE to RED

	private fun ownColor(recolored: Boolean): Int = if (recolored) ORANGE else GREEN

	private fun pressedColor(repressed: Boolean): Int = if (repressed) PURPLE else BLUE

	private fun says(scenario: ActivityScenario<GpuiActivity>, name: String): Boolean =
		texts(scenario) { true }.any { it.text == "$name: yes" }

	private fun woken(scenario: ActivityScenario<GpuiActivity>): Int =
		texts(scenario) { true }.first { it.text.startsWith("Woken: ") }.text.removePrefix("Woken: ").toInt()

	private fun awaitTweenedX(accepts: (Float) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			val x = now { activity ->
				val tweened = element(activity, "Tweened")
				tweened.translationX / tweened.resources.displayMetrics.density
			}
			if (accepts(x)) return
			check(SystemClock.uptimeMillis() < deadline) { "the tweened box is drawn $x dp from where it is laid out" }
			SystemClock.sleep(16)
		}
	}

	private fun awaitFrame(frames: List<Shown>, shows: (Shown) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!now { frames.lastOrNull()?.let(shows) == true }) {
			check(SystemClock.uptimeMillis() < deadline) { "no frame showed it: ${now { frames.takeLast(5) }}" }
			SystemClock.sleep(16)
		}
	}

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private fun View.text(): String? = createAccessibilityNodeInfo().text?.toString()

	private fun Float.isBetween(a: Float, b: Float): Boolean = this > minOf(a, b) + 0.5f && this < maxOf(a, b) - 0.5f

	private fun Int.isBetween(a: Int, b: Int): Boolean = this > minOf(a, b) && this < maxOf(a, b)

	private fun Int.channel(shift: Int): Int = (this shr shift) and 0xff

	private fun Int.isColorBetween(a: Int, b: Int): Boolean = CHANNELS.all { channel(it).isBetween(a.channel(it), b.channel(it)) }

	private fun Int.isColorFrom(a: Int, b: Int): Boolean =
		CHANNELS.all { channel(it) in minOf(a.channel(it), b.channel(it))..maxOf(a.channel(it), b.channel(it)) }

	private fun shell(command: String): String {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		return ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(command)).use { it.readBytes().decodeToString() }
	}

	private companion object {
		const val TEXTS = 17

		const val MOVED = 160f

		const val INSET = 8
		const val OUTLINED_WIDTH = 120
		const val OUTLINED_HEIGHT = 40

		const val BORDERED_X = OUTLINED_WIDTH + 16
		const val BORDERED = 40

		const val FRAMED_X = BORDERED_X + BORDERED + 16

		const val CORNER = 8
		const val BORDER = 4

		const val GAP = 40
		const val GAP_START = 60

		val GAP_POINTS = listOf(20 to 1, 1 to 6, 1 to CORNER, GAP + 4 to 1)

		val OUTSIDE = listOf(-1 to OUTLINED_HEIGHT / 2, OUTLINED_WIDTH / 2 to -1)

		const val TWEEN = 1000L

		const val CHANGE_DELAY = 2000L

		const val PRESSED_SCALE = 1.25f

		val CHANNELS = listOf(16, 8, 0)

		val GRAY = 0xffdddddd.toInt()
		val WHITE = 0xffffffff.toInt()
		val RED = 0xffc03030.toInt()
		val BLUE = 0xff3b6ea5.toInt()
		val GREEN = 0xff30a050.toInt()
		val ORANGE = 0xffe08020.toInt()
		val PURPLE = 0xff8040c0.toInt()
	}
}
