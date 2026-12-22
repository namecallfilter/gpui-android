package io.github.namecallfilter.gpui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.res.Resources
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PointF
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Region
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.text.Layout
import android.text.Spannable
import android.text.SpannableString
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextDirectionHeuristic
import android.text.TextDirectionHeuristics
import android.text.TextPaint
import android.text.TextUtils
import android.text.style.BackgroundColorSpan
import android.text.style.CharacterStyle
import android.text.style.ClickableSpan
import android.text.style.LineHeightSpan
import android.text.style.MetricAffectingSpan
import android.text.style.ReplacementSpan
import android.util.DisplayMetrics
import android.util.TypedValue
import android.view.ActionMode
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.Menu
import android.view.MenuItem
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.widget.ImageView
import android.widget.PopupWindow
import coil3.size.Dimension
import coil3.size.Size
import java.text.BreakIterator
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// How a text is laid out: the lines that are shown of it, in px, and where the part they show ends in the app's text.
internal class TextMetrics(val width: Int, val height: Int, val lines: Int, val visibleEnd: Int, val truncated: Boolean)

// The layout that the app was last told of, in a node that is `width` px wide.
internal class TextReport {
	var layout: Layout? = null
	var width = 0
}

// What a text has of its window until its props say otherwise.
internal class TextSetting(private val resources: Resources) {
	val metrics: DisplayMetrics get() = resources.displayMetrics
	var textSize = defaultTextSize()
		private set
	var typeface = defaultTypeface()
		private set

	fun update() {
		textSize = defaultTextSize()
		typeface = defaultTypeface()
	}

	private fun defaultTextSize(): Float = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, Wire.Defaults.TEXT_SIZE, metrics)

	private fun defaultTypeface(): Typeface = Fonts.resolve(Wire.Defaults.FONT_FAMILY, Wire.Defaults.FONT_WEIGHT, false)
}

