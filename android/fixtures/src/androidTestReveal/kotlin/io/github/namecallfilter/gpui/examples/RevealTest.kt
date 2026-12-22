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
import org.junit.Test
import org.junit.runner.RunWith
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

	private fun asked(texts: List<Text>): Int = texts.first { it.text.startsWith("Asked ") }.text.removePrefix("Asked ").toInt()

	private fun px(activity: GpuiActivity, dp: Float): Int = (dp * activity.resources.displayMetrics.density).roundToInt()

	private fun formScrolled(activity: GpuiActivity): Int = form(activity).scrollY

	private fun stripScrolled(activity: GpuiActivity): Int {
		val strip = checkNotNull(find<HorizontalScrollView>(root(activity)))
		val rtl = root(activity).layoutDirection == View.LAYOUT_DIRECTION_RTL
		return if (rtl) strip.getChildAt(0).width - strip.width - strip.scrollX else strip.scrollX
	}

	private fun form(activity: GpuiActivity): NestedScrollView = checkNotNull(find<NestedScrollView>(root(activity)))

	private fun root(activity: GpuiActivity): View = activity.findViewById(android.R.id.content)

	private inline fun <reified V : View> find(view: View): V? = find(view, V::class.java)

	private fun <V : View> find(view: View, type: Class<V>): V? = when {
		type.isInstance(view) -> type.cast(view)
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), type) }
		else -> null
	}

	private companion object {
		// The reveal fixture's FORM, STRIP, LONG, FIELD, CHIP, ANCHORED and BANNER.
		const val FORM = 200f
		const val STRIP = 250f
		const val LONG = 5
		const val FIELD = 60f
		const val CHIP = 100f
		const val ANCHORED = 100f
		const val BANNER = 56f
	}
}
