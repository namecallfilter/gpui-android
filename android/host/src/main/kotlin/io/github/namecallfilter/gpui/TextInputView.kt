package io.github.namecallfilter.gpui

import android.content.ClipDescription
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.Drawable
import android.graphics.drawable.InsetDrawable
import android.os.Trace
import android.text.Editable
import android.text.InputFilter
import android.text.InputType
import android.text.Layout
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextWatcher
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.View
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.TextView
import androidx.core.view.ContentInfoCompat
import androidx.core.view.OnReceiveContentListener
import androidx.core.view.ViewCompat
import androidx.core.view.inputmethod.EditorInfoCompat
import androidx.core.view.inputmethod.InputConnectionCompat
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.json.JSONObject

// Where an input draws its cursor, if that is in sight, and then the letters that are selected: the place and the size of
// each box in dp.
internal data class SelectionLayout(val hasCursor: Boolean, val boxes: List<Float>)

internal class TextInputView(context: Context, override val node: Int, private val host: GpuiView) :
	EditText(context),
	InteractiveView,
	TextFont {
	class InspectionCompanion : NodeInspection<TextInputView>()

	override var placed = false
	override var pointerEvents = Wire.PointerEvents.NONE
	override var accessibility: NodeAccessibility? = null
	override var touchTarget = 0f
	override var hitSlop: RectF? = null
	override var occludes = false

	private var revision = 0
	private var setting = false
	private var heardStart = 0
	private var heardEnd = 0

	// Guard against TextView's constructor calling onSelectionChanged before subclass fields initialize.
	private var made = false

	override var weight = Wire.Defaults.FONT_WEIGHT
		private set
	override var italic = false
		private set
	override var family = Wire.Defaults.FONT_FAMILY
		private set
	override var variations = ""
		private set
	private var lineScale = Wire.Defaults.LINE_HEIGHT
	private var multiLine = false
	private var lineClamp: Int? = null
	private var mask = ""
	private var batching = false
	private var runs = emptyList<Wire.TextRun>()
	private var painted = emptyList<PaintedRun>()
	private var decorations: Decorations? = null
	private var kindType = InputType.TYPE_CLASS_TEXT
	private var keyboardFlags = 0
	private var androidInputTypeFlags = 0
	private var action = EditorInfo.IME_ACTION_DONE
	private var androidImeFlags = 0
	private var lengthFilter: InputFilter? = null
	private var allowedFilter: InputFilter? = null
	private var customizers: JSONObject? = null

	// The read permission of an item that a keyboard commits lasts as long as its payload, which the app reads later.
	private val received = ArrayList<ContentInfoCompat>()
	private var readOnly = false
	private var horizontalGravity = Gravity.START
	private var givenType = inputType

	private val startsLines: Boolean
		get() = multiLine && kindType and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT

	private var givenHintColor: Int? = null
	private var givenSelectionColor: Int? = null
	private var givenCursorColor: Int? = null
	private val cursor = Cursor(this)
	private val insets = Rect()
	private var spacing = 0
	var keyboardWanted = false

	init {
		background = null
		includeFontPadding = false
		focusable = FOCUSABLE_AUTO
		hint = ""
		setTextSize(TypedValue.COMPLEX_UNIT_SP, Wire.Defaults.TEXT_SIZE)
		imeOptions = EditorInfo.IME_ACTION_DONE
		color(argb(Wire.Defaults.TEXT_COLOR))
		inputTypeChanged()
		fontChanged()
		gravityChanged()
		addTextChangedListener(object : TextWatcher {
			override fun beforeTextChanged(text: CharSequence, start: Int, count: Int, after: Int) = Unit

			override fun onTextChanged(text: CharSequence, start: Int, before: Int, count: Int) = Unit

			override fun afterTextChanged(text: Editable) {
				if (setting) return
				// Wait until IME batch edits finish so the IME places the cursor before masking runs.
				if (!batching) formatted()
				edited()
			}
		})
		setOnEditorActionListener { _, action, event ->
			when {
				// Soft-keyboard action: returning false lets Android handle NEXT/PREVIOUS focus movement and DONE dismissal,
				// while returning true prevents Android from synthesizing an Enter key for other actions.
				event == null -> {
					host.textSubmitted(node, revision, text.toString())
					action != EditorInfo.IME_ACTION_NEXT &&
						action != EditorInfo.IME_ACTION_PREVIOUS &&
						action != EditorInfo.IME_ACTION_DONE
				}
				startsLines -> false
				// Single-line Enter triggers the configured IME action on key-down and consumes key-up.
				else -> {
					if (event.action == KeyEvent.ACTION_DOWN) onEditorAction(imeOptions and EditorInfo.IME_MASK_ACTION)
					true
				}
			}
		}
		made = true
	}

	@Suppress("SENSELESS_COMPARISON")
	override fun requestLayout() {
		if (host != null && host.ignoringVisualRequestLayout) return
		super.requestLayout()
	}

	fun set(base: Int, forced: Boolean, text: String, selection: Wire.TextRange) {
		if (!forced && base != revision) return
		revision = base
		val changed = !this.text.contentEquals(text)
		setting {
			if (changed) unfiltered { setText(text) }
			setSelection(selection.start, selection.end)
		}
		if (changed) restyle()
		heard()
		if (formatted()) edited()
	}

	private fun edited() {
		Trace.beginSection("gpui:text")
		try {
			revision++
			heard()
			host.textEdited(node, revision, text.toString(), heardStart, heardEnd)
		} finally {
			Trace.endSection()
		}
	}

	fun mask(value: String) {
		mask = value
		if (formatted()) edited()
	}

	override fun onBeginBatchEdit() {
		batching = true
	}

	override fun onEndBatchEdit() {
		batching = false
		if (formatted()) edited()
	}

	private fun formatted(): Boolean {
		val text = text
		if (mask.isEmpty() || BaseInputConnection.getComposingSpanStart(text) != -1) return false
		val shown = masked(mask, text, selectionEnd)
		if (text.contentEquals(shown.text)) return false
		// Numeric key listeners strip mask punctuation via InputFilter; bypass filters while applying the mask.
		val filters = text.filters
		text.filters = emptyArray()
		setting {
			text.replace(0, text.length, shown.text)
			setSelection(shown.cursor)
		}
		text.filters = filters
		restyle()
		return true
	}

	fun runs(value: List<Wire.TextRun>) {
		runs = value
		decorations = if (value.any { it.underline != null || it.strikethrough != null }) {
			decorations ?: Decorations(resources.displayMetrics.density)
		} else {
			null
		}
		restyle()
	}

	private fun restyle() {
		val text = text
		for (span in text.getSpans(0, text.length, RunStyle::class.java)) text.removeSpan(span)
		for (run in painted) text.removeSpan(run)
		val before = painted.toMutableList()
		painted = runs.mapNotNull { run ->
			val end = min(run.end, text.length)
			if (run.start >= end) return@mapNotNull null
			val style = runSpan(run, this, resources.displayMetrics)
			text.setSpan(style, run.start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
			if (!run.painted) return@mapNotNull null
			paintedRun(this, host.animatedImages, run, before).also { paint ->
				paint.style = style
				paint.background = run.textBackground?.let(::argb) ?: 0
				text.setSpan(paint, run.start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
			}
		}
		for (run in before) run.fill?.loaded?.detach()
	}

	override fun onSelectionChanged(selStart: Int, selEnd: Int) {
		super.onSelectionChanged(selStart, selEnd)
		if (!made || setting || min(selStart, selEnd) == heardStart && max(selStart, selEnd) == heardEnd) return
		heard()
		host.textSelected(node, revision, heardStart, heardEnd)
	}

	private fun heard() {
		heardStart = min(selectionStart, selectionEnd)
		heardEnd = max(selectionStart, selectionEnd)
	}

	val color: Int get() = currentTextColor

	fun color(argb: Int) {
		setTextColor(argb)
		textColorsChanged()
	}

	fun hintColor(argb: Int?) {
		givenHintColor = argb
		textColorsChanged()
	}

	fun selectionColor(argb: Int?) {
		givenSelectionColor = argb
		textColorsChanged()
	}

	fun cursorColor(argb: Int?) {
		givenCursorColor = argb
		textColorsChanged()
	}

	private fun textColorsChanged() {
		val text = currentTextColor
		setHintTextColor(givenHintColor ?: text.atOpacity(HINT_ALPHA))
		highlightColor = givenSelectionColor ?: text.atOpacity(HIGHLIGHT_ALPHA)
		cursor.give(this, givenCursorColor ?: text)
	}

	fun size(sp: Float) {
		setTextSize(TypedValue.COMPLEX_UNIT_SP, sp)
		lineHeightChanged()
	}

	fun weight(value: Float) {
		weight = value
		fontChanged()
	}

	fun italic(value: Boolean) {
		italic = value
		fontChanged()
	}

	fun family(value: String) {
		family = value
		fontChanged()
	}

	fun fontFeatures(value: String) {
		fontFeatureSettings = value.ifEmpty { null }
	}

	fun fontVariations(value: String) {
		variations = value
		fontChanged()
	}

	fun lineHeight(value: Float) {
		lineScale = value
		lineHeightChanged()
	}

	fun direction(value: Int) {
		textDirection = when (value) {
			Wire.TextDirection.CONTENT -> TEXT_DIRECTION_FIRST_STRONG
			Wire.TextDirection.LEFT_TO_RIGHT -> TEXT_DIRECTION_LTR
			Wire.TextDirection.RIGHT_TO_LEFT -> TEXT_DIRECTION_RTL
			Wire.TextDirection.LAYOUT -> if (host.rtl) TEXT_DIRECTION_RTL else TEXT_DIRECTION_LTR
			else -> throw IllegalArgumentException("unknown text direction $value")
		}
	}

	fun align(value: Int) {
		horizontalGravity = when (value) {
			Wire.TextAlign.START, Wire.TextAlign.JUSTIFY -> Gravity.START
			Wire.TextAlign.CENTER -> Gravity.CENTER_HORIZONTAL
			Wire.TextAlign.END -> Gravity.END
			else -> throw IllegalArgumentException("unknown text alignment $value")
		}
		gravityChanged()
	}

	fun hint(value: String) {
		hint = value
	}

	fun autofillHints(value: String) {
		setAutofillHints(*value.split(' ').filter(String::isNotEmpty).toTypedArray())
	}

	fun multiLine(value: Boolean) {
		multiLine = value
		inputTypeChanged()
		gravityChanged()
	}

	fun lineClamp(value: Int?) {
		lineClamp = value
	}

	fun inputType(value: Int) {
		kindType = when (value) {
			Wire.InputType.TEXT -> InputType.TYPE_CLASS_TEXT
			Wire.InputType.PASSWORD -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
			Wire.InputType.EMAIL -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
			Wire.InputType.NUMBER -> InputType.TYPE_CLASS_NUMBER
			Wire.InputType.PHONE -> InputType.TYPE_CLASS_PHONE
			Wire.InputType.URI -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
			else -> throw IllegalArgumentException("unknown input type $value")
		}
		inputTypeChanged()
		gravityChanged()
	}

	fun readOnly(value: Boolean) {
		readOnly = value
		inputTypeChanged()
	}

	fun disabled(value: Boolean) {
		isEnabled = !value
	}

	fun imeAction(value: Int) {
		action = when (value) {
			Wire.ImeAction.DONE -> EditorInfo.IME_ACTION_DONE
			Wire.ImeAction.GO -> EditorInfo.IME_ACTION_GO
			Wire.ImeAction.NEXT -> EditorInfo.IME_ACTION_NEXT
			Wire.ImeAction.PREVIOUS -> EditorInfo.IME_ACTION_PREVIOUS
			Wire.ImeAction.SEARCH -> EditorInfo.IME_ACTION_SEARCH
			Wire.ImeAction.SEND -> EditorInfo.IME_ACTION_SEND
			else -> throw IllegalArgumentException("unknown IME action $value")
		}
		imeOptionsChanged()
	}

	fun keyboardFlags(value: Int) {
		keyboardFlags = value
		inputTypeChanged()
		imeOptionsChanged()
	}

	fun androidInputTypeFlags(value: Int) {
		androidInputTypeFlags = value
		inputTypeChanged()
	}

	fun androidImeFlags(value: Int) {
		androidImeFlags = value
		imeOptionsChanged()
	}

	private fun imeOptionsChanged() {
		val learning = if (has(Wire.KeyboardFlag.NO_PERSONALIZED_LEARNING)) EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING else 0
		imeOptions = action or learning or androidImeFlags
	}

	private fun has(flag: Int) = keyboardFlags and (1 shl flag) != 0

	fun maxLength(value: Int?) {
		lengthFilter = value?.let(InputFilter::LengthFilter)
		filtersChanged()
	}

	fun allowedCharacters(value: String) {
		allowedFilter = if (value.isEmpty()) null else AllowedCharacters(value)
		filtersChanged()
	}

	private fun filtersChanged() {
		filters = listOfNotNull(allowedFilter, lengthFilter).toTypedArray()
	}

	// TextView.setText runs the view's filters over the text, which limit only what the user enters.
	private inline fun unfiltered(change: () -> Unit) {
		val given = filters
		filters = emptyArray()
		try {
			change()
		} finally {
			filters = given
		}
	}

	fun receivedContentTypes(value: String) {
		val types = value.split(' ').filter(String::isNotEmpty).toTypedArray().takeIf { it.isNotEmpty() }
		ViewCompat.setOnReceiveContentListener(this, types, types?.let(::ContentReceiver))
		if (types == null) received.clear()
	}

	fun customizers(value: String) {
		customizers = if (value.isEmpty()) null else JSONObject(value)
	}

	fun propsApplied() {
		val customizers = customizers ?: return
		for (name in customizers.keys()) GpuiHost.textInputCustomizer(name)(this, customizers.getJSONObject(name))
	}

	fun showKeyboard() {
		val methods = context.getSystemService(InputMethodManager::class.java)
		if (methods.isActive(this)) methods.showSoftInput(this, 0) else keyboardWanted = true
	}

	override fun draw(canvas: Canvas) = drawBox(canvas) { super.draw(it) }

	override fun onDraw(canvas: Canvas) {
		val layout = layout
		val decorations = decorations
		// The input's text moves under its runs as it is edited, so their lines are laid out each time it is drawn.
		if (layout != null && decorations != null) decorations.laidOut(layout, text, paint, text.length, null, null, 0)
		if (layout != null && (painted.isNotEmpty() || decorations != null)) {
			inLayout(canvas, layout, painted.maxOfOrNull { it.reach } ?: 0f) {
				drawUnderPainted(canvas, layout)
				decorations?.drawUnder(canvas, currentTextColor, 1f)
			}
		}
		super.onDraw(canvas)
		if (layout != null && decorations != null) inLayout(canvas, layout, 0f) { decorations.drawOver(canvas, currentTextColor, 1f) }
	}

	// TextView draws its layout at its total padding, clipped to its padding but at the top and the bottom while it is
	// scrolled to them, and widens the clip by how far its shadow reaches.
	private inline fun inLayout(canvas: Canvas, layout: Layout, reach: Float, draw: () -> Unit) {
		val lastScrollY = layout.height - (height - compoundPaddingTop - compoundPaddingBottom)
		val saved = canvas.save()
		canvas.clipRect(
			scrollX + totalPaddingLeft - reach,
			(if (scrollY == 0) 0 else scrollY + extendedPaddingTop) - reach,
			scrollX + width - totalPaddingRight + reach,
			scrollY + height - (if (scrollY == lastScrollY) 0 else extendedPaddingBottom) + reach,
		)
		canvas.translate(totalPaddingLeft.toFloat(), totalPaddingTop.toFloat())
		draw()
		canvas.restoreToCount(saved)
	}

	// Places are from the top of the input and the edge that the layout direction starts at.
	fun selectionLayout(density: Float, parts: LineParts): SelectionLayout {
		val boxes = ArrayList<Float>()
		val layout = layout
		val start = min(selectionStart, selectionEnd)
		if (layout == null || start < 0) return SelectionLayout(false, boxes)
		val end = max(selectionStart, selectionEnd)
		val originX = totalPaddingLeft - scrollX
		val originY = totalPaddingTop - scrollY
		val top = extendedPaddingTop
		val bottom = height - extendedPaddingBottom

		// Adds the part of a box on `line` that is in sight, if there is any.
		fun add(line: Int, left: Float, right: Float): Boolean {
			val from = max(originX + left, totalPaddingLeft.toFloat())
			val to = min(originX + right, (width - totalPaddingRight).toFloat())
			val above = max(originY + layout.getLineTop(line), top)
			// The spacing between lines is under each but the last, and the cursor does not reach into it.
			val lineSpacing = if (line < layout.lineCount - 1) spacing else 0
			val below = min(originY + layout.getLineBottom(line) - lineSpacing, bottom)
			if (from > to || above >= below) return false
			boxes.add((if (host.rtl) width - to else from) / density)
			boxes.add(above / density)
			boxes.add((to - from) / density)
			boxes.add((below - above) / density)
			return true
		}

		// Android draws the cursor within the lines, where it can be past them after spaces that hang over the end of one. It
		// always shows the cursor of an empty input, which can be scrolled to a hint that is read the other way.
		val x = layout.getPrimaryHorizontal(selectionEnd)
		var cursor = max(x, 0f)
		if (length() == 0 || cursor >= scrollX - 1) cursor = max(cursor, scrollX.toFloat())
		if (length() == 0 || x < 0 || x > layout.width) cursor = min(cursor, (width - totalPaddingRight - originX).toFloat())
		val hasCursor = add(layout.getLineForOffset(selectionEnd), cursor, cursor)
		if (start == end) return SelectionLayout(hasCursor, boxes)
		val lines = max(layout.getLineForOffset(start), layout.getLineForVertical(top - originY))..
			min(layout.getLineForOffset(end), layout.getLineForVertical(bottom - originY))
		for (line in lines) {
			val from = max(start, layout.getLineStart(line))
			val to = min(end, layout.getLineVisibleEnd(line))
			if (from < to) parts.forEach(layout, line, from, to) { add(line, it.left.toFloat(), it.right.toFloat()) }
		}
		return SelectionLayout(hasCursor, boxes)
	}

	// An EditText keeps what it drew of each block of lines until a span on them changes, so a run whose shader changes
	// is set again where it is.
	private fun drawUnderPainted(canvas: Canvas, layout: Layout) {
		val text = text
		val shown = layout.text
		for (run in painted) {
			val shader = run.shader
			run.start = text.getSpanStart(run)
			run.end = text.getSpanEnd(run)
			run.laidOut(layout, shown.length)
			run.drawUnder(canvas, shown, paint)
			if (run.shader !== shader && run.start < run.end) text.setSpan(run, run.start, run.end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
		}
	}

	override fun post(action: Runnable?): Boolean = AsyncTouch.post(this, action) || super.post(action)

	override fun removeCallbacks(action: Runnable?): Boolean {
		AsyncTouch.remove(this, action)
		return super.removeCallbacks(action)
	}

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		for (run in painted) run.fill?.loaded?.attach()
	}

	override fun onDetachedFromWindow() {
		AsyncTouch.clear(this)
		for (run in painted) run.fill?.loaded?.detach()
		super.onDetachedFromWindow()
	}

	// TextView's constructor asks of the drawables it is given before the fields of this view are set.
	override fun verifyDrawable(who: Drawable): Boolean = super.verifyDrawable(who) || made && painted.any { it.fill?.loaded?.drawable === who }

	// IMM rejects showSoftInput until it has requested an InputConnection for this view. A view that is not
	// AppCompat's offers the keyboard the content types it takes, and hands on what the keyboard commits, itself.
	override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection? {
		var connection = super.onCreateInputConnection(outAttrs)
		val types = ViewCompat.getOnReceiveContentMimeTypes(this)
		if (connection != null && types != null) {
			EditorInfoCompat.setContentMimeTypes(outAttrs, types)
			connection = InputConnectionCompat.createWrapper(this, connection, outAttrs)
		}
		if (keyboardWanted) {
			keyboardWanted = false
			post { context.getSystemService(InputMethodManager::class.java).showSoftInput(this, 0) }
		}
		return connection
	}

	// Android's text fields show the text cursor whatever icon they are given.
	override fun onResolvePointerIcon(event: MotionEvent, pointerIndex: Int): PointerIcon? =
		pointerIcon ?: super.onResolvePointerIcon(event, pointerIndex)

	override fun onFocusChanged(focused: Boolean, direction: Int, previouslyFocusedRect: Rect?) {
		super.onFocusChanged(focused, direction, previouslyFocusedRect)
		if (!focused) keyboardWanted = false
	}

	fun inset(left: Int, top: Int, right: Int, bottom: Int) {
		insets.set(left, top, right, bottom)
		paddingChanged()
	}

	fun measure(maxWidth: Float): Long {
		val horizontal = insets.left + insets.right
		val vertical = insets.top + insets.bottom
		val widthSpec = if (maxWidth.isFinite()) {
			MeasureSpec.makeMeasureSpec(floor(maxWidth).toInt() + horizontal, MeasureSpec.AT_MOST)
		} else {
			MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
		}
		measure(widthSpec, MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED))
		val width = (measuredWidth - horizontal).toFloat()
		val height = ((clampedHeight() ?: measuredHeight) - vertical).toFloat()
		return (width.toRawBits().toLong() shl 32) or (height.toRawBits().toLong() and 0xFFFF_FFFF)
	}

	// Android's maxLines height includes trailing line spacing below the last visible line; subtract it.
	private fun clampedHeight(): Int? {
		val clamp = lineClamp?.takeIf { startsLines } ?: return null
		val layout = layout?.takeIf { it.lineCount > clamp } ?: return null
		return layout.getLineTop(clamp) - spacing + totalPaddingTop + totalPaddingBottom
	}

	fun place(x: Int, y: Int, width: Int, height: Int) {
		measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY))
		layout(x, y, x + width, y + height)
	}

	private fun inputTypeChanged() {
		val type = keyboardType() or androidInputTypeFlags
		if (type == givenType && readOnly == (keyListener == null)) return
		val start = selectionStart
		val end = selectionEnd
		// Changing inputType resets selection and forces monospace on password fields; restoring givenType first lets
		// TextView detect leaving password mode. Keep text selectable when leaving read-only because
		// setTextIsSelectable(false) also clears focusability.
		setting {
			if (keyListener == null) inputType = givenType
			inputType = type
			if (readOnly) {
				keyListener = null
				setTextIsSelectable(true)
			}
		}
		setSelection(start, end)
		givenType = type
		fontChanged()
	}

	private fun keyboardType(): Int {
		var type = kindType
		when (kindType and InputType.TYPE_MASK_CLASS) {
			InputType.TYPE_CLASS_NUMBER -> {
				if (has(Wire.KeyboardFlag.DECIMAL_NUMBERS)) type = type or InputType.TYPE_NUMBER_FLAG_DECIMAL
				if (has(Wire.KeyboardFlag.SIGNED_NUMBERS)) type = type or InputType.TYPE_NUMBER_FLAG_SIGNED
			}
			InputType.TYPE_CLASS_TEXT -> {
				if (has(Wire.KeyboardFlag.VISIBLE_PASSWORD)) {
					type = type and InputType.TYPE_MASK_VARIATION.inv() or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
				}
				for ((flag, bit) in TEXT_FLAGS) if (has(flag)) type = type or bit
				if (startsLines) type = type or InputType.TYPE_TEXT_FLAG_MULTI_LINE
			}
		}
		return type
	}

	private inner class ContentReceiver(private val types: Array<String>) : OnReceiveContentListener {
		override fun onReceiveContent(view: View, payload: ContentInfoCompat): ContentInfoCompat? {
			val description = payload.clip.description
			val split = payload.partition { item ->
				val uri = item.uri ?: return@partition false
				val type = context.contentResolver.getType(uri) ?: description.getMimeType(0)
				if (types.none { ClipDescription.compareMimeTypes(type, it) }) return@partition false
				host.contentReceived(node, uri.toString(), type)
				true
			}
			split.first?.let(received::add)
			return split.second
		}
	}

	// TextView caches the first cursor drawable it receives; wrap in InsetDrawable so tint updates take effect.
	private class Cursor(view: TextView) {
		private val cursor = view.textCursorDrawable
		private val shownCursor = cursor?.let { InsetDrawable(it, 0) }
		private val handle = view.textSelectHandle
		private val left = view.textSelectHandleLeft
		private val right = view.textSelectHandleRight

		private var color: Int? = null

		init {
			view.textCursorDrawable = shownCursor
		}

		fun give(view: TextView, argb: Int) {
			if (argb == color) return
			color = argb
			shownCursor?.drawable = cursor?.inColor(view, argb)
			handle?.let { view.setTextSelectHandle(it.inColor(view, argb)) }
			left?.let { view.setTextSelectHandleLeft(it.inColor(view, argb)) }
			right?.let { view.setTextSelectHandleRight(it.inColor(view, argb)) }
		}

		private fun Drawable.inColor(view: TextView, argb: Int): Drawable =
			constantState!!.newDrawable(view.resources).mutate().apply { setTint(argb) }
	}

	private inline fun setting(change: () -> Unit) {
		setting = true
		try {
			change()
		} finally {
			setting = false
		}
	}

	private fun gravityChanged() {
		gravity = horizontalGravity or if (startsLines) Gravity.TOP else Gravity.CENTER_VERTICAL
	}

	fun fontsAdded(families: Set<String>): Boolean {
		val own = family in families
		val ofRuns = runs.any { it.fontFamily in families }
		if (own) fontChanged()
		if (ofRuns) restyle()
		return own || ofRuns
	}

	private fun fontChanged() {
		typeface = typeface(family, weight, italic, variations)
		lineHeightChanged()
	}

	// Android adds line spacing only between lines; split positive leading into top/bottom padding to match CSS half-leading.
	private fun lineHeightChanged() {
		val metrics = paint.fontMetricsInt
		spacing = (lineScale * textSize).roundToInt() - (metrics.descent - metrics.ascent)
		setLineSpacing(spacing.toFloat(), 1f)
		paddingChanged()
	}

	private fun paddingChanged() {
		val leading = max(spacing, 0)
		val above = leading / 2
		setPadding(insets.left, insets.top + above, insets.right, insets.bottom + leading - above)
	}
}

