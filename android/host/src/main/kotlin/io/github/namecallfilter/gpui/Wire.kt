// Generated from the tables in crates/gpui-android-wire. Do not edit: see crates/gpui-android-wire/src/kotlin.rs.
package io.github.namecallfilter.gpui

import android.graphics.Path
import java.nio.ByteBuffer
import java.nio.ByteOrder

internal object Wire {
	const val VERSION = 25
	const val PROP_END = 0
	const val PROP_RESET = 0x8000
	const val PROP_BIND = 0x4000

	object OpCode {
		const val CREATE = 1
		const val DELETE = 2
		const val SET_PROPS = 3
		const val SET_CHILDREN = 4
		const val SET_ROOT = 5
		const val FOCUS = 6
		const val SCROLL_TO = 7
		const val LIST_SPLICE = 8
		const val LIST_ROWS = 9
		const val LIST_SCROLL_TO = 10
		const val BLUR = 11
		const val SET_TEXT = 12
		const val FINISH_ACTIVITY = 13
		const val ATTACH_AGAIN = 14
		const val HIDE_KEYBOARD = 15
		const val ANNOUNCE = 16
		const val ENTER = 20
		const val REQUEST_FRAME = 21
		const val SET_SYSTEM_BAR_ICONS = 22
		const val ANIMATE_SCROLL_TO = 23
		const val LIST_SCROLL_TO_START = 50
		const val LIST_WANTED = 51
		const val LIST_REVEAL = 52
		const val LIST_REFRESHED = 53
		const val LIST_MOVE = 54
		const val LIST_ANIMATE_SCROLL_TO = 55
		const val LIST_ANIMATE_REVEAL = 56
		const val LIST_PAUSE_FOLLOWING = 57
		const val SCROLL_TO_NODE = 85
		const val LIST_SCROLL_BY = 86
		const val CREATE_VALUE = 70
		const val DELETE_VALUE = 71
		const val SET_VALUE = 72
		const val OBSERVE_VALUE = 73
		const val ANIMATE_VALUE = 74
		const val SHOW_OVERLAY = 100
		const val REQUEST_DRAWN = 101
	}

	object NodeKind {
		const val CONTAINER = 0
		const val TEXT = 1
		const val SCROLL_X = 2
		const val SCROLL_Y = 3
		const val LIST = 4
		const val IMAGE = 5
		const val SVG = 6
		const val TEXT_INPUT = 7
		const val NATIVE_VIEW = 8
		const val OVERLAY = 9
		const val CANVAS = 30
	}

	object ValueSourceKind {
		const val FREE = 0
		const val LOOPING = 1
		const val SCROLL_OFFSET = 2
		const val SCROLL_MOVEMENT = 3
		const val PRESSED = 4
		const val BACK = 5
		const val SCROLL_MOVEMENT_TO_FRAME = 6
		const val REFRESH_PULL = 7
	}

	object Axis {
		const val HORIZONTAL = 0
		const val VERTICAL = 1
	}

	object Repeat {
		const val RESTART = 0
		const val REVERSE = 1
	}

	object PropId {
		const val DISPLAY = 1
		const val FLEX_DIRECTION = 2
		const val FLEX_GROW = 3
		const val WIDTH = 4
		const val HEIGHT = 5
		const val PADDING_TOP = 6
		const val PADDING_RIGHT = 7
		const val PADDING_BOTTOM = 8
		const val PADDING_LEFT = 9
		const val BACKGROUND = 10
		const val TEXT = 11
		const val TEXT_COLOR = 12
		const val TEXT_SIZE = 13
		const val CLICKABLE = 14
		const val POINTER_EVENTS = 16
		const val FLEX_SHRINK = 17
		const val LIST_ALIGNMENT = 18
		const val FONT_WEIGHT = 19
		const val FONT_ITALIC = 20
		const val FONT_FAMILY = 21
		const val LINE_HEIGHT = 22
		const val TEXT_ALIGN = 23
		const val TEXT_WRAP = 24
		const val TEXT_ELLIPSIS = 25
		const val LINE_CLAMP = 26
		const val TEXT_BACKGROUND = 29
		const val TEXT_RUNS = 30
		const val TEXT_BRUSH = 700
		const val IMAGE_CACHE_POLICY = 225
		const val IMAGE_REQUEST = 240
		const val IMAGE_SOURCE = 31
		const val OBJECT_FIT = 32
		const val GRAYSCALE = 33
		const val IMAGE_SOURCE_RECT = 229
		const val SVG_PRESERVES_COLORS = 241
		const val SVG_OBJECT_FIT = 242
		const val ELLIPSIS_PLACE = 243
		const val FONT_FEATURE_SETTINGS = 244
		const val FONT_VARIATION_SETTINGS = 245
		const val SELECTION_ACTIONS = 246
		const val BLUR_TILE_MODE = 247
		const val SVG_DOCUMENT = 34
		const val SVG_PATH = 35
		const val MARGIN_TOP = 40
		const val MARGIN_RIGHT = 41
		const val MARGIN_BOTTOM = 42
		const val MARGIN_LEFT = 43
		const val COLUMN_GAP = 44
		const val ROW_GAP = 45
		const val ALIGN_ITEMS = 46
		const val ALIGN_SELF = 47
		const val ALIGN_CONTENT = 48
		const val JUSTIFY_CONTENT = 49
		const val FLEX_WRAP = 50
		const val FLEX_BASIS = 51
		const val MIN_WIDTH = 52
		const val MIN_HEIGHT = 53
		const val MAX_WIDTH = 54
		const val MAX_HEIGHT = 55
		const val ASPECT_RATIO = 56
		const val POSITION = 57
		const val INSET_TOP = 58
		const val INSET_RIGHT = 59
		const val INSET_BOTTOM = 60
		const val INSET_LEFT = 61
		const val BORDER_TOP_WIDTH = 62
		const val BORDER_RIGHT_WIDTH = 63
		const val BORDER_BOTTOM_WIDTH = 64
		const val BORDER_LEFT_WIDTH = 65
		const val BORDER_COLOR = 66
		const val OPACITY = 67
		const val BOX_SHADOWS = 68
		const val HIDDEN = 69
		const val FOCUSABLE = 70
		const val HINT = 71
		const val MULTI_LINE = 72
		const val INPUT_TYPE = 73
		const val IME_ACTION = 74
		const val BACK_HANDLER = 75
		const val CURSOR_COLOR = 76
		const val SELECTION_COLOR = 77
		const val READ_ONLY = 78
		const val INPUT_DISABLED = 79
		const val AVOID_KEYBOARD = 80
		const val SCROLL_VALUES = 81
		const val PRESS_VALUES = 82
		const val DRAG = 83
		const val BACK_VALUE = 84
		const val STATE_DESCRIPTION = 85
		const val SELECTABLE_GROUP = 86
		const val FOCUSED = 87
		const val DUPLICATES_PARENT_STATE = 88
		const val DEFAULT_FOCUS_HIGHLIGHT = 89
		const val OCCLUDE = 90
		const val LONG_PRESSABLE = 91
		const val DOUBLE_TAPPABLE = 92
		const val DRAG_ACROSS = 93
		const val TAB_INDEX = 94
		const val TAB_GROUP = 95
		const val TAB_STOP = 96
		const val PINCH = 97
		const val HOVERED = 98
		const val REPORTS_HOVER = 99
		const val GRID_COLUMNS = 100
		const val GRID_ROWS = 101
		const val GRID_COLUMN_START = 102
		const val GRID_COLUMN_END = 103
		const val GRID_ROW_START = 104
		const val GRID_ROW_END = 105
		const val RAW_POINTER = 106
		const val HIT_SLOP = 107
		const val TOP_LEFT_RADIUS = 200
		const val TOP_RIGHT_RADIUS = 201
		const val BOTTOM_RIGHT_RADIUS = 202
		const val BOTTOM_LEFT_RADIUS = 203
		const val SAFE_AREA_PADDING = 204
		const val TRANSLATE_X = 205
		const val TRANSLATE_Y = 206
		const val TRANSLATE_X_RELATIVE_TO = 227
		const val TRANSLATE_Y_RELATIVE_TO = 228
		const val SCALE_X = 207
		const val SCALE_Y = 208
		const val ROTATION = 209
		const val TRANSITIONS = 210
		const val PRESSED = 211
		const val EXIT = 212
		const val TOUCH_TARGET = 213
		const val ELEVATION = 214
		const val OVERFLOW_X = 215
		const val OVERFLOW_Y = 216
		const val BORDER_OVERLAY = 217
		const val ACCESSIBILITY_ERROR = 218
		const val ACCESSIBILITY_HIDDEN = 219
		const val HINT_COLOR = 220
		const val BORDER_GAP_EDGE = 221
		const val BORDER_GAP_START = 222
		const val BORDER_GAP_LENGTH = 223
		const val REPORTS_IMAGE_LOAD = 224
		const val AUTO_MIRRORED = 226
		const val BACKGROUND_BRUSH = 701
		const val BORDER_BRUSH = 702
		const val MASK_BRUSH = 780
		const val LAYER = 781
		const val BLEND_MODE = 782
		const val COLOR_MATRIX = 783
		const val CONTENT_DRAWING = 784
		const val BORDER_DASHED = 785
		const val INSET_SHADOWS = 786
		const val POINTER_ICON = 787
		const val SCROLLBAR_WIDTH = 788
		const val CLIP_SHAPE = 231
		const val BLUR = 232
		const val AUTOFILL_HINTS = 233
		const val CLICKABLE_RANGES = 234
		const val SELECTABLE = 235
		const val TEST_TAG = 236
		const val INPUT_MASK = 237
		const val INLINE_AT = 238
		const val LONG_PRESS_RANGES = 239
		const val DEBUG_NAME = 250
		const val SCROLLBAR_COLOR = 255
		const val CLICK_LABEL = 260
		const val LONG_PRESS_LABEL = 261
		const val KEYBOARD_FLAGS = 262
		const val ANDROID_INPUT_TYPE_FLAGS = 263
		const val ANDROID_IME_FLAGS = 264
		const val MAX_LENGTH = 265
		const val ALLOWED_CHARACTERS = 266
		const val RECEIVED_CONTENT_TYPES = 267
		const val TEXT_INPUT_CUSTOMIZERS = 268
		const val NATIVE_VIEW_NAME = 500
		const val RIPPLE = 501
		const val OVERLAY_MODAL = 502
		const val ANCHOR_SIDE = 503
		const val ANCHOR_ALIGN = 504
		const val OVERLAY_ORDER = 505
		const val OVERLAY_EDGE_MARGIN_X = 506
		const val OVERLAY_EDGE_MARGIN_Y = 507
		const val NATIVE_VIEW_ARGUMENTS = 508
		const val RIPPLE_UNBOUNDED = 509
		const val VIEW_DECORATORS = 510
		const val RENDER_EFFECT = 511
		const val ACCESSIBILITY_LABEL = 600
		const val ACCESSIBILITY_ROLE = 601
		const val CHECKED = 602
		const val SELECTED = 603
		const val EXPANDED = 604
		const val DISABLED = 605
		const val VALUE_RANGE = 606
		const val ADJUSTABLE = 607
		const val LIVE_REGION = 608
		const val REPORTS_LAYOUT = 609
		const val DISPLAY_LIST = 610
		const val LETTER_SPACING = 611
		const val PANE_TITLE = 612
		const val DISMISSABLE = 613
		const val TRACKED_FRAME = 614
		const val FRAME_LENGTHS = 615
		const val ROW_HEIGHT_ESTIMATE = 616
		const val LIST_AXIS = 617
		const val LIST_LANES = 618
		const val LIST_STAGGERED = 619
		const val LIST_REFRESHABLE = 620
		const val LIST_REFRESHING = 621
		const val LIST_STICKY_HEADERS = 622
		const val LIST_PAGED = 623
		const val LIST_ANIMATED = 624
		const val LIST_REORDERABLE = 625
		const val SCROLL_SNAP_OFFSETS = 626
		const val REPORTS_LAYOUT_IN_WINDOW = 627
		const val LIST_REFRESH_OFFSET = 628
		const val LIST_REFRESH_COLOR = 629
		const val LIST_REFRESH_CONTAINER_COLOR = 630
		const val LIST_REORDERABLE_ROWS = 631
		const val DRAG_HANDLE = 632
		const val LIST_REFRESH_LABEL = 633
		const val LIST_FULL_SPAN_ROWS = 634
		const val NATIVE_VIEW_KEY = 635
		const val LIST_LANE_GAP = 636
		const val LIST_CONTENT_PADDING_START = 637
		const val LIST_CONTENT_PADDING_END = 638
		const val CUSTOM_ACTIONS = 639
		const val ROLE_DESCRIPTION = 640
		const val MERGE_DESCENDANTS = 641
		const val TRAVERSAL_BEFORE = 642
		const val TRAVERSAL_AFTER = 643
		const val COLLECTION_INFO = 644
		const val COLLECTION_ITEM_INFO = 645
		const val LIST_CONTENT_PADDING_ALONG_START = 646
		const val LIST_CONTENT_PADDING_ALONG_END = 647
		const val LIST_ITEM_GAP = 648
		const val LIST_OVERSCROLL = 649
		const val LIST_NESTED_SCROLLING = 650
		const val LIST_SNAP = 651
		const val LIST_SCROLL_STATE_REPORTED = 652
		const val LIST_REFRESH_VALUES = 653
		const val LIST_REFRESH_INDICATOR = 654
		const val OVERLAY_TRAPS_FOCUS = 655
		const val ANCHOR_OFFSET_ALONG = 656
		const val ANCHOR_OFFSET_AWAY = 657
		const val OVERLAY_Z_INDEX = 658
		const val LIST_FOLLOWS_END = 659
		const val REPORTS_SCROLL_LAYOUT = 741
		const val UNDERLINE = 720
		const val STRIKETHROUGH = 721
		const val ELLIPSIS_TEXT = 722
		const val REPORTS_TEXT_LAYOUT = 723
		const val REPORTS_SELECTION_LAYOUT = 724
		const val TEXT_DIRECTION = 725
		const val TEXT_HYPHENS = 726
		const val TEXT_LINE_BREAK = 727
	}

	object LengthTag {
		const val AUTO = 0
		const val DP = 1
		const val FRACTION = 2
	}

	object Display {
		const val BLOCK = 0
		const val FLEX = 1
		const val NONE = 2
		const val GRID = 3
	}

	object GridPlacementTag {
		const val AUTO = 0
		const val LINE = 1
		const val SPAN = 2
	}