internal class TextRenderer(
	private val setting: TextSetting,
	var rtl: Boolean,
	var onInvalidate: () -> Unit,
) : TextFont {
	val paint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
		color = argb(Wire.Defaults.TEXT_COLOR)
		textSize = setting.textSize
		typeface = setting.typeface
	}

	var text = ""
		private set
	var label = ""
		private set
	var runs = emptyList<Wire.TextRun>()
		private set
	var background = 0
		private set

	// Whether a brush fills the letters, which would fill the background that a span draws too. The view paints it then.
	var brushed = false
	private var underline: Wire.TextDecoration? = null
	private var strikethrough: Wire.TextDecoration? = null
	private var runsDecorated = false
	private var decorations: Decorations? = null

	// The layout that `decorations` are laid out in.
	private var decorated: Layout? = null

	// Built lazily on measure/draw because a batch sets text before updating runs.
	var content: SpannableString? = null
		internal set

	override var weight = Wire.Defaults.FONT_WEIGHT
		private set
	override var italic = false
		private set
	override var family = Wire.Defaults.FONT_FAMILY
		private set
	override var variations = ""
		private set
	private var lineHeight = Wire.Defaults.LINE_HEIGHT
	private var alignment = Layout.Alignment.ALIGN_NORMAL
	private var justified = false
	private var direction = Wire.TextDirection.CONTENT
	private var hyphens = false
	private var lineBreak = Wire.LineBreak.SIMPLE
	private var wrap = Wire.Defaults.TEXT_WRAP
	private var ellipsis = false
	private var ellipsisPlace = Wire.EllipsisPlace.END

	// The app's own ellipsis, if it is not the "…" that StaticLayout cuts a text with.
	private var ownEllipsis: Ellipsis? = null
	private var lineClamp: Int? = null
	private var desired: Int? = null
	private var unbroken: Int? = null
	private var layout: StaticLayout? = null
	private var previousLayout: StaticLayout? = null

	private var hasImages = false

	// Calls build() with the boxes of the text's inline images, for a text that can have them.
	var contentBuilder: (() -> SpannableString)? = null
	var onLayoutBuilt: ((StaticLayout) -> Unit)? = null

	val linePixels: Int get() = (lineHeight * paint.textSize).roundToInt()

	val maxLines: Int get() = if (ellipsis && (!wrap || lineClamp == null)) 1 else lineClamp ?: Int.MAX_VALUE

	// StaticLayout cuts a text at its start or middle only on one line.
	private val cut: TextUtils.TruncateAt?
		get() = when {
			!ellipsis -> null
			maxLines != 1 -> TextUtils.TruncateAt.END
			ellipsisPlace == Wire.EllipsisPlace.START -> TextUtils.TruncateAt.START
			ellipsisPlace == Wire.EllipsisPlace.MIDDLE -> TextUtils.TruncateAt.MIDDLE
			else -> TextUtils.TruncateAt.END
		}

	// CSS half-leading. StaticLayout skips LineHeightSpan on a trailing empty line, so measure() sums heights manually.
	val lines = LineHeightSpan { text, start, end, _, _, metrics ->
		val height = heightOfLine(text as Spanned, start, end)
		metrics.ascent -= (height - (metrics.descent - metrics.ascent)) / 2
		metrics.descent = metrics.ascent + height
		metrics.top = metrics.ascent
		metrics.bottom = metrics.descent
	}

	val color: Int get() = paint.color

	fun text(value: String): Boolean {
		if (text == value) return false
		text = value
		textChanged()
		return true
	}

	fun label(value: String): Boolean {
		if (label == value) return false
		label = value
		return true
	}

	fun runs(value: List<Wire.TextRun>): Boolean {
		if (runs.isEmpty() && value.isEmpty()) return false
		runs = value
		runsDecorated = value.any { it.underline != null || it.strikethrough != null }
		textChanged()
		return true
	}

	fun color(argb: Int) {
		if (paint.color == argb) return
		paint.color = argb
		onInvalidate()
	}

	fun background(argb: Int) {
		if (background == argb) return
		background = argb
		textChanged()
	}

	fun size(sp: Float) {
		val px = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, sp, setting.metrics)
		if (paint.textSize == px) return
		paint.textSize = px
		contentChanged()
	}

	fun weight(value: Float) {
		if (weight == value) return
		weight = value
		fontChanged()
	}

	fun italic(value: Boolean) {
		if (italic == value) return
		italic = value
		fontChanged()
	}

	fun family(value: String) {
		if (family == value) return
		family = value
		fontChanged()
	}

	fun fontFeatures(value: String) {
		val settings = value.ifEmpty { null }
		if (paint.fontFeatureSettings == settings) return
		paint.fontFeatureSettings = settings
		contentChanged()
	}

	fun fontVariations(value: String) {
		if (variations == value) return
		variations = value
		fontChanged()
	}

	fun lineHeight(value: Float) {
		if (lineHeight == value) return
		lineHeight = value
		contentChanged()
	}

	fun letterSpacing(em: Float) {
		if (paint.letterSpacing == em) return
		paint.letterSpacing = em
		contentChanged()
	}

	fun align(value: Int) {
		val next = when (value) {
			Wire.TextAlign.START, Wire.TextAlign.JUSTIFY -> Layout.Alignment.ALIGN_NORMAL
			Wire.TextAlign.CENTER -> Layout.Alignment.ALIGN_CENTER
			Wire.TextAlign.END -> Layout.Alignment.ALIGN_OPPOSITE
			else -> throw IllegalArgumentException("unknown text alignment $value")
		}
		val justifies = value == Wire.TextAlign.JUSTIFY
		if (alignment == next && justified == justifies) return
		alignment = next
		justified = justifies
		contentChanged()
	}

	fun direction(value: Int) {
		if (direction == value) return
		direction = value
		contentChanged()
	}

	fun hyphens(value: Boolean) {
		if (hyphens == value) return
		hyphens = value
		contentChanged()
	}

	fun lineBreak(value: Int) {
		if (lineBreak == value) return
		lineBreak = value
		contentChanged()
	}

	fun wrap(value: Boolean) {
		if (wrap == value) return
		wrap = value
		contentChanged()
	}

	fun ellipsis(value: Boolean) {
		if (ellipsis == value) return
		ellipsis = value
		contentChanged()
	}

	fun ellipsisPlace(value: Int) {
		if (ellipsisPlace == value) return
		ellipsisPlace = value
		contentChanged()
	}

	fun ellipsisText(value: String) {
		ownEllipsis = if (value == Wire.Defaults.ELLIPSIS_TEXT) null else Ellipsis(value)
		contentChanged()
	}

	fun lineClamp(value: Int?) {
		if (lineClamp == value) return
		lineClamp = value
		contentChanged()
	}

	fun underline(value: Wire.TextDecoration?) {
		if (underline == value) return
		// The text draws its background itself only while it has no underline.
		val moves = background != 0 && (underline == null) != (value == null)
		underline = value
		decorated = null
		if (moves) textChanged() else onInvalidate()
	}

	fun strikethrough(value: Wire.TextDecoration?) {
		if (strikethrough == value) return
		strikethrough = value
		decorated = null
		onInvalidate()
	}

	fun fontsAdded(families: Set<String>): Boolean {
		if (family !in families && runs.none { it.fontFamily in families }) return false
		fontChanged()
		return true
	}

	fun resetApplied(mask: Long) {
		var resetText = false
		var resetContent = false
		var resetFont = false
		if (mask and AppliedProps.TEXT != 0L) {
			text = ""
			resetText = true
		}
		if (mask and AppliedProps.TEXT_COLOR != 0L) {
			paint.color = argb(Wire.Defaults.TEXT_COLOR)
		}
		if (mask and AppliedProps.TEXT_SIZE != 0L) {
			paint.textSize = setting.textSize
			resetContent = true
		}
		if (mask and AppliedProps.FONT != 0L) {
			weight = Wire.Defaults.FONT_WEIGHT
			italic = false
			family = Wire.Defaults.FONT_FAMILY
			variations = ""
			paint.fontFeatureSettings = null
			resetFont = true
			resetContent = true
		}
		if (mask and AppliedProps.LINE_HEIGHT != 0L) {
			lineHeight = Wire.Defaults.LINE_HEIGHT
			resetContent = true
		}
		if (mask and AppliedProps.LETTER_SPACING != 0L) {
			paint.letterSpacing = 0f
			resetContent = true
		}
		if (mask and AppliedProps.PARAGRAPH != 0L) {
			alignment = Layout.Alignment.ALIGN_NORMAL
			justified = false
			direction = Wire.TextDirection.CONTENT
			hyphens = false
			lineBreak = Wire.LineBreak.SIMPLE
			resetContent = true
		}
		if (mask and AppliedProps.TEXT_WRAP != 0L) {
			wrap = Wire.Defaults.TEXT_WRAP
			resetContent = true
		}
		if (mask and AppliedProps.TEXT_ELLIPSIS != 0L) {
			ellipsis = false
			ellipsisPlace = Wire.EllipsisPlace.END
			ownEllipsis = null
			resetContent = true
		}
		if (mask and AppliedProps.LINE_CLAMP != 0L) {
			lineClamp = null
			resetContent = true
		}
		if (mask and AppliedProps.UNDERLINE != 0L) {
			underline = null
			decorated = null
			if (background != 0) resetText = true
		}
		if (mask and AppliedProps.STRIKETHROUGH != 0L) {
			strikethrough = null
			decorated = null
		}
		if (mask and AppliedProps.TEXT_BACKGROUND != 0L) {
			background = 0
			resetText = true
		}
		if (mask and AppliedProps.TEXT_RUNS != 0L) {
			runs = emptyList()
			runsDecorated = false
			resetText = true
		}
		if (mask and AppliedProps.TEXT_LABEL != 0L) {
			label = ""
		}
		if (resetFont) paint.typeface = setting.typeface
		if (resetText) {
			content = null
			resetContent = true
		}
		if (resetContent) {
			desired = null
			unbroken = null
			layout = null
			previousLayout = null
		}
	}

	// How many px of a room of `maxWidth` the text takes.
	fun widthIn(maxWidth: Float): Int {
		val most = floor(maxWidth).toInt()
		// Skip building unbroken()'s trial layout when most <= desired().
		return if ((wrap || ellipsis) && most <= desired()) most else unbroken()
	}

	fun measure(maxWidth: Float): Long {
		val width = widthIn(maxWidth)
		val height = heightOf(layoutFor(width))
		return (width.toFloat().toRawBits().toLong() shl 32) or (height.toFloat().toRawBits().toLong() and 0xFFFF_FFFF)
	}

	private fun shownLines(layout: Layout): Int = min(layout.lineCount, maxLines)

	private fun heightOf(layout: Layout): Int {
		val lines = shownLines(layout)
		if (!hasImages) return lines * linePixels
		var total = 0
		for (index in 0 until lines) total += heightOfLine(layout, index)
		return total
	}

	fun heightOfLine(layout: Layout, line: Int): Int = heightOfLine(layout.text as Spanned, layout.getLineStart(line), layout.getLineEnd(line))

	private fun heightOfLine(text: Spanned, start: Int, end: Int): Int {
		var height = linePixels
		if (hasImages) for (box in text.getSpans(start, end, InlineBox::class.java)) height = max(height, box.height)
		return height
	}

	// The width in px of each inline image that its image gives one.
	fun imageWidths(): IntArray {
		if (!hasImages) return IntArray(0)
		val content = content()
		return content.getSpans(0, content.length, InlineBox::class.java).filter { it.image.width == null }.map { it.width }.toIntArray()
	}

	fun metrics(layout: Layout): TextMetrics {
		val lines = shownLines(layout)
		var width = 0f
		for (index in 0 until lines) width = max(width, layout.getLineMax(index))
		val end = shownEnd(layout)
		val truncated = end < content().length || cutOut(layout) != null
		return TextMetrics(ceil(width).toInt(), heightOf(layout), lines, textOffset(runs, end), truncated)
	}

	fun draw(canvas: Canvas, width: Int, alpha: Float = 1f) {
		val layout = layoutFor(width)
		val offset = drawnFrom(layout, width)
		val decorations = decorations(layout)
		val savedColor = paint.color
		if (alpha < 1f) paint.alpha = (paint.alpha * alpha).roundToInt()
		val saved = if (offset != 0f) canvas.save().also { canvas.translate(offset, 0f) } else 0
		decorations?.drawUnder(canvas, savedColor, alpha)
		layout.draw(canvas)
		decorations?.drawOver(canvas, savedColor, alpha)
		if (saved != 0) canvas.restoreToCount(saved)
		paint.color = savedColor
	}

	// The lines that decorate the text as `layout` lays it out, if it has any.
	fun decorations(layout: StaticLayout): Decorations? {
		if (underline == null && strikethrough == null && !runsDecorated) return null
		val decorations = decorations ?: Decorations(setting.metrics.density).also { decorations = it }
		if (decorated !== layout) {
			// The ellipsis of a cut text is in the place of the first of the letters it cuts, so it has their lines.
			val drawnEnd = layout.getLineEnd(shownLines(layout) - 1)
			decorations.laidOut(layout, content(), paint, drawnEnd, underline, strikethrough, if (brushed) 0 else background)
			decorated = layout
		}
		return decorations
	}

	fun drawnFrom(layout: Layout, width: Int): Float = if (rtl) (width - layout.width).toFloat() else 0f

	fun shownEnd(layout: Layout): Int =
		cutOut(layout)?.first?.takeIf { cut == TextUtils.TruncateAt.END } ?: layout.getLineEnd(shownLines(layout) - 1)

	// The letters that the ellipsis of a cut text is in the place of.
	fun cutOut(layout: Layout): IntRange? {
		val last = shownLines(layout) - 1
		val count = layout.getEllipsisCount(last)
		if (count > 0) {
			val start = layout.getLineStart(last) + layout.getEllipsisStart(last)
			return start until start + count
		}
		return ownEllipsis?.hiddenIn(layout.text as Spanned)
	}

	fun content(): SpannableString = content ?: (contentBuilder?.invoke() ?: build(box = { InlineBox(it, setting.metrics) })).also { content = it }

	// The text with the spans of its runs. `box` makes the span of an inline image, and `placed` is told the span of each
	// run and where it is.
	inline fun build(
		box: (Wire.InlineImage) -> InlineBox,
		placed: (run: Wire.TextRun, style: CharacterStyle, start: Int, end: Int) -> Unit = { _, _, _, _ -> },
	): SpannableString {
		hasImages = runs.any { it.image != null }
		// Replace each image run with a single U+FFFC so StaticLayout never splits it across lines.
		val shown: CharSequence = if (hasImages) {
			StringBuilder(text).also { builder ->
				for (run in runs.asReversed()) if (run.image != null) builder.replace(run.start, run.end, OBJECT_REPLACEMENT)
			}
		} else {
			text
		}
		val spanned = spanned(shown)
		var taken = 0
		var base: InlineBox? = null
		var imageEnd = -1
		for (run in runs) {
			val start = run.start - taken
			val image = run.image?.let(box)
			if (image != null) {
				image.overlays.clear()
				val under = base.takeIf { image.image.overlay && run.start == imageEnd }
				image.under = under
				if (under == null) base = image else under.overlays.add(image)
				imageEnd = run.end
				taken += run.end - run.start - OBJECT_REPLACEMENT.length
			}
			val style = image ?: runSpan(run, this, setting.metrics)
			val end = run.end - taken
			spanned.setSpan(style, start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
			placed(run, style, start, end)
		}
		return spanned
	}

	// `shown` with the spans that all of the text has.
	private fun spanned(shown: CharSequence): SpannableString {
		val spanned = SpannableString(shown)
		spanned.setSpan(lines, 0, spanned.length, Spanned.SPAN_INCLUSIVE_INCLUSIVE)
		// StaticLayout only paints paint.bgColor behind text styled by a span.
		if (background != 0 && underline == null && !brushed) spanned.setSpan(BackgroundColorSpan(background), 0, spanned.length, Spanned.SPAN_INCLUSIVE_INCLUSIVE)
		return spanned
	}

	private fun desired(): Int = desired ?: run {
		if (runs.isEmpty()) {
			if (text.isEmpty()) 0 else ceil(Layout.getDesiredWidth(text, paint)).toInt()
		} else {
			ceil(Layout.getDesiredWidth(content(), paint)).toInt()
		}
	}.also { desired = it }

	// Layout.getDesiredWidth can under-measure letter-spaced text by a rounding error vs StaticLayout's line breaker (b/173574230).
	private fun unbroken(): Int = unbroken ?: run {
		val width = desired()
		if (paint.letterSpacing == 0f) return@run width
		val content = content()
		val ownLines = content.count { it == '\n' } + 1
		val broken = StaticLayout.Builder.obtain(content, 0, content.length, paint, width).build().lineCount > ownLines
		if (broken) width + 1 else width
	}.also { unbroken = it }

	fun layoutFor(width: Int): StaticLayout {
		val lineWidth = if (wrap || ellipsis) width else max(width, unbroken())
		layout?.takeIf { it.width == lineWidth }?.let { return it }
		previousLayout?.takeIf { it.width == lineWidth }?.let { cached ->
			previousLayout = layout
			layout = cached
			onLayoutBuilt?.invoke(cached)
			return cached
		}
		return layOut(lineWidth).also { built ->
			previousLayout = layout
			layout = built
			onLayoutBuilt?.invoke(built)
		}
	}

	private fun layOut(width: Int): StaticLayout {
		// The spaces that a layout widens are only its own.
		val content = if (justified) SpannableString(content()) else content()
		val cut = cut
		val direction = when (direction) {
			Wire.TextDirection.LEFT_TO_RIGHT -> TextDirectionHeuristics.LTR
			Wire.TextDirection.RIGHT_TO_LEFT -> TextDirectionHeuristics.RTL
			Wire.TextDirection.LAYOUT -> if (rtl) TextDirectionHeuristics.RTL else TextDirectionHeuristics.LTR
			else -> if (rtl) TextDirectionHeuristics.FIRSTSTRONG_RTL else TextDirectionHeuristics.FIRSTSTRONG_LTR
		}
		val built = build(content, content.length, width, direction, cut)
		val ellipsis = ownEllipsis
		if (cut == null || ellipsis == null || built.getEllipsisCount(built.lineCount - 1) == 0) {
			if (justified) justify(built, content)
			return built
		}
		// The letters that say which way a line is read can be among those that are cut.
		val shownDirection = when {
			maxLines != 1 -> direction
			built.getParagraphDirection(0) == Layout.DIR_RIGHT_TO_LEFT -> TextDirectionHeuristics.RTL
			else -> TextDirectionHeuristics.LTR
		}
		return ellipsis.layOut(content, built, cut, paint, maxLines) { shown, end -> build(shown, end, width, shownDirection, null) }
			.also { if (justified) justify(it, it.text as Spannable) }
	}

	// A layout that Android justifies has its letters at other places than it says, as only its drawing widens the spaces.
	private fun justify(layout: StaticLayout, text: Spannable) {
		val last = shownLines(layout) - 1
		for (line in 0..last) {
			val end = layout.getLineEnd(line)
			val endsParagraph = end == text.length || text[end - 1] == '\n'
			if (endsParagraph || line == last && cutOut(layout) != null) continue
			val shownEnd = layout.getLineVisibleEnd(line)
			// A wider space before a tab would move the tab's stop.
			val afterTab = if (layout.getLineContainsTab(line)) text.lastIndexOf('\t', shownEnd - 1) + 1 else 0
			val start = max(layout.getLineStart(line), afterTab)
			val spaces = (start until shownEnd).count { text[it] == ' ' }
			// Sums of widths are not exact, and a line that is any wider than the layout is measured a whole pixel wider.
			val room = layout.width - layout.getLineMax(line) - 0.5f
			if (spaces > 0 && room > 0f) text.setSpan(WideSpaces(room / spaces), start, shownEnd, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
		}
	}

	private fun build(text: Spanned, end: Int, width: Int, direction: TextDirectionHeuristic, cut: TextUtils.TruncateAt?): StaticLayout =
		StaticLayout.Builder.obtain(text, 0, end, paint, width)
			.setAlignment(alignment)
			.setTextDirection(direction)
			.setMaxLines(maxLines)
			.setEllipsize(cut)
			.setHyphenationFrequency(hyphenationFrequency(hyphens))
			.setBreakStrategy(breakStrategy(lineBreak))
			.build()

	private fun fontChanged() {
		paint.typeface = typeface(family, weight, italic, variations)
		contentChanged()
	}

	internal fun textChanged() {
		content = null
		contentChanged()
	}

	internal fun contentChanged() {
		desired = null
		unbroken = null
		layout = null
		previousLayout = null
		onInvalidate()
	}
}

// Widens the spaces of a line.
internal class WideSpaces(val by: Float) : MetricAffectingSpan() {
	override fun updateMeasureState(paint: TextPaint) {
		paint.wordSpacing = by
	}

	override fun updateDrawState(paint: TextPaint) = updateMeasureState(paint)
}

internal fun hyphenationFrequency(hyphens: Boolean): Int =
	if (hyphens) Layout.HYPHENATION_FREQUENCY_FULL else Layout.HYPHENATION_FREQUENCY_NONE

internal fun breakStrategy(lineBreak: Int): Int = when (lineBreak) {
	Wire.LineBreak.SIMPLE -> Layout.BREAK_STRATEGY_SIMPLE
	Wire.LineBreak.HIGH_QUALITY -> Layout.BREAK_STRATEGY_HIGH_QUALITY
	Wire.LineBreak.BALANCED -> Layout.BREAK_STRATEGY_BALANCED
	else -> throw IllegalArgumentException("unknown line break $lineBreak")
}

internal class TextNodeView(
	context: Context,
	node: Int,
	private val host: GpuiView,
	val renderer: TextRenderer = TextRenderer(host.textSetting, host.rtl) {},
) : View(context),
	NodeView,
	TextFont {
	class InspectionCompanion : NodeInspection<TextNodeView>()

	override var node = node
	override var placed = false
	var appliedProps = 0L

	private var clickable = emptyList<Wire.TextRange>()
	private var longPressable = emptyList<Wire.TextRange>()

	// Accessibility services identify ClickableSpans by span ID, so reuse spans until text or ranges change.
	private var accessibleText: CharSequence? = null

	private var pressed = emptyList<Int>()
	private var held = emptyList<Int>()
	private var downX = 0f
	private var downY = 0f
	private var selectable = false
	private var selectionActions = emptyList<String>()
	private var selection: Selection? = null

	private val longPress = Runnable(::pressedLong)

	private var images = emptyList<InlineImage>()
	private var painted = emptyList<PaintedRun>()
	private var fill: BrushFill? = null
		set(value) {
			field = value
			renderer.brushed = value != null
		}
	private val textBox = RectF()
	private var building = false
	private var imageBackground: Paint? = null

	override val weight: Float get() = renderer.weight
	override val italic: Boolean get() = renderer.italic
	override val family: String get() = renderer.family
	override val variations: String get() = renderer.variations

	init {
		importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
		renderer.onInvalidate = ::invalidate
		renderer.contentBuilder = ::buildContent
		renderer.onLayoutBuilt = ::onLayoutBuilt
	}

	override fun onRtlPropertiesChanged(layoutDirection: Int) {
		super.onRtlPropertiesChanged(layoutDirection)
		renderer.rtl = layoutDirection == LAYOUT_DIRECTION_RTL
	}

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
	}

	fun clearForPool() {
		removeCallbacks(longPress)
		selection?.close()
		pressed = emptyList()
		held = emptyList()
		accessibleText = null
		if (images.isNotEmpty()) {
			for (image in images) image.loaded?.detach()
			images = emptyList()
			renderer.content = null
		}
		if (painted.isNotEmpty()) {
			for (run in painted) run.fill?.loaded?.detach()
			painted = emptyList()
			renderer.content = null
		}
		fill?.loaded?.detach()
		fill = null
	}

	fun resetApplied(mask: Long) {
		renderer.resetApplied(mask)
		if (mask and AppliedProps.TEXT != 0L) {
			accessibleText = null
		}
		if (mask and AppliedProps.CLICKABLE_RANGES != 0L) {
			clickable = emptyList()
			accessibleText = null
		}
		if (mask and AppliedProps.LONG_PRESS_RANGES != 0L) {
			longPressable = emptyList()
		}
		if (mask and AppliedProps.SELECTABLE != 0L) {
			selectable = false
			selectionActions = emptyList()
		}
	}

	fun text(value: String) {
		appliedProps = appliedProps or AppliedProps.TEXT
		if (!renderer.text(value)) return
		accessibleText = null
		selection?.close()
		notifyAccessibilityChange(this, AccessibilityEvent.CONTENT_CHANGE_TYPE_TEXT, host.accessibilityManager)
	}

	fun label(value: String) {
		appliedProps = appliedProps or AppliedProps.TEXT_LABEL
		if (!renderer.label(value)) return
		notifyAccessibilityChange(this, AccessibilityEvent.CONTENT_CHANGE_TYPE_CONTENT_DESCRIPTION, host.accessibilityManager)
	}

	fun runs(value: List<Wire.TextRun>) {
		appliedProps = appliedProps or AppliedProps.TEXT_RUNS
		if (!renderer.runs(value)) return
		selection?.close()
	}

	fun selectable(value: Boolean) {
		appliedProps = appliedProps or AppliedProps.SELECTABLE
		if (selectable == value) return
		selectable = value
		if (!value) selection?.close()
	}

	fun selectionActions(value: String) {
		appliedProps = appliedProps or AppliedProps.SELECTABLE
		val actions = if (value.isEmpty()) emptyList() else value.split('\n')
		if (selectionActions == actions) return
		selectionActions = actions
		selection?.actionsChanged()
	}

	fun clickableRanges(value: List<Wire.TextRange>) {
		appliedProps = appliedProps or AppliedProps.CLICKABLE_RANGES
		if (clickable.isEmpty() && value.isEmpty()) return
		clickable = value
		accessibleText = null
		pressed = emptyList()
		notifyAccessibilityChange(this, AccessibilityEvent.CONTENT_CHANGE_TYPE_TEXT, host.accessibilityManager)
	}

	fun longPressRanges(value: List<Wire.TextRange>) {
		appliedProps = appliedProps or AppliedProps.LONG_PRESS_RANGES
		if (longPressable.isEmpty() && value.isEmpty()) return
		longPressable = value
		held = emptyList()
	}

	val color: Int get() = renderer.color

	fun color(argb: Int) {
		appliedProps = appliedProps or AppliedProps.TEXT_COLOR
		renderer.color(argb)
	}

	fun brush(value: Brush?) {
		if (fill?.brush == value) return
		if ((fill == null) != (value == null)) renderer.textChanged()
		fill?.loaded?.detach()
		fill = value?.let { BrushFill(it, this, host.animatedImages) }
		if (isAttachedToWindow) fill?.loaded?.attach()
		invalidate()
	}

	fun background(argb: Int) {
		appliedProps = appliedProps or AppliedProps.TEXT_BACKGROUND
		renderer.background(argb)
	}

	fun size(sp: Float) {
		appliedProps = appliedProps or AppliedProps.TEXT_SIZE
		renderer.size(sp)
	}

	fun weight(value: Float) {
		appliedProps = appliedProps or AppliedProps.FONT
		renderer.weight(value)
	}

	fun italic(value: Boolean) {
		appliedProps = appliedProps or AppliedProps.FONT
		renderer.italic(value)
	}

	fun family(value: String) {
		appliedProps = appliedProps or AppliedProps.FONT
		renderer.family(value)
	}

	fun fontFeatures(value: String) {
		appliedProps = appliedProps or AppliedProps.FONT
		renderer.fontFeatures(value)
	}

	fun fontVariations(value: String) {
		appliedProps = appliedProps or AppliedProps.FONT
		renderer.fontVariations(value)
	}

	fun lineHeight(value: Float) {
		appliedProps = appliedProps or AppliedProps.LINE_HEIGHT
		renderer.lineHeight(value)
	}

	fun letterSpacing(em: Float) {
		appliedProps = appliedProps or AppliedProps.LETTER_SPACING
		renderer.letterSpacing(em)
	}

	fun align(value: Int) {
		appliedProps = appliedProps or AppliedProps.PARAGRAPH
		renderer.align(value)
	}

	fun direction(value: Int) {
		appliedProps = appliedProps or AppliedProps.PARAGRAPH
		renderer.direction(value)
	}

	fun hyphens(value: Boolean) {
		appliedProps = appliedProps or AppliedProps.PARAGRAPH
		renderer.hyphens(value)
	}

	fun lineBreak(value: Int) {
		appliedProps = appliedProps or AppliedProps.PARAGRAPH
		renderer.lineBreak(value)
	}

	fun wrap(value: Boolean) {
		appliedProps = appliedProps or AppliedProps.TEXT_WRAP
		renderer.wrap(value)
	}

	fun ellipsis(value: Boolean) {
		appliedProps = appliedProps or AppliedProps.TEXT_ELLIPSIS
		renderer.ellipsis(value)
	}

	fun ellipsisPlace(value: Int) {
		appliedProps = appliedProps or AppliedProps.TEXT_ELLIPSIS
		renderer.ellipsisPlace(value)
	}

	fun ellipsisText(value: String) {
		appliedProps = appliedProps or AppliedProps.TEXT_ELLIPSIS
		renderer.ellipsisText(value)
	}

	fun lineClamp(value: Int?) {
		appliedProps = appliedProps or AppliedProps.LINE_CLAMP
		renderer.lineClamp(value)
	}

	fun underline(value: Wire.TextDecoration?) {
		appliedProps = appliedProps or AppliedProps.UNDERLINE
		renderer.underline(value)
	}

	fun strikethrough(value: Wire.TextDecoration?) {
		appliedProps = appliedProps or AppliedProps.STRIKETHROUGH
		renderer.strikethrough(value)
	}

	fun measure(maxWidth: Float): Long = renderer.measure(maxWidth)

	private fun onLayoutBuilt(built: StaticLayout) {
		if (painted.isNotEmpty()) {
			val shownEnd = renderer.shownEnd(built)
			for (run in painted) run.laidOut(built, shownEnd)
		}
	}

	override fun onDraw(canvas: Canvas) {
		val layout = renderer.layoutFor(width)
		val offset = renderer.drawnFrom(layout, width)
		if (offset != 0f) canvas.translate(offset, 0f)
		if (painted.isNotEmpty()) {
			val content = renderer.content()
			for (run in painted) run.drawUnder(canvas, content, renderer.paint)
		}
		textBox.set(0f, 0f, layout.width.toFloat(), layout.getLineBottom(min(layout.lineCount, renderer.maxLines) - 1).toFloat())
		val shader = fill?.shader(textBox)
		val decorations = renderer.decorations(layout)
		decorations?.drawUnder(canvas, renderer.color, 1f, shader)
		renderer.paint.shader = shader
		val selection = selection
		if (selection == null) layout.draw(canvas) else layout.draw(canvas, selection.path(layout), host.textHighlightPaint, 0)
		renderer.paint.shader = null
		decorations?.drawOver(canvas, renderer.color, 1f, shader)
	}

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		for (image in images) image.loaded?.attach()
		for (run in painted) run.fill?.loaded?.attach()
		fill?.loaded?.attach()
	}

	override fun onDetachedFromWindow() {
		removeCallbacks(longPress)
		selection?.close()
		for (image in images) image.loaded?.detach()
		for (run in painted) run.fill?.loaded?.detach()
		fill?.loaded?.detach()
		super.onDetachedFromWindow()
	}

	override fun verifyDrawable(who: Drawable): Boolean =
		super.verifyDrawable(who) || images.any { it.loaded?.drawable === who } || painted.any { it.fill?.loaded?.drawable === who } ||
			fill?.loaded?.drawable === who

	// DroidSim's dump-views reads this off the view and never asks for its node. Set rather than overridden, it would
	// send services an event for each change and be in every event of this view.
	override fun getContentDescription(): CharSequence? = renderer.label.ifEmpty { renderer.text }.ifEmpty { null }

	// Keeps the underlying text of inline-image runs as the accessible label.
	override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
		super.onInitializeAccessibilityNodeInfo(info)
		// View fills these in from contentDescription, but services are told the words as the node's text, and its
		// label, if it has one, as its content description, which they read in its place.
		info.contentDescription = renderer.label.ifEmpty { null }
		info.movementGranularities = 0
		info.removeAction(AccessibilityAction.ACTION_SET_SELECTION)
		info.removeAction(AccessibilityAction.ACTION_NEXT_AT_MOVEMENT_GRANULARITY)
		info.removeAction(AccessibilityAction.ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY)
		info.text = accessibleText ?: run {
			if (clickable.isEmpty()) return@run renderer.text
			val spanned = SpannableString(renderer.text)
			clickable.forEachIndexed { index, range ->
				if (range.start < range.end) spanned.setSpan(RangeSpan(index), range.start, range.end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
			}
			spanned
		}.also { accessibleText = it }
	}

	private inner class RangeSpan(private val index: Int) : ClickableSpan() {
		override fun onClick(widget: View) = host.textClicked(node, index)
	}

	fun takesTouchAt(x: Float, y: Float): Boolean = usesLongPressAt(x, y) || rangesAt(clickable, x, y).isNotEmpty()

	fun usesLongPressAt(x: Float, y: Float): Boolean = selectable || rangesAt(longPressable, x, y).isNotEmpty()

	override fun onTouchEvent(event: MotionEvent): Boolean {
		when (event.actionMasked) {
			MotionEvent.ACTION_DOWN -> {
				selection?.close()
				pressed = rangesAt(clickable, event.x, event.y)
				held = rangesAt(longPressable, event.x, event.y)
				downX = event.x
				downY = event.y
				if (selectable || held.isNotEmpty()) postDelayed(longPress, ViewConfiguration.getLongPressTimeout().toLong())
				return takesTouchAt(event.x, event.y)
			}
			MotionEvent.ACTION_MOVE -> if (hypot(event.x - downX, event.y - downY) > host.touchSlop) {
				pressed = emptyList()
				held = emptyList()
				removeCallbacks(longPress)
			}
			MotionEvent.ACTION_UP -> {
				removeCallbacks(longPress)
				for (range in pressed) host.textClicked(node, range)
				pressed = emptyList()
				held = emptyList()
			}
			MotionEvent.ACTION_CANCEL -> {
				removeCallbacks(longPress)
				pressed = emptyList()
				held = emptyList()
			}
		}
		return true
	}

	private fun pressedLong() {
		if (held.isEmpty()) {
			// A batch that changes the ranges while the finger is down leaves none held.
			if (selectable) selectWord()
			return
		}
		pressed = emptyList()
		performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
		for (range in held) host.textLongPressed(node, range)
		held = emptyList()
	}

	private fun selectWord() {
		val layout = renderer.layoutFor(width)
		val end = renderer.shownEnd(layout)
		if (end == 0) return
		pressed = emptyList()
		val shown = renderer.content()
		// Tapping the second half of a word's last character snaps to the offset after it.
		var at = min(offsetAt(layout, downX, downY), end)
		if (at == end || at > 0 && !Character.isLetterOrDigit(shown[at]) && Character.isLetterOrDigit(shown[at - 1])) at--
		val words = BreakIterator.getWordInstance()
		words.setText(shown.toString())
		val wordEnd = min(words.following(at), end)
		performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
		Selection(words.previous(), wordEnd).show()
	}

	fun imageBounds(offset: Int): RectF? {
		val layout = renderer.layoutFor(width)
		val shown = shownOffset(renderer.runs, offset, atStart = true)
		if (shown >= renderer.shownEnd(layout)) return null
		val image = renderer.content().getSpans(shown, shown + 1, InlineImage::class.java).firstOrNull() ?: return null
		val line = layout.getLineForOffset(shown)
		val edge = renderer.drawnFrom(layout, width) + layout.getPrimaryHorizontal(shown)
		val left = if (layout.isRtlCharAt(shown)) edge - image.width else edge
		val above = image.above(layout.getLineTop(line), layout.getLineBaseline(line), layout.getLineBottom(line))
		return RectF(left, above.toFloat(), left + image.width, (above + image.height).toFloat())
	}

	private fun offsetAt(layout: Layout, x: Float, y: Float): Int =
		layout.getOffsetForHorizontal(layout.getLineForVertical(y.toInt()), x - renderer.drawnFrom(layout, width))

	private fun rangesAt(ranges: List<Wire.TextRange>, x: Float, y: Float): List<Int> {
		if (ranges.isEmpty()) return emptyList()
		val layout = renderer.layoutFor(width)
		val left = x - renderer.drawnFrom(layout, width)
		val shownEnd = renderer.shownEnd(layout)
		val path = Path()
		val region = Region()
		// Multi-line selection paths extend to layout edges, so clip to the tapped line's drawn bounds.
		val line = layout.getLineForVertical(y.toInt())
		val bounds = Region(
			floor(layout.getLineLeft(line)).toInt(),
			layout.getLineTop(line),
			ceil(layout.getLineRight(line)).toInt(),
			layout.getLineBottom(line),
		)
		val under = ArrayList<Int>()
		ranges.forEachIndexed { index, range ->
			val start = shownOffset(renderer.runs, range.start, atStart = true)
			val end = min(shownOffset(renderer.runs, range.end, atStart = false), shownEnd)
			if (start >= end) return@forEachIndexed
			path.reset()
			layout.getSelectionPath(start, end, path)
			region.setPath(path, bounds)
			if (region.contains(left.toInt(), y.toInt())) under.add(index)
		}
		return under
	}

	private fun selectionHandle(attribute: Int): Drawable {
		val attributes = context.obtainStyledAttributes(intArrayOf(attribute))
		val drawable = checkNotNull(attributes.getDrawable(0)) { "the theme has no text selection handle" }
		attributes.recycle()
		return drawable
	}

	private inner class Selection(var start: Int, var end: Int) :
		ActionMode.Callback2(),
		ViewTreeObserver.OnPreDrawListener {
		private val path = Path()
		private val bounds = RectF()
		private val starts = Handle(atStart = true)
		private val ends = Handle(atStart = false)
		private var mode: ActionMode? = null
		private val origin = IntArray(2)
		private val seen = Rect()

		fun show() {
			selection = this
			viewTreeObserver.addOnPreDrawListener(this)
			mode = startActionMode(this, ActionMode.TYPE_FLOATING)
			invalidate()
		}

		fun close() {
			val mode = mode
			if (mode != null) mode.finish() else closed()
		}

		fun actionsChanged() {
			mode?.invalidate()
		}

		private fun closed() {
			mode = null
			selection = null
			viewTreeObserver.removeOnPreDrawListener(this)
			starts.hide()
			ends.hide()
			invalidate()
		}

		fun path(layout: Layout): Path {
			path.reset()
			layout.getSelectionPath(start, end, path)
			return path
		}

		fun moveTo(atStart: Boolean, x: Float, y: Float) {
			val layout = renderer.layoutFor(width)
			val offset = min(offsetAt(layout, x, y), renderer.shownEnd(layout))
			if (atStart) {
				start = min(offset, TextUtils.getOffsetBefore(renderer.content(), end))
			} else {
				end = max(offset, TextUtils.getOffsetAfter(renderer.content(), start))
			}
			mode?.invalidateContentRect()
			invalidate()
		}

		// Handles and floating ActionMode live in separate windows and must track view movement.
		override fun onPreDraw(): Boolean {
			val layout = renderer.layoutFor(width)
			val x = origin[0]
			val y = origin[1]
			getLocationInWindow(origin)
			if (origin[0] != x || origin[1] != y) mode?.invalidateContentRect()
			val seen = seen.takeIf { getGlobalVisibleRect(it) }
			starts.place(layout, start, seen)
			ends.place(layout, end, seen)
			return true
		}

		override fun onCreateActionMode(mode: ActionMode, menu: Menu): Boolean {
			menu.add(Menu.NONE, android.R.id.copy, 0, android.R.string.copy)
			// Android's "share" string is non-public and may be absent on some builds.
			val share = Resources.getSystem().getIdentifier("share", "string", "android")
			if (share != 0) menu.add(Menu.NONE, android.R.id.shareText, 1, share)
			menu.add(Menu.NONE, android.R.id.selectAll, 2, android.R.string.selectAll)
			return true
		}

		override fun onPrepareActionMode(mode: ActionMode, menu: Menu): Boolean {
			menu.findItem(android.R.id.selectAll).isVisible = start > 0 || end < renderer.shownEnd(renderer.layoutFor(width))
			menu.removeGroup(APP_ACTIONS)
			selectionActions.forEachIndexed { index, label -> menu.add(APP_ACTIONS, index, OWN_ACTIONS + index, label) }
			return true
		}

		override fun onActionItemClicked(mode: ActionMode, item: MenuItem): Boolean {
			val from = textOffset(renderer.runs, start)
			val to = textOffset(renderer.runs, end)
			if (item.groupId == APP_ACTIONS) {
				host.selectionActed(node, item.itemId, from, to)
				mode.finish()
				return true
			}
			val selected = renderer.text.substring(from, to)
			when (item.itemId) {
				android.R.id.copy ->
					context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(null, selected))
				android.R.id.shareText -> {
					val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, selected)
					context.startActivity(Intent.createChooser(send, null))
				}
				android.R.id.selectAll -> {
					start = 0
					end = renderer.shownEnd(renderer.layoutFor(width))
					mode.invalidate()
					invalidate()
					return true
				}
				else -> return false
			}
			mode.finish()
			return true
		}

		override fun onDestroyActionMode(mode: ActionMode) = closed()

		override fun onGetContentRect(mode: ActionMode, view: View, outRect: Rect) {
			val layout = renderer.layoutFor(width)
			path(layout).computeBounds(bounds, true)
			bounds.offset(renderer.drawnFrom(layout, width), 0f)
			bounds.roundOut(outRect)
		}

		private inner class Handle(private val atStart: Boolean) : View.OnTouchListener {
			private val left = selectionHandle(android.R.attr.textSelectHandleLeft)
			private val right = selectionHandle(android.R.attr.textSelectHandleRight)
			private val image = ImageView(context).apply { setOnTouchListener(this@Handle) }
			private val popup = PopupWindow(image, ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
				isClippingEnabled = false
				windowLayoutType = WindowManager.LayoutParams.TYPE_APPLICATION_SUB_PANEL
			}

			private var hotspot = 0
			private val grab = PointF()
			private val screen = IntArray(2)

			fun place(layout: Layout, offset: Int, seen: Rect?) {
				var line = layout.getLineForOffset(offset)
				// A selection ending at a line break belongs at the end of the previous line.
				val horizontal = if (!atStart && line > 0 && offset == layout.getLineStart(line)) {
					line--
					if (layout.getParagraphDirection(line) == Layout.DIR_RIGHT_TO_LEFT) layout.getLineLeft(line) else layout.getLineRight(line)
				} else {
					layout.getPrimaryHorizontal(offset)
				}
				val x = origin[0] + (renderer.drawnFrom(layout, width) + horizontal).roundToInt()
				val y = origin[1] + layout.getLineBottom(line)
				if (seen == null || x !in seen.left..seen.right || y - 1 !in seen.top..seen.bottom) {
					popup.dismiss()
					return
				}
				val drawable = if (atStart == (layout.getParagraphDirection(line) == Layout.DIR_LEFT_TO_RIGHT)) left else right
				if (image.drawable !== drawable) image.setImageDrawable(drawable)
				hotspot = if (drawable === left) drawable.intrinsicWidth * 3 / 4 else drawable.intrinsicWidth / 4
				if (popup.isShowing) {
					popup.update(x - hotspot, y, -1, -1)
				} else {
					popup.showAtLocation(this@TextNodeView, Gravity.NO_GRAVITY, x - hotspot, y)
				}
			}

			fun hide() = popup.dismiss()

			override fun onTouch(view: View, event: MotionEvent): Boolean {
				when (event.actionMasked) {
					MotionEvent.ACTION_DOWN -> {
						grab.set(event.x - hotspot, event.y)
						mode?.hide(ActionMode.DEFAULT_HIDE_DURATION.toLong())
					}
					MotionEvent.ACTION_MOVE -> {
						getLocationOnScreen(screen)
						// Handle hangs below the line; aim hit-testing at the middle of the line above.
						moveTo(atStart, event.rawX - grab.x - screen[0], event.rawY - grab.y - screen[1] - renderer.linePixels / 2f)
						mode?.hide(ActionMode.DEFAULT_HIDE_DURATION.toLong())
					}
					MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> mode?.hide(0)
				}
				return true
			}
		}
	}

	fun fontsAdded(families: Set<String>): Boolean = renderer.fontsAdded(families)

	private fun buildContent(): SpannableString {
		building = true
		val background = if (renderer.brushed) 0 else renderer.background
		val paintedBackground = if (renderer.brushed) renderer.background else 0
		// Reuse unchanged inline images and paints so animated drawables keep playing without reloading.
		val imagesBefore = images.toMutableList()
		val paintedBefore = painted.toMutableList()
		val images = ArrayList<InlineImage>()
		val painted = ArrayList<PaintedRun>()
		var backgroundStart = 0
		fun paintBackground(end: Int) {
			if (paintedBackground == 0 || backgroundStart >= end) return
			val paint = PaintedRun(this, host.animatedImages, null, emptyList())
			paint.start = backgroundStart
			paint.end = end
			paint.background = paintedBackground
			// It is drawn before the shadows of any run.
			painted.add(0, paint)
		}
		val content = renderer.build(
			box = { shown ->
				val image = imagesBefore.find { it.image == shown }?.also(imagesBefore::remove)
					?: InlineImage(shown).also { if (isAttachedToWindow) it.loaded?.attach() }
				image.also(images::add)
			},
			placed = { run, style, start, end ->
				if (run.image != null || run.textBackground != null) {
					paintBackground(start)
					backgroundStart = end
				}
				if (run.image == null && (run.painted || renderer.brushed && run.textBackground != null)) {
					val paint = paintedRun(this, host.animatedImages, run, paintedBefore)
					paint.style = style
					paint.start = start
					paint.end = end
					paint.background = run.textBackground?.let(::argb) ?: background
					painted.add(paint)
				}
			},
		)
		paintBackground(content.length)
		for (run in painted) if (run.style != null) content.setSpan(run, run.start, run.end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
		for (image in imagesBefore) image.loaded?.detach()
		for (run in paintedBefore) run.fill?.loaded?.detach()
		this.images = images
		this.painted = painted
		building = false
		return content
	}

	private fun imageSized() {
		renderer.contentChanged()
		// A load that ends while content() builds the spans is measured with them.
		if (building) return
		host.measureAgain(node)
		requestLayout()
	}

	private inner class InlineImage(image: Wire.InlineImage) : InlineBox(image, resources.displayMetrics) {
		// Coil rejects zero-area target sizes.
		val loaded = if (image.source.isEmpty() || height <= 0 || image.width != null && width <= 0) {
			null
		} else {
			val size = Size(if (image.width == null) Dimension.Undefined else Dimension(width), Dimension(height))
			LoadedImage(this@TextNodeView, host.animatedImages, image.source, size) { _, drawable ->
				drawable.callback = this@TextNodeView
				if (image.width == null) {
					width = (height.toFloat() * drawable.intrinsicWidth / drawable.intrinsicHeight).roundToInt()
					imageSized()
				}
				invalidate()
			}
		}

		override fun drawIn(canvas: Canvas, left: Int, above: Int) {
			image.background?.let { color ->
				val bg = imageBackground ?: Paint().also { imageBackground = it }
				bg.color = argb(color)
				canvas.drawRect(left.toFloat(), above.toFloat(), (left + width).toFloat(), (above + height).toFloat(), bg)
			}
			val drawable = loaded?.drawable ?: return
			val scale = min(width.toFloat() / drawable.intrinsicWidth, height.toFloat() / drawable.intrinsicHeight)
			val drawnWidth = (drawable.intrinsicWidth * scale).roundToInt()
			val drawnHeight = (drawable.intrinsicHeight * scale).roundToInt()
			val drawnLeft = left + (width - drawnWidth) / 2
			val drawnTop = above + (height - drawnHeight) / 2
			drawable.setBounds(drawnLeft, drawnTop, drawnLeft + drawnWidth, drawnTop + drawnHeight)
			drawable.draw(canvas)
		}
	}
}

