package io.github.namecallfilter.gpui.examples

import android.text.Layout
import android.text.TextPaint
import android.util.TypedValue
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BlocksTest {
	@Test
	fun onlyANoteThatIsCutHasAButtonThatShowsTheRestOfIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val cut = texts(scenario) { texts -> texts.any { it.text == MORE } }
			assertEquals("the buttons of $cut", 1, cut.count { it.text == MORE })
			val note = cut.first { it.text.startsWith(NOTE) }

			tap(cut.first { it.text == MORE })
			texts(scenario) { texts ->
				texts.none { it.text == MORE } && texts.first { it.text.startsWith(NOTE) }.bounds.height() > note.bounds.height()
			}
		}
	}

	@Test
	fun theMottoIsOnOneLineInTheLargestSizeThatFits() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == MOTTO } }
			val (line, widths) = onActivity(scenario) { activity ->
				val metrics = activity.resources.displayMetrics
				val motto = textNode(activity, MOTTO)
				val widths = SIZES.map { size ->
					val paint = TextPaint().apply { textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, size, metrics) }
					Layout.getDesiredWidth(MOTTO, paint) / metrics.density
				}
				motto.height / metrics.scaledDensity / LINE_HEIGHT to widths
			}
			val fits = SIZES[widths.indexOfFirst { it <= MOTTO_WIDTH }]
			assertTrue("the widest of $widths does not fit", widths[0] > MOTTO_WIDTH)
			assertEquals("the size of the motto, which is $widths dp wide in $SIZES", fits, line, 0.5f)
		}
	}

	private companion object {
		const val MOTTO = "Tea or sleep"
		const val MOTTO_WIDTH = 280f
		const val LINE_HEIGHT = 1.618034f
		val SIZES = listOf(57f, 45f, 36f, 28f)

		const val MORE = "Show more"
		const val NOTE = "Coffee keeps"
	}
}
