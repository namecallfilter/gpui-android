//! Generates the Kotlin host's copy of the wire constants and checks that the checked-in file is
//! current. To rewrite the file after changing a table:
//!
//! ```text
//! GPUI_ANDROID_BLESS=1 cargo test -p gpui-android-wire kotlin
//! ```

use std::fmt::Write;
use std::{env, fs};

use crate::accessibility::{
	AccessibilityAction, CUSTOM_ACTION_SEPARATOR, CollectionInfo, CollectionItemInfo, LiveRegion,
	Role, Toggled, ValueRange,
};
use crate::animated_prop::AnimatedProp;
use crate::batch::{NodeKind, OpCode, WIRE_VERSION};
use crate::binding::Easing;
use crate::blend_mode::BlendMode;
use crate::box_shadows::BoxShadow;
use crate::brush::{
	BrushArea, BrushCircle, BrushImage, BrushLine, BrushPattern, BrushSweep, BrushTag, ColorStop,
	PatternShape, RadialShape, RadialSize,
};
use crate::click_source::ClickSource;
use crate::display_list::{
	ClipRect, CommandRect, CommandTag, FillRule, ImageRect, LineCap, LineJoin, Quad, QuadShadow,
	SegmentTag, Stroke, TextLine, Transform,
};
use crate::drag::{ContentScroll, Drag, DragKind, TravelUnit};
use crate::frame_length::{FrameLength, FrameQuantity};
use crate::image_load::ImageLoad;
use crate::outline::Outline;
use crate::pinch::Pinch;
use crate::pointer_icon::PointerIcon;
use crate::pointer_phase::PointerPhase;
use crate::prop::{self, PropChange, PropId};
use crate::raw_pointer::{HitSlop, LongPress, PointerAction, PointerTool, RawPointer};
use crate::source_rect::SourceRect;
use crate::svg_path::SvgPath;
use crate::system_bar_icons::SystemBarIcons;
use crate::text_layout::{LaidCharacter, LaidLine, TextLayout, TextLayoutRequest};
use crate::text_runs::{ImageLayer, ImageStack, InlineImage, TextDecoration, TextRange, TextRun};
use crate::text_shadow::TextShadow;
use crate::timing::{Timing, TimingKind};
use crate::transition::Transition;
use crate::value::{
	AlignContent, AlignItems, AnchorAlign, AnchorSide, Display, Edge, EllipsisPlace, FlexDirection,
	FlexWrap, GridPlacementTag, ImageCachePolicy, ImeAction, InlineAlignment, InputType,
	KeyboardFlag, LengthTag, LineBreak, ListAlignment, ListSnap, ObjectFit, Overflow,
	PointerEvents, Position, RevealAt, TextAlign, TextDirection, TileMode,
};
use crate::value_source::{Axis, Repeat, ValueSourceKind};

const PATH: &str = concat!(
	env!("CARGO_MANIFEST_DIR"),
	"/../../android/host/src/main/kotlin/io/github/namecallfilter/gpui/Wire.kt"
);

const TABLES: &[(&str, &[(&str, u16)])] = &[
	("OpCode", OpCode::VARIANTS),
	("NodeKind", NodeKind::VARIANTS),
	("ValueSourceKind", ValueSourceKind::VARIANTS),
	("Axis", Axis::VARIANTS),
	("Repeat", Repeat::VARIANTS),
	("PropId", PropId::VARIANTS),
	("LengthTag", LengthTag::VARIANTS),
	("Display", Display::VARIANTS),
	("GridPlacementTag", GridPlacementTag::VARIANTS),
	("FlexDirection", FlexDirection::VARIANTS),
	("FlexWrap", FlexWrap::VARIANTS),
	("AlignItems", AlignItems::VARIANTS),
	("AlignContent", AlignContent::VARIANTS),
	("Position", Position::VARIANTS),
	("Overflow", Overflow::VARIANTS),
	("Edge", Edge::VARIANTS),
	("PointerEvents", PointerEvents::VARIANTS),
	("AnchorSide", AnchorSide::VARIANTS),
	("AnchorAlign", AnchorAlign::VARIANTS),
	("FrameQuantity", FrameQuantity::VARIANTS),
	("ListAlignment", ListAlignment::VARIANTS),
	("ListSnap", ListSnap::VARIANTS),
	("RevealAt", RevealAt::VARIANTS),
	("TextAlign", TextAlign::VARIANTS),
	("TextDirection", TextDirection::VARIANTS),
	("LineBreak", LineBreak::VARIANTS),
	("ObjectFit", ObjectFit::VARIANTS),
	("EllipsisPlace", EllipsisPlace::VARIANTS),
	("TileMode", TileMode::VARIANTS),
	("BlendMode", BlendMode::VARIANTS),
	("InlineAlignment", InlineAlignment::VARIANTS),
	("ImageCachePolicy", ImageCachePolicy::VARIANTS),
	("InputType", InputType::VARIANTS),
	("ImeAction", ImeAction::VARIANTS),
	("KeyboardFlag", KeyboardFlag::VARIANTS),
	("ClickSource", ClickSource::VARIANTS),
	("PointerIcon", PointerIcon::VARIANTS),
	("PointerPhase", PointerPhase::VARIANTS),
	("RawPointer", RawPointer::VARIANTS),
	("LongPress", LongPress::VARIANTS),
	("PointerAction", PointerAction::VARIANTS),
	("PointerTool", PointerTool::VARIANTS),
	("ImageLoad", ImageLoad::VARIANTS),
	("Role", Role::VARIANTS),
	("Toggled", Toggled::VARIANTS),
	("LiveRegion", LiveRegion::VARIANTS),
	("AccessibilityAction", AccessibilityAction::VARIANTS),
	("DrawCommand", CommandTag::VARIANTS),
	("FillRule", FillRule::VARIANTS),
	("LineCap", LineCap::VARIANTS),
	("LineJoin", LineJoin::VARIANTS),
	("BrushKind", BrushTag::VARIANTS),
	("PatternShape", PatternShape::VARIANTS),
	("PathSegment", SegmentTag::VARIANTS),
	("RadialShape", RadialShape::VARIANTS),
	("RadialSize", RadialSize::VARIANTS),
	("TimingKind", TimingKind::VARIANTS),
	("TravelUnit", TravelUnit::VARIANTS),
	("DragKind", DragKind::VARIANTS),
	("ContentScroll", ContentScroll::VARIANTS),
	("SystemBarIcons", SystemBarIcons::VARIANTS),
];

/// How a value of one wire type crosses into Kotlin.
#[derive(Clone, Copy)]
enum Shape {
	/// A `LengthTag` and a number, which is 0 for an automatic length.
	Length,
	/// A `GridPlacementTag` and a number, which is 0 for an automatic placement.
	GridPlacement,
	One(One),
}

