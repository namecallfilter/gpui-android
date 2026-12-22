package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.SystemClock
import android.text.Layout
import android.text.TextPaint
import android.util.TypedValue
import android.view.MotionEvent
import android.view.View
import android.widget.EditText
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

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

	@Test
	fun theWordUnderAMovingFingerIsLit() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val words = texts(scenario) { texts -> texts.any { it.text == WORDS } }.first { it.text == WORDS }
			// The middle of the word that starts at the letter `start`.
			fun word(start: Int): Text {
				val end = WORDS.indexOf(' ', start).let { if (it < 0) WORDS.length else it }
				val x = onActivity(scenario) { activity ->
					val paint = TextPaint().apply {
						textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 16f, activity.resources.displayMetrics)
					}
					words.bounds.left + (paint.measureText(WORDS, 0, start) + paint.measureText(WORDS, 0, end)).toInt() / 2
				}
				return Text("", Rect(x, words.bounds.centerY(), x, words.bounds.centerY()))
			}
			val down = SystemClock.uptimeMillis()
			touch(word(4), MotionEvent.ACTION_DOWN, down)
			texts(scenario) { texts -> texts.any { it.text == "Touched: early" } }
			touch(word(WORDS.lastIndexOf(' ') + 1), MotionEvent.ACTION_MOVE, down)
			texts(scenario) { texts -> texts.any { it.text == "Touched: worm" } }
			touch(words, MotionEvent.ACTION_UP, down)
			texts(scenario) { texts -> texts.any { it.text == "Touch a word" } }
		}
	}

	@Test
	fun aCallbackForTheNextFrameKnowsWhatWasLaidOutForTheRenderItWasScheduledWith() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			scrollTo(scenario, "size-2")
			val normal = pageHeight(scenario) { it > 0 }

			tapText(scenario, "Large")
			val large = try {
				pageHeight(scenario) { it > normal }
			} finally {
				tapText(scenario, "Normal")
			}
			pageHeight(scenario) { it < large }
		}
	}

	private fun pageHeight(scenario: ActivityScenario<GpuiActivity>, until: (Int) -> Boolean): Int {
		fun height(text: String) = PAGE_HEIGHT.matchEntire(text)?.run { groupValues[1].toInt() }
		return texts(scenario) { texts -> texts.any { height(it.text)?.let(until) == true } }.firstNotNullOf { height(it.text) }
	}

	private fun tapText(scenario: ActivityScenario<GpuiActivity>, text: String) =
		tap(texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text })

	private fun scrollTo(scenario: ActivityScenario<GpuiActivity>, tag: String) = await("$tag to be laid out") {
		onActivity(scenario) { activity ->
			val view = activity.window.decorView.findViewWithTag<View>(tag)?.takeIf { it.isLaidOut } ?: return@onActivity false
			val page = generateSequence(view.parent) { it.parent }.first { it is NestedScrollView } as NestedScrollView
			page.scrollTo(0, Rect().also { page.offsetDescendantRectToMyCoords(view, it) }.top)
			true
		}
	}

	@Test
	fun theNamesThatCompleteOneAreUnderTheCursorAndATapWritesOne() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == MOTTO } }
			scenario.onActivity { commit(message(it), "Tea with @al") }

			fun underTheCursor(name: Text): Boolean = onActivity(scenario) { activity ->
				val input = message(activity)
				val (left, top) = IntArray(2).also(input::getLocationOnScreen)
				val layout = input.layout
				val cursor = left + input.totalPaddingLeft - input.scrollX + layout.getPrimaryHorizontal(input.selectionEnd)
				val below = top + input.totalPaddingTop + layout.getLineBottom(0)
				abs(name.bounds.left - cursor) <= 1 && abs(name.bounds.top - below) <= 1
			}
			val names = texts(scenario) { texts -> texts.any { it.text == NAME && underTheCursor(it) } }
			assertTrue("only the name that starts so is in $names", names.none { it.text == "Ada" || it.text == "Grace" })

			tap(names.first { it.text == NAME })
			await("the name in the message") { onActivity(scenario) { message(it).text.toString() } == "Tea with @$NAME " }
			texts(scenario) { texts -> texts.none { it.text == NAME } }

			scenario.onActivity { commit(message(it), "and with everyone else who is at home today and @al") }
			texts(scenario) { texts -> texts.any { it.text == NAME && underTheCursor(it) } }
			scenario.onActivity { message(it).scrollTo(0, 0) }
			texts(scenario) { texts -> texts.none { it.text == NAME } }
			scenario.onActivity { activity ->
				val input = message(activity)
				input.selectAll()
				commit(input, "")
			}
		}
	}

	private fun message(activity: GpuiActivity): EditText = inputs(activity).single { it.hint == "Message" }

	private companion object {
		const val WORDS = "The early bird catches the worm"

		const val MOTTO = "Tea or sleep"
		const val MOTTO_WIDTH = 280f
		const val LINE_HEIGHT = 1.618034f
		val SIZES = listOf(57f, 45f, 36f, 28f)
		val PAGE_HEIGHT = Regex("The page is (\\d+) high")

		const val NAME = "Alan"

		const val MORE = "Show more"
		const val NOTE = "Coffee keeps"
	}
}
