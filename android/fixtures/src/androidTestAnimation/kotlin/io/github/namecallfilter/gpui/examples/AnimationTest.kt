package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.Choreographer
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class AnimationTest {
	@Test
	fun theSpinnerTurnsAsFarAsTheTimeBetweenTheFramesItIsDrawnIn() {
		spinning {
			val frames = record(3_000) { box(it, "Spinner").rotation }
			assertTrue("the spinner turns on frame after frame: $frames", changes(frames).size >= 20)
			assertTrue("the spinner turns as far as the time between the frames says: $frames", offBy(frames) <= LAG)
		}
	}

	@Test
	fun theSpinnerStandsStillWhileTheAppThreadIsBlockedAndThenIsDrawnWhereTheTimeSays() {
		spinning {
			val frames = record(2_500, during = { click(it, "Block") }) { box(it, "Spinner").rotation }
			val runs = runs(frames)
			val stall = runs.maxBy { it.last().time - it.first().time }
			assertTrue(
				"the spinner stands still while the app's thread is blocked: $frames",
				stall.last().time - stall.first().time >= 700_000_000,
			)
			assertTrue(
				"the spinner is drawn where the time says once the thread is free, not where it stood: $frames",
				offBy(frames.subList(frames.indexOf(stall.first()), frames.size)) <= LAG,
			)
		}
	}

	@Test
	fun aFadeEndsAndOnceTheSpinnerStopsTheScreenIsRenderedNoMore() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Stop" } }
			onActivity(scenario) { click(it, "Stop") }
			await("the spinner to go") { now { boxOrNull(it, "Spinner") == null } }
			withAnimators(scenario) {
				// The app hears the scale a few ms after the process's animators turn on, and times the fade with the scale it has.
				texts(scenario) { texts -> texts.any { it.text == "Duration scale: 1" } }
				val frames = record(1_800, during = { click(it, "Fade") }) { boxOrNull(it, "Fade box")?.alpha ?: -1f }
				val fading = frames.map { it.value }.dropWhile { it < 0f || it > 0.05f }
				assertTrue("the box fades in on frame after frame: $frames", fading.count { it > 0.05f && it < 0.95f } >= 5)
				assertTrue("the box only fades in: $frames", fading.zipWithNext().all { (earlier, later) -> later >= earlier })
				assertEquals("the box ends faded in: $frames", 1f, fading.last())
				val rendered = onActivity(scenario, ::renders)
				SystemClock.sleep(500)
				assertEquals("the screen is not rendered again once nothing on it moves", rendered, onActivity(scenario, ::renders))
			}
		}
	}

	@Test
	fun theAppHasTheDurationScaleOfAnimatorsThatTakeLongerThanTheirOwn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text.startsWith("Duration scale: ") } }
			withAnimators(scenario, durationScale = 5) {
				texts(scenario) { texts -> texts.any { it.text == "Duration scale: 5" } }
			}
		}
	}

	@Test
	fun whileAnimatorsAreOffTheSpinnerStandsStillAndTheScreenIsRenderedNoMoreUntilTheyAreOnAgain() {
		spinning { scenario ->
			animations(scenario, on = false)
			// A frame that was asked for before the app heard of the scale can still come.
			SystemClock.sleep(300)
			val rendered = onActivity(scenario, ::renders)
			val still = record(700) { box(it, "Spinner").rotation }
			assertEquals("the spinner stands still: $still", 1, changes(still).size)
			assertEquals("the screen is not rendered while animators are off", rendered, onActivity(scenario, ::renders))

			animations(scenario, on = true)
			val turning = record(1_000) { box(it, "Spinner").rotation }
			assertTrue("the spinner turns again once animators are on: $turning", changes(turning).size >= 10)
		}
	}

	// Pre-API 33 Android can deliver battery-saver broadcasts before WindowManager updates animators;
	// stop the spinner first so layout passes don't report the scale independently.
	@EmulatorOnly(Needs.HARDWARE)
	@Test
	fun batterySaverTurningAnimatorsOffAndOnReachesTheApp() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Stop" } }
			onActivity(scenario) { click(it, "Stop") }
			await("the spinner to go") { now { boxOrNull(it, "Spinner") == null } }
			withAnimators(scenario) {
				// Battery saver goes back first, as putting the scale back waits for animators, which it keeps off.
				val batterySaver = BatterySaver()
				try {
					texts(scenario) { texts -> texts.any { it.text == "Duration scale: 1" } }
					batterySaver.set(scenario, on = true)
					texts(scenario) { texts -> texts.any { it.text == "Duration scale: 0" } }
					batterySaver.set(scenario, on = false)
					texts(scenario) { texts -> texts.any { it.text == "Duration scale: 1" } }
				} finally {
					batterySaver.restore()
				}
			}
		}
	}

	@Test
	fun theScreenIsNotRenderedForFramesWhileTheActivityIsStopped() {
		spinning { scenario ->
			val stopped = whileStopped {
				// A frame that was asked for before the Activity stopped can still come.
				SystemClock.sleep(300)
				val rendered = onActivity(scenario, ::renders)
				SystemClock.sleep(700)
				assertEquals("the spinner is not rendered while the Activity is stopped", rendered, onActivity(scenario, ::renders))
				rendered
			}
			await("the spinner to be rendered again") { now(::renders) > stopped }
		}
	}

	private data class Frame(val time: Long, val value: Float)

	private fun spinning(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			withAnimators(scenario) {
				await("the Spin button") { now { elementOrNull(it, "Spin") != null } }
				now { click(it, "Spin") }
				await("the spinner") { now { boxOrNull(it, "Spinner") != null } }
				// While the Activity starts, the app's thread can take longer to render a frame.
				SystemClock.sleep(1_000)
				check(scenario)
			}
		}
	}

	private fun record(
		millis: Long,
		during: (GpuiActivity) -> Unit = {},
		read: (GpuiActivity) -> Float,
	): List<Frame> {
		val frames = ArrayList<Frame>()
		var recording = true
		now { activity ->
			Choreographer.getInstance().postFrameCallback(object : Choreographer.FrameCallback {
				override fun doFrame(time: Long) {
					if (!recording) return
					frames.add(Frame(time, read(activity)))
					Choreographer.getInstance().postFrameCallback(this)
				}
			})
			activity.window.decorView.post { during(activity) }
		}
		SystemClock.sleep(millis)
		return now {
			recording = false
			frames.toList()
		}
	}

	private fun changes(frames: List<Frame>): List<Frame> = frames.filterIndexed { index, frame -> index == 0 || frame.value != frames[index - 1].value }

	private fun runs(frames: List<Frame>): List<List<Frame>> = frames.fold(mutableListOf<MutableList<Frame>>()) { runs, frame ->
		if (runs.lastOrNull()?.last()?.value == frame.value) runs.last().add(frame) else runs.add(mutableListOf(frame))
		runs
	}

	private fun turned(earlier: Frame, later: Frame): Float = ((later.value - earlier.value) % 360f + 360f) % 360f

	private fun offBy(frames: List<Frame>): Long {
		val turned = frames.zipWithNext().sumOf { (earlier, later) -> turned(earlier, later).toDouble() }
		return abs(frames.last().time - frames.first().time - (turned / 360 * TURN).toLong())
	}

	private fun renders(activity: GpuiActivity): Int {
		val line = gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT)
			.firstOrNull { it.text?.startsWith("Renders: ") == true }?.text
		return checkNotNull(line) { "nothing says how many times the screen was rendered" }.removePrefix("Renders: ").toInt()
	}

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private fun View.text(): String? = createAccessibilityNodeInfo().text?.toString()

	private companion object {
		const val TURN = 2_000_000_000L

		const val LAG = 400_000_000L
	}
}