/// A wire type that is one Kotlin value, or one that is `null` where the wire type is an option.
#[derive(Clone, Copy)]
struct One {
	kind: Kind,
	optional: bool,
}

#[derive(Clone, Copy)]
enum Kind {
	Bool,
	/// A one-byte code, passed as an `Int`.
	Code,
	/// A `u16`, such as a prop's id, passed as an `Int`.
	Short,
	/// A `u32` or an `i32`, passed as an `Int`.
	Count,
	Float,
	/// The color's `0xRRGGBBAA` bits, passed as an `Int`.
	Rgba,
	Text,
	/// A list of the `TextRun` class that [`text_runs`] writes.
	TextRuns,
	/// A list of the `TextRange` class that [`text_runs`] writes.
	TextRanges,
	/// The `InlineImage` class that [`text_runs`] writes.
	InlineImage,
	/// The `ImageStack` class that [`text_runs`] writes.
	ImageStack,
	/// A list of the `ImageLayer` class that [`text_runs`] writes.
	ImageLayers,
	/// The `TextDecoration` class that [`text_runs`] writes.
	TextDecoration,
	/// The host's `Brush` class, which its `readBrush` reads.
	Brush,
	/// The `BrushArea` class that [`display_list`] writes.
	BrushArea,
	/// A list of the `ColorStop` class that [`text_runs`] writes.
	ColorStops,
	/// A list of the `TextShadow` class that [`text_runs`] writes.
	TextShadows,
	/// A list of the `BoxShadow` class that [`box_shadows`] writes.
	BoxShadows,
	/// Whole numbers, as an `IntArray`: the ids of driven values or the indices of rows.
	Ints,
	/// A list of the `Transition` class that [`transitions`] writes.
	Transitions,
	/// A list of the `FrameLength` class that [`frame_lengths`] writes.
	FrameLengths,
	/// The `Timing` class that [`transitions`] writes.
	Timing,
	/// The `AnimatedValues` class that [`animated_values`] writes.
	AnimatedValues,
	/// The `ValueRange` class that [`generate`] writes.
	ValueRange,
	/// The `DisplayList` class that [`display_list`] writes.
	DisplayList,
	/// The `Outline` class that [`generate`] writes.
	Outline,
	/// The segments of an outline, as an Android `Path` that the host's `readPath` reads.
	Path,
	/// Numbers, as a `FloatArray`.
	Floats,
	/// The `Drag` class that [`generate`] writes.
	Drag,
	/// The `Pinch` class that [`generate`] writes.
	Pinch,
	/// The `SourceRect` class that [`generate`] writes.
	SourceRect,
	/// The `SvgPath` class that [`generate`] writes.
	SvgPath,
	/// The `HitSlop` class that [`generate`] writes.
	HitSlop,
	/// The `CollectionInfo` class that [`generate`] writes.
	CollectionInfo,
	/// The `CollectionItemInfo` class that [`generate`] writes.
	CollectionItemInfo,
}

impl Shape {
	fn of(value_type: &str) -> Self {
		match value_type {
			"Length" | "DefiniteLength" => Self::Length,
			"GridPlacement" => Self::GridPlacement,
			one => Self::One(One::of(one)),
		}
	}

	fn parameters(self) -> String {
		match self {
			Self::Length => "tag: Int, value: Float".to_owned(),
			Self::GridPlacement => "tag: Int, value: Int".to_owned(),
			Self::One(one) => {
				let name = match one.kind {
					Kind::Rgba => "rgba",
					_ => "value",
				};
				format!("{name}: {}", one.kotlin_type())
			}
		}
	}

	/// The Kotlin statement that reads a value from `buffer` and passes it to `method`.
	fn read(self, method: &str) -> String {
		match self {
			Self::Length => format!("readLength(buffer) {{ tag, value -> {method}(tag, value) }}"),
			Self::GridPlacement => {
				format!("readGridPlacement(buffer) {{ tag, value -> {method}(tag, value) }}")
			}
			Self::One(one) => format!("{method}({})", one.read()),
		}
	}

	/// The Kotlin arguments for the value encoded in `bytes`.
	fn arguments(self, bytes: &[u8]) -> String {
		match self {
			Self::Length => match bytes {
				[tag] => format!("{tag}, 0f"),
				[tag, number @ ..] => format!("{tag}, {}", float(number)),
				[] => panic!("a length starts with its tag"),
			},
			Self::GridPlacement => match bytes {
				[tag] => format!("{tag}, 0"),
				_ => panic!("write the Kotlin for a grid placement that is a default"),
			},
			Self::One(one) => one.argument(bytes),
		}
	}
}

impl One {
	fn of(value_type: &str) -> Self {
		let inner = value_type
			.strip_prefix("Option<")
			.and_then(|rest| rest.strip_suffix('>'));
		let kind = match inner.unwrap_or(value_type) {
			"bool" => Kind::Bool,
			"Display" | "FlexDirection" | "FlexWrap" | "AlignItems" | "AlignContent"
			| "Position" | "Overflow" | "Edge" | "PointerEvents" | "ListAlignment"
			| "TextAlign" | "TextDirection" | "LineBreak" | "ObjectFit" | "InputType"
			| "ImeAction" | "Role" | "Toggled" | "LiveRegion" | "LineCap" | "LineJoin"
			| "TimingKind" | "AnchorSide" | "AnchorAlign" | "FrameQuantity" | "Axis"
			| "TravelUnit" | "DragKind" | "ContentScroll" | "Sides" | "ImageCachePolicy"
			| "FillRule" | "RadialShape" | "RadialSize" | "RawPointer" | "LongPress"
			| "EllipsisPlace" | "InlineAlignment" | "TileMode" | "ListSnap" | "BlendMode"
			| "PatternShape" | "PointerIcon" => Kind::Code,
			"u32" | "i32" | "ValueId" | "FrameId" => Kind::Count,
			"f32" | "NonNegative" => Kind::Float,
			"Rgba" => Kind::Rgba,
			"&'text str" => Kind::Text,
			"TextRuns<'text>" => Kind::TextRuns,
			"TextRanges<'text>" => Kind::TextRanges,
			"InlineImage<'text>" => Kind::InlineImage,
			"ImageStack<'text>" => Kind::ImageStack,
			"ImageLayers<'text>" => Kind::ImageLayers,
			"TextDecoration" => Kind::TextDecoration,
			"Brush<'text>" => Kind::Brush,
			"BrushArea" => Kind::BrushArea,
			"ColorStops<'text>" => Kind::ColorStops,
			"TextShadows<'text>" => Kind::TextShadows,
			"BoxShadows<'text>" => Kind::BoxShadows,
			"ValueIds<'text>" | "RowIndices<'text>" => Kind::Ints,
			"Transitions<'text>" => Kind::Transitions,
			"FrameLengths<'text>" => Kind::FrameLengths,
			"Timing" => Kind::Timing,
			"AnimatedValues<'text>" => Kind::AnimatedValues,
			"u16" | "PropId" => Kind::Short,
			"ValueRange" => Kind::ValueRange,
			"DisplayList<'text>" => Kind::DisplayList,
			"Outline<'text>" => Kind::Outline,
			"Segments<'text>" => Kind::Path,
			"SnapPoints<'text>" | "ColorMatrix<'text>" => Kind::Floats,
			"Drag<'text>" => Kind::Drag,
			"Pinch" => Kind::Pinch,
			"SourceRect" => Kind::SourceRect,
			"SvgPath<'text>" => Kind::SvgPath,
			"HitSlop" => Kind::HitSlop,
			"CollectionInfo" => Kind::CollectionInfo,
			"CollectionItemInfo" => Kind::CollectionItemInfo,
			other => panic!("teach `Kind` how Kotlin takes a `{other}`"),
		};
		Self {
			kind,
			optional: inner.is_some(),
		}
	}

