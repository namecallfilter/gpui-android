package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.os.Build
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class LinearProgressIndicatorsTest {
	@Test
	fun eachDeterminateIndicatorStrokesItsProgressFromItsLeftAndItsTrackApartFromItToAStop() {
		ActivityScenario.launch(GpuiActivity::class.java).use {
			choose("Linear progress")
			val indicators = awaitIndicators().take(PROGRESSES.size)
			val track = indicators.first().at(WIDTH / 2, ROW)
			val progress = indicators.last().at(WIDTH / 2, ROW)
			assertNotEquals("the track and the progress are one color", track, progress)
			indicators.zip(PROGRESSES).forEach { (indicator, shown) ->
				val end = (shown * WIDTH).toInt()
				if (shown > 0) assertEquals("the progress of $shown", progress, indicator.at(end / 2, ROW))
				if (shown < 1) assertEquals("the track of $shown", track, indicator.at((end + WIDTH) / 2, ROW))
				if (shown > 0 && shown < 1) {
					// The progress's round cap reaches 2 dp past it, and the track's 2 dp before the track, 8 dp past it.
					assertEquals("the gap after $shown", Color.TRANSPARENT, indicator.at(end + 3, ROW))
				}
				assertEquals("the stop of $shown", progress, indicator.at(STOP, ROW))
			}
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	fun anIndicatorStrokesItsProgressFromItsRightInAnAppShownFromRightToLeft() = inArabic {
		ActivityScenario.launch(GpuiActivity::class.java).use {
			choose("Linear progress")
			val stop = WIDTH - 1 - STOP
			val (none, quarter, half, _, all) = awaitDrawn(PROGRESSES.size + 1, stop, ROW)
			val track = none.at(WIDTH / 2, ROW)
			val progress = all.at(WIDTH / 2, ROW)
			val points = arrayOf(stop to ROW, WIDTH / 4 to ROW, WIDTH * 5 / 8 to ROW, WIDTH * 7 / 8 to ROW)
			assertEquals("a quarter", listOf(progress, track, track, progress), quarter.at(*points))
			assertEquals("half", listOf(progress, track, progress, progress), half.at(*points))
		}
	}

	@Test
	fun theIndeterminateIndicatorMovesItsLinesAcrossItsTrack() = ActivityScenario.launch(GpuiActivity::class.java).use {
		withAnimators(it) {
			choose("Linear progress")
			val indicators = awaitIndicators()
			val track = indicators.first().at(WIDTH / 2, ROW)
			val progress = indicators[PROGRESSES.size - 1].at(WIDTH / 2, ROW)
			val shown = HashSet<Int>()
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (!shown.containsAll(listOf(track, progress))) {
				check(SystemClock.uptimeMillis() < deadline) {
					"the indicator shows only ${shown.map(Integer::toHexString)} at its middle"
				}
				shown.add(now { activity -> Drawn(canvases(activity).last()).at(WIDTH / 2, ROW) })
				SystemClock.sleep(50)
			}
		}
	}

	private fun awaitIndicators(): List<Drawn> =
		awaitDrawn(PROGRESSES.size + 1, STOP, ROW)

	private companion object {
		val PROGRESSES = listOf(0f, 0.25f, 0.5f, 0.75f, 1f)

		const val WIDTH = 240

		const val ROW = 1

		const val STOP = 237
	}
}
