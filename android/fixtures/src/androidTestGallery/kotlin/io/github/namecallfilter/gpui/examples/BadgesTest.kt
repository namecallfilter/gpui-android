package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class BadgesTest {
	@Test
	fun eachBadgedBoxIsAsBigAsItsAnchorAndPlacesItsBadgeOverItsTopRightCorner() {
		inBaseline(::show) { scenario ->
			onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				// The left and top of each badge from its icon's right edge and top, and its size, in dp, where a width of 0
				// is any wider than 16 dp.
				for ((name, expected) in listOf(
					"Inbox" to listOf(6, 0, 6, 6),
					"Mail" to listOf(12, -2, 16, 16),
					"Chats" to listOf(12, -2, 0, 16),
				)) {
					val icon = neighborNode(activity, name, -2)
					val badge = badge(activity, name)
					val text = textNode(activity, name)
					check(Size(icon).isDp(24, 24) && abs(text.left - icon.right - 32 * density) <= 1) {
						"$name's text is ${text.left - icon.right} px after its icon, not the row's gap of 32 dp after a box as big as the icon"
					}
					val (fromRight, top, width, height) = expected
					val placed = listOf(icon.right - badge.left to fromRight, badge.top - icon.top to top, badge.height to height) +
						if (width == 0) emptyList() else listOf(badge.width to width)
					check(placed.all { (pixels, dp) -> abs(pixels - dp * density) <= 1 } && (width != 0 || badge.width > 16 * density)) {
						"$name's badge is ${Frame(badge)} beside its icon ${Frame(icon)}"
					}
				}
			}
			// The middle of the dot, and the pill of the badge with "8" past its box's right edge and above its top, clear of
			// its text.
			awaitShownNode(scenario, ERROR, 3, 3) { badge(it, "Inbox") }
			awaitShownNode(scenario, ERROR, 13, 8) { badge(it, "Mail") }
			awaitShownNode(scenario, ERROR, 8, 1) { badge(it, "Mail") }
		}
	}

	@Test
	fun aTouchOnTheBadgeOverTheIconButtonGoesThroughToTheButton() {
		show { scenario ->
			// 4 dp into the badge and 8 dp down it, which is 6 dp down the button's box and 8 dp in from its right.
			val touched = onActivity(scenario) { activity ->
				val badge = box(activity, "3")
				val density = activity.resources.displayMetrics.density
				val origin = IntArray(2).also { badge.locationOnScreen(it) }
				val x = origin[0] + (4.5f * density).toInt()
				val y = origin[1] + (8.5f * density).toInt()
				Text("", Rect(x, y, x, y))
			}
			tap(touched)
			texts(scenario) { texts -> texts.any { it.text == "Alerts clicks: 1" } }
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Badges")
			texts(scenario) { texts -> texts.any { it.text == "Alerts clicks: 0" } }
			check(scenario)
		}
	}

	private fun badge(activity: GpuiActivity, name: String): GpuiView.FlatInspection = neighborNode(activity, name, -1)

	private companion object {
		const val ERROR = 0xffb3261e.toInt()
	}
}