	fn kotlin_type(self) -> String {
		let kind = match self.kind {
			Kind::Bool => "Boolean",
			Kind::Code | Kind::Short | Kind::Count | Kind::Rgba => "Int",
			Kind::Float => "Float",
			Kind::Text => "String",
			Kind::TextRuns => "List<TextRun>",
			Kind::TextRanges => "List<TextRange>",
			Kind::InlineImage => "InlineImage",
			Kind::ImageStack => "ImageStack",
			Kind::ImageLayers => "List<ImageLayer>",
			Kind::TextDecoration => "TextDecoration",
			Kind::Brush => "Brush",
			Kind::BrushArea => "BrushArea",
			Kind::ColorStops => "List<ColorStop>",
			Kind::TextShadows => "List<TextShadow>",
			Kind::BoxShadows => "List<BoxShadow>",
			Kind::Ints => "IntArray",
			Kind::Transitions => "List<Transition>",
			Kind::FrameLengths => "List<FrameLength>",
			Kind::Timing => "Timing",
			Kind::AnimatedValues => "AnimatedValues",
			Kind::ValueRange => "ValueRange",
			Kind::DisplayList => "DisplayList",
			Kind::Outline => "Outline",
			Kind::Path => "Path",
			Kind::Floats => "FloatArray",
			Kind::Drag => "Drag",
			Kind::Pinch => "Pinch",
			Kind::SourceRect => "SourceRect",
			Kind::SvgPath => "SvgPath",
			Kind::HitSlop => "HitSlop",
			Kind::CollectionInfo => "CollectionInfo",
			Kind::CollectionItemInfo => "CollectionItemInfo",
		};
		let optional = if self.optional { "?" } else { "" };
		format!("{kind}{optional}")
	}

	/// The Kotlin expression that reads a value from `buffer`.
	fn read(self) -> String {
		let value = match self.kind {
			Kind::Bool => "buffer.get().toInt() != 0",
			Kind::Code => "buffer.get().toInt()",
			Kind::Count | Kind::Rgba => "buffer.getInt()",
			Kind::Float => "buffer.getFloat()",
			Kind::Text => "readString(buffer)",
			Kind::TextRuns => "readTextRuns(buffer)",
			Kind::TextRanges => "readTextRanges(buffer)",
			Kind::InlineImage => "readInlineImage(buffer)",
			Kind::ImageStack => "readImageStack(buffer)",
			Kind::ImageLayers => "readImageLayers(buffer)",
			Kind::TextDecoration => "readTextDecoration(buffer)",
			Kind::Brush => "readBrush(buffer)",
			Kind::BrushArea => "readBrushArea(buffer)",
			Kind::ColorStops => "readColorStops(buffer)",
			Kind::TextShadows => "readTextShadows(buffer)",
			Kind::BoxShadows => "readBoxShadows(buffer)",
			Kind::Ints => "IntArray(buffer.getInt()) { buffer.getInt() }",
			Kind::Transitions => "readTransitions(buffer)",
			Kind::FrameLengths => "readFrameLengths(buffer)",
			Kind::Timing => "readTiming(buffer)",
			Kind::AnimatedValues => "readAnimatedValues(buffer)",
			Kind::Short => "buffer.getShort().toInt() and 0xFFFF",
			Kind::ValueRange => "readValueRange(buffer)",
			Kind::DisplayList => "readDisplayList(buffer)",
			Kind::Outline => "readOutline(buffer)",
			Kind::Path => "readPath(buffer)",
			Kind::Floats => "FloatArray(buffer.getInt()) { buffer.getFloat() }",
			Kind::Drag => "readDrag(buffer)",
			Kind::Pinch => "readPinch(buffer)",
			Kind::SourceRect => "readSourceRect(buffer)",
			Kind::SvgPath => "readSvgPath(buffer)",
			Kind::HitSlop => "readHitSlop(buffer)",
			Kind::CollectionInfo => "readCollectionInfo(buffer)",
			Kind::CollectionItemInfo => "readCollectionItemInfo(buffer)",
		};
		if self.optional {
			format!("if (buffer.get().toInt() != 0) {value} else null")
		} else {
			value.to_owned()
		}
	}