// The room that an inline image takes in a line of text.
internal open class InlineBox(val image: Wire.InlineImage, private val metrics: DisplayMetrics) : ReplacementSpan() {
	val height = pixels(image.height)

	// An image without a width of its own has none until it is loaded.
	var width = image.width?.let(::pixels) ?: 0

	// The image that this overlay is drawn over, which draws it.
	var under: InlineBox? = null
	val overlays = ArrayList<InlineBox>()

	private fun pixels(value: Float): Int {
		val unit = if (image.fontScaled) TypedValue.COMPLEX_UNIT_SP else TypedValue.COMPLEX_UNIT_DIP
		return TypedValue.applyDimension(unit, value, metrics).roundToInt()
	}

	override fun getSize(paint: Paint, text: CharSequence?, start: Int, end: Int, metrics: Paint.FontMetricsInt?): Int =
		if (under == null) width else 0

	override fun draw(canvas: Canvas, text: CharSequence?, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint) {
		if (under != null) return
		val left = x.roundToInt()
		val above = above(top, y, bottom)
		drawIn(canvas, left, above)
		for (overlay in overlays) overlay.drawIn(canvas, left + (width - overlay.width) / 2, above + (height - overlay.height) / 2)
	}

	// The top of the image on a line from top to bottom whose baseline is at y.
	fun above(top: Int, y: Int, bottom: Int): Int = when (image.alignment) {
		Wire.InlineAlignment.TOP -> top
		Wire.InlineAlignment.BOTTOM -> bottom - height
		Wire.InlineAlignment.BASELINE -> max(top, y - height)
		else -> (top + bottom - height) / 2
	}

