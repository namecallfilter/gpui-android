package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.Build
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import io.github.namecallfilter.gpui.GpuiActivity
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.time.temporal.WeekFields
import java.util.Locale
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class DatePickersTest {
	private val today = LocalDate.now()

	@Test
	fun aTapOnADaySelectsItAndTheHeadlineAndTheLineSayIt() {
		show { scenario ->
			val todays = onActivity(scenario) { described(it, "Today, ${DAY.format(today)}").createAccessibilityNodeInfo() }
			assertEquals("Not selected", stateDescription(todays))

			val day = today.withDayOfMonth(if (today.dayOfMonth == 15) 16 else 15)
			tap(onScreen(scenario, DAY.format(day)))
			texts(scenario) { texts -> texts.any { it.text == "Calendar: $day" } }
			val info = onActivity(scenario) { described(it, DAY.format(day)).createAccessibilityNodeInfo() }
			assertEquals("android.widget.Button", info.className.toString())
			assertTrue("the day is checked", info.isCheckable && info.isChecked)
			assertEquals("Selected", stateDescription(info))
			onActivity(scenario) { described(it, "Current selection: ${DAY.format(day)}") }
		}
	}

	@Test
	fun theArrowsAndASwipeMoveTheCalendarAMonthAtATime() {
		show { scenario ->
			tap(onScreen(scenario, NEXT))
			awaitMonth(today.plusMonths(1))

			val y = onScreen(scenario, DAY.format(today.plusMonths(1).withDayOfMonth(15))).bounds.centerY()
			val (from, to) = now { dp(it, 60) to dp(it, 260) }
			fling(Text("", Rect(from, y, from, y)), Text("", Rect(to, y, to, y)))
			awaitMonth(today)

			tap(onScreen(scenario, PREVIOUS))
			awaitMonth(today.minusMonths(1))
		}
	}

	@Test
	fun theYearButtonShowsTheYearsInPlaceOfTheDaysAndATapOnOneShowsItsMonth() {
		show { scenario ->
			tap(onScreen(scenario, "${MONTH.format(today)}, Activate to change the year"))
			val year = "Navigate to year ${today.year}"
			await("the years to show") { now { describedOrNull(it, year) != null } }
			now { activity ->
				assertTrue("the shown year is checked", described(activity, year).createAccessibilityNodeInfo().isChecked)
				val content = views(activity.findViewById(android.R.id.content))
				assertTrue("the years are a pane", content.any { it.accessibilityPaneTitle == "Year picker visible" })
				described(activity, "${MONTH.format(today)}, Activate to change month and date")
				assertNull("the arrows are hidden", describedOrNull(activity, NEXT))
			}

			tap(onScreen(scenario, "Navigate to year ${today.year + 1}"))
			awaitMonth(today.plusYears(1))
		}
	}

	@Test
	fun aTypedDateIsSelectedAndAWrongOneIsAnErrorThatSaysWhy() {
		show { scenario ->
			onActivity(scenario) { field(it).run { requestRectangleOnScreen(Rect(0, 0, width, height), true) } }
			tap(Text("", onActivity(scenario) { onScreen(field(it)) }))
			await("the field to take focus") { now { field(it).isFocused } }
			onActivity(scenario) { commit(field(it), "12152026") }
			await("the line to say the typed date") { now { textViewOrNull(it, "Field: 2026-12-15") != null } }

			onActivity(scenario) { field(it).setText("") }
			onActivity(scenario) { commit(field(it), "13152026") }
			await("the field to say why the date is wrong") {
				now { activity -> textViewOrNull(activity, PATTERN_ERROR) != null && textViewOrNull(activity, "Field: none") != null }
			}
			val info = onActivity(scenario) { field(it).createAccessibilityNodeInfo() }
			assertTrue("the field's text is invalid", info.isContentInvalid)
			assertEquals(PATTERN_ERROR, info.error?.toString())
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	fun fromRightToLeftTheWeekAndTheArrowsRunFromTheRight() = inArabic {
		show { scenario ->
			val locale = Locale.forLanguageTag("ar-EG")
			val first = WeekFields.of(locale).firstDayOfWeek
			val name = { day: DayOfWeek -> day.getDisplayName(TextStyle.FULL_STANDALONE, locale) }
			onActivity(scenario) { activity ->
				val firstDay = onScreen(described(activity, name(first)))
				val secondDay = onScreen(described(activity, name(first.plus(1))))
				assertTrue("the week's first day is at its right", firstDay.left > secondDay.left)
				val previous = onScreen(described(activity, ARABIC_PREVIOUS))
				val next = onScreen(described(activity, ARABIC_NEXT))
				assertTrue("the previous month's arrow is at the right of the next month's", previous.left > next.left)
			}
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Date pickers")
			texts(scenario) { texts -> texts.any { it.text == "Calendar: none" } }
			check(scenario)
		}
	}

	private fun awaitMonth(date: LocalDate) {
		val button = "${MONTH.format(date)}, Activate to change the year"
		val middle = date.withDayOfMonth(15)
		val day = if (middle == today) "Today, ${DAY.format(middle)}" else DAY.format(middle)
		await("the calendar to show ${MONTH.format(date)}") {
			now { activity ->
				val rest = describedOrNull(activity, day)?.let { view -> Rect().also(view::getGlobalVisibleRect).width() == view.width }
				describedOrNull(activity, button) != null && rest == true
			}
		}
	}

	private fun field(activity: GpuiActivity): EditText =
		views(activity.findViewById(android.R.id.content)).filterIsInstance<EditText>().single()

	private fun dp(activity: GpuiActivity, dp: Int): Int = (dp * activity.resources.displayMetrics.density).roundToInt()

	private companion object {
		val DAY: DateTimeFormatter = DateTimeFormatter.ofPattern("EEEE, MMMM d, y", Locale.US)

		val MONTH: DateTimeFormatter = DateTimeFormatter.ofPattern("MMMM y", Locale.US)

		const val NEXT = "Change to next month"
		const val PREVIOUS = "Change to previous month"

		const val ARABIC_NEXT = "التغيير إلى الشهر التالي"
		const val ARABIC_PREVIOUS = "التغيير إلى الشهر السابق"

		const val PATTERN_ERROR = "Date does not match expected pattern: MM/DD/YYYY"
	}
}