	/// The Kotlin expression for the value encoded in `bytes`.
	fn argument(self, bytes: &[u8]) -> String {
		let ((false, bytes) | (true, [1, bytes @ ..])) = (self.optional, bytes) else {
			return "null".to_owned();
		};
		match self.kind {
			Kind::Bool => (bytes[0] != 0).to_string(),
			Kind::Code => bytes[0].to_string(),
			Kind::Short => {
				u16::from_le_bytes(bytes.try_into().expect("it is two bytes")).to_string()
			}
			Kind::Count | Kind::Rgba => {
				let bits = u32::from_le_bytes(bytes.try_into().expect("it is four bytes"));
				bits.cast_signed().to_string()
			}
			Kind::Float => float(bytes),
			Kind::Text => {
				let text = str::from_utf8(&bytes[4..]).expect("the encoder writes UTF-8");
				assert!(
					!text.contains(['$', '\\', '"']),
					"escape the default text for Kotlin"
				);
				format!("\"{text}\"")
			}
			Kind::TextRuns
			| Kind::TextRanges
			| Kind::BoxShadows
			| Kind::Transitions
			| Kind::FrameLengths => {
				assert_eq!(
					bytes, [0; 4],
					"write the Kotlin for a list that is not empty"
				);
				"emptyList()".to_owned()
			}
			Kind::Ints => {
				assert_eq!(
					bytes, [0; 4],
					"write the Kotlin for a list that is not empty"
				);
				"IntArray(0)".to_owned()
			}
			Kind::Floats => {
				assert_eq!(
					bytes, [0; 4],
					"write the Kotlin for a list that is not empty"
				);
				"FloatArray(0)".to_owned()
			}
			Kind::AnimatedValues => {
				assert_eq!(
					bytes, [0; 4],
					"write the Kotlin for values that are not none"
				);
				"AnimatedValues.NONE".to_owned()
			}
			Kind::InlineImage
			| Kind::ImageStack
			| Kind::ImageLayers
			| Kind::TextDecoration
			| Kind::ColorStops
			| Kind::TextShadows => {
				panic!("write the Kotlin for a part of a run that is a default")
			}
			Kind::Brush | Kind::BrushArea => {
				panic!("write the Kotlin for a brush that is a default")
			}
			Kind::ValueRange => panic!("write the Kotlin for a range that is a default"),
			Kind::Timing => panic!("write the Kotlin for a timing that is a default"),
			Kind::Drag => panic!("write the Kotlin for a drag that is a default"),
			Kind::Outline | Kind::Path => {
				panic!("write the Kotlin for an outline that is a default")
			}
			Kind::Pinch => panic!("write the Kotlin for a pinch that is a default"),
			Kind::SourceRect => panic!("write the Kotlin for a part of an image that is a default"),
			Kind::SvgPath => panic!("write the Kotlin for an SVG path that is a default"),
			Kind::CollectionInfo | Kind::CollectionItemInfo => {
				panic!("write the Kotlin for a collection's info that is a default")
			}
			Kind::HitSlop => {
				assert_eq!(
					bytes, [0; 16],
					"write the Kotlin for a hit slop that is not none"
				);
				"HitSlop(0f, 0f, 0f, 0f)".to_owned()
			}
			Kind::DisplayList => {
				assert_eq!(
					bytes, [0; 16],
					"write the Kotlin for a list that is not empty"
				);
				"DisplayList.NONE".to_owned()
			}
		}
	}
}

fn float(bytes: &[u8]) -> String {
	let bytes = bytes.try_into().expect("a float is four bytes");
	format!("{:?}f", f32::from_le_bytes(bytes))
}

fn generate() -> String {
	let mut kotlin = format!(
		"// Generated from the tables in crates/gpui-android-wire. Do not edit: see crates/gpui-android-wire/src/kotlin.rs.\n\
		 package io.github.namecallfilter.gpui\n\n\
		 import android.graphics.Path\n\
		 import java.nio.ByteBuffer\n\
		 import java.nio.ByteOrder\n\n\
		 internal object Wire {{\n\
		 \tconst val VERSION = {WIRE_VERSION}\n\
		 \tconst val PROP_END = {}\n\
		 \tconst val PROP_RESET = {:#x}\n\
		 \tconst val PROP_BIND = {:#x}\n",
		prop::END,
		prop::RESET,
		prop::BIND,
	);
	kotlin.push_str(&tables());
	kotlin.push_str(&text_runs());
	kotlin.push_str(&box_shadows());
	kotlin.push_str(&transitions());
	kotlin.push_str(&frame_lengths());
	kotlin.push_str(&display_list());
	kotlin.push_str(&class(
		"Easing",
		&[
			"How a canvas's drawing moves over an interval between two stops of the drawings it is",
			"bound to: along the cubic Bézier curve from (0, 0) to (1, 1) through ([x1], [y1]) and",
			"([x2], [y2]).",
		],
		Easing::FIELDS,
	));
	kotlin.push_str(&class(
		"Outline",
		&[
			"The shape inside [segments], by the [FillRule] [rule], in a box [width] by [height], which it is",
			"stretched with.",
		],
		Outline::FIELDS,
	));
	kotlin.push_str(&accessibility());
	kotlin.push_str(&class(
		"Drag",
		&[
			"A drag that a node declares, which moves the value [value] from [min] to [max] as the finger",
			"moves [travel] [TravelUnit]s along [axis], by its movement or its position as [kind] says,",
			"and settles it on one of [snapPoints] with [settle], as [velocityThreshold] and",
			"[positionalThreshold] choose, or has it coast with the friction [coast] if it has none,",
			"leaving the touch to content inside the node that scrolls while the value is at the bound",
			"[scrollsContentAt] names.",
		],
		Drag::FIELDS,
	));
	kotlin.push_str(&class(
		"Pinch",
		&[
			"A pinch that a node declares, which moves the value [scale] from [minScale] to [maxScale], the",
			"value [rotation] in degrees and the values [panX] and [panY] in dp with two fingers, each if it",
			"names one.",
		],
		Pinch::FIELDS,
	));
	kotlin.push_str(&class(
		"SourceRect",
		&[
			"The part of an image that an image node shows, in the image's pixels from its top left",
			"corner.",
		],
		SourceRect::FIELDS,
	));
	kotlin.push_str(&class(
		"SvgPath",
		&[
			"A single SVG path in its view box, which an SVG node draws directly as a vector in its",
			"`TextColor`.",
		],
		SvgPath::FIELDS,
	));
	kotlin.push_str(&class(
		"HitSlop",
		&["How far past each edge of a node's view, in dp, the view takes touches."],
		HitSlop::FIELDS,
	));
	kotlin.push_str(&animated_values());
	kotlin.push_str(&text_layout());
	kotlin.push_str(&defaults());
	kotlin.push_str(&prop_reader());
	kotlin.push_str("}\n");
	kotlin
}

/// The records of what a node tells accessibility services, and what separates its custom actions.
fn accessibility() -> String {
	let mut kotlin = format!(
		"\tconst val CUSTOM_ACTION_SEPARATOR = '\\u{:04X}'\n",
		u32::from(CUSTOM_ACTION_SEPARATOR)
	);
	kotlin.push_str(&class(
		"ValueRange",
		&["A value from [min] to [max], as a slider or a progress indicator has one."],
		ValueRange::FIELDS,
	));
	kotlin.push_str(&class(
		"CollectionInfo",
		&["A collection of [rows] rows and [columns] columns, as a grid or a table is."],
		CollectionInfo::FIELDS,
	));
	kotlin.push_str(&class(
		"CollectionItemInfo",
		&[
			"An item of a collection that starts at row [row] and column [column], from 0, covers [rowSpan]",
			"rows and [columnSpan] columns, and heads its row or column if [heading].",
		],
		CollectionItemInfo::FIELDS,
	));
	kotlin
}

fn tables() -> String {
	let mut out = String::new();
	for (table, variants) in TABLES {
		write!(out, "\n\tobject {table} {{\n").expect("writing to a String cannot fail");
		for (variant, code) in *variants {
			let name = screaming_snake_case(variant);
			writeln!(out, "\t\tconst val {name} = {code}")
				.expect("writing to a String cannot fail");
		}
		out.push_str("\t}\n");
	}
	out
}