	object FlexDirection {
		const val ROW = 0
		const val COLUMN = 1
		const val ROW_REVERSE = 2
		const val COLUMN_REVERSE = 3
	}

	object FlexWrap {
		const val NO_WRAP = 0
		const val WRAP = 1
		const val WRAP_REVERSE = 2
	}

	object AlignItems {
		const val START = 0
		const val END = 1
		const val FLEX_START = 2
		const val FLEX_END = 3
		const val CENTER = 4
		const val BASELINE = 5
		const val STRETCH = 6
	}

	object AlignContent {
		const val START = 0
		const val END = 1
		const val FLEX_START = 2
		const val FLEX_END = 3
		const val CENTER = 4
		const val STRETCH = 5
		const val SPACE_BETWEEN = 6
		const val SPACE_EVENLY = 7
		const val SPACE_AROUND = 8
	}

	object Position {
		const val RELATIVE = 0
		const val ABSOLUTE = 1
	}

	object Overflow {
		const val VISIBLE = 0
		const val CLIP = 1
		const val HIDDEN = 2
		const val SCROLL = 3
	}

	object Edge {
		const val TOP = 0
		const val RIGHT = 1
		const val BOTTOM = 2
		const val LEFT = 3
	}

	object PointerEvents {
		const val NONE = 0
		const val EDGES = 1
		const val ALL = 2
	}

	object AnchorSide {
		const val TOP = 0
		const val RIGHT = 1
		const val BOTTOM = 2
		const val LEFT = 3
	}

	object AnchorAlign {
		const val START = 0
		const val CENTER = 1
		const val END = 2
	}

	object FrameQuantity {
		const val LEFT = 0
		const val WIDTH = 1
		const val HEIGHT = 2
	}

	object ListAlignment {
		const val TOP = 0
		const val BOTTOM = 1
	}

	object ListSnap {
		const val NONE = 0
		const val START = 1
		const val CENTER = 2
		const val END = 3
	}

	object RevealAt {
		const val NEAREST = 0
		const val START = 1
		const val CENTER = 2
		const val END = 3
	}

	object TextAlign {
		const val START = 0
		const val CENTER = 1
		const val END = 2
		const val JUSTIFY = 3
	}

	object TextDirection {
		const val CONTENT = 0
		const val LEFT_TO_RIGHT = 1
		const val RIGHT_TO_LEFT = 2
		const val LAYOUT = 3
	}

	object LineBreak {
		const val SIMPLE = 0
		const val HIGH_QUALITY = 1
		const val BALANCED = 2
	}

	object ObjectFit {
		const val FILL = 0
		const val CONTAIN = 1
		const val COVER = 2
		const val SCALE_DOWN = 3
		const val NONE = 4
	}

	object EllipsisPlace {
		const val END = 0
		const val START = 1
		const val MIDDLE = 2
	}

	object TileMode {
		const val DECAL = 0
		const val CLAMP = 1
		const val REPEAT = 2
		const val MIRROR = 3
	}

	object BlendMode {
		const val CLEAR = 0
		const val SOURCE = 1
		const val DESTINATION = 2
		const val SOURCE_OVER = 3
		const val DESTINATION_OVER = 4
		const val SOURCE_IN = 5
		const val DESTINATION_IN = 6
		const val SOURCE_OUT = 7
		const val DESTINATION_OUT = 8
		const val SOURCE_ATOP = 9
		const val DESTINATION_ATOP = 10
		const val XOR = 11
		const val PLUS = 12
		const val MODULATE = 13
		const val SCREEN = 14
		const val OVERLAY = 15
		const val DARKEN = 16
		const val LIGHTEN = 17
		const val COLOR_DODGE = 18
		const val COLOR_BURN = 19
		const val HARD_LIGHT = 20
		const val SOFT_LIGHT = 21
		const val DIFFERENCE = 22
		const val EXCLUSION = 23
		const val MULTIPLY = 24
		const val HUE = 25
		const val SATURATION = 26
		const val COLOR = 27
		const val LUMINOSITY = 28
	}

	object InlineAlignment {
		const val CENTER = 0
		const val BASELINE = 1
		const val TOP = 2
		const val BOTTOM = 3
	}

	object ImageCachePolicy {
		const val MEMORY_AND_DISK = 0
		const val MEMORY = 1
		const val DISK = 2
		const val NONE = 3
	}

	object InputType {
		const val TEXT = 0
		const val PASSWORD = 1
		const val EMAIL = 2
		const val NUMBER = 3
		const val PHONE = 4
		const val URI = 5
	}

	object ImeAction {
		const val DONE = 0
		const val GO = 1
		const val NEXT = 2
		const val PREVIOUS = 3
		const val SEARCH = 4
		const val SEND = 5
	}

	object KeyboardFlag {
		const val DECIMAL_NUMBERS = 0
		const val SIGNED_NUMBERS = 1
		const val CAPITALIZE_CHARACTERS = 2
		const val CAPITALIZE_WORDS = 3
		const val CAPITALIZE_SENTENCES = 4
		const val AUTOCORRECT = 5
		const val NO_SUGGESTIONS = 6
		const val VISIBLE_PASSWORD = 7
		const val NO_PERSONALIZED_LEARNING = 8
	}

	object ClickSource {
		const val TOUCH = 0
		const val KEYBOARD = 1
		const val ACCESSIBILITY = 2
	}

	object PointerIcon {
		const val ARROW = 0
		const val CONTEXT_MENU = 1
		const val HAND = 2
		const val CROSSHAIR = 7
		const val TEXT = 8
		const val VERTICAL_TEXT = 9
		const val ALIAS = 10
		const val COPY = 11
		const val NO_DROP = 12
		const val HORIZONTAL_DOUBLE_ARROW = 14
		const val VERTICAL_DOUBLE_ARROW = 15
		const val TOP_RIGHT_DIAGONAL_DOUBLE_ARROW = 16
		const val TOP_LEFT_DIAGONAL_DOUBLE_ARROW = 17
		const val GRAB = 20
		const val GRABBING = 21
	}

	object PointerPhase {
		const val DOWN = 0
		const val MOVE = 1
		const val UP = 2
		const val CANCEL = 3
		const val HOVER = 4
	}

	object RawPointer {
		const val OFF = 0
		const val OBSERVE = 1
		const val CLAIM = 2
		const val CLAIM_AFTER_LONG_PRESS = 3
	}

	object LongPress {
		const val OFF = 0
		const val OWN = 1
		const val AROUND = 2
	}

	object PointerAction {
		const val DOWN = 0
		const val MOVE = 1
		const val UP = 2
		const val CANCEL = 3
		const val HOVER = 4
		const val SCROLL = 5
		const val LONG_PRESS = 6
	}

	object PointerTool {
		const val UNKNOWN = 0
		const val FINGER = 1
		const val STYLUS = 2
		const val MOUSE = 3
		const val ERASER = 4
	}

	object ImageLoad {
		const val LOADING = 0
		const val LOADED = 1
		const val FAILED = 2
	}

	object Role {
		const val BUTTON = 0
		const val CHECKBOX = 1
		const val SWITCH = 2
		const val RADIO_BUTTON = 3
		const val SLIDER = 4
		const val PROGRESS_INDICATOR = 5
		const val IMAGE = 6
		const val HEADING = 7
		const val TAB = 8
	}

	object Toggled {
		const val FALSE = 0
		const val TRUE = 1
		const val MIXED = 2
	}

	object LiveRegion {
		const val OFF = 0
		const val POLITE = 1
		const val ASSERTIVE = 2
	}

	object AccessibilityAction {
		const val SET_VALUE = 0
		const val INCREMENT = 1
		const val DECREMENT = 2
		const val DISMISS = 3
	}

	object DrawCommand {
		const val FILL = 0
		const val STROKE = 1
		const val CLIP = 2
		const val TRANSFORM = 3
		const val END = 4
		const val QUAD = 5
		const val TEXT = 6
		const val IMAGE = 7
		const val CLIP_PATH = 8
		const val LAYER = 9
		const val CUSTOM = 10
		const val BLEND = 11
		const val CONTENT = 12
		const val STYLED_QUAD = 13
		const val DROP_SHADOW = 14
		const val INSET_SHADOW = 15
	}

	object FillRule {
		const val EVEN_ODD = 0
		const val NON_ZERO = 1
	}

	object LineCap {
		const val BUTT = 0
		const val SQUARE = 1
		const val ROUND = 2
	}

	object LineJoin {
		const val MITER = 0
		const val ROUND = 1
		const val BEVEL = 2
	}

	object BrushKind {
		const val SOLID = 0
		const val LINEAR = 1
		const val RADIAL = 2
		const val IMAGE = 3
		const val LINEAR_BETWEEN = 4
		const val SWEEP = 5
		const val OFFSETS = 6
		const val PATTERN = 7
	}

	object PatternShape {
		const val SLASH = 0
		const val CHECKERBOARD = 1
	}

	object PathSegment {
		const val MOVE_TO = 0
		const val LINE_TO = 1
		const val QUAD_TO = 2
		const val CUBIC_TO = 3
		const val CLOSE = 4
	}

	object RadialShape {
		const val CIRCLE = 0
		const val ELLIPSE = 1
	}

	object RadialSize {
		const val BOX = 0
		const val FARTHEST_CORNER = 1
	}

	object TimingKind {
		const val TWEEN = 0
		const val SPRING = 1
	}

	object TravelUnit {
		const val DP = 0
		const val OWN_SIZE = 1
	}

	object DragKind {
		const val MOVEMENT = 0
		const val POSITION = 1
		const val STEPS = 2
	}

	object ContentScroll {
		const val NEVER = 0
		const val START = 1
		const val END = 2
	}

	object SystemBarIcons {
		const val DARK = 0
		const val LIGHT = 1
	}

	/**
	 * A part of a text that is drawn in another style than the text's own, or as an image
	 * in its place, from [start] to [end] in UTF-16 code units. A field that is null leaves
	 * the run what the text's prop of that name gives it.
	 */
	data class TextRun(
		val start: Int,
		val end: Int,
		val textColor: Int?,
		val textBackground: Int?,
		val fontWeight: Float?,
		val fontItalic: Boolean?,
		val fontFamily: String?,
		val underline: TextDecoration?,
		val strikethrough: TextDecoration?,
		val image: InlineImage?,
		val brush: Brush?,
		val shadows: List<TextShadow>,
		val fontFeatures: String?,
		val textSize: Float?,
		val baselineShift: Float?,
		val letterSpacing: Float?,
	)

	internal fun readTextRun(buffer: ByteBuffer) =
		TextRun(
			buffer.getInt(),
			buffer.getInt(),
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			if (buffer.get().toInt() != 0) buffer.get().toInt() != 0 else null,
			if (buffer.get().toInt() != 0) readString(buffer) else null,
			if (buffer.get().toInt() != 0) readTextDecoration(buffer) else null,
			if (buffer.get().toInt() != 0) readTextDecoration(buffer) else null,
			if (buffer.get().toInt() != 0) readInlineImage(buffer) else null,
			if (buffer.get().toInt() != 0) readBrush(buffer) else null,
			readTextShadows(buffer),
			if (buffer.get().toInt() != 0) readString(buffer) else null,
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
		)

	/**
	 * A line that is drawn under or through letters, [thickness] dp thick, in [color] or, if that is
	 * null, the letters' own.
	 */
	data class TextDecoration(
		val thickness: Float,
		val color: Int?,
		val wavy: Boolean,
	)

	internal fun readTextDecoration(buffer: ByteBuffer) =
		TextDecoration(
			buffer.getFloat(),
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			buffer.get().toInt() != 0,
		)

	/**
	 * An image that is drawn in the place of a part of a text, [width] by [height] dp.
	 */
	data class InlineImage(
		val source: String,
		val width: Float?,
		val height: Float,
		val fontScaled: Boolean,
		val background: Int?,
		val overlay: Boolean,
		val alignment: Int,
		val stack: ImageStack?,
	)

	internal fun readInlineImage(buffer: ByteBuffer) =
		InlineImage(
			readString(buffer),
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			buffer.getFloat(),
			buffer.get().toInt() != 0,
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			buffer.get().toInt() != 0,
			buffer.get().toInt(),
			if (buffer.get().toInt() != 0) readImageStack(buffer) else null,
		)

	/**
	 * The [layers] that are drawn over an inline image, which takes the room of them all if [fitted].
	 */
	data class ImageStack(
		val layers: List<ImageLayer>,
		val fitted: Boolean,
	)

	internal fun readImageStack(buffer: ByteBuffer) =
		ImageStack(
			readImageLayers(buffer),
			buffer.get().toInt() != 0,
		)

	/**
	 * An image that is drawn over an inline image, whose [AnchorAlign]s [across] and [down] line up
	 * with its own.
	 */
	data class ImageLayer(
		val source: String,
		val width: Float?,
		val height: Float,
		val background: Int?,
		val across: Int,
		val down: Int,
		val offsetX: Float,
		val offsetY: Float,
	)

