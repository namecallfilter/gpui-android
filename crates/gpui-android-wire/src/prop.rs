use std::f32::consts::GOLDEN_RATIO;
use std::fmt::{self, Debug, Formatter};

use crate::accessibility::{
	CollectionInfo, CollectionItemInfo, LiveRegion, Role, Toggled, ValueRange,
};
use crate::animated_prop::AnimatedValues;
use crate::batch::ValueId;
use crate::binding::Binding;
use crate::blend_mode::BlendMode;
use crate::box_shadows::BoxShadows;
use crate::brush::Brush;
use crate::color_matrix::ColorMatrix;
use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::display_list::DisplayList;
use crate::drag::{Drag, SnapPoints};
use crate::frame_length::{FrameId, FrameLengths};
use crate::outline::Outline;
use crate::pinch::Pinch;
use crate::pointer_icon::PointerIcon;
use crate::raw_pointer::{HitSlop, LongPress, RawPointer};
use crate::reader::Reader;
use crate::rows::RowIndices;
use crate::sides::Sides;
use crate::source_rect::SourceRect;
use crate::svg_path::SvgPath;
use crate::text_runs::{TextDecoration, TextRanges, TextRuns};
use crate::transition::Transitions;
use crate::value::{
	AlignContent, AlignItems, AnchorAlign, AnchorSide, DefiniteLength, Display, Edge,
	EllipsisPlace, FlexDirection, FlexWrap, GridPlacement, ImageCachePolicy, ImeAction, InputType,
	Length, LineBreak, ListAlignment, ListSnap, ObjectFit, Overflow, PointerEvents, Position, Rgba,
	TextAlign, TextDirection, TileMode, Value,
};
use crate::value_ids::ValueIds;
use crate::value_source::Axis;