/// The Kotlin classes that a run of a text, its image and a range of a text are read into, and the
/// functions that read the runs and the ranges of a text.
fn text_runs() -> String {
	let run = class(
		"TextRun",
		&[
			"A part of a text that is drawn in another style than the text's own, or as an image",
			"in its place, from [start] to [end] in UTF-16 code units. A field that is null leaves",
			"the run what the text's prop of that name gives it.",
		],
		TextRun::FIELDS,
	);
	let decoration = class(
		"TextDecoration",
		&[
			"A line that is drawn under or through letters, [thickness] dp thick, in [color] or, if that is",
			"null, the letters' own.",
		],
		TextDecoration::FIELDS,
	);
	let image = class(
		"InlineImage",
		&["An image that is drawn in the place of a part of a text, [width] by [height] dp."],
		InlineImage::FIELDS,
	);
	let stack = class(
		"ImageStack",
		&[
			"The [layers] that are drawn over an inline image, which takes the room of them all if [fitted].",
		],
		ImageStack::FIELDS,
	);
	let layer = class(
		"ImageLayer",
		&[
			"An image that is drawn over an inline image, whose [AnchorAlign]s [across] and [down] line up",
			"with its own.",
		],
		ImageLayer::FIELDS,
	);
	let stop = class(
		"ColorStop",
		&["The color [color] at [at] along a gradient."],
		ColorStop::FIELDS,
	);
	let shadow = class(
		"TextShadow",
		&["A shadow that the letters of a run cast, with its lengths in dp."],
		TextShadow::FIELDS,
	);
	let range = class(
		"TextRange",
		&["A part of a text, from [start] to [end] in UTF-16 code units."],
		TextRange::FIELDS,
	);
	format!(
		"{run}{decoration}{image}{stack}{layer}{stop}{shadow}{range}\n\
		 \tprivate fun readTextRuns(buffer: ByteBuffer): List<TextRun> =\n\
		 \t\tList(buffer.getInt()) {{ readTextRun(buffer) }}\n\n\
		 \tprivate fun readImageLayers(buffer: ByteBuffer): List<ImageLayer> =\n\
		 \t\tList(buffer.getInt()) {{ readImageLayer(buffer) }}\n\n\
		 \tprivate fun readColorStops(buffer: ByteBuffer): List<ColorStop> =\n\
		 \t\tList(buffer.getInt()) {{ readColorStop(buffer) }}\n\n\
		 \tprivate fun readTextShadows(buffer: ByteBuffer): List<TextShadow> =\n\
		 \t\tList(buffer.getInt()) {{ readTextShadow(buffer) }}\n\n\
		 \tprivate fun readTextRanges(buffer: ByteBuffer): List<TextRange> =\n\
		 \t\tList(buffer.getInt()) {{ readTextRange(buffer) }}\n"
	)
}

/// The Kotlin class that a shadow of a box is read into, and the function that reads the shadows
/// of a box.
fn box_shadows() -> String {
	let shadow = class(
		"BoxShadow",
		&["A shadow of a box, in the color [color], with its lengths in dp."],
		BoxShadow::FIELDS,
	);
	format!(
		"{shadow}\n\
		 \tprivate fun readBoxShadows(buffer: ByteBuffer): List<BoxShadow> =\n\
		 \t\tList(buffer.getInt()) {{ readBoxShadow(buffer) }}\n"
	)
}

/// The Kotlin classes that a timing and a transition of a prop are read into, and the function that
/// reads the transitions of a node.
fn transitions() -> String {
	let timing = class(
		"Timing",
		&[
			"How a number moves to a new one: a [TimingKind.TWEEN] over [duration] milliseconds along the",
			"cubic Bézier curve through ([x1], [y1]) and ([x2], [y2]), or a [TimingKind.SPRING] of",
			"[stiffness] and [dampingRatio].",
		],
		Timing::FIELDS,
	);
	let transition = class(
		"Transition",
		&["How [prop] moves to each new value."],
		Transition::FIELDS,
	);
	format!(
		"{timing}{transition}\n\
		 \tprivate fun readTransitions(buffer: ByteBuffer): List<Transition> =\n\
		 \t\tList(buffer.getInt()) {{ readTransition(buffer) }}\n"
	)
}

/// The Kotlin class that a prop's length that follows a frame is read into, and the function that
/// reads those of a node.
fn frame_lengths() -> String {
	let length = class(
		"FrameLength",
		&[
			"A length of [prop] that is [scale] times the [FrameQuantity] [quantity] of the laid-out frame",
			"that [frame] names, in dp, plus [offset] dp.",
		],
		FrameLength::FIELDS,
	);
	format!(
		"{length}\n\
		 \tprivate fun readFrameLengths(buffer: ByteBuffer): List<FrameLength> =\n\
		 \t\tList(buffer.getInt()) {{ readFrameLength(buffer) }}\n"
	)
}

/// The Kotlin class that a display list is read into, which keeps its commands as they are on the
/// wire, and the function that reads one, with the classes and functions that read the parts of a
/// command that are structs, and what each field of those structs is.
const DISPLAY_LIST: &str = "\n\t/**\n\
	 \t * What a canvas draws: [count] commands, as the wire encodes them in [commands], recorded for a\n\
	 \t * canvas [width] by [height] dp.\n\
	 \t */\n\
	 \tclass DisplayList(val width: Float, val height: Float, val count: Int, val commands: ByteArray) {\n\
	 \t\tcompanion object {\n\
	 \t\t\tval NONE = DisplayList(0f, 0f, 0, ByteArray(0))\n\
	 \t\t}\n\
	 \t}\n\n\
	 \tinternal fun readDisplayList(buffer: ByteBuffer): DisplayList {\n\
	 \t\tval width = buffer.getFloat()\n\
	 \t\tval height = buffer.getFloat()\n\
	 \t\tval count = buffer.getInt()\n\
	 \t\tval commands = ByteArray(buffer.getInt())\n\
	 \t\tbuffer.get(commands)\n\
	 \t\treturn DisplayList(width, height, count, commands)\n\
	 \t}\n";

/// The Kotlin classes of the structs of a display list's commands, and the codes of their fields'
/// kinds for `Fields`.
#[derive(Default)]
struct Listed {
	classes: String,
	kinds: String,
}

impl Listed {
	fn add(&mut self, name: &str, doc: &[&str], fields: &[(&str, &str)]) {
		self.classes.push_str(&class(name, doc, fields));
		let codes: String = fields
			.iter()
			.map(|(_, value_type)| match One::of(value_type).kind {
				Kind::Float if *value_type == "NonNegative" => 'z',
				Kind::Float => 'n',
				Kind::Rgba => 'c',
				Kind::Code | Kind::Bool => 'b',
				_ => panic!("teach `display_list` what a `{value_type}` field of a struct is"),
			})
			.collect();
		let name = screaming_snake_case(name);
		writeln!(self.kinds, "\t\tconst val {name} = \"{codes}\"")
			.expect("writing to a String cannot fail");
	}
}

