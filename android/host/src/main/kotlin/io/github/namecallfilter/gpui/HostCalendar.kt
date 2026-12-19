package io.github.namecallfilter.gpui

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.icu.text.DateFormatSymbols
import android.icu.util.Calendar
import android.text.format.DateFormat
import java.time.chrono.Chronology
import java.time.format.DateTimeFormatterBuilder
import java.time.format.DecimalStyle
import java.time.format.FormatStyle
import java.util.Locale

// Order must match Rust HostCalendar fields; force Gregorian skeletons since the app uses Gregorian dates.
internal fun calendarNames(locale: Locale): List<String> {
	val gregorian = Locale.Builder().setLocale(locale).setUnicodeLocaleKeyword("ca", "gregory").build()
	val symbols = DateFormatSymbols.getInstance(gregorian)
	val names = ArrayList<String>(62)
	fun addMonths(context: Int, width: Int) {
		val months = symbols.getMonths(context, width)
		for (index in 0 until 12) names.add(months[index])
	}
	fun addWeekdays(context: Int, width: Int) {
		val days = symbols.getWeekdays(context, width)
		names.add(days[Calendar.MONDAY])
		names.add(days[Calendar.TUESDAY])
		names.add(days[Calendar.WEDNESDAY])
		names.add(days[Calendar.THURSDAY])
		names.add(days[Calendar.FRIDAY])
		names.add(days[Calendar.SATURDAY])
		names.add(days[Calendar.SUNDAY])
	}
	addMonths(DateFormatSymbols.FORMAT, DateFormatSymbols.WIDE)
	addMonths(DateFormatSymbols.STANDALONE, DateFormatSymbols.WIDE)
	addMonths(DateFormatSymbols.FORMAT, DateFormatSymbols.ABBREVIATED)
	addWeekdays(DateFormatSymbols.FORMAT, DateFormatSymbols.WIDE)
	addWeekdays(DateFormatSymbols.STANDALONE, DateFormatSymbols.WIDE)
	addWeekdays(DateFormatSymbols.STANDALONE, DateFormatSymbols.NARROW)
	names.add(DateTimeFormatterBuilder.getLocalizedDateTimePattern(FormatStyle.SHORT, null, Chronology.ofLocale(locale), locale))
	names.add(DateFormat.getBestDateTimePattern(gregorian, "yMMMM"))
	names.add(DateFormat.getBestDateTimePattern(gregorian, "yMMMd"))
	names.add(DateFormat.getBestDateTimePattern(gregorian, "yMMMMEEEEd"))
	names.add(DecimalStyle.of(locale).zeroDigit.toString())
	return names
}

internal fun watchDate(context: Context, changed: () -> Unit): AutoCloseable {
	val app = context.applicationContext
	val receiver = object : BroadcastReceiver() {
		override fun onReceive(context: Context, intent: Intent) = changed()
	}
	val filter = IntentFilter().apply {
		addAction(Intent.ACTION_DATE_CHANGED)
		addAction(Intent.ACTION_TIME_CHANGED)
		addAction(Intent.ACTION_TIMEZONE_CHANGED)
	}
	app.registerReceiver(receiver, filter)
	return AutoCloseable { app.unregisterReceiver(receiver) }
}