/// Declares every prop once: its name, its id on the wire, the type of its value and its default.
macro_rules! props {
	($($(#[$meta:meta])* $name:ident = $code:literal => $value:ty = $default:expr,)+) => {
		/// Identifies a prop on the wire.
		#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
		#[repr(u16)]
		pub enum PropId {
			$($(#[$meta])* $name = $code,)+
		}

		$(const _: () = assert!($code != END && $code & (RESET | BIND) == 0, "id is reserved");)+

		impl PropId {
			/// Every prop, in id order.
			pub const ALL: &[Self] = &[$(Self::$name,)+];

			#[cfg(test)]
			pub(crate) const VARIANTS: &[(&str, u16)] = &[$((stringify!($name), $code),)+];

			/// The name of each prop's value type, in the order of [`ALL`](Self::ALL).
			#[cfg(test)]
			pub(crate) const VALUE_TYPES: &[&str] = &[$(stringify!($value),)+];

			/// The value the prop has on a new node, and again after it is reset.
			#[must_use]
			pub fn default_value(self) -> Prop<'static> {
				match self {
					$(Self::$name => Prop::$name($default),)+
				}
			}

			const fn code(self) -> u16 {
				self as u16
			}

			/// Returns the dense index of this prop in [`ALL`](Self::ALL), in `0..Self::ALL.len()`.
			#[must_use]
			pub const fn index(self) -> usize {
				const fn position(target: u16) -> usize {
					let mut index = 0;
					while index < PropId::ALL.len() {
						if PropId::ALL[index].code() == target {
							return index;
						}
						index += 1;
					}
					panic!("every PropId variant is listed in PropId::ALL")
				}
				match self {
					$(Self::$name => const { position($code) },)+
				}
			}

			/// The prop whose id is `code`, if there is one.
			#[must_use]
			pub fn from_code(code: u16) -> Option<Self> {
				match code {
					$($code => Some(Self::$name),)+
					_ => None,
				}
			}
		}

		/// A prop together with its value.
		#[derive(Debug, Clone, Copy, PartialEq)]
		pub enum Prop<'text> {
			$($(#[$meta])* $name($value),)+
		}

		impl<'text> Prop<'text> {
			#[must_use]
			pub fn id(&self) -> PropId {
				match self {
					$(Self::$name(_) => PropId::$name,)+
				}
			}

			pub(crate) fn write_value(&self, out: &mut Vec<u8>) {
				match self {
					$(Self::$name(value) => value.write(out),)+
				}
			}

			pub(crate) fn read_value(id: PropId, reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
				match id {
					$(PropId::$name => Value::read(reader).map(Self::$name),)+
				}
			}

			pub(crate) fn fixed_value_size(id: PropId) -> Option<u32> {
				match id {
					$(PropId::$name => <$value as Value>::FIXED_SIZE,)+
				}
			}

			pub(crate) fn skip_value(id: PropId, reader: &mut Reader<'_>) -> Result<(), DecodeError> {
				match id {
					$(PropId::$name => <$value as Value>::skip(reader),)+
				}
			}
		}
	};
}

// Ids are part of the wire format: never reuse or renumber one. Id 0 ends a prop list, and the bits
// 0x8000 and 0x4000 mark resets and bindings, so none of them can name a prop.
props! {
	Display = 1 => Display = Display::Block,
	FlexDirection = 2 => FlexDirection = FlexDirection::Row,
	FlexGrow = 3 => f32 = 0.,
	Width = 4 => Length = Length::Auto,
	Height = 5 => Length = Length::Auto,
	PaddingTop = 6 => DefiniteLength = DefiniteLength::Dp(0.),
	PaddingRight = 7 => DefiniteLength = DefiniteLength::Dp(0.),
	PaddingBottom = 8 => DefiniteLength = DefiniteLength::Dp(0.),
	PaddingLeft = 9 => DefiniteLength = DefiniteLength::Dp(0.),
	Background = 10 => Rgba = Rgba(0),
	/// The content of a text node.
	Text = 11 => &'text str = "",
	TextColor = 12 => Rgba = Rgba(0x0000_00ff),
	/// In sp, so the host applies the system font scale.
	TextSize = 13 => f32 = 16.,
	/// Whether the host reports clicks on the node.
	Clickable = 14 => bool = false,
	// 15 is retired, and an id is never reused.
	/// Which events of a pointer over the node's view the host reports as on the node.
	PointerEvents = 16 => PointerEvents = PointerEvents::None,
	FlexShrink = 17 => f32 = 1.,
	/// Which end a list lays its rows out from. Only a list reads it.
	ListAlignment = 18 => ListAlignment = ListAlignment::Top,
	/// As in CSS, where 400 is normal and 700 is bold.
	FontWeight = 19 => f32 = 400.,
	FontItalic = 20 => bool = false,
	/// The name of a font family. A host draws a family it does not have in its default one.
	FontFamily = 21 => &'text str = "sans-serif",
	/// The height of each line of a text, as a multiple of its `TextSize`.
	LineHeight = 22 => f32 = GOLDEN_RATIO,
	TextAlign = 23 => TextAlign = TextAlign::Start,
	/// Whether a text is broken into lines that fit the width of its node. A text that is not
	/// has a line for each of its own.
	TextWrap = 24 => bool = true,
	/// Whether a text is cut short where it would pass the width of its node, and ends in an
	/// ellipsis where it is cut. Such a text has one line, unless it is broken into lines and
	/// `LineClamp` gives it more.
	TextEllipsis = 25 => bool = false,
	/// How many lines of a text are shown, if not all of them. A text input of several lines
	/// grows with its text to that many, and scrolls its text past them.
	LineClamp = 26 => Option<u32> = None,
	// 27 and 28 are retired.
	/// What is drawn behind a text, over the height of its lines. A color that is fully
	/// transparent is nothing.
	TextBackground = 29 => Rgba = Rgba(0),
	/// The parts of a text that are drawn in another style than the one its other props give
	/// it, or as an image in their place.
	TextRuns = 30 => TextRuns<'text> = TextRuns::NONE,
	/// What the letters of a text are filled with in the place of its color, of which only the
	/// opacity is kept, over the width that the text is laid out in and the height of its lines.
	/// A text input does not read it.
	TextBrush = 700 => Option<Brush<'text>> = None,
	/// Where the image of an image node is kept. A batch has it before the `ImageSource` that it
	/// changes with, as a host loads the image once it has that.
	ImageCachePolicy = 225 => ImageCachePolicy = ImageCachePolicy::MemoryAndDisk,
	/// What a host's request for the image of an image node has besides its URI, as a JSON
	/// object: `headers`, the `[name, value]` of each HTTP header that it sends; `options`, the
	/// app's options for the host's image request interceptors, by tag; and `retry_key`, a number
	/// that has the host load the image again each time it changes. A member that is missing is
	/// none, and an empty string is none of them. A batch has it before the `ImageSource` that it
	/// changes with, as a host loads the image once it has that.
	ImageRequest = 240 => &'text str = "",
	/// The URI that a host loads the image of an image node from. One that is only a path names
	/// a file. An empty one is no image.
	ImageSource = 31 => &'text str = "",
	ObjectFit = 32 => ObjectFit = ObjectFit::Contain,
	/// Whether an image is drawn in shades of gray.
	Grayscale = 33 => bool = false,
	/// The part of an image node's image that it shows, as if that part were the whole image: the
	/// host reports its size as the image's, and `ObjectFit` fits it to the node. None is all of
	/// it. A batch has it after the `ImageSource` that it changes with, so that the host cuts the
	/// new image and not the one it replaces.
	ImageSourceRect = 229 => Option<SourceRect> = None,
	/// Whether an SVG node draws its `SvgDocument` in the document's own colors, and not in the
	/// node's `TextColor`.
	SvgPreservesColors = 241 => bool = false,
	/// How an SVG node fits its `SvgDocument` or `SvgPath` to the node, as `ObjectFit` fits an image.
	/// None scales it until it is as wide as the node, in the middle of the node's height.
	SvgObjectFit = 242 => Option<ObjectFit> = None,
	/// Where `TextEllipsis` cuts a text. Android cuts a text at its start or its middle only on
	/// one line, so a text of more lines is cut at its end.
	EllipsisPlace = 243 => EllipsisPlace = EllipsisPlace::End,
	/// The OpenType features of a text's font as CSS's `font-feature-settings` writes them, such
	/// as `'tnum' 1, 'liga' 0`. An empty one leaves the font's own.
	FontFeatureSettings = 244 => &'text str = "",
	/// The values of the axes of a text's variable font but its weight, which `FontWeight` gives,
	/// as CSS's `font-variation-settings` writes them, such as `'wdth' 75`. An empty one leaves the
	/// font's own.
	FontVariationSettings = 245 => &'text str = "",
	/// The labels of the actions that a selectable text's selection menu has after its own, one
	/// on each line. The host reports a tap on one with its place in this list.
	SelectionActions = 246 => &'text str = "",
	/// What the node's [`Blur`](Self::Blur) reads past the edges of the node's view.
	BlurTileMode = 247 => TileMode = TileMode::Decal,
	/// The text of the SVG document that a host renders in an SVG node. An empty one is no SVG.
	SvgDocument = 34 => &'text str = "",
	/// A single SVG path in its view box that a host draws directly as a vector in an SVG node.
	/// None is no path.
	SvgPath = 35 => Option<SvgPath<'text>> = None,
	MarginTop = 40 => Length = Length::Dp(0.),
	MarginRight = 41 => Length = Length::Dp(0.),
	MarginBottom = 42 => Length = Length::Dp(0.),
	MarginLeft = 43 => Length = Length::Dp(0.),
	/// The room between the children of a flex node that are side by side, and between the columns
	/// of a grid node.
	ColumnGap = 44 => DefiniteLength = DefiniteLength::Dp(0.),
	/// The room between the children of a flex node that are one above the other, and between the
	/// rows of a grid node.
	RowGap = 45 => DefiniteLength = DefiniteLength::Dp(0.),
	/// `None` is `Stretch`.
	AlignItems = 46 => Option<AlignItems> = None,
	/// `None` is the parent's `AlignItems`.
	AlignSelf = 47 => Option<AlignItems> = None,
	/// How the lines of a flex node that wraps share the room across them. `None` is `Stretch`.
	AlignContent = 48 => Option<AlignContent> = None,
	/// How the children of a flex node share the room along each line. `None` is `FlexStart`.
	JustifyContent = 49 => Option<AlignContent> = None,
	FlexWrap = 50 => FlexWrap = FlexWrap::NoWrap,
	/// How long a child of a flex node is along the main axis before it grows or shrinks.
	FlexBasis = 51 => Length = Length::Auto,
	MinWidth = 52 => Length = Length::Auto,
	MinHeight = 53 => Length = Length::Auto,
	MaxWidth = 54 => Length = Length::Auto,
	MaxHeight = 55 => Length = Length::Auto,
	/// The width over the height that a node keeps along an axis whose length is auto.
	AspectRatio = 56 => Option<f32> = None,
	Position = 57 => Position = Position::Relative,
	/// How far a node is moved from where it is laid out, or how far a node that is positioned
	/// `Absolute` is from the edge of its parent's padding box.
	InsetTop = 58 => Length = Length::Auto,
	InsetRight = 59 => Length = Length::Auto,
	InsetBottom = 60 => Length = Length::Auto,
	InsetLeft = 61 => Length = Length::Auto,
	/// The width of the border along the top edge of a node's box, in dp. A border takes room in
	/// layout as padding does, unless it is an [overlay](Self::BorderOverlay), and is drawn over
	/// what the node shows.
	BorderTopWidth = 62 => f32 = 0.,
	BorderRightWidth = 63 => f32 = 0.,
	BorderBottomWidth = 64 => f32 = 0.,
	BorderLeftWidth = 65 => f32 = 0.,
	BorderColor = 66 => Rgba = Rgba(0),
	/// How opaque a node and what is inside it are drawn, each thing on its own, from 0 to 1.
	Opacity = 67 => f32 = 1.,
	/// The shadows that a node's box casts, which are drawn under it and may reach past it.
	BoxShadows = 68 => BoxShadows<'text> = BoxShadows::NONE,
	/// Whether a node is hidden: it keeps its place in layout, and it and what is in it are not
	/// drawn and take no touch and no focus, and accessibility services do not see them.
	Hidden = 69 => bool = false,
	/// Whether the node can take input focus, which a node of the kind cannot take otherwise.
	Focusable = 70 => bool = false,
	/// What a text input shows while it has no text.
	Hint = 71 => &'text str = "",
	/// Whether a text input has as many lines as its text needs, each started by the Enter key.
	/// One that does not has one line, which the Enter key submits.
	MultiLine = 72 => bool = false,
	InputType = 73 => InputType = InputType::Text,
	/// What the action key of the on-screen keyboard is for a text input of one line. Pressing
	/// it submits the text.
	ImeAction = 74 => ImeAction = ImeAction::Done,
	/// Where the node's back handler comes in the order that the window's back handlers were
	/// given in, if it has one. While a node that is not hidden and is in no hidden node has one,
	/// the host takes back from the system and reports it on the one of those last in that order.
	BackHandler = 75 => Option<u32> = None,
	/// The color of a text input's cursor and of the handles that select its text. None is the
	/// input's text color.
	CursorColor = 76 => Option<Rgba> = None,
	/// The color behind the text that is selected in a text input. None is the input's text color
	/// at 40% of that color's opacity, as Material draws a selection in its handles' color.
	SelectionColor = 77 => Option<Rgba> = None,
	/// Whether a text input's text can be selected and copied but not edited, though the app can
	/// set it. The on-screen keyboard does not show for it.
	ReadOnly = 78 => bool = false,
	/// Whether a text input takes no touch, no focus and no edit.
	InputDisabled = 79 => bool = false,
	/// Whether the node avoids the keyboard: how far up from the bottom of the host's view the
	/// keyboard covers it is added to the node's bottom padding, where that is more than the safe
	/// area that the node is padded by.
	AvoidKeyboard = 80 => bool = false,
	/// The driven values that the node's scrolls move, each a scroll-linked one, on a node that
	/// scrolls or a list. A value follows the node's scrolls from the batch that names it here, and
	/// stands still while no node names it.
	ScrollValues = 81 => ValueIds<'text> = ValueIds::NONE,
	/// The driven values that the node presses, each a press-linked one: a value goes to 1 while a
	/// node that names it here is pressed, from the batch that names it on, and back to 0 once none
	/// is. A node that names one is pressed as one with `Pressed` is.
	PressValues = 82 => ValueIds<'text> = ValueIds::NONE,
	/// The drag that the node declares, if it does. Of the nodes under a finger that declare a
	/// drag along one axis, the innermost is the one whose drag a touch along that axis starts.
	Drag = 83 => Option<Drag<'text>> = None,
	/// The driven value, a back-linked one, that the system's back gesture moves while back goes
	/// to the node, which has a `BackHandler`, if it names one.
	BackValue = 84 => Option<ValueId> = None,
	/// What an accessibility service reads as the node's state, in place of what it would make of
	/// its `Checked` or `ValueRange`. An empty one is the one that the host has for such a node, if
	/// it has one.
	StateDescription = 85 => &'text str = "",
	/// Whether the node is a group of the nodes under it that have `Selected`, as a row of tabs is:
	/// the nearest ones that tell accessibility services anything. Services are told how many
	/// those nodes are, in one row or one column as their middles lie, and each of them its place
	/// among them.
	SelectableGroup = 86 => bool = false,
	/// What the node's props that a transition can move show while its view's focus is visible,
	/// in place of their own values, which they go back to when it is not: while the view has
	/// focus out of touch mode, as after a keyboard moves focus to it. A view that takes its
	/// parent's state, as [`DuplicatesParentState`](Self::DuplicatesParentState) says, has focus
	/// while the view it takes it from does. While the view is pressed, what
	/// [`Pressed`](Self::Pressed) shows is shown over these. They move to and from these
	/// values as `Pressed`'s do, and a batch can give the node its own value of a prop before or
	/// after these, as the prop's id is lower or higher.
	Focused = 87 => AnimatedValues<'text> = AnimatedValues::NONE,
	/// Whether the node's view takes its parent's state in place of its own, as Android's
	/// `duplicateParentState` makes it: whether it is pressed, focused, hovered, selected,
	/// activated and enabled, as its box, its ripple and [`Focused`](Self::Focused) see them.
	DuplicatesParentState = 88 => bool = false,
	/// Whether Android draws its default highlight over the node's view while the view has focus
	/// out of touch mode.
	DefaultFocusHighlight = 89 => bool = true,
	/// Whether the node's view takes every touch that starts on it, and the hover and the scroll
	/// wheel of a pointer over it, which then reach no view drawn under it.
	Occlude = 90 => bool = false,
	/// Whose long presses the host reports on the node, if any, as [`LongPress`](crate::LongPress)
	/// says. It presses such a node as it does a `Clickable` one. A node that has this is `Clickable`
	/// too unless a click on it would reach no listener.
	LongPressable = 91 => LongPress = LongPress::Off,
	/// Whether the host reports double taps on the node. A click that a touch makes on it is then
	/// reported only once no second tap can follow it, and two that make a double tap are not
	/// reported as clicks. A node that has this is `Clickable` too.
	DoubleTappable = 92 => bool = false,
	/// A drag that a finger runs together with the node's `Drag`, along the other axis: a touch
	/// that starts either starts both. They move different values, and neither has content scroll
	/// at a bound. A node that has this has a `Drag`.
	DragAcross = 93 => Option<Drag<'text>> = None,
	/// Where the node comes in the order that the Tab key moves focus in, among the nodes of the
	/// nearest [`TabGroup`](Self::TabGroup) around it: after those with a lower index, and where
	/// the host would visit it otherwise among those with the same one. The nodes of an overlay
	/// come after those beneath it, and the rows of a list come together where the list does.
	TabIndex = 94 => i32 = 0,
	/// Whether the nodes in the node come together in the order that the Tab key moves focus in,
	/// where the node's [`TabIndex`](Self::TabIndex) says.
	TabGroup = 95 => bool = false,
	/// Whether the keys that move focus can move it to the node, if it can take focus.
	TabStop = 96 => bool = true,
	/// The pinch that the node declares, if it does. Of the nodes under two fingers that declare
	/// one, the innermost is the one whose pinch they start.
	Pinch = 97 => Option<Pinch> = None,
	/// What the node's props that a transition can move show while a mouse or a stylus hovers over
	/// the node's view, in place of their own values, which they go back to when it does not. One
	/// that hovers over a view hovers over those around it too, out to one that has
	/// [`Occlude`](Self::Occlude). What [`Pressed`](Self::Pressed) shows is shown over these, and
	/// these over what [`Focused`](Self::Focused) shows. They move to and from these values as
	/// `Pressed`'s do, and a batch can give the node its own value of a prop before or after these,
	/// as the prop's id is lower or higher.
	Hovered = 98 => AnimatedValues<'text> = AnimatedValues::NONE,
	/// Whether the host reports when a mouse or a stylus starts to hover over the node's view, as
	/// [`Hovered`](Self::Hovered) says, and when it stops.
	ReportsHover = 99 => bool = false,
	/// How many columns a grid node has, each an equal share of the room that its gaps leave, as
	/// CSS's `repeat(n, minmax(0, 1fr))`. None is no explicit columns: a child placed past them
	/// makes columns as wide as what is in them.
	GridColumns = 100 => Option<u16> = None,
	/// How many rows a grid node has, as [`GridColumns`](Self::GridColumns) says of its columns.
	GridRows = 101 => Option<u16> = None,
	/// Where a child of a grid node starts along the grid's columns.
	GridColumnStart = 102 => GridPlacement = GridPlacement::Auto,
	GridColumnEnd = 103 => GridPlacement = GridPlacement::Auto,
	/// Where a child of a grid node starts along the grid's rows.
	GridRowStart = 104 => GridPlacement = GridPlacement::Auto,
	GridRowEnd = 105 => GridPlacement = GridPlacement::Auto,
	/// Whether the host reports every pointer over the node's view to the node, as the
	/// [`RawPointer`](crate::RawPointer) says: each finger of a touch that comes down on the view
	/// until the last lifts, and a mouse or a stylus that hovers or scrolls over it. A pointer is
	/// reported to the innermost of the nodes under it that have this, out to one that has
	/// [`Occlude`](Self::Occlude).
	RawPointer = 106 => RawPointer = RawPointer::Off,
	/// How far past each edge of the node's view it takes touches, in dp, as it takes those in the
	/// box that [`TouchTarget`](Self::TouchTarget) gives it. Where the node has both, the box reaches
	/// as far as the farther of the two on each side.
	HitSlop = 107 => HitSlop = HitSlop::NONE,
	/// The radius of the top left corner of a node's box, in dp. The box is drawn with its corners
	/// rounded, and what the node shows is cut to them. A radius larger than half the box's width
	/// or height is drawn as that half.
	TopLeftRadius = 200 => f32 = 0.,
	TopRightRadius = 201 => f32 = 0.,
	BottomRightRadius = 202 => f32 = 0.,
	BottomLeftRadius = 203 => f32 = 0.,
	/// The sides at which the node is padded by the safe area: at each of them, how far the
	/// system bars and the display cutout cover that edge of the host's view is added to the
	/// node's padding.
	SafeAreaPadding = 204 => Sides = Sides::NONE,
	/// How far right of its frame a node is drawn. A fraction is of the node's own width, which
	/// the host reads on each layout, or of the length that
	/// [`TranslateXRelativeTo`](Self::TranslateXRelativeTo) gives. A node's transform does not
	/// change its frame, so it does not change the layout; a touch goes to where the node is drawn.
	TranslateX = 205 => DefiniteLength = DefiniteLength::Dp(0.),
	/// How far down from its frame a node is drawn. A fraction is of the node's own height, or of
	/// the length that [`TranslateYRelativeTo`](Self::TranslateYRelativeTo) gives.
	TranslateY = 206 => DefiniteLength = DefiniteLength::Dp(0.),
	/// The length in dp that a fraction of a node's [`TranslateX`](Self::TranslateX) is of,
	/// whether a batch, a transition or a driven value gives the fraction. None is the node's own
	/// width.
	TranslateXRelativeTo = 227 => Option<f32> = None,
	/// The length in dp that a fraction of a node's [`TranslateY`](Self::TranslateY) is of, as
	/// [`TranslateXRelativeTo`](Self::TranslateXRelativeTo) is for `TranslateX`. None is the
	/// node's own height.
	TranslateYRelativeTo = 228 => Option<f32> = None,
	/// How many times its width a node is drawn, about its center, or, if the node is an anchored
	/// overlay or a child of one, about the point of the overlay's content that
	/// [`AnchorSide`](Self::AnchorSide) says.
	ScaleX = 207 => f32 = 1.,
	/// How many times its height a node is drawn, about the point that [`ScaleX`](Self::ScaleX)
	/// says.
	ScaleY = 208 => f32 = 1.,
	/// How far a node is turned about the point that [`ScaleX`](Self::ScaleX) says, in degrees
	/// clockwise. A node is scaled, then turned, then moved by its translation.
	Rotation = 209 => f32 = 0.,
	/// How the node's props move to each new value that a later batch gives them. A prop that has
	/// no transition takes its new value at once, as every prop does while the system's settings
	/// turn animations off. A change that the node is given in the same batch as its transitions
	/// is not moved by them.
	Transitions = 210 => Transitions<'text> = Transitions::NONE,
	/// What the node's props that a transition can move show while the node's view is pressed, in
	/// place of their own values, which they go back to when it is not. A change to the node's own
	/// value of a prop while it is pressed shows once it is not. The props of a pressed value move
	/// to and from it as their transitions say. A batch can give the node its own value of a prop
	/// before or after these, as the prop's id is lower or higher.
	Pressed = 211 => AnimatedValues<'text> = AnimatedValues::NONE,
	/// What the node's props that are drawn and not laid out go to when the node is removed: its
	/// exit. The host keeps drawing the node's views where they were until each of those props
	/// gets there as its transition moves it, though the node and those inside it are gone, and
	/// their ids free. Only the exit of the outermost node that a batch removes runs, and a native
	/// view node has none.
	Exit = 212 => AnimatedValues<'text> = AnimatedValues::NONE,
	/// The least width and height, in dp, of the box centered on the node that its view takes
	/// touches in. Where the view is smaller, a touch in the box that is in the bounds of none of
	/// its siblings goes into the view at the nearest point of its bounds, the nearest view winning
	/// where the boxes of siblings overlap, and the box is what accessibility services are told of.
	/// A box is cut where the view's parent ends, as any touch is. 0 is the view's own bounds.
	TouchTarget = 213 => f32 = 0.,
	/// How far above its parent a node's box is, in dp, which casts a shadow under the box, past
	/// it, from the box's corners, as a light above the window lights it. The node is drawn in its
	/// place among its siblings all the same, and takes touches there. Less than 0 is 0. A host on
	/// Android draws the shadow only on a canvas that the GPU draws.
	Elevation = 214 => f32 = 0.,
	/// What the node does with what is in it past its left and right edges. A node that cuts off
	/// what is past its edges along either axis cuts it along both, at its bounds, as GPUI's
	/// content mask does. Where its border has a color and is not an
	/// [overlay](Self::BorderOverlay), the cut is inset by the border's widths: on every edge when
	/// both axes cut, and only on the edges of the axis that does not when one does, as in GPUI. The
	/// cut is a rectangle, and it does not cut the node's own shadow.
	OverflowX = 215 => Overflow = Overflow::Visible,
	/// What the node does with what is in it past its top and bottom edges, as
	/// [`OverflowX`](Self::OverflowX) says.
	OverflowY = 216 => Overflow = Overflow::Visible,
	/// Whether the node's border is an overlay: it is drawn as a border is, over what the node
	/// shows, but takes no room in layout, so the node's padding starts at its edges and what it
	/// scrolls ends with its padding, and it does not inset the node's overflow cut.
	BorderOverlay = 217 => bool = false,
	/// Whether what the node holds is not valid, and the error an accessibility service reads for
	/// it, which is the host's own if it is empty.
	AccessibilityError = 218 => Option<&'text str> = None,
	/// Whether accessibility services see neither the node nor what is in it.
	AccessibilityHidden = 219 => bool = false,
	/// The color of a text input's hint. None is the input's text color at 70% of that color's
	/// opacity, as Android's dark Material themes draw a hint.
	HintColor = 220 => Option<Rgba> = None,
	/// The edge of a node's box whose border has a gap of
	/// [`BorderGapLength`](Self::BorderGapLength). There is no gap while that length is 0.
	BorderGapEdge = 221 => Edge = Edge::Top,
	/// How far along its edge from the edge's left or top end the gap in a node's border starts,
	/// in dp, whichever way the node's text runs. Less than 0 is 0.
	BorderGapStart = 222 => f32 = 0.,
	/// How long the gap in a node's border is along its edge, in dp. Less than 0 is 0.
	BorderGapLength = 223 => f32 = 0.,
	/// Whether the host reports how the load of an image node's image stands, as an
	/// [`ImageLoad`](crate::ImageLoad).
	ReportsImageLoad = 224 => bool = false,
	/// Whether an image, an SVG or a canvas node shows its drawing mirrored where the window is laid
	/// out from right to left, as Android shows a drawable that is `autoMirrored`.
	AutoMirrored = 226 => bool = false,
	// 230 is retired.
	/// What fills a node's box, to its corners, under its [`Background`](Self::Background).
	BackgroundBrush = 701 => Option<Brush<'text>> = None,
	/// What a node's border is filled with, over the node's box, under its
	/// [`BorderColor`](Self::BorderColor).
	BorderBrush = 702 => Option<Brush<'text>> = None,
	/// Has the node, with everything in it, only as opaque as the brush is at each point of the box
	/// that a [`BackgroundBrush`](Self::BackgroundBrush) fills, whatever the brush's colors are, or
	/// not at all while the brush's image is not loaded. A mask has the node drawn as one picture, as
	/// [`Layer`](Self::Layer) does.
	MaskBrush = 780 => Option<Brush<'text>> = None,
	/// Draws the node with everything in it, but not the shadows of its box, as one picture as large as
	/// the node's view, which is then drawn where the node is. What is past the view's edges is cut off.
	Layer = 781 => bool = false,
	/// How the node is combined with what is under it in the picture that it is in: that of the
	/// nearest node around it that has one of its own, or else the window's. Any mode but
	/// `SourceOver` has the node drawn as one picture, as [`Layer`](Self::Layer) does.
	BlendMode = 782 => BlendMode = BlendMode::SourceOver,
	/// What each color of the node, with everything in it, is multiplied by, before the node's
	/// [`MaskBrush`](Self::MaskBrush) and its `Opacity` fade it. A matrix has the node drawn as one picture, as [`Layer`](Self::Layer) does.
	ColorMatrix = 783 => ColorMatrix<'text> = ColorMatrix::NONE,
	/// What is drawn in place of the node, but not of the shadows of its box: a list that draws the node
	/// itself with each [`Command::Content`](crate::Command::Content) in it, and what is around it with
	/// the rest. A host that lays the node out at another size than the list was recorded for reports
	/// the size and scales the list to it, as it does for a canvas. A list for no size draws only the node,
	/// where it has a `Content`.
	ContentDrawing = 784 => Option<DisplayList<'text>> = None,
	/// Whether a node's border is drawn in dashes twice as long as it is wide, with gaps as long as
	/// it is wide between them, made a little longer so that a whole number of them fits: along each
	/// edge from corner to corner, or clockwise around the whole box if any of its corners is round.
	BorderDashed = 785 => bool = false,
	/// The shadows inside a node's box, drawn over its background and under what is in it, and cut to
	/// its corners: each is what is around the shadow's box, which is the node's moved by the offset
	/// and shrunk by the spread on each side, with its corners, blurred.
	InsetShadows = 786 => BoxShadows<'text> = BoxShadows::NONE,
	/// The icon of a mouse pointer over the node, if the node sets one. That of a node in it is shown
	/// in its place over that node.
	PointerIcon = 787 => Option<PointerIcon> = None,
	/// How much room layout leaves for a scroll bar at the end of the other axis, inside the node's
	/// border, for each axis whose overflow is `Scroll`, in dp.
	ScrollbarWidth = 788 => f32 = 0.,
	/// The shape that everything the node's view shows is cut to, its box and its border too, if it
	/// is. It does not cut the shadows of the box, nor where the view takes touches.
	ClipShape = 231 => Option<Outline<'text>> = None,
	/// The standard deviation, in dp, of the blur that the node's view is drawn with, its box and
	/// its border too, but not the shadows of the box. A host before Android 12 cannot blur a view,
	/// and draws it as it is.
	Blur = 232 => f32 = 0.,
	/// What Android's autofill services fill a text input with: the hints that Android names them
	/// by, such as `username` and `password`, each after a space but the first. With none, the
	/// services make out what the input is for themselves.
	AutofillHints = 233 => &'text str = "",
	/// The parts of a text node's text that a host reports taps on, each by its place in this
	/// list. A touch that comes down on none of them, nor on one of the node's `LongPressRanges`,
	/// is left to the views around the node.
	ClickableRanges = 234 => TextRanges<'text> = TextRanges::NONE,
	/// Whether a long press on a text node's text selects the word under the finger, with a handle
	/// at each end of the selection that moves it and a menu that copies or shares it.
	Selectable = 235 => bool = false,
	/// The tag that tests find the node by. An Android host makes it the tag of the node's view and
	/// the resource name of the view's accessibility node. An empty one is none.
	TestTag = 236 => &'text str = "",
	/// The pattern that a text input formats its text to as the user types: each `#` a place for
	/// a digit, each `A` one for a letter and each `*` one for either, and each other character
	/// one of the pattern's own. An empty one formats nothing.
	InputMask = 237 => &'text str = "",
	/// Where the node is drawn in the text of its parent's first child, a text node: in the place
	/// of the inline image whose run starts at this offset of the text, in UTF-16 code units, with
	/// the node's middle at the middle of the image's line. None is where the node's layout puts
	/// it. The node is not drawn while the text does not show the image, as where a line clamp or
	/// an ellipsis cuts the text before it.
	InlineAt = 238 => Option<u32> = None,
	/// The parts of a text node's text that a host reports long presses on, each by its place in
	/// this list: a finger that stays down on one for Android's long press timeout. The press makes
	/// no tap of the node's `ClickableRanges`, and a selectable text selects no word under it.
	LongPressRanges = 239 => TextRanges<'text> = TextRanges::NONE,
	/// What a developer knows the node by: the type of the view whose render made it and its
	/// element's id, which an Android host shows in Android Studio's Layout Inspector. It is laid
	/// out and drawn as nothing, so a node that has only this has no view of its own. An empty one is
	/// none.
	DebugName = 250 => &'text str = "",
	/// The color of the thumb of the scrollbar that the node's view draws while it is scrolled, if
	/// it scrolls. None is the color of the Activity's theme, and a transparent one hides the
	/// scrollbar.
	ScrollbarColor = 255 => Option<Rgba> = None,
	/// What accessibility services are told a click on the node does, as the label of the click
	/// they are offered. An empty one is none.
	ClickLabel = 260 => &'text str = "",
	/// What accessibility services are told a long press on the node does, as the label of the
	/// long click they are offered. An empty one is none.
	LongPressLabel = 261 => &'text str = "",
	/// How the on-screen keyboard helps with what is typed in a text input, beside its
	/// `InputType`: each `KeyboardFlag` that is set, at `1 << flag`. A flag that does not apply to
	/// the input's type, such as `DecimalNumbers` to a text, does nothing.
	KeyboardFlags = 262 => u32 = 0,
	/// Flags of Android's `InputType` that a text input's view adds to the input type that its
	/// `InputType` and its `KeyboardFlags` make.
	AndroidInputTypeFlags = 263 => u32 = 0,
	/// Flags of Android's `EditorInfo.imeOptions` that a text input's view adds to its action.
	AndroidImeFlags = 264 => u32 = 0,
	/// The most characters, in UTF-16 code units, that a text input takes from the user. None is no
	/// limit.
	MaxLength = 265 => Option<u32> = None,
	/// The only characters that a text input takes from the user: a character typed or pasted
	/// that is not one of them is dropped. An empty one takes every character.
	AllowedCharacters = 266 => &'text str = "",
	/// The MIME types, each after a space but the first, of the content that a text input takes
	/// from the keyboard, the clipboard or a drag, such as `image/*`: the host reports each item
	/// of one of them with a URI to the app, and inserts the rest as it would. An empty one
	/// reports nothing.
	ReceivedContentTypes = 267 => &'text str = "",
	/// The customizers that a text input's view is given to, as a JSON object of the arguments of
	/// each by the name that the app's code on the host registered it under. The host calls each
	/// with the view and its arguments after the node's props of each batch that sets or resets
	/// any of them are applied. An empty one is none.
	TextInputCustomizers = 268 => &'text str = "",
	/// The name that the app's own code on the host registered the factory of a native view
	/// node's view under. An empty one is no view.
	NativeViewName = 500 => &'text str = "",
	/// The color of the ripple that Android draws over what the node's view shows while it is
	/// pressed, within the node's corners, if it draws one.
	Ripple = 501 => Option<Rgba> = None,
	/// Whether an overlay blocks what is beneath it while it is shown: a touch on none of its
	/// children is reported as a click outside it as it ends, and what is beneath it takes no
	/// touch, no mouse or hover event and no back, and is hidden from accessibility services. Keys
	/// and focus are kept from it by [`OverlayTrapsFocus`](Self::OverlayTrapsFocus).
	OverlayModal = 502 => bool = false,
	/// Which side of the node it is declared in, its anchor, an overlay's content is placed
	/// against. None is an overlay that is not anchored, whose content is where its layout puts
	/// it.
	///
	/// The content is kept inside the window's safe area, above the keyboard, and inside that by
	/// the overlay's edge margins, as Compose places a menu. Along each axis it goes to the first
	/// place in a list that fits, or, if none does, to the last moved the least way inside the
	/// margins, or centered in the area if it is too long for that. Across the side, the list is
	/// against the side, against the opposite side, for the top and bottom centered on the anchor's
	/// top edge, and against the edge of the area nearer the anchor. Along it, the list is lined up
	/// as [`AnchorAlign`](Self::AnchorAlign) says, lined up by the other end if that is the start
	/// or the end, and against the edge of the area nearer the anchor.
	///
	/// The overlay and its children scale and turn about the point of the content that faces the
	/// anchor: along each axis, the content's edge nearer the anchor, or the middle of where the two
	/// overlap.
	AnchorSide = 503 => Option<AnchorSide> = None,
	/// How an anchored overlay's content lines up with the node it is declared in, where it fits,
	/// as [`AnchorSide`](Self::AnchorSide) says.
	AnchorAlign = 504 => AnchorAlign = AnchorAlign::Start,
	/// Where an overlay comes in the order that the window's overlays were mounted in. Of two with
	/// the same [`OverlayZIndex`](Self::OverlayZIndex), the one that comes later is shown above the
	/// one that comes earlier.
	OverlayOrder = 505 => u32 = 0,
	/// How far inside the left and right edges of the area that
	/// [`AnchorSide`](Self::AnchorSide) says an anchored overlay's content is kept, in dp.
	OverlayEdgeMarginX = 506 => f32 = 0.,
	/// How far inside the top and bottom edges of the area that
	/// [`AnchorSide`](Self::AnchorSide) says an anchored overlay's content is kept, in dp.
	OverlayEdgeMarginY = 507 => f32 = 0.,
	/// What the host gives the factory of a native view node's view, as the text of a JSON object,
	/// when it makes the view and each time the arguments change. An empty one is an object with no
	/// members.
	NativeViewArguments = 508 => &'text str = "",
	/// Whether the node's [`Ripple`](Self::Ripple) is not cut to the node's box: a circle out from
	/// where the touch came down, as wide as the box's diagonal, as Android's borderless ripple is.
	/// What cuts off what is in an ancestor of the node cuts it all the same.
	RippleUnbounded = 509 => bool = false,
	/// The decorators that the app's own code on the host registered that the host gives the
	/// node's view to after it applies the node's props, each time it applies any, as the text of
	/// a JSON object of the arguments that it gives each by the name it is registered under. An
	/// empty one is none.
	ViewDecorators = 510 => &'text str = "",
	/// The effect that the app's own code on the host registered that the node's view is drawn
	/// through, after its [`Blur`](Self::Blur), as the text of a JSON object of the `name` that it
	/// is registered under and the `arguments` that the host gives it. An empty one is none. A host
	/// before Android 12 draws the view as it is.
	RenderEffect = 511 => &'text str = "",
	/// What an accessibility service reads for the node in place of what is in it. An empty one is
	/// none, and the service reads what is in the node.
	AccessibilityLabel = 600 => &'text str = "",
	AccessibilityRole = 601 => Option<Role> = None,
	/// Whether the node is checked, if it is something that can be.
	Checked = 602 => Option<Toggled> = None,
	/// Whether the node is the one chosen of those beside it, as a tab is, if it is something that
	/// can be.
	Selected = 603 => Option<bool> = None,
	/// Whether what the node shows and hides is shown, if it is something that can be.
	Expanded = 604 => Option<bool> = None,
	/// Whether the node does nothing for now, which an accessibility service tells the user.
	Disabled = 605 => bool = false,
	/// The value of the node, as a slider or a progress indicator has one.
	ValueRange = 606 => Option<ValueRange> = None,
	/// Whether an accessibility service can set the value of the node's range or move it a step,
	/// which the host reports and does not do itself.
	Adjustable = 607 => bool = false,
	LiveRegion = 608 => LiveRegion = LiveRegion::Off,
	/// Whether the host reports the node's frame once it lays the node out, and again whenever
	/// that changes.
	ReportsLayout = 609 => bool = false,
	/// What a canvas node draws.
	DisplayList = 610 => DisplayList<'text> = DisplayList::NONE,
	/// The space added between the letters of a text, as a multiple of its `TextSize`, as
	/// Android's ems are.
	LetterSpacing = 611 => f32 = 0.,
	/// The title of the pane that the node is. Accessibility services are told when the pane
	/// appears, with its title, and when it goes. An empty one is none, and the node is no pane.
	PaneTitle = 612 => &'text str = "",
	/// Whether an accessibility service can dismiss the node, which the host reports and does not
	/// do itself.
	Dismissable = 613 => bool = false,
	/// The id that names the node's frame for the [`FrameLength`](crate::FrameLength)s of other
	/// nodes, if it has one.
	TrackedFrame = 614 => Option<FrameId> = None,
	/// The props of the node that take their length from another node's laid-out frame. A host
	/// shows each such prop at that length, once a layout has laid out both nodes, as it would
	/// show the prop given that length: a change of it moves under the prop's transition. Until
	/// then, and while the frame is not one the prop can follow, the prop shows its own value.
	FrameLengths = 615 => FrameLengths<'text> = FrameLengths::NONE,
	/// The length in dp along the list of the blank that a list shows for a row whose node the host
	/// does not have, until the list has laid out a row with its node. Only a list reads it.
	RowHeightEstimate = 616 => f32 = 48.,
	/// Which way a list lays its rows out, one after another, and scrolls. A horizontal list lays
	/// them out from the side that a line of text starts at. Only a list reads it.
	ListAxis = 617 => Axis = Axis::Vertical,
	/// How many lanes a list lays its rows out in, side by side across it, which share its width,
	/// or its height if it is horizontal, evenly. The rows fill a line of the lanes at a time, in
	/// order, and each line is as long along the list as its longest row, unless the list is
	/// staggered. Only a list reads it.
	ListLanes = 618 => u16 = 1,
	/// Whether a list in more than one lane puts each row in the lane that ends nearest its start,
	/// right after the last row in it, rather than fill a line of the lanes at a time. Only a list
	/// reads it.
	ListStaggered = 619 => bool = false,
	/// Whether the user can pull a list down from its top to refresh it, which the host reports
	/// as it lets go. The list then shows that it refreshes until the
	/// [`ListRefreshed`](crate::Op::ListRefreshed) op that answers the pull, and is not pulled
	/// again while it shows that. Only a vertical list reads it.
	ListRefreshable = 620 => bool = false,
	/// Whether a list shows at its top that it refreshes, as it does from a pull until the pull
	/// is answered. Only a vertical list reads it.
	ListRefreshing = 621 => bool = false,
	/// The rows of a list that head its sections, which each run up to the next. The header of the
	/// section that the first row in sight is in stays at the start of the list, over the rows
	/// that scroll under it, until the next header pushes it out. A host that wants rows from
	/// the middle of a section wants its header as well, and is given a node for it with them.
	/// Only a vertical list that is not staggered reads it.
	ListStickyHeaders = 622 => RowIndices<'text> = RowIndices::NONE,
	/// Whether a list is a pager: each of its rows is laid out in the list's size and has the
	/// list's length along it to itself, and a swipe or a fling settles the list with one row
	/// filling it. Only a list in one lane with no sticky headers reads it.
	ListPaged = 623 => bool = false,
	/// Whether a list animates its rows as they come, go and move: a row that a `ListSplice`
	/// inserts fades in, one that it removes fades out where it was, though its node is gone, and
	/// the rows that a splice or a `ListMove` moves slide to their places. Only a list reads it.
	ListAnimated = 624 => bool = false,
	/// Whether the user can drag a list's rows to reorder it: a row that is pressed and held lifts
	/// and follows the finger, and the rows it passes make way. The host tells the app where the
	/// row went when the user lets go of it, as of the list's version. A `ListMove` op of that row
	/// at the next version answers it, and any other op that gives the list a version undoes the
	/// drag first. Accessibility services are offered to move a row up or down a place, which the
	/// host tells the app of as it does a drag, and moves only when that op comes. Only a list
	/// reads it.
	ListReorderable = 625 => bool = false,
	/// Where a node that scrolls sideways settles once a finger lets it go, in dp from the start
	/// of its content, in ascending order, besides the two ends of its content: a fling on the
	/// next the way it moves, and a release with no fling on the nearest. Accessibility services'
	/// scrolls right and left, forward and backward among them, move it to the next that way, and
	/// a view brought into sight in it, as a focused one is, to the nearest that shows it. With
	/// none, it rests wherever it is let go.
	ScrollSnapOffsets = 626 => SnapPoints<'text> = SnapPoints::NONE,
	/// Whether the host reports where the node is in the window once it lays the node out, and
	/// again whenever that changes, as the node or a node it is in is laid out, scrolled or
	/// translated.
	ReportsLayoutInWindow = 627 => bool = false,
	/// How far below the top of a list, in dp, the indicator that it refreshes comes down from as
	/// the list is pulled, and so how much lower it rests while the list refreshes. The indicator
	/// is not drawn above that. Only a vertical list reads it.
	ListRefreshOffset = 628 => f32 = 0.,
	/// The color of the arrow and the spinner of the indicator that a list refreshes. None is the
	/// host's, which suits whether the system's theme is light or dark. Only a vertical list reads
	/// it.
	ListRefreshColor = 629 => Option<Rgba> = None,
	/// The color of the circle that the indicator that a list refreshes draws its arrow and its
	/// spinner on. None is the host's, which suits whether the system's theme is light or dark.
	/// Only a vertical list reads it.
	ListRefreshContainerColor = 630 => Option<Rgba> = None,
	/// The rows of a reorderable list that the user can move, as the first of them and the row
	/// past the last: the others are not moved, and stay where they are. With none, the user can
	/// move every row. Only a list reads it.
	ListReorderableRows = 631 => RowIndices<'text> = RowIndices::NONE,
	/// Whether a finger that goes down on the node's view, in a row that the user can move in a
	/// [`ListReorderable`](Self::ListReorderable) list, lifts the row at once with no long press,
	/// and presses neither the view nor anything around it. A node in no such row ignores it.
	DragHandle = 632 => bool = false,
	/// What accessibility services are told, wherever their focus is, once a list starts to show that
	/// it refreshes. An empty one is the host's, a localized "In progress". Only a vertical list
	/// reads it.
	ListRefreshLabel = 633 => &'text str = "",
	/// The rows of a list in more than one lane that each take a line of the lanes to themselves,
	/// across all of them, as its sticky headers do, in ascending order. The rows after one fill
	/// the lanes from the first again. Only a list in more than one lane reads it.
	ListFullSpanRows = 634 => RowIndices<'text> = RowIndices::NONE,
	/// What the host knows a native view node's view by. A node that the host shows with the key of
	/// another native view node that has a view of the same factory, which is still shown or was
	/// deleted in the same batch, takes that view, rather than having the factory make one, wherever
	/// it is in the window. An empty one is none.
	NativeViewKey = 635 => &'text str = "",
	/// The space in dp between neighboring lanes of a list in more than one lane: between columns
	/// in a vertical list, or between rows in a horizontal one. Each lane shares the remaining room
	/// across the list evenly, and full-span rows and sticky headers span all lanes with no gap.
	/// Only a list in more than one lane reads it.
	ListLaneGap = 636 => f32 = 0.,
	/// The padding in dp across a list before its first lane (at its left in a vertical list, or
	/// its right in a right-to-left locale, and at its top in a horizontal list). Full-span rows
	/// and sticky headers share this outer edge. Only a list reads it.
	ListContentPaddingStart = 637 => f32 = 0.,
	/// The padding in dp across a list after its last lane (at its right in a vertical list, or
	/// its left in a right-to-left locale, and at its bottom in a horizontal list). Full-span rows
	/// and sticky headers share this outer edge. Only a list reads it.
	ListContentPaddingEnd = 638 => f32 = 0.,
	/// The labels of what accessibility services offer to do with the node besides what its own
	/// listeners do, each after a [`CUSTOM_ACTION_SEPARATOR`](crate::CUSTOM_ACTION_SEPARATOR) but
	/// the first. The host reports which a
	/// service performs, by its place among them, and does nothing itself. An empty one is none.
	CustomActions = 639 => &'text str = "",
	/// What a service says the node is, in place of what its role or its view's class says. An
	/// empty one is none.
	RoleDescription = 640 => &'text str = "",
	/// Whether a service moves to the node as one, and reads what is in it as part of it, rather
	/// than moving to each node in it that tells it something.
	MergeDescendants = 641 => bool = false,
	/// The `TestTag` of the node that a service moves to after this one, in place of the next in
	/// the tree. An empty one is none.
	TraversalBefore = 642 => &'text str = "",
	/// The `TestTag` of the node that a service moves to before this one, in place of the one
	/// before it in the tree. An empty one is none.
	TraversalAfter = 643 => &'text str = "",
	/// The rows and columns of the collection that the node is, which tells a service so.
	CollectionInfo = 644 => Option<CollectionInfo> = None,
	/// Where the node is in the collection around it, which tells a service so.
	CollectionItemInfo = 645 => Option<CollectionItemInfo> = None,
	/// The padding in dp along a list before its first row (at its top in a vertical list, and at
	/// its left in a horizontal list, or its right in a right-to-left locale), which the rows
	/// scroll through. Only a list reads it.
	ListContentPaddingAlongStart = 646 => f32 = 0.,
	/// The padding in dp along a list after its last row (at its bottom in a vertical list, and at
	/// its right in a horizontal list, or its left in a right-to-left locale), which the rows
	/// scroll through. Only a list reads it.
	ListContentPaddingAlongEnd = 647 => f32 = 0.,
	/// The space in dp along a list between neighboring lines of its rows. Only a list reads it.
	ListItemGap = 648 => f32 = 0.,
	/// Whether a list stretches as a finger pulls it past an end, and when a fling reaches one, as
	/// Android's `EdgeEffect` does. A list that is pulled to refresh is pulled at its top either
	/// way. Only a list reads it.
	ListOverscroll = 649 => bool = true,
	/// Whether a list scrolls as a nested scrolling child, passing the scrolls it does not take on
	/// to the nested scrolling parent around it. Only a list reads it.
	ListNestedScrolling = 650 => bool = true,
	/// Where a list settles a row once a finger lets it go. Only a list that is not a pager reads
	/// it.
	ListSnap = 651 => ListSnap = ListSnap::None,
	/// Whether the host reports each time a list starts to be dragged, settles or stops scrolling.
	/// Only a list reads it.
	ListScrollStateReported = 652 => bool = false,
	/// The values that the host has at how far a list is pulled to refresh, which are all
	/// `RefreshPull`. Only a vertical list reads it.
	ListRefreshValues = 653 => ValueIds<'text> = ValueIds::NONE,
	/// Whether a list draws its indicator that it refreshes. A list that does not still refreshes,
	/// moves its `ListRefreshValues` and tells services that it refreshes. Only a vertical list reads
	/// it.
	ListRefreshIndicator = 654 => bool = true,
	/// Whether an overlay keeps input focus inside it while it is shown: Android's focus search,
	/// as the arrow keys and Tab move focus, finds nothing beneath the topmost overlay that does.
	/// The app moves focus into the overlay as it is shown.
	OverlayTrapsFocus = 655 => bool = false,
	/// How far an anchored overlay's content is moved along the side of its anchor that
	/// [`AnchorSide`](Self::AnchorSide) says, in dp: toward the end, right in a left-to-right
	/// layout and left in a right-to-left one, for the top and the bottom, and down for the left
	/// and the right. It moves the content lined up either way, but not where the content is
	/// against an edge of the area.
	AnchorOffsetAlong = 656 => f32 = 0.,
	/// How far an anchored overlay's content is moved away from its anchor, in dp, where the
	/// content is against the side of the anchor that [`AnchorSide`](Self::AnchorSide) says or
	/// the opposite one: a negative length moves it over the anchor.
	AnchorOffsetAway = 657 => f32 = 0.,
	/// Where an overlay is stacked among the window's overlays: above every one with a lower
	/// z-index, and below every one with a higher, whatever their
	/// [`OverlayOrder`](Self::OverlayOrder). It is shown, takes touches and back, and is seen by
	/// accessibility services and focus search, as stacked so.
	OverlayZIndex = 658 => i32 = 0,
	/// Whether a list follows its end: while the end of its last row is at its own end, or its
	/// rows end before it, the host keeps them so as it lays the list out, whatever rows come, go
	/// or change length and however long the list is. A list that is scrolled away from its end
	/// stops following it, and keeps the rows in sight where they are, until it is at its end
	/// again. Only a list in one lane reads it.
	ListFollowsEnd = 659 => bool = false,
	/// Whether the host reports where a node that scrolls and its children are laid out in the
	/// window, and how far the node scrolls, once it lays the node out and again as that changes.
	ReportsScrollLayout = 741 => bool = false,
	/// The line under the letters of a text of no runs. A text that has runs has its line in
	/// them.
	Underline = 720 => Option<TextDecoration> = None,
	/// The line through the letters of a text of no runs. A text that has runs has its line in
	/// them.
	Strikethrough = 721 => Option<TextDecoration> = None,
	/// What a text that `TextEllipsis` cuts has in the place of the part that is cut.
	EllipsisText = 722 => &'text str = "…",
	/// Whether the host reports how it laid a text out: once it lays the text out after a batch that
	/// changes the text or how it is laid out, and again whenever that changes.
	ReportsTextLayout = 723 => bool = false,
	/// Whether the host reports where the cursor and the selection of a text input are drawn: once
	/// it draws the input, and again whenever that changes.
	ReportsSelectionLayout = 724 => bool = false,
	/// Which way the paragraphs of a text or a text input are read.
	TextDirection = 725 => TextDirection = TextDirection::Content,
	/// Whether a line of a text or a text input can end within a word that is not hyphenated in the
	/// text, after which it has a hyphen.
	TextHyphens = 726 => bool = false,
	/// How the lines of a text or a text input are chosen.
	TextLineBreak = 727 => LineBreak = LineBreak::Simple,
}

pub(crate) const END: u16 = 0;
pub(crate) const RESET: u16 = 0x8000;
pub(crate) const BIND: u16 = 0x4000;

/// One entry of a [`SetProps`](crate::Op::SetProps) op.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PropChange<'text> {
	Set(Prop<'text>),
	/// Returns the prop to its default.
	Reset(PropId),
	/// Has a driven value give the prop its value from here on.
	Bind(Binding<'text>),
}

impl Value<'_> for PropId {
	const FIXED_SIZE: Option<u32> = Some(2);

	fn write(&self, out: &mut Vec<u8>) {
		out.extend_from_slice(&self.code().to_le_bytes());
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		let code = reader.u16()?;
		Self::from_code(code).ok_or(DecodeError {
			offset,
			kind: DecodeErrorKind::UnknownCode {
				type_name: "PropId",
				code,
			},
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(2)
	}
}

impl Prop<'_> {
	/// Writes the prop's id and its value to `out`, as an entry of a
	/// [`SetProps`](crate::Op::SetProps) op that sets it.
	pub fn write_entry(self, out: &mut Vec<u8>) {
		PropChange::Set(self).write(out);
	}
}

impl<'text> PropChange<'text> {
	pub(crate) fn write(&self, out: &mut Vec<u8>) {
		match self {
			Self::Set(prop) => {
				out.extend_from_slice(&prop.id().code().to_le_bytes());
				prop.write_value(out);
			}
			Self::Reset(id) => out.extend_from_slice(&(id.code() | RESET).to_le_bytes()),
			Self::Bind(binding) => {
				out.extend_from_slice(&(binding.prop().code() | BIND).to_le_bytes());
				binding.write(out);
			}
		}
	}

	/// Reads the next entry of a prop list, or `None` at its end.
	fn read(reader: &mut Reader<'text>) -> Result<Option<Self>, DecodeError> {
		let offset = reader.position();
		let code = reader.u16()?;
		if code == END {
			return Ok(None);
		}
		let unknown = |type_name| DecodeError {
			offset,
			kind: DecodeErrorKind::UnknownCode { type_name, code },
		};
		let id = PropId::from_code(code & !(RESET | BIND)).ok_or(unknown("PropId"))?;
		match (code & RESET != 0, code & BIND != 0) {
			(false, false) => Prop::read_value(id, reader).map(|prop| Some(Self::Set(prop))),
			(true, false) => Ok(Some(Self::Reset(id))),
			(false, true) => match Binding::read(id, reader)? {
				Some(binding) => Ok(Some(Self::Bind(binding))),
				None => Err(unknown("PropChange")),
			},
			(true, true) => Err(unknown("PropChange")),
		}
	}
}

pub(crate) fn write_end(out: &mut Vec<u8>) {
	out.extend_from_slice(&END.to_le_bytes());
}

/// The entries of a [`SetProps`](crate::Op::SetProps) op, in the order they were written.
#[must_use]
#[derive(Clone)]
pub struct Props<'batch> {
	entries: Reader<'batch>,
}

impl<'batch> Props<'batch> {
	/// Takes a whole prop list off `reader`, checking every entry.
	pub(crate) fn read(reader: &mut Reader<'batch>) -> Result<Self, DecodeError> {
		let start = reader.position();
		while PropChange::read(reader)?.is_some() {}
		let (entries, _end) = reader
			.since(start)
			.split_last_chunk::<2>()
			.expect("the loop stopped after reading the two-byte end marker");
		Ok(Self {
			entries: Reader::new(entries),
		})
	}
}

impl<'batch> Iterator for Props<'batch> {
	type Item = PropChange<'batch>;

	fn next(&mut self) -> Option<Self::Item> {
		if self.entries.is_at_end() {
			return None;
		}
		PropChange::read(&mut self.entries).expect("`Props::read` checked every entry")
	}
}

impl PartialEq for Props<'_> {
	fn eq(&self, other: &Self) -> bool {
		self.entries.rest() == other.entries.rest()
	}
}

impl Debug for Props<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_list().entries(self.clone()).finish()
	}
}