fn display_list() -> String {
	let mut list = Listed::default();
	list.add(
		"Stroke",
		&["How an outline is stroked, apart from its dash lengths, with its lengths in dp."],
		Stroke::FIELDS,
	);
	brushes(&mut list);
	list.add(
		"ClipRect",
		&["A rectangle that what is drawn is clipped to, in dp."],
		ClipRect::FIELDS,
	);
	list.add(
		"Transform",
		&[
			"A change of coordinates: a point is scaled, then rotated [rotation] degrees clockwise, about",
			"([originX], [originY]), then translated, all in dp.",
		],
		Transform::FIELDS,
	);
	list.add(
		"Quad",
		&[
			"A rectangle with rounded corners and a border, in dp, drawn as a node's box is, with its",
			"colors as `0xRRGGBBAA`.",
		],
		Quad::FIELDS,
	);
	list.add(
		"QuadShadow",
		&["A shadow of a rectangle with rounded corners, in the color [color], in dp."],
		QuadShadow::FIELDS,
	);
	list.add(
		"TextLine",
		&[
			"How a line of text is drawn: [anchor] of its width left of [x] dp, the middle of its font's height at",
			"[y] dp, [size] sp, [weight] from 1 to 1000 and [letterSpacing] in ems, with its color as `0xRRGGBBAA`.",
		],
		TextLine::FIELDS,
	);
	list.add(
		"ImageRect",
		&[
			"A rectangle, in dp, that an image is fitted to as the [ObjectFit] [fit] says and cut to the rounded",
			"corners of.",
		],
		ImageRect::FIELDS,
	);
	list.add(
		"CommandRect",
		&["A rectangle, in dp, that a command the app's own code on the host registered draws in."],
		CommandRect::FIELDS,
	);
	let Listed { classes, kinds } = list;
	format!(
		"{DISPLAY_LIST}{classes}\n\
		 \t/**\n\
		 \t * What each field of each struct in a display list's commands is, in order: `n` a number, `z` a number\n\
		 \t * that is held at 0 where a transition moves it below 0 and `c` a color, each four bytes, and `b` a byte\n\
		 \t * that is a code or a flag.\n\
		 \t */\n\
		 \tobject Fields {{\n\
		 {kinds}\
		 \t}}\n"
	)
}

/// The structs of a brush, apart from its gradient's stops, which a text run's brush shares.
fn brushes(list: &mut Listed) {
	list.add(
		"BrushCircle",
		&[
			"Where a radial gradient goes out from, in fractions of its box's width and height, and how far,",
			"as the [RadialShape] [shape] and the [RadialSize] [size] measure [radius] from the box.",
		],
		BrushCircle::FIELDS,
	);
	list.add(
		"BrushLine",
		&[
			"The line a gradient goes along, from ([startX], [startY]) at 0 to ([endX], [endY]) at 1, in fractions",
			"of its box's width and height.",
		],
		BrushLine::FIELDS,
	);
	list.add(
		"BrushSweep",
		&[
			"Where a sweep gradient turns about, in fractions of its box's width and height, and the angle it",
			"starts at, [startAngle] degrees clockwise from up.",
		],
		BrushSweep::FIELDS,
	);
	list.add(
		"BrushArea",
		&["The box that a brush fills, in dp, in the coordinates of what it is drawn in."],
		BrushArea::FIELDS,
	);
	list.add(
		"BrushImage",
		&[
			"How an image brush draws its image in its box: fitted as the [ObjectFit] [fit] says, with what",
			"the [TileMode] [tile] says past its edges, at [opacity] from 0 to 1.",
		],
		BrushImage::FIELDS,
	);
	list.add(
		"BrushPattern",
		&[
			"What a pattern brush repeats from the top left of its box, a [PatternShape] in [color]: stripes that",
			"are [size] dp wide along the box with [gap] dp between them, or squares with sides of [size].",
		],
		BrushPattern::FIELDS,
	);
}

/// The Kotlin class `name` of a struct with `fields`, documented with the lines of `doc`, and the
/// function that reads one.
fn class(name: &str, doc: &[&str], fields: &[(&str, &str)]) -> String {
	let doc = doc.join("\n\t * ");
	let mut properties = Vec::new();
	let mut reads = Vec::new();
	for (field, value_type) in fields {
		let one = One::of(value_type);
		properties.push(format!(
			"\t\tval {}: {},\n",
			lower_camel_case(field),
			one.kotlin_type()
		));
		reads.push(format!("\t\t\t{},\n", one.read()));
	}
	format!(
		"\n\t/**\n\
		 \t * {doc}\n\
		 \t */\n\
		 \tdata class {name}(\n\
		 {properties}\
		 \t)\n\n\
		 \tinternal fun read{name}(buffer: ByteBuffer) =\n\
		 \t\t{name}(\n\
		 {reads}\
		 \t\t)\n",
		properties = properties.concat(),
		reads = reads.concat(),
	)
}