	// Draws the image, which a text that is only measured has no need of.
	protected open fun drawIn(canvas: Canvas, left: Int, above: Int) = Unit
}

private const val OBJECT_REPLACEMENT = "\uFFFC"

// The group of the actions that the app adds to a selection's menu, after the host's own three.
private const val APP_ACTIONS = 1
private const val OWN_ACTIONS = 3

internal fun shownOffset(runs: List<Wire.TextRun>, offset: Int, atStart: Boolean): Int {
	var taken = 0
	for (run in runs) {
		if (run.image == null) continue
		if (run.start >= offset) break
		if (run.end > offset) return run.start - taken + if (atStart) 0 else OBJECT_REPLACEMENT.length
		taken += run.end - run.start - OBJECT_REPLACEMENT.length
	}
	return offset - taken
}

internal fun textOffset(runs: List<Wire.TextRun>, shown: Int): Int {
	var taken = 0
	for (run in runs) {
		if (run.image == null) continue
		if (run.start - taken >= shown) break
		taken += run.end - run.start - OBJECT_REPLACEMENT.length
	}
	return shown + taken
}

internal fun typeface(family: String, weight: Float, italic: Boolean, variations: String): Typeface {
	val typeface = Fonts.resolve(family, weight, italic)
	return if (variations.isEmpty()) typeface else Fonts.varied(typeface, "'wght' $weight, $variations")
}