private val TEXT_FLAGS = arrayOf(
	Wire.KeyboardFlag.CAPITALIZE_CHARACTERS to InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS,
	Wire.KeyboardFlag.CAPITALIZE_WORDS to InputType.TYPE_TEXT_FLAG_CAP_WORDS,
	Wire.KeyboardFlag.CAPITALIZE_SENTENCES to InputType.TYPE_TEXT_FLAG_CAP_SENTENCES,
	Wire.KeyboardFlag.AUTOCORRECT to InputType.TYPE_TEXT_FLAG_AUTO_CORRECT,
	Wire.KeyboardFlag.NO_SUGGESTIONS to InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS,
)

// Drops each character typed or pasted that is not one of [characters], as DigitsKeyListener drops non-digits.
private class AllowedCharacters(characters: String) : InputFilter {
	private val allowed = characters.codePoints().toArray().toSet()

	override fun filter(source: CharSequence, start: Int, end: Int, dest: Spanned, dstart: Int, dend: Int): CharSequence? {
		var kept: SpannableStringBuilder? = null
		var index = end
		while (index > start) {
			val character = Character.codePointBefore(source, index)
			val count = Character.charCount(character)
			if (character !in allowed) {
				val filtered = kept ?: SpannableStringBuilder(source, start, end).also { kept = it }
				filtered.delete(index - count - start, index - start)
			}
			index -= count
		}
		return kept
	}
}

// Matches Android Material secondary_content_alpha_material_dark (0.7; light themes use ~0.62–0.69 of text alpha).
private const val HINT_ALPHA = 0.7f

// Matches Android highlighted_text_material and Compose TextSelectionBackgroundOpacity.
private const val HIGHLIGHT_ALPHA = 0.4f

private fun Int.atOpacity(fraction: Float): Int = (Color.alpha(this) * fraction).roundToInt() shl 24 or (this and 0xffffff)
