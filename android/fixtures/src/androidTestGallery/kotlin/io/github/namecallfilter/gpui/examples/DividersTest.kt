package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class DividersTest {
	@Test
	fun eachDividerStretchesAcrossItsParentOneDpThickInTheOutlineVariantColor() {
		inBaseline(::show) { scenario ->
			onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				// The texts beside each divider are as wide as its column and as tall as its row.
				val (horizontal, column) = divider(activity, "Above") to textNode(activity, "Above")
				val (vertical, row) = divider(activity, "Left") to textNode(activity, "Left")
				// Each view's bounds are whole pixels, so a length is to within a pixel of its dp.
				assertEquals("the horizontal divider's width", column.width.toFloat(), horizontal.width.toFloat(), 1f)
				assertEquals("the vertical divider's height", row.height.toFloat(), vertical.height.toFloat(), 1f)
				for ((kind, thickness) in listOf("horizontal" to horizontal.height, "vertical" to vertical.width)) {
					check(abs(thickness - density) < 1) { "the $kind divider is $thickness px thick, not 1 dp" }
				}
			}
			for (first in listOf("Above", "Left")) {
				awaitShownNode(scenario, OUTLINE_VARIANT, 0, 0) { divider(it, first) }
			}
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Dividers")
			awaitLaidOut(scenario)
			check(scenario)
		}
	}

	private fun awaitLaidOut(scenario: ActivityScenario<GpuiActivity>) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!onActivity(scenario) { activity -> textNodeOrNull(activity, "Above") != null && listOf("Above", "Left").all { divider(activity, it).isLaidOut } }) {
			check(SystemClock.uptimeMillis() < deadline) { "the gallery does not lay out its dividers" }
			SystemClock.sleep(50)
		}
	}

	private fun divider(activity: GpuiActivity, first: String): GpuiView.FlatInspection = neighborNode(activity, first, 1)

	private companion object {
		const val OUTLINE_VARIANT = 0xffcac4d0.toInt()
	}
}