internal interface TextFont {
	val family: String
	val weight: Float
	val italic: Boolean
	val variations: String
}

// The span that styles the letters of a run.
internal interface RunStyle {
	val run: Wire.TextRun
}

// Only use MetricAffectingSpan when the font or its metrics change so Android does not split text shaping unnecessarily.
internal fun runSpan(run: Wire.TextRun, font: TextFont, metrics: DisplayMetrics): CharacterStyle =
	if (run.ownsFont || run.fontFeatures != null || run.textSize != null || run.baselineShift != null || run.letterSpacing != null) {
		RunFont(run, font, metrics)
	} else {
		RunPaint(run)
	}

private val Wire.TextRun.ownsFont: Boolean get() = fontFamily != null || fontWeight != null || fontItalic != null

private class RunPaint(override val run: Wire.TextRun) :
	CharacterStyle(),
	RunStyle {
	override fun updateDrawState(paint: TextPaint) = restyle(paint, run)
}

private class RunFont(override val run: Wire.TextRun, private val font: TextFont, metrics: DisplayMetrics) :
	MetricAffectingSpan(),
	RunStyle {
	private val textSize = run.textSize?.let { TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, it, metrics) }
	private val raised = run.baselineShift?.let { TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, it, metrics).roundToInt() }

	override fun updateMeasureState(paint: TextPaint) {
		if (run.ownsFont) {
			val weight = run.fontWeight ?: font.weight
			paint.typeface = typeface(run.fontFamily ?: font.family, weight, run.fontItalic ?: font.italic, font.variations)
		}
		run.fontFeatures?.let { paint.fontFeatureSettings = it }
		textSize?.let { paint.textSize = it }
		raised?.let { paint.baselineShift -= it }
		run.letterSpacing?.let { paint.letterSpacing = it }
	}

	override fun updateDrawState(paint: TextPaint) {
		updateMeasureState(paint)
		restyle(paint, run)
	}
}

private fun restyle(paint: TextPaint, run: Wire.TextRun) {
	run.textColor?.let { paint.color = argb(it) }
	// Decorations draws the background of letters that have an underline.
	if (run.underline != null) paint.bgColor = 0 else run.textBackground?.let { paint.bgColor = argb(it) }
}