	internal fun readImageLayer(buffer: ByteBuffer) =
		ImageLayer(
			readString(buffer),
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			buffer.getFloat(),
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			buffer.get().toInt(),
			buffer.get().toInt(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * The color [color] at [at] along a gradient.
	 */
	data class ColorStop(
		val at: Float,
		val color: Int,
	)

	internal fun readColorStop(buffer: ByteBuffer) =
		ColorStop(
			buffer.getFloat(),
			buffer.getInt(),
		)

	/**
	 * A shadow that the letters of a run cast, with its lengths in dp.
	 */
	data class TextShadow(
		val color: Int,
		val offsetX: Float,
		val offsetY: Float,
		val blur: Float,
	)

	internal fun readTextShadow(buffer: ByteBuffer) =
		TextShadow(
			buffer.getInt(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * A part of a text, from [start] to [end] in UTF-16 code units.
	 */
	data class TextRange(
		val start: Int,
		val end: Int,
	)

	internal fun readTextRange(buffer: ByteBuffer) =
		TextRange(
			buffer.getInt(),
			buffer.getInt(),
		)

	private fun readTextRuns(buffer: ByteBuffer): List<TextRun> =
		List(buffer.getInt()) { readTextRun(buffer) }

	private fun readImageLayers(buffer: ByteBuffer): List<ImageLayer> =
		List(buffer.getInt()) { readImageLayer(buffer) }

	private fun readColorStops(buffer: ByteBuffer): List<ColorStop> =
		List(buffer.getInt()) { readColorStop(buffer) }

	private fun readTextShadows(buffer: ByteBuffer): List<TextShadow> =
		List(buffer.getInt()) { readTextShadow(buffer) }

	private fun readTextRanges(buffer: ByteBuffer): List<TextRange> =
		List(buffer.getInt()) { readTextRange(buffer) }

	/**
	 * A shadow of a box, in the color [color], with its lengths in dp.
	 */
	data class BoxShadow(
		val color: Int,
		val offsetX: Float,
		val offsetY: Float,
		val blur: Float,
		val spread: Float,
	)

	internal fun readBoxShadow(buffer: ByteBuffer) =
		BoxShadow(
			buffer.getInt(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	private fun readBoxShadows(buffer: ByteBuffer): List<BoxShadow> =
		List(buffer.getInt()) { readBoxShadow(buffer) }

	/**
	 * How a number moves to a new one: a [TimingKind.TWEEN] over [duration] milliseconds along the
	 * cubic Bézier curve through ([x1], [y1]) and ([x2], [y2]), or a [TimingKind.SPRING] of
	 * [stiffness] and [dampingRatio].
	 */
	data class Timing(
		val kind: Int,
		val duration: Float,
		val x1: Float,
		val y1: Float,
		val x2: Float,
		val y2: Float,
		val stiffness: Float,
		val dampingRatio: Float,
		val delay: Float,
	)

	internal fun readTiming(buffer: ByteBuffer) =
		Timing(
			buffer.get().toInt(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * How [prop] moves to each new value.
	 */
	data class Transition(
		val prop: Int,
		val timing: Timing,
	)

	internal fun readTransition(buffer: ByteBuffer) =
		Transition(
			buffer.getShort().toInt() and 0xFFFF,
			readTiming(buffer),
		)

	private fun readTransitions(buffer: ByteBuffer): List<Transition> =
		List(buffer.getInt()) { readTransition(buffer) }

	/**
	 * A length of [prop] that is [scale] times the [FrameQuantity] [quantity] of the laid-out frame
	 * that [frame] names, in dp, plus [offset] dp.
	 */
	data class FrameLength(
		val prop: Int,
		val frame: Int,
		val quantity: Int,
		val scale: Float,
		val offset: Float,
	)

	internal fun readFrameLength(buffer: ByteBuffer) =
		FrameLength(
			buffer.getShort().toInt() and 0xFFFF,
			buffer.getInt(),
			buffer.get().toInt(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	private fun readFrameLengths(buffer: ByteBuffer): List<FrameLength> =
		List(buffer.getInt()) { readFrameLength(buffer) }

	/**
	 * What a canvas draws: [count] commands, as the wire encodes them in [commands], recorded for a
	 * canvas [width] by [height] dp.
	 */
	class DisplayList(val width: Float, val height: Float, val count: Int, val commands: ByteArray) {
		companion object {
			val NONE = DisplayList(0f, 0f, 0, ByteArray(0))
		}
	}

	internal fun readDisplayList(buffer: ByteBuffer): DisplayList {
		val width = buffer.getFloat()
		val height = buffer.getFloat()
		val count = buffer.getInt()
		val commands = ByteArray(buffer.getInt())
		buffer.get(commands)
		return DisplayList(width, height, count, commands)
	}

	/**
	 * How an outline is stroked, apart from its dash lengths, with its lengths in dp.
	 */
	data class Stroke(
		val width: Float,
		val cap: Int,
		val join: Int,
		val miterLimit: Float,
		val trimStart: Float,
		val trimEnd: Float,
		val dashPhase: Float,
	)

	internal fun readStroke(buffer: ByteBuffer) =
		Stroke(
			buffer.getFloat(),
			buffer.get().toInt(),
			buffer.get().toInt(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * Where a radial gradient goes out from, in fractions of its box's width and height, and how far,
	 * as the [RadialShape] [shape] and the [RadialSize] [size] measure [radius] from the box.
	 */
	data class BrushCircle(
		val centerX: Float,
		val centerY: Float,
		val radius: Float,
		val shape: Int,
		val size: Int,
	)

	internal fun readBrushCircle(buffer: ByteBuffer) =
		BrushCircle(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.get().toInt(),
			buffer.get().toInt(),
		)

	/**
	 * The line a gradient goes along, from ([startX], [startY]) at 0 to ([endX], [endY]) at 1, in fractions
	 * of its box's width and height.
	 */
	data class BrushLine(
		val startX: Float,
		val startY: Float,
		val endX: Float,
		val endY: Float,
	)

	internal fun readBrushLine(buffer: ByteBuffer) =
		BrushLine(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * Where a sweep gradient turns about, in fractions of its box's width and height, and the angle it
	 * starts at, [startAngle] degrees clockwise from up.
	 */
	data class BrushSweep(
		val centerX: Float,
		val centerY: Float,
		val startAngle: Float,
	)

	internal fun readBrushSweep(buffer: ByteBuffer) =
		BrushSweep(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * The box that a brush fills, in dp, in the coordinates of what it is drawn in.
	 */
	data class BrushArea(
		val x: Float,
		val y: Float,
		val width: Float,
		val height: Float,
	)

	internal fun readBrushArea(buffer: ByteBuffer) =
		BrushArea(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * How an image brush draws its image in its box: fitted as the [ObjectFit] [fit] says, with what
	 * the [TileMode] [tile] says past its edges, at [opacity] from 0 to 1.
	 */
	data class BrushImage(
		val fit: Int,
		val tile: Int,
		val opacity: Float,
	)

	internal fun readBrushImage(buffer: ByteBuffer) =
		BrushImage(
			buffer.get().toInt(),
			buffer.get().toInt(),
			buffer.getFloat(),
		)

	/**
	 * What a pattern brush repeats from the top left of its box, a [PatternShape] in [color]: stripes that
	 * are [size] dp wide along the box with [gap] dp between them, or squares with sides of [size].
	 */
	data class BrushPattern(
		val shape: Int,
		val color: Int,
		val size: Float,
		val gap: Float,
	)

	internal fun readBrushPattern(buffer: ByteBuffer) =
		BrushPattern(
			buffer.get().toInt(),
			buffer.getInt(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * A rectangle that what is drawn is clipped to, in dp.
	 */
	data class ClipRect(
		val x: Float,
		val y: Float,
		val width: Float,
		val height: Float,
	)

	internal fun readClipRect(buffer: ByteBuffer) =
		ClipRect(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * A change of coordinates: a point is scaled, then rotated [rotation] degrees clockwise, about
	 * ([originX], [originY]), then translated, all in dp.
	 */
	data class Transform(
		val translateX: Float,
		val translateY: Float,
		val rotation: Float,
		val scaleX: Float,
		val scaleY: Float,
		val originX: Float,
		val originY: Float,
	)

	internal fun readTransform(buffer: ByteBuffer) =
		Transform(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * A rectangle with rounded corners and a border, in dp, drawn as a node's box is, with its
	 * colors as `0xRRGGBBAA`.
	 */
	data class Quad(
		val x: Float,
		val y: Float,
		val width: Float,
		val height: Float,
		val topLeftRadius: Float,
		val topRightRadius: Float,
		val bottomRightRadius: Float,
		val bottomLeftRadius: Float,
		val background: Int,
		val borderTopWidth: Float,
		val borderRightWidth: Float,
		val borderBottomWidth: Float,
		val borderLeftWidth: Float,
		val borderColor: Int,
	)

	internal fun readQuad(buffer: ByteBuffer) =
		Quad(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getInt(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getInt(),
		)

	/**
	 * A shadow of a rectangle with rounded corners, in the color [color], in dp.
	 */
	data class QuadShadow(
		val x: Float,
		val y: Float,
		val width: Float,
		val height: Float,
		val topLeftRadius: Float,
		val topRightRadius: Float,
		val bottomRightRadius: Float,
		val bottomLeftRadius: Float,
		val color: Int,
		val offsetX: Float,
		val offsetY: Float,
		val blur: Float,
		val spread: Float,
	)

	internal fun readQuadShadow(buffer: ByteBuffer) =
		QuadShadow(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getInt(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * How a line of text is drawn: [anchor] of its width left of [x] dp, the middle of its font's height at
	 * [y] dp, [size] sp, [weight] from 1 to 1000 and [letterSpacing] in ems, with its color as `0xRRGGBBAA`.
	 */
	data class TextLine(
		val x: Float,
		val y: Float,
		val anchor: Float,
		val size: Float,
		val weight: Float,
		val letterSpacing: Float,
		val color: Int,
		val italic: Boolean,
		val underline: Boolean,
		val strikethrough: Boolean,
	)

	internal fun readTextLine(buffer: ByteBuffer) =
		TextLine(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getInt(),
			buffer.get().toInt() != 0,
			buffer.get().toInt() != 0,
			buffer.get().toInt() != 0,
		)

	/**
	 * A rectangle, in dp, that an image is fitted to as the [ObjectFit] [fit] says and cut to the rounded
	 * corners of.
	 */
	data class ImageRect(
		val x: Float,
		val y: Float,
		val width: Float,
		val height: Float,
		val topLeftRadius: Float,
		val topRightRadius: Float,
		val bottomRightRadius: Float,
		val bottomLeftRadius: Float,
		val fit: Int,
		val grayscale: Boolean,
	)

	internal fun readImageRect(buffer: ByteBuffer) =
		ImageRect(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.get().toInt(),
			buffer.get().toInt() != 0,
		)

	/**
	 * A rectangle, in dp, that a command the app's own code on the host registered draws in.
	 */
	data class CommandRect(
		val x: Float,
		val y: Float,
		val width: Float,
		val height: Float,
	)

	internal fun readCommandRect(buffer: ByteBuffer) =
		CommandRect(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * What each field of each struct in a display list's commands is, in order: `n` a number, `z` a number
	 * that is held at 0 where a transition moves it below 0 and `c` a color, each four bytes, and `b` a byte
	 * that is a code or a flag.
	 */
	object Fields {
		const val STROKE = "zbbznnn"
		const val BRUSH_CIRCLE = "nnzbb"
		const val BRUSH_LINE = "nnnn"
		const val BRUSH_SWEEP = "nnn"
		const val BRUSH_AREA = "nnnn"
		const val BRUSH_IMAGE = "bbn"
		const val BRUSH_PATTERN = "bczz"
		const val CLIP_RECT = "nnzz"
		const val TRANSFORM = "nnnnnnn"
		const val QUAD = "nnzzzzzzczzzzc"
		const val QUAD_SHADOW = "nnzzzzzzcnnzn"
		const val TEXT_LINE = "nnnznncbbb"
		const val IMAGE_RECT = "nnzzzzzzbb"
		const val COMMAND_RECT = "nnzz"
	}

	/**
	 * How a canvas's drawing moves over an interval between two stops of the drawings it is
	 * bound to: along the cubic Bézier curve from (0, 0) to (1, 1) through ([x1], [y1]) and
	 * ([x2], [y2]).
	 */
	data class Easing(
		val x1: Float,
		val y1: Float,
		val x2: Float,
		val y2: Float,
	)

	internal fun readEasing(buffer: ByteBuffer) =
		Easing(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * The shape inside [segments], by the [FillRule] [rule], in a box [width] by [height], which it is
	 * stretched with.
	 */
	data class Outline(
		val width: Float,
		val height: Float,
		val rule: Int,
		val segments: Path,
	)

	internal fun readOutline(buffer: ByteBuffer) =
		Outline(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.get().toInt(),
			readPath(buffer),
		)
	const val CUSTOM_ACTION_SEPARATOR = '\u001F'

	/**
	 * A value from [min] to [max], as a slider or a progress indicator has one.
	 */
	data class ValueRange(
		val min: Float,
		val max: Float,
		val value: Float,
	)

	internal fun readValueRange(buffer: ByteBuffer) =
		ValueRange(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/**
	 * A collection of [rows] rows and [columns] columns, as a grid or a table is.
	 */
	data class CollectionInfo(
		val rows: Int,
		val columns: Int,
	)

	internal fun readCollectionInfo(buffer: ByteBuffer) =
		CollectionInfo(
			buffer.getInt(),
			buffer.getInt(),
		)

	/**
	 * An item of a collection that starts at row [row] and column [column], from 0, covers [rowSpan]
	 * rows and [columnSpan] columns, and heads its row or column if [heading].
	 */
	data class CollectionItemInfo(
		val row: Int,
		val rowSpan: Int,
		val column: Int,
		val columnSpan: Int,
		val heading: Boolean,
	)

	internal fun readCollectionItemInfo(buffer: ByteBuffer) =
		CollectionItemInfo(
			buffer.getInt(),
			buffer.getInt(),
			buffer.getInt(),
			buffer.getInt(),
			buffer.get().toInt() != 0,
		)

	/**
	 * A drag that a node declares, which moves the value [value] from [min] to [max] as the finger
	 * moves [travel] [TravelUnit]s along [axis], by its movement or its position as [kind] says,
	 * and settles it on one of [snapPoints] with [settle], as [velocityThreshold] and
	 * [positionalThreshold] choose, or has it coast with the friction [coast] if it has none,
	 * leaving the touch to content inside the node that scrolls while the value is at the bound
	 * [scrollsContentAt] names.
	 */
	data class Drag(
		val kind: Int,
		val axis: Int,
		val value: Int,
		val min: Float,
		val max: Float,
		val travelUnit: Int,
		val travel: Float,
		val snapPoints: FloatArray,
		val settle: Timing,
		val scrollsContentAt: Int,
		val presses: IntArray,
		val velocityThreshold: Float?,
		val positionalThreshold: Float?,
		val coast: Float?,
		val afterLongPress: Boolean,
	)

	internal fun readDrag(buffer: ByteBuffer) =
		Drag(
			buffer.get().toInt(),
			buffer.get().toInt(),
			buffer.getInt(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.get().toInt(),
			buffer.getFloat(),
			FloatArray(buffer.getInt()) { buffer.getFloat() },
			readTiming(buffer),
			buffer.get().toInt(),
			IntArray(buffer.getInt()) { buffer.getInt() },
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			buffer.get().toInt() != 0,
		)

	/**
	 * A pinch that a node declares, which moves the value [scale] from [minScale] to [maxScale], the
	 * value [rotation] in degrees and the values [panX] and [panY] in dp with two fingers, each if it
	 * names one.
	 */
	data class Pinch(
		val scale: Int?,
		val minScale: Float,
		val maxScale: Float,
		val rotation: Int?,
		val panX: Int?,
		val panY: Int?,
		val minPanX: Float,
		val maxPanX: Float,
		val minPanY: Float,
		val maxPanY: Float,
		val coast: Float?,
	)

	internal fun readPinch(buffer: ByteBuffer) =
		Pinch(
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			buffer.getFloat(),
			buffer.getFloat(),
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
		)

	/**
	 * The part of an image that an image node shows, in the image's pixels from its top left
	 * corner.
	 */
	data class SourceRect(
		val x: Int,
		val y: Int,
		val width: Int,
		val height: Int,
	)

	internal fun readSourceRect(buffer: ByteBuffer) =
		SourceRect(
			buffer.getInt(),
			buffer.getInt(),
			buffer.getInt(),
			buffer.getInt(),
		)

	/**
	 * A single SVG path in its view box, which an SVG node draws directly as a vector in its
	 * `TextColor`.
	 */
	data class SvgPath(
		val minX: Float,
		val minY: Float,
		val width: Float,
		val height: Float,
		val data: String,
	)

	internal fun readSvgPath(buffer: ByteBuffer) =
		SvgPath(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			readString(buffer),
		)

	/**
	 * How far past each edge of a node's view, in dp, the view takes touches.
	 */
	data class HitSlop(
		val top: Float,
		val right: Float,
		val bottom: Float,
		val left: Float,
	)

	internal fun readHitSlop(buffer: ByteBuffer) =
		HitSlop(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.getFloat(),
		)

	/** Is given the value of each prop that a transition can move, as [PropReader] is. */
	abstract class AnimatedPropReader {
		abstract fun width(tag: Int, value: Float)
		abstract fun height(tag: Int, value: Float)
		abstract fun paddingTop(tag: Int, value: Float)
		abstract fun paddingRight(tag: Int, value: Float)
		abstract fun paddingBottom(tag: Int, value: Float)
		abstract fun paddingLeft(tag: Int, value: Float)
		abstract fun background(rgba: Int)
		abstract fun textColor(rgba: Int)
		abstract fun marginTop(tag: Int, value: Float)
		abstract fun marginRight(tag: Int, value: Float)
		abstract fun marginBottom(tag: Int, value: Float)
		abstract fun marginLeft(tag: Int, value: Float)
		abstract fun columnGap(tag: Int, value: Float)
		abstract fun rowGap(tag: Int, value: Float)
		abstract fun borderTopWidth(value: Float)
		abstract fun borderRightWidth(value: Float)
		abstract fun borderBottomWidth(value: Float)
		abstract fun borderLeftWidth(value: Float)
		abstract fun borderColor(rgba: Int)
		abstract fun opacity(value: Float)
		abstract fun topLeftRadius(value: Float)
		abstract fun topRightRadius(value: Float)
		abstract fun bottomRightRadius(value: Float)
		abstract fun bottomLeftRadius(value: Float)
		abstract fun translateX(tag: Int, value: Float)
		abstract fun translateY(tag: Int, value: Float)
		abstract fun scaleX(value: Float)
		abstract fun scaleY(value: Float)
		abstract fun rotation(value: Float)
		abstract fun elevation(value: Float)
		abstract fun borderGapStart(value: Float)
		abstract fun borderGapLength(value: Float)
		abstract fun blur(value: Float)

		/** Reads the value of prop [id] from [buffer], which is little-endian, and passes it on. */
		fun read(id: Int, buffer: ByteBuffer) {
			when (id) {
				PropId.WIDTH -> readLength(buffer) { tag, value -> width(tag, value) }
				PropId.HEIGHT -> readLength(buffer) { tag, value -> height(tag, value) }
				PropId.PADDING_TOP -> readLength(buffer) { tag, value -> paddingTop(tag, value) }
				PropId.PADDING_RIGHT -> readLength(buffer) { tag, value -> paddingRight(tag, value) }
				PropId.PADDING_BOTTOM -> readLength(buffer) { tag, value -> paddingBottom(tag, value) }
				PropId.PADDING_LEFT -> readLength(buffer) { tag, value -> paddingLeft(tag, value) }
				PropId.BACKGROUND -> background(buffer.getInt())
				PropId.TEXT_COLOR -> textColor(buffer.getInt())
				PropId.MARGIN_TOP -> readLength(buffer) { tag, value -> marginTop(tag, value) }
				PropId.MARGIN_RIGHT -> readLength(buffer) { tag, value -> marginRight(tag, value) }
				PropId.MARGIN_BOTTOM -> readLength(buffer) { tag, value -> marginBottom(tag, value) }
				PropId.MARGIN_LEFT -> readLength(buffer) { tag, value -> marginLeft(tag, value) }
				PropId.COLUMN_GAP -> readLength(buffer) { tag, value -> columnGap(tag, value) }
				PropId.ROW_GAP -> readLength(buffer) { tag, value -> rowGap(tag, value) }
				PropId.BORDER_TOP_WIDTH -> borderTopWidth(buffer.getFloat())
				PropId.BORDER_RIGHT_WIDTH -> borderRightWidth(buffer.getFloat())
				PropId.BORDER_BOTTOM_WIDTH -> borderBottomWidth(buffer.getFloat())
				PropId.BORDER_LEFT_WIDTH -> borderLeftWidth(buffer.getFloat())
				PropId.BORDER_COLOR -> borderColor(buffer.getInt())
				PropId.OPACITY -> opacity(buffer.getFloat())
				PropId.TOP_LEFT_RADIUS -> topLeftRadius(buffer.getFloat())
				PropId.TOP_RIGHT_RADIUS -> topRightRadius(buffer.getFloat())
				PropId.BOTTOM_RIGHT_RADIUS -> bottomRightRadius(buffer.getFloat())
				PropId.BOTTOM_LEFT_RADIUS -> bottomLeftRadius(buffer.getFloat())
				PropId.TRANSLATE_X -> readLength(buffer) { tag, value -> translateX(tag, value) }
				PropId.TRANSLATE_Y -> readLength(buffer) { tag, value -> translateY(tag, value) }
				PropId.SCALE_X -> scaleX(buffer.getFloat())
				PropId.SCALE_Y -> scaleY(buffer.getFloat())
				PropId.ROTATION -> rotation(buffer.getFloat())
				PropId.ELEVATION -> elevation(buffer.getFloat())
				PropId.BORDER_GAP_START -> borderGapStart(buffer.getFloat())
				PropId.BORDER_GAP_LENGTH -> borderGapLength(buffer.getFloat())
				PropId.BLUR -> blur(buffer.getFloat())
				else -> throw IllegalArgumentException("prop $id is not one that a transition can move")
			}
		}
	}

	private object SkipAnimated : AnimatedPropReader() {
		override fun width(tag: Int, value: Float) = Unit
		override fun height(tag: Int, value: Float) = Unit
		override fun paddingTop(tag: Int, value: Float) = Unit
		override fun paddingRight(tag: Int, value: Float) = Unit
		override fun paddingBottom(tag: Int, value: Float) = Unit
		override fun paddingLeft(tag: Int, value: Float) = Unit
		override fun background(rgba: Int) = Unit
		override fun textColor(rgba: Int) = Unit
		override fun marginTop(tag: Int, value: Float) = Unit
		override fun marginRight(tag: Int, value: Float) = Unit
		override fun marginBottom(tag: Int, value: Float) = Unit
		override fun marginLeft(tag: Int, value: Float) = Unit
		override fun columnGap(tag: Int, value: Float) = Unit
		override fun rowGap(tag: Int, value: Float) = Unit
		override fun borderTopWidth(value: Float) = Unit
		override fun borderRightWidth(value: Float) = Unit
		override fun borderBottomWidth(value: Float) = Unit
		override fun borderLeftWidth(value: Float) = Unit
		override fun borderColor(rgba: Int) = Unit
		override fun opacity(value: Float) = Unit
		override fun topLeftRadius(value: Float) = Unit
		override fun topRightRadius(value: Float) = Unit
		override fun bottomRightRadius(value: Float) = Unit
		override fun bottomLeftRadius(value: Float) = Unit
		override fun translateX(tag: Int, value: Float) = Unit
		override fun translateY(tag: Int, value: Float) = Unit
		override fun scaleX(value: Float) = Unit
		override fun scaleY(value: Float) = Unit
		override fun rotation(value: Float) = Unit
		override fun elevation(value: Float) = Unit
		override fun borderGapStart(value: Float) = Unit
		override fun borderGapLength(value: Float) = Unit
		override fun blur(value: Float) = Unit
	}

	/** Values of props that a transition can move, [size] of them, each a prop's id and its value. */
	class AnimatedValues(val size: Int, private val entries: ByteBuffer) {
		/** Reads each value in turn into [reader], and then calls [take]. */
		fun forEach(reader: AnimatedPropReader, take: () -> Unit) {
			val buffer = entries.duplicate().order(ByteOrder.LITTLE_ENDIAN)
			repeat(size) {
				reader.read(buffer.getShort().toInt() and 0xFFFF, buffer)
				take()
			}
		}

		companion object {
			val NONE = AnimatedValues(0, ByteBuffer.allocate(0))
		}
	}

	internal fun readAnimatedValues(buffer: ByteBuffer): AnimatedValues {
		val size = buffer.getInt()
		val start = buffer.position()
		repeat(size) { SkipAnimated.read(buffer.getShort().toInt() and 0xFFFF, buffer) }
		val entries = buffer.duplicate()
		entries.position(start)
		entries.limit(buffer.position())
		return AnimatedValues(size, entries.slice())
	}

	/**
	 * Asks how the text that the props after it describe is laid out: [width] device pixels wide, or if
	 * that is null as wide as it is in the room of [maxWidth] dp.
	 */
	data class TextLayoutRequest(
		val scaleFactor: Float,
		val fontScale: Float,
		val rightToLeft: Boolean,
		val width: Int?,
		val maxWidth: Float?,
		val imageWidths: IntArray,
		val line: Int?,
	)

	internal fun readTextLayoutRequest(buffer: ByteBuffer) =
		TextLayoutRequest(
			buffer.getFloat(),
			buffer.getFloat(),
			buffer.get().toInt() != 0,
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
			if (buffer.get().toInt() != 0) buffer.getFloat() else null,
			IntArray(buffer.getInt()) { buffer.getInt() },
			if (buffer.get().toInt() != 0) buffer.getInt() else null,
		)

	/** A line of a text, in dp from the top and the start of the text. */
	class LaidLine(
		val start: Int,
		val end: Int,
		val x: Float,
		val y: Float,
		val width: Float,
		val height: Float,
		val baseline: Float,
	) {
		val size: Int get() = 4 + 4 + 4 + 4 + 4 + 4 + 4

		fun write(buffer: ByteBuffer) {
			buffer.putInt(start)
			buffer.putInt(end)
			buffer.putFloat(x)
			buffer.putFloat(y)
			buffer.putFloat(width)
			buffer.putFloat(height)
			buffer.putFloat(baseline)
		}
	}

	/** A character of a text, read from the edge at [from] dp to the one at [to]. */
	class LaidCharacter(
		val start: Int,
		val end: Int,
		val from: Float,
		val to: Float,
	) {
		val size: Int get() = 4 + 4 + 4 + 4

		fun write(buffer: ByteBuffer) {
			buffer.putInt(start)
			buffer.putInt(end)
			buffer.putFloat(from)
			buffer.putFloat(to)
		}
	}

	/** How a text is laid out, [width] device pixels wide, with its other lengths in dp. */
	class TextLayout(
		val width: Int,
		val textWidth: Float,
		val height: Float,
		val lineHeight: Float,
		val visibleEnd: Int,
		val truncated: Boolean,
		val lines: List<LaidLine>,
		val characters: List<LaidCharacter>,
	) {
		val size: Int get() = 4 + 4 + 4 + 4 + 4 + 1 + 4 + lines.sumOf { it.size } + 4 + characters.sumOf { it.size }

		fun write(buffer: ByteBuffer) {
			buffer.putInt(width)
			buffer.putFloat(textWidth)
			buffer.putFloat(height)
			buffer.putFloat(lineHeight)
			buffer.putInt(visibleEnd)
			buffer.put(if (truncated) 1 else 0)
			buffer.putInt(lines.size)
			for (one in lines) one.write(buffer)
			buffer.putInt(characters.size)
			for (one in characters) one.write(buffer)
		}
	}

	/** Is given the value of each prop that lays a text out, as [PropReader] is. */
	abstract class TextLayoutPropReader {
		abstract fun text(value: String)
		abstract fun textSize(value: Float)
		abstract fun fontWeight(value: Float)
		abstract fun fontItalic(value: Boolean)
		abstract fun fontFamily(value: String)
		abstract fun lineHeight(value: Float)
		abstract fun textAlign(value: Int)
		abstract fun textWrap(value: Boolean)
		abstract fun textEllipsis(value: Boolean)
		abstract fun lineClamp(value: Int?)
		abstract fun textRuns(value: List<TextRun>)
		abstract fun letterSpacing(value: Float)
		abstract fun ellipsisPlace(value: Int)
		abstract fun fontFeatureSettings(value: String)
		abstract fun fontVariationSettings(value: String)
		abstract fun ellipsisText(value: String)
		abstract fun textDirection(value: Int)
		abstract fun textHyphens(value: Boolean)
		abstract fun textLineBreak(value: Int)

		/** Reads the props that [buffer], which is little-endian, has next, and passes them on. */
		fun readAll(buffer: ByteBuffer) {
			while (true) {
				val id = buffer.getShort().toInt() and 0xFFFF
				if (id == PROP_END) return
				read(id, buffer)
			}
		}

		private fun read(id: Int, buffer: ByteBuffer) {
			when (id) {
				PropId.TEXT -> text(readString(buffer))
				PropId.TEXT_SIZE -> textSize(buffer.getFloat())
				PropId.FONT_WEIGHT -> fontWeight(buffer.getFloat())
				PropId.FONT_ITALIC -> fontItalic(buffer.get().toInt() != 0)
				PropId.FONT_FAMILY -> fontFamily(readString(buffer))
				PropId.LINE_HEIGHT -> lineHeight(buffer.getFloat())
				PropId.TEXT_ALIGN -> textAlign(buffer.get().toInt())
				PropId.TEXT_WRAP -> textWrap(buffer.get().toInt() != 0)
				PropId.TEXT_ELLIPSIS -> textEllipsis(buffer.get().toInt() != 0)
				PropId.LINE_CLAMP -> lineClamp(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.TEXT_RUNS -> textRuns(readTextRuns(buffer))
				PropId.LETTER_SPACING -> letterSpacing(buffer.getFloat())
				PropId.ELLIPSIS_PLACE -> ellipsisPlace(buffer.get().toInt())
				PropId.FONT_FEATURE_SETTINGS -> fontFeatureSettings(readString(buffer))
				PropId.FONT_VARIATION_SETTINGS -> fontVariationSettings(readString(buffer))
				PropId.ELLIPSIS_TEXT -> ellipsisText(readString(buffer))
				PropId.TEXT_DIRECTION -> textDirection(buffer.get().toInt())
				PropId.TEXT_HYPHENS -> textHyphens(buffer.get().toInt() != 0)
				PropId.TEXT_LINE_BREAK -> textLineBreak(buffer.get().toInt())
				else -> throw IllegalArgumentException("prop $id is not one that lays a text out")
			}
		}
	}

	object Defaults {
		const val TEXT_COLOR = 255
		const val TEXT_SIZE = 16.0f
		const val FLEX_SHRINK = 1.0f
		const val FONT_WEIGHT = 400.0f
		const val FONT_FAMILY = "sans-serif"
		const val LINE_HEIGHT = 1.618034f
		const val TEXT_WRAP = true
		const val OBJECT_FIT = 1
		const val OPACITY = 1.0f
		const val DEFAULT_FOCUS_HIGHLIGHT = true
		const val TAB_STOP = true
		const val SCALE_X = 1.0f
		const val SCALE_Y = 1.0f
		const val BLEND_MODE = 3
		const val ROW_HEIGHT_ESTIMATE = 48.0f
		const val LIST_AXIS = 1
		const val LIST_LANES = 1
		const val LIST_OVERSCROLL = true
		const val LIST_NESTED_SCROLLING = true
		const val LIST_REFRESH_INDICATOR = true
		const val ELLIPSIS_TEXT = "…"
	}

	/**
	 * Is given the value of each prop. A length is its [LengthTag] and its number, which is 0 for an
	 * automatic one, and a grid placement its [GridPlacementTag] and its line or span, which is 0 for an
	 * automatic one. A color is its `0xRRGGBBAA` bits, or null where a prop can have none.
	 */
	abstract class PropReader {
		abstract fun display(value: Int)
		abstract fun flexDirection(value: Int)
		abstract fun flexGrow(value: Float)
		abstract fun width(tag: Int, value: Float)
		abstract fun height(tag: Int, value: Float)
		abstract fun paddingTop(tag: Int, value: Float)
		abstract fun paddingRight(tag: Int, value: Float)
		abstract fun paddingBottom(tag: Int, value: Float)
		abstract fun paddingLeft(tag: Int, value: Float)
		abstract fun background(rgba: Int)
		abstract fun text(value: String)
		abstract fun textColor(rgba: Int)
		abstract fun textSize(value: Float)
		abstract fun clickable(value: Boolean)
		abstract fun pointerEvents(value: Int)
		abstract fun flexShrink(value: Float)
		abstract fun listAlignment(value: Int)
		abstract fun fontWeight(value: Float)
		abstract fun fontItalic(value: Boolean)
		abstract fun fontFamily(value: String)
		abstract fun lineHeight(value: Float)
		abstract fun textAlign(value: Int)
		abstract fun textWrap(value: Boolean)
		abstract fun textEllipsis(value: Boolean)
		abstract fun lineClamp(value: Int?)
		abstract fun textBackground(rgba: Int)
		abstract fun textRuns(value: List<TextRun>)
		abstract fun textBrush(value: Brush?)
		abstract fun imageCachePolicy(value: Int)
		abstract fun imageRequest(value: String)
		abstract fun imageSource(value: String)
		abstract fun objectFit(value: Int)
		abstract fun grayscale(value: Boolean)
		abstract fun imageSourceRect(value: SourceRect?)
		abstract fun svgPreservesColors(value: Boolean)
		abstract fun svgObjectFit(value: Int?)
		abstract fun ellipsisPlace(value: Int)
		abstract fun fontFeatureSettings(value: String)
		abstract fun fontVariationSettings(value: String)
		abstract fun selectionActions(value: String)
		abstract fun blurTileMode(value: Int)
		abstract fun svgDocument(value: String)
		abstract fun svgPath(value: SvgPath?)
		abstract fun marginTop(tag: Int, value: Float)
		abstract fun marginRight(tag: Int, value: Float)
		abstract fun marginBottom(tag: Int, value: Float)
		abstract fun marginLeft(tag: Int, value: Float)
		abstract fun columnGap(tag: Int, value: Float)
		abstract fun rowGap(tag: Int, value: Float)
		abstract fun alignItems(value: Int?)
		abstract fun alignSelf(value: Int?)
		abstract fun alignContent(value: Int?)
		abstract fun justifyContent(value: Int?)
		abstract fun flexWrap(value: Int)
		abstract fun flexBasis(tag: Int, value: Float)
		abstract fun minWidth(tag: Int, value: Float)
		abstract fun minHeight(tag: Int, value: Float)
		abstract fun maxWidth(tag: Int, value: Float)
		abstract fun maxHeight(tag: Int, value: Float)
		abstract fun aspectRatio(value: Float?)
		abstract fun position(value: Int)
		abstract fun insetTop(tag: Int, value: Float)
		abstract fun insetRight(tag: Int, value: Float)
		abstract fun insetBottom(tag: Int, value: Float)
		abstract fun insetLeft(tag: Int, value: Float)
		abstract fun borderTopWidth(value: Float)
		abstract fun borderRightWidth(value: Float)
		abstract fun borderBottomWidth(value: Float)
		abstract fun borderLeftWidth(value: Float)
		abstract fun borderColor(rgba: Int)
		abstract fun opacity(value: Float)
		abstract fun boxShadows(value: List<BoxShadow>)
		abstract fun hidden(value: Boolean)
		abstract fun focusable(value: Boolean)
		abstract fun hint(value: String)
		abstract fun multiLine(value: Boolean)
		abstract fun inputType(value: Int)
		abstract fun imeAction(value: Int)
		abstract fun backHandler(value: Int?)
		abstract fun cursorColor(rgba: Int?)
		abstract fun selectionColor(rgba: Int?)
		abstract fun readOnly(value: Boolean)
		abstract fun inputDisabled(value: Boolean)
		abstract fun avoidKeyboard(value: Boolean)
		abstract fun scrollValues(value: IntArray)
		abstract fun pressValues(value: IntArray)
		abstract fun drag(value: Drag?)
		abstract fun backValue(value: Int?)
		abstract fun stateDescription(value: String)
		abstract fun selectableGroup(value: Boolean)
		abstract fun focused(value: AnimatedValues)
		abstract fun duplicatesParentState(value: Boolean)
		abstract fun defaultFocusHighlight(value: Boolean)
		abstract fun occlude(value: Boolean)
		abstract fun longPressable(value: Int)
		abstract fun doubleTappable(value: Boolean)
		abstract fun dragAcross(value: Drag?)
		abstract fun tabIndex(value: Int)
		abstract fun tabGroup(value: Boolean)
		abstract fun tabStop(value: Boolean)
		abstract fun pinch(value: Pinch?)
		abstract fun hovered(value: AnimatedValues)
		abstract fun reportsHover(value: Boolean)
		abstract fun gridColumns(value: Int?)
		abstract fun gridRows(value: Int?)
		abstract fun gridColumnStart(tag: Int, value: Int)
		abstract fun gridColumnEnd(tag: Int, value: Int)
		abstract fun gridRowStart(tag: Int, value: Int)
		abstract fun gridRowEnd(tag: Int, value: Int)
		abstract fun rawPointer(value: Int)
		abstract fun hitSlop(value: HitSlop)
		abstract fun topLeftRadius(value: Float)
		abstract fun topRightRadius(value: Float)
		abstract fun bottomRightRadius(value: Float)
		abstract fun bottomLeftRadius(value: Float)
		abstract fun safeAreaPadding(value: Int)
		abstract fun translateX(tag: Int, value: Float)
		abstract fun translateY(tag: Int, value: Float)
		abstract fun translateXRelativeTo(value: Float?)
		abstract fun translateYRelativeTo(value: Float?)
		abstract fun scaleX(value: Float)
		abstract fun scaleY(value: Float)
		abstract fun rotation(value: Float)
		abstract fun transitions(value: List<Transition>)
		abstract fun pressed(value: AnimatedValues)
		abstract fun exit(value: AnimatedValues)
		abstract fun touchTarget(value: Float)
		abstract fun elevation(value: Float)
		abstract fun overflowX(value: Int)
		abstract fun overflowY(value: Int)
		abstract fun borderOverlay(value: Boolean)
		abstract fun accessibilityError(value: String?)
		abstract fun accessibilityHidden(value: Boolean)
		abstract fun hintColor(rgba: Int?)
		abstract fun borderGapEdge(value: Int)
		abstract fun borderGapStart(value: Float)
		abstract fun borderGapLength(value: Float)
		abstract fun reportsImageLoad(value: Boolean)
		abstract fun autoMirrored(value: Boolean)
		abstract fun backgroundBrush(value: Brush?)
		abstract fun borderBrush(value: Brush?)
		abstract fun maskBrush(value: Brush?)
		abstract fun layer(value: Boolean)
		abstract fun blendMode(value: Int)
		abstract fun colorMatrix(value: FloatArray)
		abstract fun contentDrawing(value: DisplayList?)
		abstract fun borderDashed(value: Boolean)
		abstract fun insetShadows(value: List<BoxShadow>)
		abstract fun pointerIcon(value: Int?)
		abstract fun scrollbarWidth(value: Float)
		abstract fun clipShape(value: Outline?)
		abstract fun blur(value: Float)
		abstract fun autofillHints(value: String)
		abstract fun clickableRanges(value: List<TextRange>)
		abstract fun selectable(value: Boolean)
		abstract fun testTag(value: String)
		abstract fun inputMask(value: String)
		abstract fun inlineAt(value: Int?)
		abstract fun longPressRanges(value: List<TextRange>)
		abstract fun debugName(value: String)
		abstract fun scrollbarColor(rgba: Int?)
		abstract fun clickLabel(value: String)
		abstract fun longPressLabel(value: String)
		abstract fun keyboardFlags(value: Int)
		abstract fun androidInputTypeFlags(value: Int)
		abstract fun androidImeFlags(value: Int)
		abstract fun maxLength(value: Int?)
		abstract fun allowedCharacters(value: String)
		abstract fun receivedContentTypes(value: String)
		abstract fun textInputCustomizers(value: String)
		abstract fun nativeViewName(value: String)
		abstract fun ripple(rgba: Int?)
		abstract fun overlayModal(value: Boolean)
		abstract fun anchorSide(value: Int?)
		abstract fun anchorAlign(value: Int)
		abstract fun overlayOrder(value: Int)
		abstract fun overlayEdgeMarginX(value: Float)
		abstract fun overlayEdgeMarginY(value: Float)
		abstract fun nativeViewArguments(value: String)
		abstract fun rippleUnbounded(value: Boolean)
		abstract fun viewDecorators(value: String)
		abstract fun renderEffect(value: String)
		abstract fun accessibilityLabel(value: String)
		abstract fun accessibilityRole(value: Int?)
		abstract fun checked(value: Int?)
		abstract fun selected(value: Boolean?)
		abstract fun expanded(value: Boolean?)
		abstract fun disabled(value: Boolean)
		abstract fun valueRange(value: ValueRange?)
		abstract fun adjustable(value: Boolean)
		abstract fun liveRegion(value: Int)
		abstract fun reportsLayout(value: Boolean)
		abstract fun displayList(value: DisplayList)
		abstract fun letterSpacing(value: Float)
		abstract fun paneTitle(value: String)
		abstract fun dismissable(value: Boolean)
		abstract fun trackedFrame(value: Int?)
		abstract fun frameLengths(value: List<FrameLength>)
		abstract fun rowHeightEstimate(value: Float)
		abstract fun listAxis(value: Int)
		abstract fun listLanes(value: Int)
		abstract fun listStaggered(value: Boolean)
		abstract fun listRefreshable(value: Boolean)
		abstract fun listRefreshing(value: Boolean)
		abstract fun listStickyHeaders(value: IntArray)
		abstract fun listPaged(value: Boolean)
		abstract fun listAnimated(value: Boolean)
		abstract fun listReorderable(value: Boolean)
		abstract fun scrollSnapOffsets(value: FloatArray)
		abstract fun reportsLayoutInWindow(value: Boolean)
		abstract fun listRefreshOffset(value: Float)
		abstract fun listRefreshColor(rgba: Int?)
		abstract fun listRefreshContainerColor(rgba: Int?)
		abstract fun listReorderableRows(value: IntArray)
		abstract fun dragHandle(value: Boolean)
		abstract fun listRefreshLabel(value: String)
		abstract fun listFullSpanRows(value: IntArray)
		abstract fun nativeViewKey(value: String)
		abstract fun listLaneGap(value: Float)
		abstract fun listContentPaddingStart(value: Float)
		abstract fun listContentPaddingEnd(value: Float)
		abstract fun customActions(value: String)
		abstract fun roleDescription(value: String)
		abstract fun mergeDescendants(value: Boolean)
		abstract fun traversalBefore(value: String)
		abstract fun traversalAfter(value: String)
		abstract fun collectionInfo(value: CollectionInfo?)
		abstract fun collectionItemInfo(value: CollectionItemInfo?)
		abstract fun listContentPaddingAlongStart(value: Float)
		abstract fun listContentPaddingAlongEnd(value: Float)
		abstract fun listItemGap(value: Float)
		abstract fun listOverscroll(value: Boolean)
		abstract fun listNestedScrolling(value: Boolean)
		abstract fun listSnap(value: Int)
		abstract fun listScrollStateReported(value: Boolean)
		abstract fun listRefreshValues(value: IntArray)
		abstract fun listRefreshIndicator(value: Boolean)
		abstract fun overlayTrapsFocus(value: Boolean)
		abstract fun anchorOffsetAlong(value: Float)
		abstract fun anchorOffsetAway(value: Float)
		abstract fun overlayZIndex(value: Int)
		abstract fun listFollowsEnd(value: Boolean)
		abstract fun reportsScrollLayout(value: Boolean)
		abstract fun underline(value: TextDecoration?)
		abstract fun strikethrough(value: TextDecoration?)
		abstract fun ellipsisText(value: String)
		abstract fun reportsTextLayout(value: Boolean)
		abstract fun reportsSelectionLayout(value: Boolean)
		abstract fun textDirection(value: Int)
		abstract fun textHyphens(value: Boolean)
		abstract fun textLineBreak(value: Int)

		/** Reads the value of prop [id] from [buffer], which is little-endian, and passes it on. */
		fun read(id: Int, buffer: ByteBuffer) {
			when (id) {
				PropId.DISPLAY -> display(buffer.get().toInt())
				PropId.FLEX_DIRECTION -> flexDirection(buffer.get().toInt())
				PropId.FLEX_GROW -> flexGrow(buffer.getFloat())
				PropId.WIDTH -> readLength(buffer) { tag, value -> width(tag, value) }
				PropId.HEIGHT -> readLength(buffer) { tag, value -> height(tag, value) }
				PropId.PADDING_TOP -> readLength(buffer) { tag, value -> paddingTop(tag, value) }
				PropId.PADDING_RIGHT -> readLength(buffer) { tag, value -> paddingRight(tag, value) }
				PropId.PADDING_BOTTOM -> readLength(buffer) { tag, value -> paddingBottom(tag, value) }
				PropId.PADDING_LEFT -> readLength(buffer) { tag, value -> paddingLeft(tag, value) }
				PropId.BACKGROUND -> background(buffer.getInt())
				PropId.TEXT -> text(readString(buffer))
				PropId.TEXT_COLOR -> textColor(buffer.getInt())
				PropId.TEXT_SIZE -> textSize(buffer.getFloat())
				PropId.CLICKABLE -> clickable(buffer.get().toInt() != 0)
				PropId.POINTER_EVENTS -> pointerEvents(buffer.get().toInt())
				PropId.FLEX_SHRINK -> flexShrink(buffer.getFloat())
				PropId.LIST_ALIGNMENT -> listAlignment(buffer.get().toInt())
				PropId.FONT_WEIGHT -> fontWeight(buffer.getFloat())
				PropId.FONT_ITALIC -> fontItalic(buffer.get().toInt() != 0)
				PropId.FONT_FAMILY -> fontFamily(readString(buffer))
				PropId.LINE_HEIGHT -> lineHeight(buffer.getFloat())
				PropId.TEXT_ALIGN -> textAlign(buffer.get().toInt())
				PropId.TEXT_WRAP -> textWrap(buffer.get().toInt() != 0)
				PropId.TEXT_ELLIPSIS -> textEllipsis(buffer.get().toInt() != 0)
				PropId.LINE_CLAMP -> lineClamp(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.TEXT_BACKGROUND -> textBackground(buffer.getInt())
				PropId.TEXT_RUNS -> textRuns(readTextRuns(buffer))
				PropId.TEXT_BRUSH -> textBrush(if (buffer.get().toInt() != 0) readBrush(buffer) else null)
				PropId.IMAGE_CACHE_POLICY -> imageCachePolicy(buffer.get().toInt())
				PropId.IMAGE_REQUEST -> imageRequest(readString(buffer))
				PropId.IMAGE_SOURCE -> imageSource(readString(buffer))
				PropId.OBJECT_FIT -> objectFit(buffer.get().toInt())
				PropId.GRAYSCALE -> grayscale(buffer.get().toInt() != 0)
				PropId.IMAGE_SOURCE_RECT -> imageSourceRect(if (buffer.get().toInt() != 0) readSourceRect(buffer) else null)
				PropId.SVG_PRESERVES_COLORS -> svgPreservesColors(buffer.get().toInt() != 0)
				PropId.SVG_OBJECT_FIT -> svgObjectFit(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.ELLIPSIS_PLACE -> ellipsisPlace(buffer.get().toInt())
				PropId.FONT_FEATURE_SETTINGS -> fontFeatureSettings(readString(buffer))
				PropId.FONT_VARIATION_SETTINGS -> fontVariationSettings(readString(buffer))
				PropId.SELECTION_ACTIONS -> selectionActions(readString(buffer))
				PropId.BLUR_TILE_MODE -> blurTileMode(buffer.get().toInt())
				PropId.SVG_DOCUMENT -> svgDocument(readString(buffer))
				PropId.SVG_PATH -> svgPath(if (buffer.get().toInt() != 0) readSvgPath(buffer) else null)
				PropId.MARGIN_TOP -> readLength(buffer) { tag, value -> marginTop(tag, value) }
				PropId.MARGIN_RIGHT -> readLength(buffer) { tag, value -> marginRight(tag, value) }
				PropId.MARGIN_BOTTOM -> readLength(buffer) { tag, value -> marginBottom(tag, value) }
				PropId.MARGIN_LEFT -> readLength(buffer) { tag, value -> marginLeft(tag, value) }
				PropId.COLUMN_GAP -> readLength(buffer) { tag, value -> columnGap(tag, value) }
				PropId.ROW_GAP -> readLength(buffer) { tag, value -> rowGap(tag, value) }
				PropId.ALIGN_ITEMS -> alignItems(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.ALIGN_SELF -> alignSelf(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.ALIGN_CONTENT -> alignContent(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.JUSTIFY_CONTENT -> justifyContent(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.FLEX_WRAP -> flexWrap(buffer.get().toInt())
				PropId.FLEX_BASIS -> readLength(buffer) { tag, value -> flexBasis(tag, value) }
				PropId.MIN_WIDTH -> readLength(buffer) { tag, value -> minWidth(tag, value) }
				PropId.MIN_HEIGHT -> readLength(buffer) { tag, value -> minHeight(tag, value) }
				PropId.MAX_WIDTH -> readLength(buffer) { tag, value -> maxWidth(tag, value) }
				PropId.MAX_HEIGHT -> readLength(buffer) { tag, value -> maxHeight(tag, value) }
				PropId.ASPECT_RATIO -> aspectRatio(if (buffer.get().toInt() != 0) buffer.getFloat() else null)
				PropId.POSITION -> position(buffer.get().toInt())
				PropId.INSET_TOP -> readLength(buffer) { tag, value -> insetTop(tag, value) }
				PropId.INSET_RIGHT -> readLength(buffer) { tag, value -> insetRight(tag, value) }
				PropId.INSET_BOTTOM -> readLength(buffer) { tag, value -> insetBottom(tag, value) }
				PropId.INSET_LEFT -> readLength(buffer) { tag, value -> insetLeft(tag, value) }
				PropId.BORDER_TOP_WIDTH -> borderTopWidth(buffer.getFloat())
				PropId.BORDER_RIGHT_WIDTH -> borderRightWidth(buffer.getFloat())
				PropId.BORDER_BOTTOM_WIDTH -> borderBottomWidth(buffer.getFloat())
				PropId.BORDER_LEFT_WIDTH -> borderLeftWidth(buffer.getFloat())
				PropId.BORDER_COLOR -> borderColor(buffer.getInt())
				PropId.OPACITY -> opacity(buffer.getFloat())
				PropId.BOX_SHADOWS -> boxShadows(readBoxShadows(buffer))
				PropId.HIDDEN -> hidden(buffer.get().toInt() != 0)
				PropId.FOCUSABLE -> focusable(buffer.get().toInt() != 0)
				PropId.HINT -> hint(readString(buffer))
				PropId.MULTI_LINE -> multiLine(buffer.get().toInt() != 0)
				PropId.INPUT_TYPE -> inputType(buffer.get().toInt())
				PropId.IME_ACTION -> imeAction(buffer.get().toInt())
				PropId.BACK_HANDLER -> backHandler(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.CURSOR_COLOR -> cursorColor(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.SELECTION_COLOR -> selectionColor(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.READ_ONLY -> readOnly(buffer.get().toInt() != 0)
				PropId.INPUT_DISABLED -> inputDisabled(buffer.get().toInt() != 0)
				PropId.AVOID_KEYBOARD -> avoidKeyboard(buffer.get().toInt() != 0)
				PropId.SCROLL_VALUES -> scrollValues(IntArray(buffer.getInt()) { buffer.getInt() })
				PropId.PRESS_VALUES -> pressValues(IntArray(buffer.getInt()) { buffer.getInt() })
				PropId.DRAG -> drag(if (buffer.get().toInt() != 0) readDrag(buffer) else null)
				PropId.BACK_VALUE -> backValue(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.STATE_DESCRIPTION -> stateDescription(readString(buffer))
				PropId.SELECTABLE_GROUP -> selectableGroup(buffer.get().toInt() != 0)
				PropId.FOCUSED -> focused(readAnimatedValues(buffer))
				PropId.DUPLICATES_PARENT_STATE -> duplicatesParentState(buffer.get().toInt() != 0)
				PropId.DEFAULT_FOCUS_HIGHLIGHT -> defaultFocusHighlight(buffer.get().toInt() != 0)
				PropId.OCCLUDE -> occlude(buffer.get().toInt() != 0)
				PropId.LONG_PRESSABLE -> longPressable(buffer.get().toInt())
				PropId.DOUBLE_TAPPABLE -> doubleTappable(buffer.get().toInt() != 0)
				PropId.DRAG_ACROSS -> dragAcross(if (buffer.get().toInt() != 0) readDrag(buffer) else null)
				PropId.TAB_INDEX -> tabIndex(buffer.getInt())
				PropId.TAB_GROUP -> tabGroup(buffer.get().toInt() != 0)
				PropId.TAB_STOP -> tabStop(buffer.get().toInt() != 0)
				PropId.PINCH -> pinch(if (buffer.get().toInt() != 0) readPinch(buffer) else null)
				PropId.HOVERED -> hovered(readAnimatedValues(buffer))
				PropId.REPORTS_HOVER -> reportsHover(buffer.get().toInt() != 0)
				PropId.GRID_COLUMNS -> gridColumns(if (buffer.get().toInt() != 0) buffer.getShort().toInt() and 0xFFFF else null)
				PropId.GRID_ROWS -> gridRows(if (buffer.get().toInt() != 0) buffer.getShort().toInt() and 0xFFFF else null)
				PropId.GRID_COLUMN_START -> readGridPlacement(buffer) { tag, value -> gridColumnStart(tag, value) }
				PropId.GRID_COLUMN_END -> readGridPlacement(buffer) { tag, value -> gridColumnEnd(tag, value) }
				PropId.GRID_ROW_START -> readGridPlacement(buffer) { tag, value -> gridRowStart(tag, value) }
				PropId.GRID_ROW_END -> readGridPlacement(buffer) { tag, value -> gridRowEnd(tag, value) }
				PropId.RAW_POINTER -> rawPointer(buffer.get().toInt())
				PropId.HIT_SLOP -> hitSlop(readHitSlop(buffer))
				PropId.TOP_LEFT_RADIUS -> topLeftRadius(buffer.getFloat())
				PropId.TOP_RIGHT_RADIUS -> topRightRadius(buffer.getFloat())
				PropId.BOTTOM_RIGHT_RADIUS -> bottomRightRadius(buffer.getFloat())
				PropId.BOTTOM_LEFT_RADIUS -> bottomLeftRadius(buffer.getFloat())
				PropId.SAFE_AREA_PADDING -> safeAreaPadding(buffer.get().toInt())
				PropId.TRANSLATE_X -> readLength(buffer) { tag, value -> translateX(tag, value) }
				PropId.TRANSLATE_Y -> readLength(buffer) { tag, value -> translateY(tag, value) }
				PropId.TRANSLATE_X_RELATIVE_TO -> translateXRelativeTo(if (buffer.get().toInt() != 0) buffer.getFloat() else null)
				PropId.TRANSLATE_Y_RELATIVE_TO -> translateYRelativeTo(if (buffer.get().toInt() != 0) buffer.getFloat() else null)
				PropId.SCALE_X -> scaleX(buffer.getFloat())
				PropId.SCALE_Y -> scaleY(buffer.getFloat())
				PropId.ROTATION -> rotation(buffer.getFloat())
				PropId.TRANSITIONS -> transitions(readTransitions(buffer))
				PropId.PRESSED -> pressed(readAnimatedValues(buffer))
				PropId.EXIT -> exit(readAnimatedValues(buffer))
				PropId.TOUCH_TARGET -> touchTarget(buffer.getFloat())
				PropId.ELEVATION -> elevation(buffer.getFloat())
				PropId.OVERFLOW_X -> overflowX(buffer.get().toInt())
				PropId.OVERFLOW_Y -> overflowY(buffer.get().toInt())
				PropId.BORDER_OVERLAY -> borderOverlay(buffer.get().toInt() != 0)
				PropId.ACCESSIBILITY_ERROR -> accessibilityError(if (buffer.get().toInt() != 0) readString(buffer) else null)
				PropId.ACCESSIBILITY_HIDDEN -> accessibilityHidden(buffer.get().toInt() != 0)
				PropId.HINT_COLOR -> hintColor(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.BORDER_GAP_EDGE -> borderGapEdge(buffer.get().toInt())
				PropId.BORDER_GAP_START -> borderGapStart(buffer.getFloat())
				PropId.BORDER_GAP_LENGTH -> borderGapLength(buffer.getFloat())
				PropId.REPORTS_IMAGE_LOAD -> reportsImageLoad(buffer.get().toInt() != 0)
				PropId.AUTO_MIRRORED -> autoMirrored(buffer.get().toInt() != 0)
				PropId.BACKGROUND_BRUSH -> backgroundBrush(if (buffer.get().toInt() != 0) readBrush(buffer) else null)
				PropId.BORDER_BRUSH -> borderBrush(if (buffer.get().toInt() != 0) readBrush(buffer) else null)
				PropId.MASK_BRUSH -> maskBrush(if (buffer.get().toInt() != 0) readBrush(buffer) else null)
				PropId.LAYER -> layer(buffer.get().toInt() != 0)
				PropId.BLEND_MODE -> blendMode(buffer.get().toInt())
				PropId.COLOR_MATRIX -> colorMatrix(FloatArray(buffer.getInt()) { buffer.getFloat() })
				PropId.CONTENT_DRAWING -> contentDrawing(if (buffer.get().toInt() != 0) readDisplayList(buffer) else null)
				PropId.BORDER_DASHED -> borderDashed(buffer.get().toInt() != 0)
				PropId.INSET_SHADOWS -> insetShadows(readBoxShadows(buffer))
				PropId.POINTER_ICON -> pointerIcon(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.SCROLLBAR_WIDTH -> scrollbarWidth(buffer.getFloat())
				PropId.CLIP_SHAPE -> clipShape(if (buffer.get().toInt() != 0) readOutline(buffer) else null)
				PropId.BLUR -> blur(buffer.getFloat())
				PropId.AUTOFILL_HINTS -> autofillHints(readString(buffer))
				PropId.CLICKABLE_RANGES -> clickableRanges(readTextRanges(buffer))
				PropId.SELECTABLE -> selectable(buffer.get().toInt() != 0)
				PropId.TEST_TAG -> testTag(readString(buffer))
				PropId.INPUT_MASK -> inputMask(readString(buffer))
				PropId.INLINE_AT -> inlineAt(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.LONG_PRESS_RANGES -> longPressRanges(readTextRanges(buffer))
				PropId.DEBUG_NAME -> debugName(readString(buffer))
				PropId.SCROLLBAR_COLOR -> scrollbarColor(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.CLICK_LABEL -> clickLabel(readString(buffer))
				PropId.LONG_PRESS_LABEL -> longPressLabel(readString(buffer))
				PropId.KEYBOARD_FLAGS -> keyboardFlags(buffer.getInt())
				PropId.ANDROID_INPUT_TYPE_FLAGS -> androidInputTypeFlags(buffer.getInt())
				PropId.ANDROID_IME_FLAGS -> androidImeFlags(buffer.getInt())
				PropId.MAX_LENGTH -> maxLength(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.ALLOWED_CHARACTERS -> allowedCharacters(readString(buffer))
				PropId.RECEIVED_CONTENT_TYPES -> receivedContentTypes(readString(buffer))
				PropId.TEXT_INPUT_CUSTOMIZERS -> textInputCustomizers(readString(buffer))
				PropId.NATIVE_VIEW_NAME -> nativeViewName(readString(buffer))
				PropId.RIPPLE -> ripple(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.OVERLAY_MODAL -> overlayModal(buffer.get().toInt() != 0)
				PropId.ANCHOR_SIDE -> anchorSide(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.ANCHOR_ALIGN -> anchorAlign(buffer.get().toInt())
				PropId.OVERLAY_ORDER -> overlayOrder(buffer.getInt())
				PropId.OVERLAY_EDGE_MARGIN_X -> overlayEdgeMarginX(buffer.getFloat())
				PropId.OVERLAY_EDGE_MARGIN_Y -> overlayEdgeMarginY(buffer.getFloat())
				PropId.NATIVE_VIEW_ARGUMENTS -> nativeViewArguments(readString(buffer))
				PropId.RIPPLE_UNBOUNDED -> rippleUnbounded(buffer.get().toInt() != 0)
				PropId.VIEW_DECORATORS -> viewDecorators(readString(buffer))
				PropId.RENDER_EFFECT -> renderEffect(readString(buffer))
				PropId.ACCESSIBILITY_LABEL -> accessibilityLabel(readString(buffer))
				PropId.ACCESSIBILITY_ROLE -> accessibilityRole(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.CHECKED -> checked(if (buffer.get().toInt() != 0) buffer.get().toInt() else null)
				PropId.SELECTED -> selected(if (buffer.get().toInt() != 0) buffer.get().toInt() != 0 else null)
				PropId.EXPANDED -> expanded(if (buffer.get().toInt() != 0) buffer.get().toInt() != 0 else null)
				PropId.DISABLED -> disabled(buffer.get().toInt() != 0)
				PropId.VALUE_RANGE -> valueRange(if (buffer.get().toInt() != 0) readValueRange(buffer) else null)
				PropId.ADJUSTABLE -> adjustable(buffer.get().toInt() != 0)
				PropId.LIVE_REGION -> liveRegion(buffer.get().toInt())
				PropId.REPORTS_LAYOUT -> reportsLayout(buffer.get().toInt() != 0)
				PropId.DISPLAY_LIST -> displayList(readDisplayList(buffer))
				PropId.LETTER_SPACING -> letterSpacing(buffer.getFloat())
				PropId.PANE_TITLE -> paneTitle(readString(buffer))
				PropId.DISMISSABLE -> dismissable(buffer.get().toInt() != 0)
				PropId.TRACKED_FRAME -> trackedFrame(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.FRAME_LENGTHS -> frameLengths(readFrameLengths(buffer))
				PropId.ROW_HEIGHT_ESTIMATE -> rowHeightEstimate(buffer.getFloat())
				PropId.LIST_AXIS -> listAxis(buffer.get().toInt())
				PropId.LIST_LANES -> listLanes(buffer.getShort().toInt() and 0xFFFF)
				PropId.LIST_STAGGERED -> listStaggered(buffer.get().toInt() != 0)
				PropId.LIST_REFRESHABLE -> listRefreshable(buffer.get().toInt() != 0)
				PropId.LIST_REFRESHING -> listRefreshing(buffer.get().toInt() != 0)
				PropId.LIST_STICKY_HEADERS -> listStickyHeaders(IntArray(buffer.getInt()) { buffer.getInt() })
				PropId.LIST_PAGED -> listPaged(buffer.get().toInt() != 0)
				PropId.LIST_ANIMATED -> listAnimated(buffer.get().toInt() != 0)
				PropId.LIST_REORDERABLE -> listReorderable(buffer.get().toInt() != 0)
				PropId.SCROLL_SNAP_OFFSETS -> scrollSnapOffsets(FloatArray(buffer.getInt()) { buffer.getFloat() })
				PropId.REPORTS_LAYOUT_IN_WINDOW -> reportsLayoutInWindow(buffer.get().toInt() != 0)
				PropId.LIST_REFRESH_OFFSET -> listRefreshOffset(buffer.getFloat())
				PropId.LIST_REFRESH_COLOR -> listRefreshColor(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.LIST_REFRESH_CONTAINER_COLOR -> listRefreshContainerColor(if (buffer.get().toInt() != 0) buffer.getInt() else null)
				PropId.LIST_REORDERABLE_ROWS -> listReorderableRows(IntArray(buffer.getInt()) { buffer.getInt() })
				PropId.DRAG_HANDLE -> dragHandle(buffer.get().toInt() != 0)
				PropId.LIST_REFRESH_LABEL -> listRefreshLabel(readString(buffer))
				PropId.LIST_FULL_SPAN_ROWS -> listFullSpanRows(IntArray(buffer.getInt()) { buffer.getInt() })
				PropId.NATIVE_VIEW_KEY -> nativeViewKey(readString(buffer))
				PropId.LIST_LANE_GAP -> listLaneGap(buffer.getFloat())
				PropId.LIST_CONTENT_PADDING_START -> listContentPaddingStart(buffer.getFloat())
				PropId.LIST_CONTENT_PADDING_END -> listContentPaddingEnd(buffer.getFloat())
				PropId.CUSTOM_ACTIONS -> customActions(readString(buffer))
				PropId.ROLE_DESCRIPTION -> roleDescription(readString(buffer))
				PropId.MERGE_DESCENDANTS -> mergeDescendants(buffer.get().toInt() != 0)
				PropId.TRAVERSAL_BEFORE -> traversalBefore(readString(buffer))
				PropId.TRAVERSAL_AFTER -> traversalAfter(readString(buffer))
				PropId.COLLECTION_INFO -> collectionInfo(if (buffer.get().toInt() != 0) readCollectionInfo(buffer) else null)
				PropId.COLLECTION_ITEM_INFO -> collectionItemInfo(if (buffer.get().toInt() != 0) readCollectionItemInfo(buffer) else null)
				PropId.LIST_CONTENT_PADDING_ALONG_START -> listContentPaddingAlongStart(buffer.getFloat())
				PropId.LIST_CONTENT_PADDING_ALONG_END -> listContentPaddingAlongEnd(buffer.getFloat())
				PropId.LIST_ITEM_GAP -> listItemGap(buffer.getFloat())
				PropId.LIST_OVERSCROLL -> listOverscroll(buffer.get().toInt() != 0)
				PropId.LIST_NESTED_SCROLLING -> listNestedScrolling(buffer.get().toInt() != 0)
				PropId.LIST_SNAP -> listSnap(buffer.get().toInt())
				PropId.LIST_SCROLL_STATE_REPORTED -> listScrollStateReported(buffer.get().toInt() != 0)
				PropId.LIST_REFRESH_VALUES -> listRefreshValues(IntArray(buffer.getInt()) { buffer.getInt() })
				PropId.LIST_REFRESH_INDICATOR -> listRefreshIndicator(buffer.get().toInt() != 0)
				PropId.OVERLAY_TRAPS_FOCUS -> overlayTrapsFocus(buffer.get().toInt() != 0)
				PropId.ANCHOR_OFFSET_ALONG -> anchorOffsetAlong(buffer.getFloat())
				PropId.ANCHOR_OFFSET_AWAY -> anchorOffsetAway(buffer.getFloat())
				PropId.OVERLAY_Z_INDEX -> overlayZIndex(buffer.getInt())
				PropId.LIST_FOLLOWS_END -> listFollowsEnd(buffer.get().toInt() != 0)
				PropId.REPORTS_SCROLL_LAYOUT -> reportsScrollLayout(buffer.get().toInt() != 0)
				PropId.UNDERLINE -> underline(if (buffer.get().toInt() != 0) readTextDecoration(buffer) else null)
				PropId.STRIKETHROUGH -> strikethrough(if (buffer.get().toInt() != 0) readTextDecoration(buffer) else null)
				PropId.ELLIPSIS_TEXT -> ellipsisText(readString(buffer))
				PropId.REPORTS_TEXT_LAYOUT -> reportsTextLayout(buffer.get().toInt() != 0)
				PropId.REPORTS_SELECTION_LAYOUT -> reportsSelectionLayout(buffer.get().toInt() != 0)
				PropId.TEXT_DIRECTION -> textDirection(buffer.get().toInt())
				PropId.TEXT_HYPHENS -> textHyphens(buffer.get().toInt() != 0)
				PropId.TEXT_LINE_BREAK -> textLineBreak(buffer.get().toInt())
				else -> throw IllegalArgumentException("unknown prop $id")
			}
		}

		/** Passes on the default of prop [id]. */
		fun reset(id: Int) {
			when (id) {
				PropId.DISPLAY -> display(0)
				PropId.FLEX_DIRECTION -> flexDirection(0)
				PropId.FLEX_GROW -> flexGrow(0.0f)
				PropId.WIDTH -> width(0, 0f)
				PropId.HEIGHT -> height(0, 0f)
				PropId.PADDING_TOP -> paddingTop(1, 0.0f)
				PropId.PADDING_RIGHT -> paddingRight(1, 0.0f)
				PropId.PADDING_BOTTOM -> paddingBottom(1, 0.0f)
				PropId.PADDING_LEFT -> paddingLeft(1, 0.0f)
				PropId.BACKGROUND -> background(0)
				PropId.TEXT -> text("")
				PropId.TEXT_COLOR -> textColor(255)
				PropId.TEXT_SIZE -> textSize(16.0f)
				PropId.CLICKABLE -> clickable(false)
				PropId.POINTER_EVENTS -> pointerEvents(0)
				PropId.FLEX_SHRINK -> flexShrink(1.0f)
				PropId.LIST_ALIGNMENT -> listAlignment(0)
				PropId.FONT_WEIGHT -> fontWeight(400.0f)
				PropId.FONT_ITALIC -> fontItalic(false)
				PropId.FONT_FAMILY -> fontFamily("sans-serif")
				PropId.LINE_HEIGHT -> lineHeight(1.618034f)
				PropId.TEXT_ALIGN -> textAlign(0)
				PropId.TEXT_WRAP -> textWrap(true)
				PropId.TEXT_ELLIPSIS -> textEllipsis(false)
				PropId.LINE_CLAMP -> lineClamp(null)
				PropId.TEXT_BACKGROUND -> textBackground(0)
				PropId.TEXT_RUNS -> textRuns(emptyList())
				PropId.TEXT_BRUSH -> textBrush(null)
				PropId.IMAGE_CACHE_POLICY -> imageCachePolicy(0)
				PropId.IMAGE_REQUEST -> imageRequest("")
				PropId.IMAGE_SOURCE -> imageSource("")
				PropId.OBJECT_FIT -> objectFit(1)
				PropId.GRAYSCALE -> grayscale(false)
				PropId.IMAGE_SOURCE_RECT -> imageSourceRect(null)
				PropId.SVG_PRESERVES_COLORS -> svgPreservesColors(false)
				PropId.SVG_OBJECT_FIT -> svgObjectFit(null)
				PropId.ELLIPSIS_PLACE -> ellipsisPlace(0)
				PropId.FONT_FEATURE_SETTINGS -> fontFeatureSettings("")
				PropId.FONT_VARIATION_SETTINGS -> fontVariationSettings("")
				PropId.SELECTION_ACTIONS -> selectionActions("")
				PropId.BLUR_TILE_MODE -> blurTileMode(0)
				PropId.SVG_DOCUMENT -> svgDocument("")
				PropId.SVG_PATH -> svgPath(null)
				PropId.MARGIN_TOP -> marginTop(1, 0.0f)
				PropId.MARGIN_RIGHT -> marginRight(1, 0.0f)
				PropId.MARGIN_BOTTOM -> marginBottom(1, 0.0f)
				PropId.MARGIN_LEFT -> marginLeft(1, 0.0f)
				PropId.COLUMN_GAP -> columnGap(1, 0.0f)
				PropId.ROW_GAP -> rowGap(1, 0.0f)
				PropId.ALIGN_ITEMS -> alignItems(null)
				PropId.ALIGN_SELF -> alignSelf(null)
				PropId.ALIGN_CONTENT -> alignContent(null)
				PropId.JUSTIFY_CONTENT -> justifyContent(null)
				PropId.FLEX_WRAP -> flexWrap(0)
				PropId.FLEX_BASIS -> flexBasis(0, 0f)
				PropId.MIN_WIDTH -> minWidth(0, 0f)
				PropId.MIN_HEIGHT -> minHeight(0, 0f)
				PropId.MAX_WIDTH -> maxWidth(0, 0f)
				PropId.MAX_HEIGHT -> maxHeight(0, 0f)
				PropId.ASPECT_RATIO -> aspectRatio(null)
				PropId.POSITION -> position(0)
				PropId.INSET_TOP -> insetTop(0, 0f)
				PropId.INSET_RIGHT -> insetRight(0, 0f)
				PropId.INSET_BOTTOM -> insetBottom(0, 0f)
				PropId.INSET_LEFT -> insetLeft(0, 0f)
				PropId.BORDER_TOP_WIDTH -> borderTopWidth(0.0f)
				PropId.BORDER_RIGHT_WIDTH -> borderRightWidth(0.0f)
				PropId.BORDER_BOTTOM_WIDTH -> borderBottomWidth(0.0f)
				PropId.BORDER_LEFT_WIDTH -> borderLeftWidth(0.0f)
				PropId.BORDER_COLOR -> borderColor(0)
				PropId.OPACITY -> opacity(1.0f)
				PropId.BOX_SHADOWS -> boxShadows(emptyList())
				PropId.HIDDEN -> hidden(false)
				PropId.FOCUSABLE -> focusable(false)
				PropId.HINT -> hint("")
				PropId.MULTI_LINE -> multiLine(false)
				PropId.INPUT_TYPE -> inputType(0)
				PropId.IME_ACTION -> imeAction(0)
				PropId.BACK_HANDLER -> backHandler(null)
				PropId.CURSOR_COLOR -> cursorColor(null)
				PropId.SELECTION_COLOR -> selectionColor(null)
				PropId.READ_ONLY -> readOnly(false)
				PropId.INPUT_DISABLED -> inputDisabled(false)
				PropId.AVOID_KEYBOARD -> avoidKeyboard(false)
				PropId.SCROLL_VALUES -> scrollValues(IntArray(0))
				PropId.PRESS_VALUES -> pressValues(IntArray(0))
				PropId.DRAG -> drag(null)
				PropId.BACK_VALUE -> backValue(null)
				PropId.STATE_DESCRIPTION -> stateDescription("")
				PropId.SELECTABLE_GROUP -> selectableGroup(false)
				PropId.FOCUSED -> focused(AnimatedValues.NONE)
				PropId.DUPLICATES_PARENT_STATE -> duplicatesParentState(false)
				PropId.DEFAULT_FOCUS_HIGHLIGHT -> defaultFocusHighlight(true)
				PropId.OCCLUDE -> occlude(false)
				PropId.LONG_PRESSABLE -> longPressable(0)
				PropId.DOUBLE_TAPPABLE -> doubleTappable(false)
				PropId.DRAG_ACROSS -> dragAcross(null)
				PropId.TAB_INDEX -> tabIndex(0)
				PropId.TAB_GROUP -> tabGroup(false)
				PropId.TAB_STOP -> tabStop(true)
				PropId.PINCH -> pinch(null)
				PropId.HOVERED -> hovered(AnimatedValues.NONE)
				PropId.REPORTS_HOVER -> reportsHover(false)
				PropId.GRID_COLUMNS -> gridColumns(null)
				PropId.GRID_ROWS -> gridRows(null)
				PropId.GRID_COLUMN_START -> gridColumnStart(0, 0)
				PropId.GRID_COLUMN_END -> gridColumnEnd(0, 0)
				PropId.GRID_ROW_START -> gridRowStart(0, 0)
				PropId.GRID_ROW_END -> gridRowEnd(0, 0)
				PropId.RAW_POINTER -> rawPointer(0)
				PropId.HIT_SLOP -> hitSlop(HitSlop(0f, 0f, 0f, 0f))
				PropId.TOP_LEFT_RADIUS -> topLeftRadius(0.0f)
				PropId.TOP_RIGHT_RADIUS -> topRightRadius(0.0f)
				PropId.BOTTOM_RIGHT_RADIUS -> bottomRightRadius(0.0f)
				PropId.BOTTOM_LEFT_RADIUS -> bottomLeftRadius(0.0f)
				PropId.SAFE_AREA_PADDING -> safeAreaPadding(0)
				PropId.TRANSLATE_X -> translateX(1, 0.0f)
				PropId.TRANSLATE_Y -> translateY(1, 0.0f)
				PropId.TRANSLATE_X_RELATIVE_TO -> translateXRelativeTo(null)
				PropId.TRANSLATE_Y_RELATIVE_TO -> translateYRelativeTo(null)
				PropId.SCALE_X -> scaleX(1.0f)
				PropId.SCALE_Y -> scaleY(1.0f)
				PropId.ROTATION -> rotation(0.0f)
				PropId.TRANSITIONS -> transitions(emptyList())
				PropId.PRESSED -> pressed(AnimatedValues.NONE)
				PropId.EXIT -> exit(AnimatedValues.NONE)
				PropId.TOUCH_TARGET -> touchTarget(0.0f)
				PropId.ELEVATION -> elevation(0.0f)
				PropId.OVERFLOW_X -> overflowX(0)
				PropId.OVERFLOW_Y -> overflowY(0)
				PropId.BORDER_OVERLAY -> borderOverlay(false)
				PropId.ACCESSIBILITY_ERROR -> accessibilityError(null)
				PropId.ACCESSIBILITY_HIDDEN -> accessibilityHidden(false)
				PropId.HINT_COLOR -> hintColor(null)
				PropId.BORDER_GAP_EDGE -> borderGapEdge(0)
				PropId.BORDER_GAP_START -> borderGapStart(0.0f)
				PropId.BORDER_GAP_LENGTH -> borderGapLength(0.0f)
				PropId.REPORTS_IMAGE_LOAD -> reportsImageLoad(false)
				PropId.AUTO_MIRRORED -> autoMirrored(false)
				PropId.BACKGROUND_BRUSH -> backgroundBrush(null)
				PropId.BORDER_BRUSH -> borderBrush(null)
				PropId.MASK_BRUSH -> maskBrush(null)
				PropId.LAYER -> layer(false)
				PropId.BLEND_MODE -> blendMode(3)
				PropId.COLOR_MATRIX -> colorMatrix(FloatArray(0))
				PropId.CONTENT_DRAWING -> contentDrawing(null)
				PropId.BORDER_DASHED -> borderDashed(false)
				PropId.INSET_SHADOWS -> insetShadows(emptyList())
				PropId.POINTER_ICON -> pointerIcon(null)
				PropId.SCROLLBAR_WIDTH -> scrollbarWidth(0.0f)
				PropId.CLIP_SHAPE -> clipShape(null)
				PropId.BLUR -> blur(0.0f)
				PropId.AUTOFILL_HINTS -> autofillHints("")
				PropId.CLICKABLE_RANGES -> clickableRanges(emptyList())
				PropId.SELECTABLE -> selectable(false)
				PropId.TEST_TAG -> testTag("")
				PropId.INPUT_MASK -> inputMask("")
				PropId.INLINE_AT -> inlineAt(null)
				PropId.LONG_PRESS_RANGES -> longPressRanges(emptyList())
				PropId.DEBUG_NAME -> debugName("")
				PropId.SCROLLBAR_COLOR -> scrollbarColor(null)
				PropId.CLICK_LABEL -> clickLabel("")
				PropId.LONG_PRESS_LABEL -> longPressLabel("")
				PropId.KEYBOARD_FLAGS -> keyboardFlags(0)
				PropId.ANDROID_INPUT_TYPE_FLAGS -> androidInputTypeFlags(0)
				PropId.ANDROID_IME_FLAGS -> androidImeFlags(0)
				PropId.MAX_LENGTH -> maxLength(null)
				PropId.ALLOWED_CHARACTERS -> allowedCharacters("")
				PropId.RECEIVED_CONTENT_TYPES -> receivedContentTypes("")
				PropId.TEXT_INPUT_CUSTOMIZERS -> textInputCustomizers("")
				PropId.NATIVE_VIEW_NAME -> nativeViewName("")
				PropId.RIPPLE -> ripple(null)
				PropId.OVERLAY_MODAL -> overlayModal(false)
				PropId.ANCHOR_SIDE -> anchorSide(null)
				PropId.ANCHOR_ALIGN -> anchorAlign(0)
				PropId.OVERLAY_ORDER -> overlayOrder(0)
				PropId.OVERLAY_EDGE_MARGIN_X -> overlayEdgeMarginX(0.0f)
				PropId.OVERLAY_EDGE_MARGIN_Y -> overlayEdgeMarginY(0.0f)
				PropId.NATIVE_VIEW_ARGUMENTS -> nativeViewArguments("")
				PropId.RIPPLE_UNBOUNDED -> rippleUnbounded(false)
				PropId.VIEW_DECORATORS -> viewDecorators("")
				PropId.RENDER_EFFECT -> renderEffect("")
				PropId.ACCESSIBILITY_LABEL -> accessibilityLabel("")
				PropId.ACCESSIBILITY_ROLE -> accessibilityRole(null)
				PropId.CHECKED -> checked(null)
				PropId.SELECTED -> selected(null)
				PropId.EXPANDED -> expanded(null)
				PropId.DISABLED -> disabled(false)
				PropId.VALUE_RANGE -> valueRange(null)
				PropId.ADJUSTABLE -> adjustable(false)
				PropId.LIVE_REGION -> liveRegion(0)
				PropId.REPORTS_LAYOUT -> reportsLayout(false)
				PropId.DISPLAY_LIST -> displayList(DisplayList.NONE)
				PropId.LETTER_SPACING -> letterSpacing(0.0f)
				PropId.PANE_TITLE -> paneTitle("")
				PropId.DISMISSABLE -> dismissable(false)
				PropId.TRACKED_FRAME -> trackedFrame(null)
				PropId.FRAME_LENGTHS -> frameLengths(emptyList())
				PropId.ROW_HEIGHT_ESTIMATE -> rowHeightEstimate(48.0f)
				PropId.LIST_AXIS -> listAxis(1)
				PropId.LIST_LANES -> listLanes(1)
				PropId.LIST_STAGGERED -> listStaggered(false)
				PropId.LIST_REFRESHABLE -> listRefreshable(false)
				PropId.LIST_REFRESHING -> listRefreshing(false)
				PropId.LIST_STICKY_HEADERS -> listStickyHeaders(IntArray(0))
				PropId.LIST_PAGED -> listPaged(false)
				PropId.LIST_ANIMATED -> listAnimated(false)
				PropId.LIST_REORDERABLE -> listReorderable(false)
				PropId.SCROLL_SNAP_OFFSETS -> scrollSnapOffsets(FloatArray(0))
				PropId.REPORTS_LAYOUT_IN_WINDOW -> reportsLayoutInWindow(false)
				PropId.LIST_REFRESH_OFFSET -> listRefreshOffset(0.0f)
				PropId.LIST_REFRESH_COLOR -> listRefreshColor(null)
				PropId.LIST_REFRESH_CONTAINER_COLOR -> listRefreshContainerColor(null)
				PropId.LIST_REORDERABLE_ROWS -> listReorderableRows(IntArray(0))
				PropId.DRAG_HANDLE -> dragHandle(false)
				PropId.LIST_REFRESH_LABEL -> listRefreshLabel("")
				PropId.LIST_FULL_SPAN_ROWS -> listFullSpanRows(IntArray(0))
				PropId.NATIVE_VIEW_KEY -> nativeViewKey("")
				PropId.LIST_LANE_GAP -> listLaneGap(0.0f)
				PropId.LIST_CONTENT_PADDING_START -> listContentPaddingStart(0.0f)
				PropId.LIST_CONTENT_PADDING_END -> listContentPaddingEnd(0.0f)
				PropId.CUSTOM_ACTIONS -> customActions("")
				PropId.ROLE_DESCRIPTION -> roleDescription("")
				PropId.MERGE_DESCENDANTS -> mergeDescendants(false)
				PropId.TRAVERSAL_BEFORE -> traversalBefore("")
				PropId.TRAVERSAL_AFTER -> traversalAfter("")
				PropId.COLLECTION_INFO -> collectionInfo(null)
				PropId.COLLECTION_ITEM_INFO -> collectionItemInfo(null)
				PropId.LIST_CONTENT_PADDING_ALONG_START -> listContentPaddingAlongStart(0.0f)
				PropId.LIST_CONTENT_PADDING_ALONG_END -> listContentPaddingAlongEnd(0.0f)
				PropId.LIST_ITEM_GAP -> listItemGap(0.0f)
				PropId.LIST_OVERSCROLL -> listOverscroll(true)
				PropId.LIST_NESTED_SCROLLING -> listNestedScrolling(true)
				PropId.LIST_SNAP -> listSnap(0)
				PropId.LIST_SCROLL_STATE_REPORTED -> listScrollStateReported(false)
				PropId.LIST_REFRESH_VALUES -> listRefreshValues(IntArray(0))
				PropId.LIST_REFRESH_INDICATOR -> listRefreshIndicator(true)
				PropId.OVERLAY_TRAPS_FOCUS -> overlayTrapsFocus(false)
				PropId.ANCHOR_OFFSET_ALONG -> anchorOffsetAlong(0.0f)
				PropId.ANCHOR_OFFSET_AWAY -> anchorOffsetAway(0.0f)
				PropId.OVERLAY_Z_INDEX -> overlayZIndex(0)
				PropId.LIST_FOLLOWS_END -> listFollowsEnd(false)
				PropId.REPORTS_SCROLL_LAYOUT -> reportsScrollLayout(false)
				PropId.UNDERLINE -> underline(null)
				PropId.STRIKETHROUGH -> strikethrough(null)
				PropId.ELLIPSIS_TEXT -> ellipsisText("…")
				PropId.REPORTS_TEXT_LAYOUT -> reportsTextLayout(false)
				PropId.REPORTS_SELECTION_LAYOUT -> reportsSelectionLayout(false)
				PropId.TEXT_DIRECTION -> textDirection(0)
				PropId.TEXT_HYPHENS -> textHyphens(false)
				PropId.TEXT_LINE_BREAK -> textLineBreak(0)
				else -> throw IllegalArgumentException("unknown prop $id")
			}
		}
	}

	private const val MAX_STRING_SCRATCH = 64 * 1024
	private val stringScratch = ThreadLocal<ByteArray>()

	internal fun readString(buffer: ByteBuffer): String {
		val len = buffer.getInt()
		if (len == 0) return ""
		if (buffer.hasArray()) {
			val start = buffer.position()
			buffer.position(start + len)
			return String(buffer.array(), buffer.arrayOffset() + start, len, Charsets.UTF_8)
		}
		val bytes = if (len <= MAX_STRING_SCRATCH) {
			var scratch = stringScratch.get()
			if (scratch == null || scratch.size < len) {
				scratch = ByteArray(maxOf(len, 256))
				stringScratch.set(scratch)
			}
			scratch
		} else {
			ByteArray(len)
		}
		buffer.get(bytes, 0, len)
		return String(bytes, 0, len, Charsets.UTF_8)
	}

	private inline fun readLength(buffer: ByteBuffer, take: (Int, Float) -> Unit) {
		val tag = buffer.get().toInt()
		take(tag, if (tag == LengthTag.AUTO) 0f else buffer.getFloat())
	}

	private inline fun readGridPlacement(buffer: ByteBuffer, take: (Int, Int) -> Unit) {
		val tag = buffer.get().toInt()
		take(
			tag,
			when (tag) {
				GridPlacementTag.LINE -> buffer.getShort().toInt()
				GridPlacementTag.SPAN -> buffer.getShort().toInt() and 0xFFFF
				else -> 0
			},
		)
	}
}
