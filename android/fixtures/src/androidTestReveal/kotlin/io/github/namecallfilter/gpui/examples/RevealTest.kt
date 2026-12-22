package io.github.namecallfilter.gpui.examples

import android.os.Build
import android.view.View
import android.view.ViewGroup
import android.widget.HorizontalScrollView
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.roundToInt

@RunWith(AndroidJUnit4::class)
class RevealTest {
	@Test
	fun aFormScrollsTheLeastThatShowsAFieldAndToTheTopOfOneThatIsTallerThanItIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			scrolls(scenario, ::formScrolled, "To field 0" to 0f)
			scrolls(scenario, ::formScrolled, "To field 4" to 5 * FIELD - FORM)
			scrolls(scenario, ::formScrolled, "To field 2" to 5 * FIELD - FORM)
			scrolls(scenario, ::formScrolled, "To field $LONG" to LONG * FIELD)
			scrolls(scenario, ::formScrolled, "To field 2" to 2 * FIELD)
		}
	}

	@Test
	fun aFormScrollsToTheTopOfAFieldOrAsFarAsItGoes() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			scrolls(scenario, ::formScrolled, "To field 0" to 0f)
			scrolls(scenario, ::formScrolled, "To top of 2" to 2 * FIELD)
			val end = onActivity(scenario) { form(it).run { getChildAt(0).height - height } }
			ask(scenario, "To top of 9")
			assertEquals("the form is at its end", end, onActivity(scenario, ::formScrolled))
		}
	}

	@Test
	fun aFormScrollsToAFieldThatTheSameUpdateAddsAndToAnElementInsideAField() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			scrolls(scenario, ::formScrolled, "To field 0" to 0f)
			val before = onActivity(scenario) { form(it).run { getChildAt(0).height - height } }
			val added = before + onActivity(scenario) { px(it, FIELD) }
			ask(scenario, "Add a field")
			assertEquals("the form is at the field it adds", added, onActivity(scenario, ::formScrolled))
			scrolls(scenario, ::formScrolled, "To the anchor" to LONG * FIELD + ANCHORED)
		}
	}

	@Test
	fun aFormScrollsToWhereAFieldIsOnceTheBannerOverTheFormHasItsHeight() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			scrolls(scenario, ::formScrolled, "To field 0" to 0f)
			scrolls(scenario, ::formScrolled, "Banner" to BANNER + 4 * FIELD)
			scrolls(scenario, ::formScrolled, "To field 0" to BANNER)
			scrolls(scenario, ::formScrolled, "Banner" to 5 * FIELD - FORM)
		}
	}

	@Test
	fun theFormsHandleSaysHowFarItScrollsAndWhereItAndItsFieldsAre() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			scrolls(scenario, ::formScrolled, "To field 0" to 0f)
			val start = says(scenario, "Form") { it[TOP] == 0f }
			val end = onActivity(scenario) { form(it).run { getChildAt(0).height - height } / it.resources.displayMetrics.density }
			assertSame(listOf(0f, 3f, 0f, end), start.take(4))
			val frame = onActivity(scenario) { frameOf(it, form(it)) }
			assertSame(frame, start.frame(OF_VIEW))
			assertSame(listOf(frame[0], frame[1] + TRACKED * FIELD, frame[2], FIELD), start.frame(OF_TRACKED))

			scrolls(scenario, ::formScrolled, "To field 4" to 5 * FIELD - FORM)
			val scrolled = says(scenario, "Form") { it[TOP] == 1f }
			assertSame(listOf(1f, 4f), scrolled.take(2))
			assertSame(start.frame(OF_TRACKED), scrolled.frame(OF_TRACKED))

			ask(scenario, "Add a field")
			says(scenario, "Form") { abs(it[MAX_Y] - (end + FIELD)) <= 1f }
			ask(scenario, "Banner")
			says(scenario, "Form") { abs(it.frame(OF_TRACKED)[1] - (frame[1] + BANNER + TRACKED * FIELD)) <= 1f }
			ask(scenario, "Banner")
		}
	}

	@Test
	fun aStripScrollsSideways() = ActivityScenario.launch(GpuiActivity::class.java).use(::stripScrolls)

	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun aStripThatRunsFromTheRightScrollsFromTheRight() {
		setAppLocale("ar")
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				assertEquals(View.LAYOUT_DIRECTION_RTL, onActivity(scenario) { root(it).layoutDirection })
				stripScrolls(scenario)
			}
		} finally {
			setAppLocale("")
		}
	}

	private fun stripScrolls(scenario: ActivityScenario<GpuiActivity>) {
		scrolls(scenario, ::stripScrolled, "To chip 0" to 0f)
		val says = says(scenario, "Strip") { it[MAX_X] > 0f }
		val frame = onActivity(scenario) { frameOf(it, strip(it)) }
		assertSame(listOf(frame[2]), listOf(STRIP))
		assertSame(frame, says.frame(OF_VIEW))
		assertSame(listOf(frame[0] + TRACKED * CHIP, frame[1], CHIP, frame[3]), says.frame(OF_TRACKED))
		scrolls(scenario, ::stripScrolled, "To chip 4" to 5 * CHIP - STRIP)
		scrolls(scenario, ::stripScrolled, "To chip $LONG" to LONG * CHIP)
		scrolls(scenario, ::stripScrolled, "To chip 1" to CHIP)
	}

	// The host rounds each edge to a pixel, so a distance between two of them can be a pixel off.
	private fun scrolls(scenario: ActivityScenario<GpuiActivity>, scrolled: (GpuiActivity) -> Int, asked: Pair<String, Float>) {
		val (label, dp) = asked
		ask(scenario, label)
		val expected = onActivity(scenario) { px(it, dp) }
		assertEquals(label, expected.toFloat(), onActivity(scenario, scrolled).toFloat(), 1f)
	}

	// The batch that shows the count of scrolls asked for is the one that has the host scroll.
	private fun ask(scenario: ActivityScenario<GpuiActivity>, label: String) {
		val shown = texts(scenario) { texts -> texts.any { it.text == label } }
		tap(shown.first { it.text == label })
		texts(scenario) { asked(it) == asked(shown) + 1 }
	}

	// The numbers of the text that starts with `name`, once they are as `ready` has them.
	private fun says(scenario: ActivityScenario<GpuiActivity>, name: String, ready: (List<Float>) -> Boolean): List<Float> {
		val numbers = { texts: List<Text> ->
			val text = texts.first { it.text.startsWith("$name ") }.text
			text.split(' ').drop(1).map(String::toFloat)
		}
		return numbers(texts(scenario) { texts -> texts.any { it.text.startsWith("$name ") } && ready(numbers(texts)) })
	}

	private fun List<Float>.frame(at: Int): List<Float> = subList(at, at + 4)

	// Where `view` is in the app's window, in dp, from the side that its text runs from, as the app is told.
	private fun frameOf(activity: GpuiActivity, view: View): List<Float> {
		val at = IntArray(2).also(view::getLocationInWindow)
		val host = IntArray(2).also(gpuiView(activity)::getLocationInWindow)
		val rtl = root(activity).layoutDirection == View.LAYOUT_DIRECTION_RTL
		val left = at[0] - host[0]
		val start = if (rtl) gpuiView(activity).width - left - view.width else left
		return listOf(start, at[1] - host[1], view.width, view.height).map { it / view.resources.displayMetrics.density }
	}

	private fun assertSame(expected: List<Float>, told: List<Float>) =
		assertTrue("the app is told $told, within a dp of $expected", expected.zip(told).all { (a, b) -> abs(a - b) <= 1f })

	private fun asked(texts: List<Text>): Int = texts.first { it.text.startsWith("Asked ") }.text.removePrefix("Asked ").toInt()

	private fun px(activity: GpuiActivity, dp: Float): Int = (dp * activity.resources.displayMetrics.density).roundToInt()

	private fun formScrolled(activity: GpuiActivity): Int = form(activity).scrollY

	private fun stripScrolled(activity: GpuiActivity): Int {
		val strip = strip(activity)
		val rtl = root(activity).layoutDirection == View.LAYOUT_DIRECTION_RTL
		return if (rtl) strip.getChildAt(0).width - strip.width - strip.scrollX else strip.scrollX
	}

	private fun strip(activity: GpuiActivity): HorizontalScrollView = checkNotNull(find<HorizontalScrollView>(root(activity)))

	private fun form(activity: GpuiActivity): NestedScrollView = checkNotNull(find<NestedScrollView>(root(activity)))

	private fun root(activity: GpuiActivity): View = activity.findViewById(android.R.id.content)

	private inline fun <reified V : View> find(view: View): V? = find(view, V::class.java)

	private fun <V : View> find(view: View, type: Class<V>): V? = when {
		type.isInstance(view) -> type.cast(view)
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), type) }
		else -> null
	}

	private companion object {
		// The reveal fixture's FORM, STRIP, LONG, FIELD, CHIP, ANCHORED, TRACKED and BANNER.
		const val FORM = 200f
		const val STRIP = 250f
		const val LONG = 5
		const val FIELD = 60f
		const val CHIP = 100f
		const val ANCHORED = 100f
		const val TRACKED = 2
		const val BANNER = 56f

		// Where each number is in what the app says of a handle.
		const val TOP = 0
		const val MAX_X = 2
		const val MAX_Y = 3
		const val OF_VIEW = 4
		const val OF_TRACKED = 8
	}
}
