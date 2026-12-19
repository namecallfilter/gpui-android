package io.github.namecallfilter.gpui.examples

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.MotionEvent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class QueueTest {
	@Test
	fun aTapServesTheGuestItsButtonNamedWhenTheFingerLifted() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val first = twoWaiting(scenario)
			val serve = texts(scenario) { it.size == 4 }[1]
			scenario.onActivity { activity ->
				click(activity, serve.text)
				// The app answers with the batch that names the next guest while this thread sleeps;
				// dispatching the tap before returning lets that queued batch arrive while the tap's
				// PerformClick is still settling, so the batch waits until the click runs.
				SystemClock.sleep(100)
				val down = SystemClock.uptimeMillis()
				for (action in intArrayOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
					val event = motion(serve, action, down)
					activity.dispatchTouchEvent(event)
					event.recycle()
				}
				// A view posts the click its touch ends in, so this click is made after it.
				Handler(Looper.getMainLooper()).post { click(activity, "Add a guest") }
			}

			val shown = texts(scenario) { it.last().text == "Guest ${first + 2}" }
			assertEquals(
				listOf("Add a guest", "Serve Guest ${first + 1}", "Guest ${first + 1}", "Guest ${first + 2}"),
				shown.map(Text::text),
			)
		}
	}

	@Test
	fun aTouchThatIsDownWhileTheViewsAroundItChangeStillClicks() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val first = twoWaiting(scenario)
			val (add, serve) = texts(scenario) { it.size == 4 }
			tap(serve)
			texts(scenario) { it.size == 3 }

			val down = SystemClock.uptimeMillis()
			touch(add, MotionEvent.ACTION_DOWN, down)
			// "Serve" goes with the last guest, and it is beside "Add a guest".
			scenario.onActivity { click(it, "Serve Guest ${first + 1}") }
			texts(scenario) { it.size == 1 }
			touch(add, MotionEvent.ACTION_UP, down)

			texts(scenario) {
				it.map(Text::text) == listOf("Add a guest", "Serve Guest ${first + 2}", "Guest ${first + 2}")
			}
		}
	}

	private fun twoWaiting(scenario: ActivityScenario<GpuiActivity>): Int {
		while (true) {
			val shown = texts(scenario) { it.isNotEmpty() }
			if (shown.size == 1) break
			tap(shown[1])
			texts(scenario) { it.size < shown.size }
		}
		val add = texts(scenario) { it.size == 1 }[0]
		tap(add)
		texts(scenario) { it.size == 3 }
		tap(add)
		return texts(scenario) { it.size == 4 }[2].text.removePrefix("Guest ").toInt()
	}
}
