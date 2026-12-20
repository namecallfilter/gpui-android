package io.github.namecallfilter.gpui.examples

import android.graphics.Bitmap
import android.graphics.Color
import android.os.SystemClock
import android.view.MotionEvent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class RippleTest {
	@Test
	fun aRippleShowsInsideTheRoundedCornersOfItsBoxAndNotOutsideThem() {
		show { scenario ->
			whilePressed(scenario, "Round") { shown ->
				assertDarkened(BLUE, shown.at(14, 14))
				assertEquals(Color.WHITE, shown.at(6, 6))
			}
		}
	}

	@Test
	fun aRippleShowsInsideCornersOfMoreThanOneRadius() {
		show { scenario ->
			whilePressed(scenario, "Corner") { shown ->
				assertDarkened(BLUE, shown.at(14, 14))
				assertEquals(Color.WHITE, shown.at(6, 6))
				assertDarkened(BLUE, shown.at(157, 77))
			}
		}
	}

	@Test
	fun aRippleShowsOverTheActiveBackground() {
		show { scenario ->
			whilePressed(scenario, "Active") { shown ->
				assertDarkened(GREEN, shown.at(14, 14))
				assertEquals(Color.WHITE, shown.at(6, 6))
			}
		}
	}

	@Test
	fun aRippleShowsInABoxThatScrolls() {
		show { scenario ->
			whilePressed(scenario, "Scrolled") { shown ->
				assertDarkened(BLUE, shown.at(14, 14))
				assertEquals(GRAY, shown.at(6, 6))
			}
		}
	}

	@Test
	fun anUnboundedRippleShowsPastItsBox() {
		show { scenario ->
			whilePressed(scenario, "Unbounded", around = AROUND) { shown ->
				assertDarkened(BLUE, shown.at(AROUND + 14, AROUND + 14))
				assertDarkened(Color.WHITE, shown.at(AROUND + 80, AROUND + 88))
			}
		}
	}

	@Test
	fun anActiveStyleColorsABoxWithNoBackgroundWhileItIsPressed() {
		show { scenario ->
			whilePressed(scenario, "Pressed") { shown ->
				assertEquals(GREEN, shown.at(4, 4))
			}
		}
	}

	@Test
	fun aGroupRippleShowsWhileATouchAwayFromItPressesTheGroup() {
		show { scenario ->
			whilePressed(scenario, "Clicked ${clicks(scenario)}", box = "Pill") { shown ->
				assertDarkened(BLUE, shown.at(6, 16))
				assertEquals(GRAY, shown.at(1, 1))
			}
		}
	}

	@Test
	fun aTapOnAMemberOfAGroupClicksTheGroupOnce() {
		show { scenario ->
			val before = clicks(scenario)
			tap(texts(scenario) { true }.single { it.text == "Pill" })
			texts(scenario) { texts -> texts.any { it.text == "Clicked ${before + 1}" } }
			SystemClock.sleep(300)
			assertEquals("the item is clicked again", before + 1, clicks(scenario))
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { it.size == TEXTS }
			// The screen shows the views some frames after they have their texts. Until then a box's place shows the
			// theme's background, which a test would take for the box unpressed. One frame draws every box.
			awaitShown(scenario, BLUE, 80, 4) { element(it, "Round") }
			check(scenario)
		}
	}

	private fun whilePressed(
		scenario: ActivityScenario<GpuiActivity>,
		label: String,
		box: String = label,
		around: Int = 0,
		read: (Drawn) -> Unit,
	) {
		val text = texts(scenario) { true }.single { it.text == label }
		val unpressed = shown(scenario, box, around)
		val down = SystemClock.uptimeMillis()
		touch(text, MotionEvent.ACTION_DOWN, down)
		try {
			var last = unpressed
			while (true) {
				SystemClock.sleep(50)
				val now = shown(scenario, box, around)
				if (!now.sameAs(unpressed) && now.sameAs(last)) break
				last = now
				check(SystemClock.uptimeMillis() < down + 10_000) { "$box did not settle pressed" }
			}
			read(Drawn(last, onActivity(scenario) { it.resources.displayMetrics.density }))
		} finally {
			touch(text, MotionEvent.ACTION_UP, down)
		}
	}

	private fun clicks(scenario: ActivityScenario<GpuiActivity>): Int =
		texts(scenario) { true }.single { it.text.startsWith("Clicked ") }.text.removePrefix("Clicked ").toInt()

	private fun assertDarkened(base: Int, color: Int) {
		val darker = (0 until 24 step 8).all { (color shr it and 0xff) <= (base shr it and 0xff) }
		assertTrue("#${Integer.toHexString(color)} is not #${Integer.toHexString(base)} darkened", color != base && darker)
	}

	// A box and `around` dp past each of its sides.
	private fun shown(scenario: ActivityScenario<GpuiActivity>, label: String, around: Int = 0): Bitmap {
		val (origin, size) = onActivity(scenario) { activity ->
			val box = element(activity, label)
			val past = (around * activity.resources.displayMetrics.density).toInt()
			val origin = IntArray(2).also { box.getLocationOnScreen(it) }.map { it - past }
			origin to (box.width + 2 * past to box.height + 2 * past)
		}
		val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
		val box = Bitmap.createBitmap(screen, origin[0], origin[1], size.first, size.second)
		screen.recycle()
		return box
	}

	private companion object {
		const val TEXTS = 8
		const val AROUND = 12

		val BLUE = 0xff3b6ea5.toInt()
		val GREEN = 0xff30a050.toInt()
		val GRAY = 0xffdddddd.toInt()
	}
}