/// The Kotlin class that is given the value of each prop that a transition can move, and the
/// class and the function that read a list of such values, such as a node's pressed values or
/// where its entrance starts.
fn animated_values() -> String {
	let mut methods = Vec::new();
	let mut skips = Vec::new();
	let mut reads = Vec::new();
	for id in AnimatedProp::IDS {
		let shape = Shape::of(PropId::VALUE_TYPES[id.index()]);
		let (variant, _) = PropId::VARIANTS[id.index()];
		let method = lower_camel_case(variant);
		let constant = screaming_snake_case(variant);
		let parameters = shape.parameters();
		methods.push(format!("\t\tabstract fun {method}({parameters})\n"));
		skips.push(format!("\t\toverride fun {method}({parameters}) = Unit\n"));
		reads.push(format!(
			"\t\t\t\tPropId.{constant} -> {}\n",
			shape.read(&method)
		));
	}
	format!(
		"\n\t/** Is given the value of each prop that a transition can move, as [PropReader] is. */\n\
		 \tabstract class AnimatedPropReader {{\n\
		 {methods}\n\
		 \t\t/** Reads the value of prop [id] from [buffer], which is little-endian, and passes it \
		 on. */\n\
		 \t\tfun read(id: Int, buffer: ByteBuffer) {{\n\
		 \t\t\twhen (id) {{\n\
		 {reads}\
		 \t\t\t\telse -> throw IllegalArgumentException(\"prop $id is not one that a transition can \
		 move\")\n\
		 \t\t\t}}\n\
		 \t\t}}\n\
		 \t}}\n\n\
		 \tprivate object SkipAnimated : AnimatedPropReader() {{\n\
		 {skips}\
		 \t}}\n\n\
		 \t/** Values of props that a transition can move, [size] of them, each a prop's id and its value. */\n\
		 \tclass AnimatedValues(val size: Int, private val entries: ByteBuffer) {{\n\
		 \t\t/** Reads each value in turn into [reader], and then calls [take]. */\n\
		 \t\tfun forEach(reader: AnimatedPropReader, take: () -> Unit) {{\n\
		 \t\t\tval buffer = entries.duplicate().order(ByteOrder.LITTLE_ENDIAN)\n\
		 \t\t\trepeat(size) {{\n\
		 \t\t\t\treader.read(buffer.getShort().toInt() and 0xFFFF, buffer)\n\
		 \t\t\t\ttake()\n\
		 \t\t\t}}\n\
		 \t\t}}\n\n\
		 \t\tcompanion object {{\n\
		 \t\t\tval NONE = AnimatedValues(0, ByteBuffer.allocate(0))\n\
		 \t\t}}\n\
		 \t}}\n\n\
		 \tinternal fun readAnimatedValues(buffer: ByteBuffer): AnimatedValues {{\n\
		 \t\tval size = buffer.getInt()\n\
		 \t\tval start = buffer.position()\n\
		 \t\trepeat(size) {{ SkipAnimated.read(buffer.getShort().toInt() and 0xFFFF, buffer) }}\n\
		 \t\tval entries = buffer.duplicate()\n\
		 \t\tentries.position(start)\n\
		 \t\tentries.limit(buffer.position())\n\
		 \t\treturn AnimatedValues(size, entries.slice())\n\
		 \t}}\n",
		methods = methods.concat(),
		skips = skips.concat(),
		reads = reads.concat(),
	)
}

/// The Kotlin classes of what the app's thread asks the host of a text's layout, which is read, and
/// of the answer, which is written.
fn text_layout() -> String {
	let mut methods = String::new();
	let mut reads = String::new();
	for id in PropId::LAYS_OUT_TEXT {
		let shape = Shape::of(PropId::VALUE_TYPES[id.index()]);
		let (variant, _) = PropId::VARIANTS[id.index()];
		let method = lower_camel_case(variant);
		writeln!(methods, "\t\tabstract fun {method}({})", shape.parameters())
			.expect("writing to a String cannot fail");
		writeln!(
			reads,
			"\t\t\t\tPropId.{} -> {}",
			screaming_snake_case(variant),
			shape.read(&method)
		)
		.expect("writing to a String cannot fail");
	}
	let request = class(
		"TextLayoutRequest",
		&[
			"Asks how the text that the props after it describe is laid out: [width] device pixels wide, or if",
			"that is null as wide as it is in the room of [maxWidth] dp.",
		],
		TextLayoutRequest::FIELDS,
	);
	let line = written_class(
		"LaidLine",
		"A line of a text, in dp from the top and the start of the text.",
		LaidLine::FIELDS,
	);
	let character = written_class(
		"LaidCharacter",
		"A character of a text, read from the edge at [from] dp to the one at [to].",
		LaidCharacter::FIELDS,
	);
	let layout = written_class(
		"TextLayout",
		"How a text is laid out, [width] device pixels wide, with its other lengths in dp.",
		TextLayout::FIELDS,
	);
	format!(
		"{request}{line}{character}{layout}\n\
		 \t/** Is given the value of each prop that lays a text out, as [PropReader] is. */\n\
		 \tabstract class TextLayoutPropReader {{\n\
		 {methods}\n\
		 \t\t/** Reads the props that [buffer], which is little-endian, has next, and passes them on. */\n\
		 \t\tfun readAll(buffer: ByteBuffer) {{\n\
		 \t\t\twhile (true) {{\n\
		 \t\t\t\tval id = buffer.getShort().toInt() and 0xFFFF\n\
		 \t\t\t\tif (id == PROP_END) return\n\
		 \t\t\t\tread(id, buffer)\n\
		 \t\t\t}}\n\
		 \t\t}}\n\n\
		 \t\tprivate fun read(id: Int, buffer: ByteBuffer) {{\n\
		 \t\t\twhen (id) {{\n\
		 {reads}\
		 \t\t\t\telse -> throw IllegalArgumentException(\"prop $id is not one that lays a text out\")\n\
		 \t\t\t}}\n\
		 \t\t}}\n\
		 \t}}\n"
	)
}

/// The Kotlin class `name` of a struct with `fields`, documented as `doc` says, that writes itself.
fn written_class(name: &str, doc: &str, fields: &[(&str, &str)]) -> String {
	let mut properties = String::new();
	let mut sizes = Vec::new();
	let mut writes = String::new();
	for (field, value_type) in fields {
		let field = lower_camel_case(field);
		let (kotlin_type, size, write) = match *value_type {
			"u32" => ("Int", "4".to_owned(), format!("buffer.putInt({field})")),
			"f32" => ("Float", "4".to_owned(), format!("buffer.putFloat({field})")),
			"bool" => (
				"Boolean",
				"1".to_owned(),
				format!("buffer.put(if ({field}) 1 else 0)"),
			),
			"LaidLines<'text>" | "LaidCharacters<'text>" => (
				if value_type.starts_with("LaidLines") {
					"List<LaidLine>"
				} else {
					"List<LaidCharacter>"
				},
				format!("4 + {field}.sumOf {{ it.size }}"),
				format!(
					"buffer.putInt({field}.size)\n\t\t\tfor (one in {field}) one.write(buffer)"
				),
			),
			other => panic!("teach `written_class` how Kotlin writes a `{other}`"),
		};
		writeln!(properties, "\t\tval {field}: {kotlin_type},")
			.expect("writing to a String cannot fail");
		writeln!(writes, "\t\t\t{write}").expect("writing to a String cannot fail");
		sizes.push(size);
	}
	format!(
		"\n\t/** {doc} */\n\
		 \tclass {name}(\n\
		 {properties}\
		 \t) {{\n\
		 \t\tval size: Int get() = {}\n\n\
		 \t\tfun write(buffer: ByteBuffer) {{\n\
		 {writes}\
		 \t\t}}\n\
		 \t}}\n",
		sizes.join(" + ")
	)
}

/// Non-zero primitive/string wire prop defaults used by freshly constructed host views.
fn defaults() -> String {
	let mut entries = String::new();
	for ((id, (variant, _)), value_type) in PropId::ALL
		.iter()
		.zip(PropId::VARIANTS)
		.zip(PropId::VALUE_TYPES)
	{
		let Shape::One(one) = Shape::of(value_type) else {
			continue;
		};
		if one.optional
			|| !matches!(
				one.kind,
				Kind::Bool
					| Kind::Code
					| Kind::Short
					| Kind::Count
					| Kind::Rgba
					| Kind::Float
					| Kind::Text
			) {
			continue;
		}
		let mut encoded = Vec::new();
		PropChange::Set(id.default_value()).write(&mut encoded);
		let value = one.argument(&encoded[2..]);
		if matches!(value.as_str(), "false" | "0" | "0.0f" | "\"\"") {
			continue;
		}
		let constant = screaming_snake_case(variant);
		writeln!(entries, "\t\tconst val {constant} = {value}")
			.expect("writing to a String cannot fail");
	}
	format!("\n\tobject Defaults {{\n{entries}\t}}\n")
}

