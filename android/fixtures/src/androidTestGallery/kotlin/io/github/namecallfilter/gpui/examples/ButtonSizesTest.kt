package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.view.View
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class ButtonSizesTest {
	@Test
	fun aButtonIsAsTallAndSpacedAsItsSizeWithItsSizesIconAndLine() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				for (size in SIZES) {
					val label = textNode(activity, size.name)
					val container = element(activity, size.name)
					val icon = neighborNode(activity, size.name, -1)
					assertDp("${size.name}'s container's height", size.height, container.height, density)
					assertDp("${size.name}'s space before its icon", size.side, icon.left, density)
					assertDp("${size.name}'s icon's width", size.icon, icon.width, density)
					assertDp("${size.name}'s icon's height", size.icon, icon.height, density)
					assertDp("${size.name}'s space between its icon and its label", size.between, label.left - icon.right, density)
					assertDp("${size.name}'s line", size.line, label.height, density)
				}
			}
		}
	}

	@Test
	fun anIconButtonIsAsLargeAsItsSizeAndWidthOptionWithItsSizesIcon() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val density = activity.resources.displayMetrics.density
				val svgs = gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_SVG)
				for (size in SIZES) {
					for ((option, width) in OPTIONS.zip(size.iconButtonWidths)) {
						val name = "${size.name} $option"
						val container = described(activity, name)
						val icon = svgs.single { it.host === container }
						assertDp("$name's width", width, container.width, density)
						assertDp("$name's height", size.height, container.height, density)
						assertDp("$name's icon", size.icon, icon.width, density)
					}
				}
			}
		}
	}

	@Test
	fun anExtraLargeToggleButtonSquaresToTheExtraLargeShapeWhileCheckedAndIsFullOnceUnchecked() {
		inBaseline(::show) { scenario ->
			onActivity(scenario) { activity -> toggle(activity).run { requestRectangleOnScreen(Rect(0, 0, width, height), true) } }
			awaitShown(scenario, PRIMARY, INSIDE, INSIDE, tolerance = 2, view = ::toggle)
			awaitShown(scenario, SURFACE, OUTSIDE, OUTSIDE, tolerance = 2, view = ::toggle)
			tap(texts(scenario) { texts -> texts.any { it.text == "Checked" } }.first { it.text == "Checked" })
			awaitShown(scenario, SURFACE, INSIDE, INSIDE, tolerance = 2, view = ::toggle)
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Button sizes")
			await("the button sizes") { onActivity(scenario) { elementOrNull(it, "Checked") != null } }
			check(scenario)
		}
	}

	private fun toggle(activity: GpuiActivity): View = element(activity, "Checked")

	private fun assertDp(what: String, dp: Int, px: Int, density: Float) =
		assertTrue("$what is $dp dp: $px px", abs(px - dp * density) <= 1f)

	private class Size(
		val name: String,
		val height: Int,
		val side: Int,
		val icon: Int,
		val between: Int,
		val line: Int,
		val iconButtonWidths: List<Int>,
	)

	private companion object {
		val SIZES = listOf(
			Size("Extra small", height = 32, side = 12, icon = 20, between = 4, line = 20, iconButtonWidths = listOf(28, 32, 40)),
			Size("Extra large", height = 136, side = 64, icon = 40, between = 16, line = 40, iconButtonWidths = listOf(104, 136, 184)),
		)

		val OPTIONS = listOf("narrow", "uniform", "wide")

		const val SURFACE = 0xfffef7ff.toInt()

		const val PRIMARY = 0xff6750a4.toInt()

		const val INSIDE = 10

		const val OUTSIDE = 6
	}
}
