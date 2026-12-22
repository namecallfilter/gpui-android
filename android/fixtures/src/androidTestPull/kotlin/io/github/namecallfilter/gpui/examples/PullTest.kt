package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class PullTest {
	@Test
	fun aListThatItsPullMovesStaysUnderTheFinger() = staysUnderTheFinger("Moved")

	@Test
	fun aListThatItsPullLaysOutLowerStaysUnderTheFinger() = staysUnderTheFinger("Laid out")

	private fun staysUnderTheFinger(kind: String) = pulled(kind) { list ->
		list.down()
		for (dp in listOf(16f, 32f, 48f, 64f, 80f, DISTANCE, 72f, 40f, 88f)) {
			list.moveTo(dp)
			list.awaitAt("under the finger", dp)
		}
		list.moveTo(DISTANCE * LIMIT)
		list.awaitAt("at its lowest", DISTANCE + FARTHER)
		list.moveTo(DISTANCE * LIMIT + 60f)
		list.awaitAt("still at its lowest", DISTANCE + FARTHER)
		list.moveTo(60f)
		list.awaitAt("under the finger again", 60f)
		list.up()
		list.awaitAt("back up", 0f)
		assertEquals(0, list.refreshes())
	}

	@Test
	fun aPullPastItsDistanceRefreshesTheListAndShowsItUntilTheAppIsDone() = pulled("Moved") { list ->
		list.down()
		list.moveTo(DISTANCE + 40f)
		assertEquals("a finger that holds the list refreshes nothing", 0f, list.shown())
		list.up()
		await("the list to show that it refreshes") { list.shown() == 1f }
		list.awaitAt("as low as it refreshes from", DISTANCE)
		assertEquals(1, list.refreshes())
		assertEquals(1f, list.shown())

		list.click("Done")
		await("the list to show that it is done") { list.shown() == 0f }
		list.awaitAt("back up", 0f)
	}

	@Test
	fun aFingerThatPullsAListThatSettlesPullsItOnFromWhereItIs() = pulled("Moved") { list ->
		list.down()
		list.moveTo(40f)
		list.awaitAt("under the finger", 40f)
		list.up()
		list.down()
		list.moveTo(10f)
		val caught = list.at()
		assertTrue("the finger alone would have the list 10 dp down, and it is $caught dp down", caught > 25f)
		list.moveTo(20f)
		list.awaitAt("10 dp lower", caught + 10f)
		list.up()
		list.awaitAt("back up", 0f)
	}

	private fun pulled(kind: String, test: (Pulled) -> Unit) = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		await("the list") { onActivity(scenario) { given(it) && (elementOrNull(it, "Moved") ?: elementOrNull(it, "Laid out")) != null } }
		val list = Pulled(scenario)
		if (onActivity(scenario) { elementOrNull(it, kind) } == null) {
			list.click(if (kind == "Moved") "Laid out" else "Moved")
			await("the list to be $kind") { onActivity(scenario) { elementOrNull(it, kind) } != null }
		}
		try {
			test(list)
		} finally {
			// The app keeps its window from one test to the next.
			list.up()
			list.click("Done")
		}
	}

	// The app's list, where the finger pulls it by a distance in dp past touch slop.
	private class Pulled(private val scenario: ActivityScenario<GpuiActivity>) {
		private val density = onActivity(scenario) { it.resources.displayMetrics.density }
		private val slop = onActivity(scenario) { ViewConfiguration.get(it).scaledTouchSlop }
		private val refreshed = total()
		private val x: Float
		private val y: Float
		private var downAt = 0L
		private var finger = 0f

		init {
			await("the list's rows") { onActivity(scenario) { rows(it).childCount > 0 && !rows(it).isLayoutRequested } }
			awaitAt("at rest", 0f)
			val (x, y) = onActivity(scenario) { rows(it).width / 2f to top(rows(it)) + 200 * density }
			this.x = x
			this.y = y
		}

		fun down() {
			downAt = SystemClock.uptimeMillis()
			finger = y
			touch(MotionEvent.ACTION_DOWN)
		}

		fun moveTo(dp: Float) {
			val from = finger
			val to = y + slop + dp * density
			for (step in 1..STEPS) {
				finger = from + (to - from) * step / STEPS
				touch(MotionEvent.ACTION_MOVE)
			}
			// Android has a finger that moves a little ahead of where it is, and would fling a list let go of at speed.
			SystemClock.sleep(50)
			for (px in listOf(1f, 0f)) {
				finger = to + px
				touch(MotionEvent.ACTION_MOVE)
			}
		}

		fun up() {
			if (downAt != 0L) touch(MotionEvent.ACTION_UP)
			downAt = 0L
		}

		private fun touch(action: Int) {
			val event = MotionEvent.obtain(downAt, SystemClock.uptimeMillis(), action, x, finger, 0)
			event.source = InputDevice.SOURCE_TOUCHSCREEN
			inject(event)
			event.recycle()
		}

		fun click(label: String) {
			scenario.onActivity { click(it, label) }
		}

		// How far down the list is, in dp.
		fun at(): Float = onActivity(scenario) { (top(rows(it)) - top(element(it, REFRESHING))) / density }

		private fun top(view: View): Int = IntArray(2).also(view::getLocationOnScreen)[1]

		fun awaitAt(what: String, dp: Float) {
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (abs(at() - dp) > 1.5f) {
				check(SystemClock.uptimeMillis() < deadline) { "the list is ${at()} dp down, not $what, $dp dp down" }
				SystemClock.sleep(16)
			}
		}

		// How much of what shows that the list refreshes is shown.
		fun shown(): Float = onActivity(scenario) { element(it, REFRESHING).alpha }

		fun refreshes(): Int = total() - refreshed

		private fun total(): Int = onActivity(scenario) { activity ->
			generateSequence(0) { it + 1 }.take(100).first { textNodeOrNull(activity, "Refreshed $it") != null }
		}


		private fun rows(activity: GpuiActivity): RecyclerView = checkNotNull(find(activity.findViewById(android.R.id.content))) { "the app has no list" }

		private fun find(view: View): RecyclerView? = view as? RecyclerView
			?: (view as? ViewGroup)?.let { group -> (0 until group.childCount).firstNotNullOfOrNull { find(group.getChildAt(it)) } }
	}

	private companion object {
		// The pull fixture's DISTANCE, LIMIT, FARTHER and REFRESHING.
		const val DISTANCE = 96f
		const val LIMIT = 2f
		const val FARTHER = 48f
		const val REFRESHING = "Refreshing"

		const val STEPS = 8
	}
}