/// The Kotlin class a host extends to be given each prop's value with its own type. A prop the
/// host does not handle is then a compile error there.
fn prop_reader() -> String {
	let mut methods = Vec::new();
	let mut reads = Vec::new();
	let mut resets = Vec::new();
	for ((id, (variant, _)), value_type) in PropId::ALL
		.iter()
		.zip(PropId::VARIANTS)
		.zip(PropId::VALUE_TYPES)
	{
		let shape = Shape::of(value_type);
		let method = lower_camel_case(variant);
		let constant = screaming_snake_case(variant);
		let mut default = Vec::new();
		PropChange::Set(id.default_value()).write(&mut default);
		let default = shape.arguments(&default[2..]);

		methods.push(format!(
			"\t\tabstract fun {method}({})\n",
			shape.parameters()
		));
		reads.push(format!(
			"\t\t\t\tPropId.{constant} -> {}\n",
			shape.read(&method)
		));
		resets.push(format!(
			"\t\t\t\tPropId.{constant} -> {method}({default})\n"
		));
	}
	format!(
		"\n\t/**\n\
		 \t * Is given the value of each prop. A length is its [LengthTag] and its number, which is 0 \
		 for an\n\
		 \t * automatic one, and a grid placement its [GridPlacementTag] and its line or span, which is 0 for an\n\
		 \t * automatic one. A color is its `0xRRGGBBAA` bits, or null where a prop can have none.\n\
		 \t */\n\
		 \tabstract class PropReader {{\n\
		 {methods}\n\
		 \t\t/** Reads the value of prop [id] from [buffer], which is little-endian, and passes it \
		 on. */\n\
		 \t\tfun read(id: Int, buffer: ByteBuffer) {{\n\
		 \t\t\twhen (id) {{\n\
		 {reads}\
		 \t\t\t\telse -> throw IllegalArgumentException(\"unknown prop $id\")\n\
		 \t\t\t}}\n\
		 \t\t}}\n\n\
		 \t\t/** Passes on the default of prop [id]. */\n\
		 \t\tfun reset(id: Int) {{\n\
		 \t\t\twhen (id) {{\n\
		 {resets}\
		 \t\t\t\telse -> throw IllegalArgumentException(\"unknown prop $id\")\n\
		 \t\t\t}}\n\
		 \t\t}}\n\
		 \t}}\n\n\
		 \tprivate const val MAX_STRING_SCRATCH = 64 * 1024\n\
		 \tprivate val stringScratch = ThreadLocal<ByteArray>()\n\n\
		 \tinternal fun readString(buffer: ByteBuffer): String {{\n\
		 \t\tval len = buffer.getInt()\n\
		 \t\tif (len == 0) return \"\"\n\
		 \t\tif (buffer.hasArray()) {{\n\
		 \t\t\tval start = buffer.position()\n\
		 \t\t\tbuffer.position(start + len)\n\
		 \t\t\treturn String(buffer.array(), buffer.arrayOffset() + start, len, Charsets.UTF_8)\n\
		 \t\t}}\n\
		 \t\tval bytes = if (len <= MAX_STRING_SCRATCH) {{\n\
		 \t\t\tvar scratch = stringScratch.get()\n\
		 \t\t\tif (scratch == null || scratch.size < len) {{\n\
		 \t\t\t\tscratch = ByteArray(maxOf(len, 256))\n\
		 \t\t\t\tstringScratch.set(scratch)\n\
		 \t\t\t}}\n\
		 \t\t\tscratch\n\
		 \t\t}} else {{\n\
		 \t\t\tByteArray(len)\n\
		 \t\t}}\n\
		 \t\tbuffer.get(bytes, 0, len)\n\
		 \t\treturn String(bytes, 0, len, Charsets.UTF_8)\n\
		 \t}}\n\n\
		 \tprivate inline fun readLength(buffer: ByteBuffer, take: (Int, Float) -> Unit) {{\n\
		 \t\tval tag = buffer.get().toInt()\n\
		 \t\ttake(tag, if (tag == LengthTag.AUTO) 0f else buffer.getFloat())\n\
		 \t}}\n\n\
		 \tprivate inline fun readGridPlacement(buffer: ByteBuffer, take: (Int, Int) -> Unit) {{\n\
		 \t\tval tag = buffer.get().toInt()\n\
		 \t\ttake(\n\
		 \t\t\ttag,\n\
		 \t\t\twhen (tag) {{\n\
		 \t\t\t\tGridPlacementTag.LINE -> buffer.getShort().toInt()\n\
		 \t\t\t\tGridPlacementTag.SPAN -> buffer.getShort().toInt() and 0xFFFF\n\
		 \t\t\t\telse -> 0\n\
		 \t\t\t}},\n\
		 \t\t)\n\
		 \t}}\n",
		methods = methods.concat(),
		reads = reads.concat(),
		resets = resets.concat(),
	)
}

/// The name in `camelCase` of what is named in `CamelCase` or in `snake_case`.
fn lower_camel_case(name: &str) -> String {
	let mut words = name.split('_');
	let mut camel_case = words.next().expect("a split has a first part").to_owned();
	camel_case[..1].make_ascii_lowercase();
	for word in words {
		camel_case.push_str(&word[..1].to_ascii_uppercase());
		camel_case.push_str(&word[1..]);
	}
	camel_case
}

fn screaming_snake_case(camel_case: &str) -> String {
	let mut name = String::new();
	for (index, letter) in camel_case.char_indices() {
		if index > 0 && letter.is_ascii_uppercase() {
			name.push('_');
		}
		name.push(letter.to_ascii_uppercase());
	}
	name
}

#[test]
fn the_checked_in_kotlin_constants_match_the_tables() {
	let generated = generate();
	if env::var_os("GPUI_ANDROID_BLESS").is_some() {
		fs::write(PATH, &generated).unwrap();
	}
	let checked_in = fs::read_to_string(PATH).unwrap();
	assert!(
		checked_in == generated,
		"Wire.kt is out of date with the wire tables. If the change is meant, rerun this test with \
		 GPUI_ANDROID_BLESS=1. A change to the tables does not raise `WIRE_VERSION`; a release does.\n\n\
		 Expected:\n{generated}"
	);
}
