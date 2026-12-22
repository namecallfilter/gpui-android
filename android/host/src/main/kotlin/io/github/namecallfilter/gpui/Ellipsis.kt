package io.github.namecallfilter.gpui

import android.graphics.Canvas
import android.graphics.Paint
import android.text.Layout
import android.text.SpannableString
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils.TruncateAt
import android.text.style.CharacterStyle
import android.text.style.MetricAffectingSpan
import android.text.style.ReplacementSpan
import java.text.BreakIterator
import kotlin.math.ceil

// The ellipsis that an app gave a text, as StaticLayout only knows "…". It takes the place of the letters that it cuts,
// so that the offsets of the text stay what they were.
internal class Ellipsis(private val letters: String) : ReplacementSpan() {
	private val drawn = TextPaint()

	// Spans the letters that are cut.
	private val hidden = Any()

	// The letters that this hides in `shown`, if it does any.
	fun hiddenIn(shown: Spanned): IntRange? {
		val start = shown.getSpanStart(hidden)
		return if (start < 0) null else start until shown.getSpanEnd(hidden)
	}

	override fun getSize(paint: Paint, text: CharSequence?, start: Int, end: Int, metrics: Paint.FontMetricsInt?): Int =
		ceil(paint.measureText(letters)).toInt()

	override fun draw(canvas: Canvas, text: CharSequence, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint) {
		drawn.set(paint as TextPaint)
		// A line has applied only the spans that change the size of letters.
		for (span in (text as Spanned).getSpans(start, start + 1, CharacterStyle::class.java)) {
			if (span !is MetricAffectingSpan) span.updateDrawState(drawn)
		}
		if (drawn.bgColor != 0) {
			val color = drawn.color
			val shader = drawn.shader
			drawn.color = drawn.bgColor
			drawn.shader = null
			canvas.drawRect(x, top.toFloat(), x + getSize(paint, text, start, end, null), bottom.toFloat(), drawn)
			drawn.color = color
			drawn.shader = shader
		}
		canvas.drawText(letters, x, (y + drawn.baselineShift).toFloat(), drawn)
	}

	// Lays `content` out as `cut` does, which cuts it at `place` on its last line, but with this in the place of "…".
	// `build` lays out a text up to an offset.
	fun layOut(
		content: Spanned,
		cut: StaticLayout,
		place: TruncateAt,
		paint: TextPaint,
		maxLines: Int,
		build: (Spanned, Int) -> StaticLayout,
	): StaticLayout {
		val line = cut.lineCount - 1
		val text = content.toString()
		val from = cut.getLineStart(line)
		val until = text.indexOf('\n', from).let { if (it < 0) text.length else it }
		var start = from + cut.getEllipsisStart(line)
		var end = if (place == TruncateAt.END) text.length else start + cut.getEllipsisCount(line)
		val characters = BreakIterator.getCharacterInstance()
		characters.setText(text)
		val measured = TextPaint()

		fun fits(start: Int, end: Int): Boolean {
			measured.set(paint)
			for (span in content.getSpans(start, start + 1, MetricAffectingSpan::class.java)) {
				if (span !is ReplacementSpan) span.updateMeasureState(measured)
			}
			val before = Layout.getDesiredWidth(content, from, start, paint)
			val after = if (end < until) Layout.getDesiredWidth(content, end, until, paint) else 0f
			return before + getSize(measured, null, 0, 0, null) + after <= cut.width
		}

		var fromStart = true

		// Cuts one more character, from either side of a cut in the middle in turn.
		fun shorten(): Boolean {
			val before = place != TruncateAt.START && start > from
			val after = place != TruncateAt.END && end < until
			if (!before && !after) return false
			if (before && (fromStart || !after)) start = characters.preceding(start) else end = characters.following(end)
			fromStart = !fromStart
			return true
		}

		while (!fits(start, end) && shorten()) Unit
		// An ellipsis narrower than "…" leaves room for more.
		var longer = true
		while (longer) {
			longer = false
			if (place != TruncateAt.START && start < until) {
				val next = characters.following(start)
				if (next < end && fits(next, end)) {
					start = next
					longer = true
				}
			}
			if (place != TruncateAt.END) {
				val next = characters.preceding(end)
				if (next > start && fits(start, next)) {
					end = next
					longer = true
				}
			}
		}
		// A layout that cuts nothing itself has every line of its text, and only a cut at the end hides those after it.
		val shownEnd = if (place == TruncateAt.END) text.length else until
		while (true) {
			val built = build(inPlaceOf(content, text, start, end), shownEnd)
			val last = if (place == TruncateAt.END) (built.text as Spanned).getSpanStart(this) else until - 1
			// A line can be measured a rounding error wider than its letters.
			if (built.getLineForOffset(last) < maxLines || !shorten()) return built
		}
	}

	private fun inPlaceOf(content: Spanned, text: String, start: Int, end: Int): Spanned {
		// A line break among the letters that are cut would end the line in the middle of the ellipsis.
		val cut = text.substring(start, end).replace('\n', ' ')
		// A line can break before a replacement, and what is left of a cut word can fit on the line before without it.
		val joined = cut.length > 1 && start > 0 && !text[start - 1].isWhitespace()
		val shown = SpannableString(text.replaceRange(start, end, if (joined) NO_BREAK + cut.substring(1) else cut))
		for (span in content.getSpans(0, content.length, Any::class.java)) {
			val spanStart = content.getSpanStart(span)
			val spanEnd = content.getSpanEnd(span)
			if (span is ReplacementSpan && spanStart < end && spanEnd > start) continue
			// A line draws a replacement once for each part of it that another span starts or ends in.
			val from = if (spanStart in start + 1..<end) end else spanStart
			val to = if (spanEnd in start + 1..<end) end else spanEnd
			if (from < to) shown.setSpan(span, from, to, content.getSpanFlags(span))
		}
		shown.setSpan(this, if (joined) start + 1 else start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
		shown.setSpan(hidden, start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
		return shown
	}

	private companion object {
		// A zero width no-break space, which every font can draw.
		const val NO_BREAK = "\uFEFF"
	}
}
