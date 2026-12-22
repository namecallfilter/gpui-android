use std::array;
use std::f32::consts::GOLDEN_RATIO;
use std::fmt::{self, Write as _};
use std::ops::Range;

use gpui_android_wire::{self as wire, Prop, PropChange, PropId};
use refineable::Refineable;

use crate::android::{
	Accessibility, Anchor, AnchorOffset, Animated, Brush, ColorFilter, DrivenValue, Edge, HostView,
	Hyphens, InlineImage, LineBreak, ListLayout, NamedValues, NodeBinding, NodeDrag, NodePinch,
	OverlayBehavior, RefreshIndicator, SelectionConfig, TextDirection, TextInput, TileMode, Timing,
	wire_shadows,
};
use crate::color::BackgroundTag;
use crate::elements::{SvgFit, SvgPathData, TextPresses};
use crate::image_location::{ImageLocation, LocateImage};
use crate::listeners::Listeners;
use crate::styled::ELLIPSIS;
use crate::tab_order::{Stacking, TabPlace};
use crate::text_layout::{LaidOutBy, placing};
use crate::{
	AbsoluteLength, AlignContent, AlignItems, App, Background, BorderStyle, BoxShadow, CursorStyle,
	DefiniteLength, Display, Entity, Fill, FlexDirection, FlexWrap, FontStyle, GridPlacement, Hsla,
	ImageSource, ImageStyle, Length, ObjectFit, Overflow, Pixels, Position, Rgba, SharedString,
	Size, StrikethroughStyle, Style, StyleRefinement, StyledText, TextAlign, TextOverflow, TextRun,
	TextStyle, UnderlineStyle, Visibility, WhiteSpace, px, transparent_black,
};

/// The size of a rem in a window that the app has not given another.
pub(crate) const DEFAULT_REM_SIZE: Pixels = px(16.);

const PROP_MASK_WORDS: usize = 4;
const _: () = assert!(
	PropId::ALL.len() <= PROP_MASK_WORDS * 64,
	"PropMask must have enough bits for every PropId"
);

#[inline]
fn is_default_f32(value: f32, default: f32) -> bool {
	value.to_bits() == default.to_bits()
}

/// Compact bitmask indexed by [`PropId::index`], tracking wire props that may differ from default
/// or that follow a driven-value binding.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct PropMask([u64; PROP_MASK_WORDS]);

impl PropMask {
	const EMPTY: Self = Self([0; PROP_MASK_WORDS]);

	#[inline]
	fn set(&mut self, id: PropId) {
		let idx = id.index();
		self.0[idx / 64] |= 1_u64 << (idx % 64);
	}

	#[inline]
	fn contains_index(self, idx: usize) -> bool {
		(self.0[idx / 64] & (1_u64 << (idx % 64))) != 0
	}

	#[inline]
	fn is_empty(self) -> bool {
		self.0 == [0; PROP_MASK_WORDS]
	}

	#[inline]
	fn union(self, other: Self) -> Self {
		Self(array::from_fn(|word| self.0[word] | other.0[word]))
	}

	#[inline]
	fn iter_indices(self) -> PropMaskIter {
		PropMaskIter {
			words: self.0,
			word_idx: 0,
		}
	}
}

struct PropMaskIter {
	words: [u64; PROP_MASK_WORDS],
	word_idx: usize,
}

impl Iterator for PropMaskIter {
	type Item = usize;

	#[inline]
	fn next(&mut self) -> Option<usize> {
		while self.word_idx < PROP_MASK_WORDS {
			let word = self.words[self.word_idx];
			if word != 0 {
				let tz = usize::try_from(word.trailing_zeros())
					.expect("trailing_zeros of a u64 fits in usize");
				self.words[self.word_idx] = word & (word - 1);
				return Some(self.word_idx * 64 + tz);
			}
			self.word_idx += 1;
		}
		None
	}
}

/// The value of every wire prop of one node, and what decides how it shows focus.
///
/// A node of any kind has every prop, as it does on the host: the ones its element does not set
/// stay at their defaults.
#[derive(Debug, Clone, PartialEq)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is the value of a wire prop or focus state bool"
)]
pub(crate) struct NodeProps {
	/// Superset of every prop index in `PropId::ALL` whose value may differ from its wire default.
	non_default: PropMask,
	/// Exact set of every prop index in `PropId::ALL` present in `cold.bindings`.
	bound: PropMask,
	style: StyleProps,
	clickable: bool,
	long_pressable: wire::LongPress,
	double_tappable: bool,
	pointer_events: wire::PointerEvents,
	focusable: bool,
	/// Whether Android focuses the node's view itself.
	focus_target: bool,
	/// Whether a node inside this one shows focus through this one's view.
	focus_shown_inside: bool,
	tab_place: TabPlace,
	/// Whether the node's view takes every touch that starts on it, and the hover and the wheel of a
	/// pointer over it.
	occludes: bool,
	/// Present on text, text-input, and SVG nodes (boxed so plain containers stay compact).
	text: Option<Box<TextProps>>,
	/// Infrequent props boxed out of `NodeProps` so containers and texts avoid storing/cloning them.
	cold: Option<Box<ColdNodeProps>>,
}

#[derive(Debug, Clone, PartialEq)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is the value of a wire prop that is a bool"
)]
struct ColdNodeProps {
	ripple: Option<wire::Rgba>,
	ripple_unbounded: bool,
	view_decorators: SharedString,
	render_effect: SharedString,
	list_alignment: wire::ListAlignment,
	list: ListProps,
	image: ImageProps,
	/// What an SVG node draws: an SVG document, a single vector path, or nothing.
	svg: SvgContent,
	/// How an SVG node draws what it does.
	svg_fit: SvgFit,
	input: InputProps,
	native_view: NativeViewProps,
	accessibility: Accessibility,
	/// Whether the host offers accessibility services to set the node's range and to move it a
	/// step.
	adjustable: bool,
	/// Whether the host offers accessibility services to dismiss the node.
	dismissable: bool,
	reports_layout: bool,
	reports_layout_in_window: bool,
	reports_scroll_layout: bool,
	reports_selection_layout: bool,
	/// Where in the text of its parent's first child the node is drawn, as the `InlineAt` prop says.
	inline_at: Option<u32>,
	/// What the host draws on a canvas node, which is no commands on a node of another kind and
	/// on a canvas whose size is not known yet.
	display_list: wire::DisplayListBuf,
	content_drawing: Option<wire::DisplayListBuf>,
	/// Where the node's back listeners come in the order that the window's were given in.
	back_handler: Option<u32>,
	/// The sides at which the host pads the node by the safe area.
	safe_area_padding: wire::Sides,
	/// The least width and height of the box in which the node's view takes touches, in dp.
	touch_target: f32,
	/// How far past each edge the node's view takes touches, in dp.
	hit_slop: wire::HitSlop,
	/// Whether the host reports every pointer over the node's view to it.
	raw_pointer: wire::RawPointer,
	/// The shape that everything the node's view shows is cut to.
	clip_shape: Option<wire::OutlineBuf>,
	transitions: wire::TransitionsBuf,
	/// What the node's props that a transition can move show while it is pressed, where that is
	/// not their own value.
	pressed: wire::AnimatedValuesBuf,
	/// What the node's props that a transition can move show while focus is visible.
	focus_shown: wire::AnimatedValuesBuf,
	hover: HoverProps,
	/// Where the node's props that are drawn and not laid out go when it is removed, where that is
	/// not their own value.
	exit: wire::AnimatedValuesBuf,
	avoids_keyboard: bool,
	/// Whether a finger that goes down on the node lifts the row of a reorderable list that it is in.
	drag_handle: bool,
	/// The props that follow a driven value, each once. A bound prop has the value the binding
	/// gives it, and not the one the fields above give it.
	bindings: Vec<NodeBinding>,
	scroll_link: NamedValues,
	/// Where the node settles as it scrolls sideways, in dp from the start of its content.
	scroll_snap: wire::SnapPointsBuf,
	presses: NamedValues,
	drag: Option<NodeDrag>,
	pinch: Option<NodePinch>,
	/// The value that the system's back gesture moves while back goes to the node.
	back_value: NamedValues,
	/// The values that the list moves as it is pulled to refresh.
	refresh_values: NamedValues,
	overlay: OverlayProps,
	tracked_frame: Option<wire::FrameId>,
	/// The props that take their lengths from frames, each once.
	frame_lengths: wire::FrameLengthsBuf,
	/// The rows of a list that head its sections.
	sticky_headers: wire::RowIndicesBuf,
	/// The rows of a list that each take a line of its lanes to themselves.
	full_span_rows: wire::RowIndicesBuf,
	/// The first row of a reorderable list that the user can move and the row past the last.
	reorderable_rows: wire::RowIndicesBuf,
	refresh_label: SharedString,
	/// What a developer knows the node by, which is empty unless the app names its nodes.
	debug_name: SharedString,
}

impl Default for ColdNodeProps {
	fn default() -> Self {
		Self {
			ripple: None,
			ripple_unbounded: false,
			view_decorators: SharedString::default(),
			render_effect: SharedString::default(),
			list_alignment: wire::ListAlignment::Top,
			list: ListProps::DEFAULT,
			image: ImageProps::default(),
			svg: SvgContent::None,
			svg_fit: SvgFit::default(),
			input: InputProps::default(),
			native_view: NativeViewProps::default(),
			accessibility: Accessibility::default(),
			adjustable: false,
			dismissable: false,
			reports_layout: false,
			reports_layout_in_window: false,
			reports_scroll_layout: false,
			reports_selection_layout: false,
			inline_at: None,
			display_list: wire::DisplayListBuf::default(),
			content_drawing: None,
			back_handler: None,
			safe_area_padding: wire::Sides::NONE,
			touch_target: 0.,
			hit_slop: wire::HitSlop::NONE,
			raw_pointer: wire::RawPointer::Off,
			clip_shape: None,
			transitions: wire::TransitionsBuf::default(),
			pressed: wire::AnimatedValuesBuf::default(),
			focus_shown: wire::AnimatedValuesBuf::default(),
			hover: HoverProps::default(),
			exit: wire::AnimatedValuesBuf::default(),
			avoids_keyboard: false,
			drag_handle: false,
			bindings: Vec::new(),
			scroll_link: NamedValues::default(),
			scroll_snap: wire::SnapPointsBuf::default(),
			presses: NamedValues::default(),
			drag: None,
			pinch: None,
			back_value: NamedValues::default(),
			refresh_values: NamedValues::default(),
			overlay: OverlayProps::DEFAULT,
			tracked_frame: None,
			frame_lengths: wire::FrameLengthsBuf::default(),
			sticky_headers: wire::RowIndicesBuf::default(),
			full_span_rows: wire::RowIndicesBuf::default(),
			reorderable_rows: wire::RowIndicesBuf::default(),
			refresh_label: SharedString::default(),
			debug_name: SharedString::default(),
		}
	}
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum SvgContent {
	#[default]
	None,
	Document(SharedString),
	Path(SvgPathData),
}

#[derive(Debug, Clone, Default, PartialEq)]
struct HoverProps {
	/// What the node's props that a transition can move show then, where that is not their own
	/// value.
	shown: wire::AnimatedValuesBuf,
	/// Whether the host reports when the hover starts and ends.
	reported: bool,
}

/// What the host shows of an overlay node, which is the defaults on a node of another kind.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OverlayProps {
	blocks_underneath: bool,
	traps_focus: bool,
	anchor_side: Option<wire::AnchorSide>,
	anchor_align: wire::AnchorAlign,
	anchor_along: f32,
	anchor_away: f32,
	edge_margin_x: f32,
	edge_margin_y: f32,
	/// Where the overlay comes in the order the window's overlays were mounted in.
	order: u32,
	z_index: i32,
}

impl OverlayProps {
	const DEFAULT: Self = Self {
		blocks_underneath: false,
		traps_focus: false,
		anchor_side: None,
		anchor_align: wire::AnchorAlign::Start,
		anchor_along: 0.,
		anchor_away: 0.,
		edge_margin_x: 0.,
		edge_margin_y: 0.,
		order: 0,
		z_index: 0,
	};
}

#[derive(Debug, Clone, PartialEq)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is the value of a wire prop that is a bool"
)]
struct StyleProps {
	display: wire::Display,
	flex_direction: wire::FlexDirection,
	flex_grow: f32,
	flex_shrink: f32,
	width: wire::Length,
	height: wire::Length,
	padding_top: wire::DefiniteLength,
	padding_right: wire::DefiniteLength,
	padding_bottom: wire::DefiniteLength,
	padding_left: wire::DefiniteLength,
	background: wire::Rgba,
	background_brush: Option<Box<ShownBrush>>,
	margin_top: wire::Length,
	margin_right: wire::Length,
	margin_bottom: wire::Length,
	margin_left: wire::Length,
	column_gap: wire::DefiniteLength,
	row_gap: wire::DefiniteLength,
	align_items: Option<wire::AlignItems>,
	align_self: Option<wire::AlignItems>,
	align_content: Option<wire::AlignContent>,
	justify_content: Option<wire::AlignContent>,
	flex_wrap: wire::FlexWrap,
	flex_basis: wire::Length,
	min_width: wire::Length,
	min_height: wire::Length,
	max_width: wire::Length,
	max_height: wire::Length,
	aspect_ratio: Option<f32>,
	grid_columns: Option<u16>,
	grid_rows: Option<u16>,
	grid_column: Range<wire::GridPlacement>,
	grid_row: Range<wire::GridPlacement>,
	position: wire::Position,
	inset_top: wire::Length,
	inset_right: wire::Length,
	inset_bottom: wire::Length,
	inset_left: wire::Length,
	border_top_width: f32,
	border_right_width: f32,
	border_bottom_width: f32,
	border_left_width: f32,
	border_color: wire::Rgba,
	border_brush: Option<Box<ShownBrush>>,
	border_dashed: bool,
	opacity: f32,
	box_shadows: wire::BoxShadowsBuf,
	inset_shadows: wire::BoxShadowsBuf,
	hidden: bool,
	top_left_radius: f32,
	top_right_radius: f32,
	bottom_right_radius: f32,
	bottom_left_radius: f32,
	translate_x: wire::DefiniteLength,
	translate_y: wire::DefiniteLength,
	scale_x: f32,
	scale_y: f32,
	rotation: f32,
	elevation: f32,
	blur: f32,
	blur_tile_mode: wire::TileMode,
	mask_brush: Option<Box<ShownBrush>>,
	layer: bool,
	color_matrix: wire::ColorMatrixBuf,
	blend_mode: wire::BlendMode,
	scrollbar_color: Option<wire::Rgba>,
	overflow_x: wire::Overflow,
	overflow_y: wire::Overflow,
	scrollbar_width: f32,
	pointer_icon: Option<wire::PointerIcon>,
	border_overlay: bool,
	border_gap_edge: wire::Edge,
	border_gap_start: f32,
	border_gap_length: f32,
	auto_mirrored: bool,
}

#[derive(Debug, Clone, PartialEq)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is the value of a wire prop that is a bool"
)]
struct TextProps {
	text: SharedString,
	color: wire::Rgba,
	size: f32,
	weight: f32,
	italic: bool,
	family: SharedString,
	line_height: f32,
	letter_spacing: f32,
	align: wire::TextAlign,
	direction: wire::TextDirection,
	hyphens: bool,
	line_break: wire::LineBreak,
	wrap: bool,
	ellipsis: bool,
	ellipsis_place: wire::EllipsisPlace,
	ellipsis_text: SharedString,
	line_clamp: Option<u32>,
	/// The text's own line, which a text that has runs has in them.
	underline: Option<wire::TextDecoration>,
	/// The text's own line, which a text that has runs has in them.
	strikethrough: Option<wire::TextDecoration>,
	background: wire::Rgba,
	/// As CSS's `font-feature-settings` writes them.
	font_features: String,
	/// As CSS's `font-variation-settings` writes them.
	font_variations: String,
	runs: wire::TextRunsBuf,
	/// The parts of the text that a host reports taps on.
	clickable: wire::TextRangesBuf,
	/// The parts of the text that a host reports long presses on.
	long_pressable: wire::TextRangesBuf,
	selectable: bool,
	/// The labels of the actions of the selection menu, one on each line.
	selection_actions: String,
	reports_layout: bool,
	/// Where the host loads the images in `runs` from.
	images: Vec<ImageLocation>,
	/// Where the host loads the images that the brushes in `runs` fill letters with from.
	brush_images: Vec<ImageLocation>,
	/// What the text's own letters are filled with, which is not solid.
	brush: Option<ShownBrush>,
}

/// A brush that a prop of its own sends, with where the host loads its image from if it is one.
#[derive(Debug, Clone, PartialEq)]
struct ShownBrush {
	brush: Brush,
	image: ImageLocation,
}

impl ShownBrush {
	/// `brush`, if every number of it is finite, as the host takes only those.
	fn new(brush: &Brush, locate: LocateImage<'_>) -> Option<Self> {
		let shown = Self {
			brush: brush.clone(),
			image: brush.image_source().map_or_default(locate),
		};
		shown.to_wire().is_some().then_some(shown)
	}

	fn to_wire(&self) -> Option<wire::Brush<'_>> {
		self.brush.to_wire(self.image.uri(), None)
	}
}

impl Default for TextProps {
	fn default() -> Self {
		Self {
			text: SharedString::default(),
			color: wire::Rgba(0x0000_00ff),
			size: 16.,
			weight: 400.,
			italic: false,
			family: SharedString::new_static("sans-serif"),
			line_height: GOLDEN_RATIO,
			letter_spacing: 0.,
			align: wire::TextAlign::Start,
			direction: wire::TextDirection::Content,
			hyphens: false,
			line_break: wire::LineBreak::Simple,
			wrap: true,
			ellipsis: false,
			ellipsis_place: wire::EllipsisPlace::End,
			ellipsis_text: SharedString::new_static(ELLIPSIS),
			line_clamp: None,
			underline: None,
			strikethrough: None,
			background: wire::Rgba(0),
			font_features: String::new(),
			font_variations: String::new(),
			runs: wire::TextRunsBuf::default(),
			clickable: wire::TextRangesBuf::default(),
			long_pressable: wire::TextRangesBuf::default(),
			selectable: false,
			selection_actions: String::new(),
			reports_layout: false,
			images: Vec::new(),
			brush_images: Vec::new(),
			brush: None,
		}
	}
}

#[derive(Debug, Clone, PartialEq)]
struct InputProps {
	hint: SharedString,
	hint_color: Option<wire::Rgba>,
	multi_line: bool,
	input_type: wire::InputType,
	ime_action: wire::ImeAction,
	cursor_color: Option<wire::Rgba>,
	selection_color: Option<wire::Rgba>,
	read_only: bool,
	disabled: bool,
	autofill_hints: SharedString,
	mask: SharedString,
	keyboard_flags: u32,
	android_input_type_flags: u32,
	android_ime_flags: u32,
	max_length: Option<u32>,
	allowed_characters: SharedString,
	received_content_types: SharedString,
	customizers: SharedString,
}

impl Default for InputProps {
	fn default() -> Self {
		Self {
			hint: SharedString::default(),
			hint_color: None,
			multi_line: false,
			input_type: wire::InputType::Text,
			ime_action: wire::ImeAction::Done,
			cursor_color: None,
			selection_color: None,
			read_only: false,
			disabled: false,
			autofill_hints: SharedString::default(),
			mask: SharedString::default(),
			keyboard_flags: 0,
			android_input_type_flags: 0,
			android_ime_flags: 0,
			max_length: None,
			allowed_characters: SharedString::default(),
			received_content_types: SharedString::default(),
			customizers: SharedString::default(),
		}
	}
}

/// The props that only a list reads, but for its alignment.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is the value of a wire prop that is a bool"
)]
pub(crate) struct ListProps {
	/// The length in dp along the list of a blank row, until the list has laid out a row.
	pub(crate) row_height_estimate: f32,
	pub(crate) axis: wire::Axis,
	pub(crate) lanes: u16,
	pub(crate) lane_gap: f32,
	pub(crate) content_padding_start: f32,
	pub(crate) content_padding_end: f32,
	pub(crate) content_padding_along_start: f32,
	pub(crate) content_padding_along_end: f32,
	pub(crate) item_gap: f32,
	pub(crate) overscroll: bool,
	pub(crate) nested_scrolling: bool,
	pub(crate) snap: wire::ListSnap,
	pub(crate) staggered: bool,
	pub(crate) refreshable: bool,
	pub(crate) refreshing: bool,
	/// How far below the top of the list, in dp, the indicator that it refreshes comes down from.
	pub(crate) refresh_offset: f32,
	pub(crate) refresh_color: Option<wire::Rgba>,
	pub(crate) refresh_container_color: Option<wire::Rgba>,
	pub(crate) paged: bool,
	pub(crate) animated: bool,
	pub(crate) reorderable: bool,
	pub(crate) scroll_state_reported: bool,
	pub(crate) refresh_indicator: bool,
	pub(crate) follows_end: bool,
}

impl ListProps {
	const DEFAULT: Self = Self {
		row_height_estimate: 48.,
		axis: wire::Axis::Vertical,
		lanes: 1,
		lane_gap: 0.,
		content_padding_start: 0.,
		content_padding_end: 0.,
		content_padding_along_start: 0.,
		content_padding_along_end: 0.,
		item_gap: 0.,
		overscroll: true,
		nested_scrolling: true,
		snap: wire::ListSnap::None,
		staggered: false,
		refreshable: false,
		refreshing: false,
		refresh_offset: 0.,
		refresh_color: None,
		refresh_container_color: None,
		paged: false,
		animated: false,
		reorderable: false,
		scroll_state_reported: false,
		refresh_indicator: true,
		follows_end: false,
	};
}

#[derive(Debug, Clone, PartialEq)]
struct ImageProps {
	/// Where the host loads the image from, which is nowhere on a node that is not an image and on
	/// one whose image the host is given nowhere to load from.
	source: ImageLocation,
	/// The wire's `ImageRequest`, which is empty for none.
	request: SharedString,
	cache_policy: wire::ImageCachePolicy,
	object_fit: wire::ObjectFit,
	grayscale: bool,
	source_rect: Option<wire::SourceRect>,
	reports_load: bool,
}

impl Default for ImageProps {
	fn default() -> Self {
		Self {
			source: ImageLocation::default(),
			request: SharedString::default(),
			cache_policy: wire::ImageCachePolicy::MemoryAndDisk,
			object_fit: wire::ObjectFit::Contain,
			grayscale: false,
			source_rect: None,
			reports_load: false,
		}
	}
}

/// The props of a native view node, which are empty on a node of another kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct NativeViewProps {
	/// The name of the factory that makes the node's view.
	pub(crate) name: SharedString,
	/// The JSON object that the host gives the factory, which is empty for one with no members.
	pub(crate) arguments: SharedString,
	/// What the host knows the node's view by as it moves to another node, which is empty for none.
	pub(crate) key: SharedString,
}

/// How an element is pressed: the style it has while it is, the ripple drawn over it then, the
/// driven values it presses, and the style and ripple it has while its group is pressed.
#[derive(Debug, Default)]
pub(crate) struct Press {
	pub(crate) active_style: Option<Box<StyleRefinement>>,
	pub(crate) ripple: Option<Ripple>,
	pub(crate) presses: Vec<Entity<DrivenValue>>,
	pub(crate) group_active: Option<GroupFeedback<Box<StyleRefinement>>>,
	pub(crate) group_ripple: Option<GroupFeedback<Hsla>>,
}

/// How an element shows focus: the style it has while its own focus is visible, and the style
/// it has while its group's is.
#[derive(Debug, Default)]
pub(crate) struct Focus {
	pub(crate) visible_style: Option<Box<StyleRefinement>>,
	pub(crate) group: Option<GroupFeedback<Box<StyleRefinement>>>,
}

impl Focus {
	/// Has the styles of `other` that it gives in place of these.
	pub(crate) fn merge(&mut self, other: Self) {
		let Self {
			visible_style,
			group,
		} = other;
		self.visible_style = visible_style.or(self.visible_style.take());
		self.group = group.or(self.group.take());
	}

	/// The style the element has while its focus, or its group's, is visible.
	pub(crate) fn focused_style(&self) -> Option<&StyleRefinement> {
		let group_style = self.group.as_ref().map(|group| &*group.shown);
		self.visible_style.as_deref().or(group_style)
	}

	/// The style the element has while focus is visible, given whether Android focuses it as a
	/// `target`, and if not, the group of the target that it is in, `focused_group`. A target
	/// shows its own focus, and an element that is not one shows its group's if the group is that
	/// target. Also returns the name of the group whose style it leaves out because it does not.
	pub(crate) fn settle(
		self, target: bool, focused_group: Option<&SharedString>,
	) -> (Option<Box<StyleRefinement>>, Option<SharedString>) {
		let Self {
			visible_style,
			group,
		} = self;
		if target {
			return (visible_style, None);
		}
		let mut dropped = Vec::new();
		let style = GroupFeedback::shown(group, focused_group, &mut dropped);
		(style, dropped.pop())
	}
}

/// The ripple that Android draws over an element while it is pressed: its color, and whether it is
/// not cut to the element's box.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ripple {
	pub(crate) color: Hsla,
	pub(crate) unbounded: bool,
}

/// What an element shows while the group of a name is pressed.
#[derive(Debug)]
pub(crate) struct GroupFeedback<T> {
	pub(crate) group: SharedString,
	pub(crate) shown: T,
}

/// What an element shows of a press.
pub(crate) enum Feedback {
	/// Its own, which with its click listeners makes it a click target.
	Own {
		style: Option<Box<StyleRefinement>>,
		ripple: Option<Ripple>,
		presses: Vec<Entity<DrivenValue>>,
		has_click_listeners: bool,
	},
	/// Its group's, which Android shows while it presses the click target that the element is
	/// in, the group's element.
	Group {
		style: Option<Box<StyleRefinement>>,
		ripple: Option<Ripple>,
	},
}

impl Press {
	/// Has the element press `value` too, once however often it is given.
	pub(crate) fn add(&mut self, value: Entity<DrivenValue>) {
		if !self.presses.contains(&value) {
			self.presses.push(value);
		}
	}

	/// Has the element press the values of `other` too, and show what else `other` gives of a
	/// press in place of what this gives.
	pub(crate) fn merge(&mut self, other: Self) {
		let Self {
			active_style,
			ripple,
			presses,
			group_active,
			group_ripple,
		} = other;
		self.active_style = active_style.or(self.active_style.take());
		self.ripple = ripple.or(self.ripple);
		for value in presses {
			self.add(value);
		}
		self.group_active = group_active.or(self.group_active.take());
		self.group_ripple = group_ripple.or(self.group_ripple.take());
	}

	/// The style the element has while it is pressed, or while its group is.
	pub(crate) fn pressed_style(&self) -> Option<&StyleRefinement> {
		let group_style = self.group_active.as_ref().map(|active| &*active.shown);
		self.active_style.as_deref().or(group_style)
	}

	/// What the element shows of a press, given whether it `has_click_listeners` and the group
	/// that Android presses it with if it is not clickable. Also returns the names of the groups
	/// whose feedback it leaves out because Android does not press it with them.
	///
	/// Feedback or click listeners of its own make it a click target, which Android does not press
	/// with the click target it is in, so it then shows its own feedback and not its group's.
	pub(crate) fn settle(
		self, has_click_listeners: bool, pressed_group: Option<&SharedString>,
	) -> (Feedback, Vec<SharedString>) {
		let Self {
			active_style,
			ripple,
			presses,
			group_active,
			group_ripple,
		} = self;
		if has_click_listeners || active_style.is_some() || ripple.is_some() || !presses.is_empty()
		{
			let own = Feedback::Own {
				style: active_style,
				ripple,
				presses,
				has_click_listeners,
			};
			return (own, Vec::new());
		}
		let mut dropped = Vec::new();
		let style = GroupFeedback::shown(group_active, pressed_group, &mut dropped);
		let ripple =
			GroupFeedback::shown(group_ripple, pressed_group, &mut dropped).map(|color| Ripple {
				color,
				unbounded: false,
			});
		(Feedback::Group { style, ripple }, dropped)
	}
}

impl<T> GroupFeedback<T> {
	/// What `feedback` shows, if its group is the `pressed_group` that Android presses the element
	/// with. If not, the group's name is added to `dropped`.
	fn shown(
		feedback: Option<Self>, pressed_group: Option<&SharedString>,
		dropped: &mut Vec<SharedString>,
	) -> Option<T> {
		let feedback = feedback?;
		if pressed_group == Some(&feedback.group) {
			return Some(feedback.shown);
		}
		if !dropped.contains(&feedback.group) {
			dropped.push(feedback.group);
		}
		None
	}
}

impl NodeProps {
	fn text_mut(&mut self) -> &mut TextProps {
		self.text.get_or_insert_default()
	}

	fn cold_mut(&mut self) -> &mut ColdNodeProps {
		self.cold.get_or_insert_default()
	}

	fn focus_shows(&self) -> bool {
		self.focus_shown_inside
			|| self
				.cold
				.as_deref()
				.is_some_and(|cold| cold.focus_shown.as_records() != wire::AnimatedValues::NONE)
	}

	/// Whether Android draws its default highlight over the node's view while it has focus,
	/// which it does unless the view's focus is shown otherwise.
	fn default_focus_highlight(&self) -> bool {
		!self.focus_target || !self.focus_shows()
	}

	fn sync_focus_bits(&mut self) {
		if self.duplicates_parent_state() {
			self.non_default.set(PropId::DuplicatesParentState);
		}
		if !self.default_focus_highlight() {
			self.non_default.set(PropId::DefaultFocusHighlight);
		}
	}

	/// Container props lowered directly from an optional `StyleRefinement` without materializing a
	/// full `Style`.
	pub(crate) fn for_container_refinement(
		base_style: Option<&StyleRefinement>, pointer_events: wire::PointerEvents,
		locate: LocateImage<'_>, rem_size: Pixels,
	) -> Self {
		let mut props = Self::default();
		if let Some(refinement) = base_style {
			let mask = &mut props.non_default;
			props.style = StyleProps::lower_refinement(refinement, mask, locate, rem_size);
		}
		if pointer_events != wire::PointerEvents::None {
			props.pointer_events = pointer_events;
			props.non_default.set(PropId::PointerEvents);
		}
		props
	}

	/// Container props lowered from a materialized `Style`, used when state styles (pressed, hover,
	/// focus, entrance, exit) refine on top of it.
	pub(crate) fn for_container(
		style: &Style, pointer_events: wire::PointerEvents, locate: LocateImage<'_>,
		rem_size: Pixels,
	) -> Self {
		let mut props = Self::default();
		let mask = &mut props.non_default;
		props.style = StyleProps::lower_with_mask(style, mask, locate, rem_size);
		if pointer_events != wire::PointerEvents::None {
			props.pointer_events = pointer_events;
			props.non_default.set(PropId::PointerEvents);
		}
		props
	}

	/// These props for a node with the `style` that shows `feedback` of a press: what its props
	/// that a transition can move show while it is pressed, the ripple drawn over it then, the
	/// values it presses, and whether the host reports clicks on it.
	///
	/// A node with click listeners is clickable, and one with none is clickable all the same if it
	/// shows its own press or presses a value, because Android presses only a view that is
	/// clickable. One that shows its group's press is not, so that Android presses it with the
	/// click target it is in.
	pub(crate) fn with_press(
		mut self, feedback: Feedback, style: Option<&Style>, rem_size: Pixels, cx: &App,
	) -> Self {
		let own = matches!(feedback, Feedback::Own { .. });
		let (pressed_style, ripple, presses, has_click_listeners) = match feedback {
			Feedback::Own {
				style,
				ripple,
				presses,
				has_click_listeners,
			} => (style, ripple, presses, has_click_listeners),
			Feedback::Group { style, ripple } => (style, ripple, Vec::new(), false),
		};
		let mut has_pressed = false;
		if let Some(pressed) = pressed_style {
			let base = style.expect("pressed styles always materialize the base style");
			let values = self.shown_values(&base.clone().refined(*pressed), rem_size);
			if values.as_records() != wire::AnimatedValues::NONE {
				has_pressed = true;
				self.cold_mut().pressed = values;
				self.non_default.set(PropId::Pressed);
			}
		}
		let has_ripple = ripple.is_some();
		if let Some(Ripple { color, unbounded }) = ripple {
			let cold = self.cold_mut();
			cold.ripple = Some(rgba(color));
			cold.ripple_unbounded = unbounded;
			self.non_default.set(PropId::Ripple);
			if unbounded {
				self.non_default.set(PropId::RippleUnbounded);
			}
		}
		let has_press_values = !presses.is_empty();
		if has_press_values {
			self.cold_mut().presses = NamedValues::pressed(presses, cx);
			self.non_default.set(PropId::PressValues);
		}
		self.clickable =
			has_click_listeners || own && (has_ripple || has_pressed || has_press_values);
		if self.clickable {
			self.non_default.set(PropId::Clickable);
		}
		self
	}

	/// What these props that a transition can move show while the node has the style `shown`,
	/// where that is not their own value.
	fn shown_values(&self, shown: &Style, rem_size: Pixels) -> wire::AnimatedValuesBuf {
		let mut values = wire::AnimatedValuesBuf::default();
		let (shown, shown_mask) = self.lower_shown(shown, rem_size);
		let mask = self.non_default.union(shown_mask);
		for idx in mask.iter_indices() {
			let id = PropId::ALL[idx];
			let own = self.prop(id, &self.style);
			let there = self.prop(id, &shown);
			if let Some(value) = wire::AnimatedProp::new(there).filter(|_| own != there) {
				values.push(&value);
			}
		}
		values
	}

	/// The props of `style`, which the node shows for a while in place of its own. No transition
	/// moves a brush, so where `style` has one, the node keeps the background or the border it has.
	fn lower_shown(&self, style: &Style, rem_size: Pixels) -> (StyleProps, PropMask) {
		let mut mask = PropMask::EMPTY;
		let locate = &ImageSource::location;
		let mut shown = StyleProps::lower_with_mask(style, &mut mask, locate, rem_size);
		if shown.background_brush.is_some() {
			shown.background = self.style.background;
		}
		let brush = shown.border_brush.as_ref().map(|shown| &shown.brush);
		if brush != self.style.border_brush.as_ref().map(|own| &own.brush) {
			shown.border_color = self.style.border_color;
		}
		(shown, mask)
	}

	/// These props for a node of `kind` whose element has the style `style` and shows `focus`,
	/// where Android focuses the element of `focused_group` in its place if it does not focus the
	/// node's view. Android focuses the view if the node is clickable, can take input focus or
	/// scrolls, or is a list or a text input. A node inside it shows focus through its view if one
	/// did in the node it had before, `kept`, and Android focuses both or neither. Also returns the
	/// name of the group whose focus style it leaves out.
	pub(crate) fn with_focus(
		mut self, focus: Focus, kind: wire::NodeKind, focused_group: Option<&SharedString>,
		style: Option<&Style>, rem_size: Pixels, kept: Option<&Self>,
	) -> (Self, Option<SharedString>) {
		let target = self.clickable
			|| self.focusable
			|| kind.scrolls()
			|| matches!(kind, wire::NodeKind::List | wire::NodeKind::TextInput);
		let (focused, dropped) = focus.settle(target, focused_group);
		if let Some(focused) = focused {
			let base = style.expect("focus styles always materialize the base style");
			let values = self.shown_values(&base.clone().refined(*focused), rem_size);
			if values.as_records() != wire::AnimatedValues::NONE {
				self.cold_mut().focus_shown = values;
				self.non_default.set(PropId::Focused);
			}
		}
		self.focus_target = target;
		self.focus_shown_inside =
			kept.is_some_and(|kept| kept.focus_target == target && kept.focus_shown_inside);
		self.sync_focus_bits();
		(self, dropped)
	}

	/// Fast path for [`with_focus`](Self::with_focus) when the element declares no focus styles.
	pub(crate) fn with_default_focus(mut self, kind: wire::NodeKind, kept: Option<&Self>) -> Self {
		let target = self.clickable
			|| self.focusable
			|| kind.scrolls()
			|| matches!(kind, wire::NodeKind::List | wire::NodeKind::TextInput);
		self.focus_target = target;
		self.focus_shown_inside =
			kept.is_some_and(|kept| kept.focus_target == target && kept.focus_shown_inside);
		self.sync_focus_bits();
		self
	}

	/// These props for a node with the `style` that has `hovered` over it while a mouse or a stylus
	/// hovers over it, and whose hover the host reports if `reported`.
	pub(crate) fn with_hover(
		mut self, hovered: Option<Box<StyleRefinement>>, style: Option<&Style>, rem_size: Pixels,
		reported: bool,
	) -> Self {
		if let Some(hovered) = hovered {
			if let Some(cursor) = hovered.mouse_cursor {
				self.style.pointer_icon = Some(cursor.to_wire());
				self.non_default.set(PropId::PointerIcon);
			}
			let base = style.expect("hover styles always materialize the base style");
			let shown = self.shown_values(&base.clone().refined(*hovered), rem_size);
			if shown.as_records() != wire::AnimatedValues::NONE {
				self.cold_mut().hover.shown = shown;
				self.non_default.set(PropId::Hovered);
			}
		}
		if reported {
			self.cold_mut().hover.reported = true;
			self.non_default.set(PropId::ReportsHover);
		}
		self
	}

	/// These props for a node in which a node shows focus through its view if `shown_inside`.
	pub(crate) fn with_focus_shown_inside(mut self, shown_inside: bool) -> Self {
		self.focus_shown_inside = shown_inside;
		self.sync_focus_bits();
		self
	}

	/// Whether Android focuses the node's view itself, rather than a view around it whose focus
	/// it can show.
	pub(crate) fn focus_target(&self) -> bool {
		self.focus_target
	}

	/// Whether a node inside this one shows focus through this one's view.
	pub(crate) fn focus_shown_inside(&self) -> bool {
		self.focus_shown_inside
	}

	/// Whether the node's view takes its parent's state, through which it or a node inside it
	/// shows the focus of the target it is in.
	pub(crate) fn duplicates_parent_state(&self) -> bool {
		!self.focus_target && self.focus_shows()
	}

	/// The values in `style` of these props that are drawn and not laid out, where those are not
	/// their own: where an entrance starts them from, or where an exit takes them.
	pub(crate) fn drawn_values(&self, style: &Style, rem_size: Pixels) -> wire::AnimatedValuesBuf {
		let mut values = wire::AnimatedValuesBuf::default();
		let (shown, shown_mask) = self.lower_shown(style, rem_size);
		let mask = self.non_default.union(shown_mask);
		for idx in mask.iter_indices() {
			let id = PropId::ALL[idx];
			let own = self.prop(id, &self.style);
			let there = self.prop(id, &shown);
			if own != there && wire::AnimatedProp::DRAWN.contains(&id) {
				values.push(
					&wire::AnimatedProp::new(there).expect("a transition moves each drawn prop"),
				);
			}
		}
		values
	}

	/// These props for a node that has the style `exit` where its exit goes, if it has an exit.
	pub(crate) fn with_exit(mut self, exit: Option<&Style>, rem_size: Pixels) -> Self {
		if let Some(exit) = exit {
			let values = self.drawn_values(exit, rem_size);
			if values.as_records() != wire::AnimatedValues::NONE {
				self.cold_mut().exit = values;
				self.non_default.set(PropId::Exit);
			}
		}
		self
	}

	/// These props for a list that lays its rows out from the end `alignment`.
	pub(crate) fn with_list_alignment(mut self, alignment: wire::ListAlignment) -> Self {
		if alignment != wire::ListAlignment::Top {
			self.cold_mut().list_alignment = alignment;
			self.non_default.set(PropId::ListAlignment);
		}
		self
	}

	/// These props for a list that lays its rows out and shows that it refreshes as `layout` says,
	/// and that the user can pull to refresh if `refreshable`.
	pub(crate) fn with_list_layout(mut self, layout: ListLayout, refreshable: bool) -> Self {
		self = self.with_list_scrolling(&layout);
		let row_height_estimate = layout.row_height_estimate.map_or(48., f32::from);
		let lane_gap: f32 = layout.lane_gap.into();
		let content_padding_start: f32 = layout.content_padding_start.into();
		let content_padding_end: f32 = layout.content_padding_end.into();
		let refresh_offset: f32 = layout.refresh_offset.into();
		let refresh_color = layout.refresh_color.map(rgba);
		let refresh_container_color = layout.refresh_container_color.map(rgba);
		let mut mask = PropMask::EMPTY;
		if !is_default_f32(row_height_estimate, 48.) {
			mask.set(PropId::RowHeightEstimate);
		}
		if layout.axis != wire::Axis::Vertical {
			mask.set(PropId::ListAxis);
		}
		if layout.lanes != 1 {
			mask.set(PropId::ListLanes);
		}
		if lane_gap != 0. {
			mask.set(PropId::ListLaneGap);
		}
		if content_padding_start != 0. {
			mask.set(PropId::ListContentPaddingStart);
		}
		if content_padding_end != 0. {
			mask.set(PropId::ListContentPaddingEnd);
		}
		if layout.staggered {
			mask.set(PropId::ListStaggered);
		}
		if refreshable {
			mask.set(PropId::ListRefreshable);
		}
		if layout.refreshing {
			mask.set(PropId::ListRefreshing);
		}
		if refresh_offset != 0. {
			mask.set(PropId::ListRefreshOffset);
		}
		if refresh_color.is_some() {
			mask.set(PropId::ListRefreshColor);
		}
		if refresh_container_color.is_some() {
			mask.set(PropId::ListRefreshContainerColor);
		}
		if layout.paged {
			mask.set(PropId::ListPaged);
		}
		if layout.animated {
			mask.set(PropId::ListAnimated);
		}
		if layout.sticky_headers.as_records() != wire::RowIndices::NONE {
			mask.set(PropId::ListStickyHeaders);
		}
		if layout.full_span_items.as_records() != wire::RowIndices::NONE {
			mask.set(PropId::ListFullSpanRows);
		}
		if layout.reorderable_items.as_records() != wire::RowIndices::NONE {
			mask.set(PropId::ListReorderableRows);
		}
		if !layout.refresh_label.is_empty() {
			mask.set(PropId::ListRefreshLabel);
		}
		if mask.is_empty() {
			return self;
		}
		self.non_default = self.non_default.union(mask);
		let cold = self.cold.get_or_insert_default();
		cold.list.row_height_estimate = row_height_estimate;
		cold.list.axis = layout.axis;
		cold.list.lanes = layout.lanes;
		cold.list.lane_gap = lane_gap;
		cold.list.content_padding_start = content_padding_start;
		cold.list.content_padding_end = content_padding_end;
		cold.list.staggered = layout.staggered;
		cold.list.refreshable = refreshable;
		cold.list.refreshing = layout.refreshing;
		cold.list.refresh_offset = refresh_offset;
		cold.list.refresh_color = refresh_color;
		cold.list.refresh_container_color = refresh_container_color;
		cold.list.paged = layout.paged;
		cold.list.animated = layout.animated;
		cold.sticky_headers = layout.sticky_headers;
		cold.full_span_rows = layout.full_span_items;
		cold.reorderable_rows = layout.reorderable_items;
		cold.refresh_label = layout.refresh_label;
		self
	}

	/// These props for a list that is padded and spaced along it and scrolls as `layout` says.
	fn with_list_scrolling(mut self, layout: &ListLayout) -> Self {
		let content_padding_along_start: f32 = layout.content_padding_along_start.into();
		let content_padding_along_end: f32 = layout.content_padding_along_end.into();
		let item_gap: f32 = layout.item_gap.into();
		let snap = layout.snap.wire();
		let mut mask = PropMask::EMPTY;
		if content_padding_along_start != 0. {
			mask.set(PropId::ListContentPaddingAlongStart);
		}
		if content_padding_along_end != 0. {
			mask.set(PropId::ListContentPaddingAlongEnd);
		}
		if item_gap != 0. {
			mask.set(PropId::ListItemGap);
		}
		if !layout.scroll_config.overscroll {
			mask.set(PropId::ListOverscroll);
		}
		if !layout.scroll_config.nested_scrolling {
			mask.set(PropId::ListNestedScrolling);
		}
		if snap != wire::ListSnap::None {
			mask.set(PropId::ListSnap);
		}
		if mask.is_empty() {
			return self;
		}
		self.non_default = self.non_default.union(mask);
		let list = &mut self.cold.get_or_insert_default().list;
		list.content_padding_along_start = content_padding_along_start;
		list.content_padding_along_end = content_padding_along_end;
		list.item_gap = item_gap;
		list.overscroll = layout.scroll_config.overscroll;
		list.nested_scrolling = layout.scroll_config.nested_scrolling;
		list.snap = snap;
		self
	}

	/// These props for a list whose items the user can drag to reorder it if `reorderable`.
	pub(crate) fn with_list_reorderable(mut self, reorderable: bool) -> Self {
		if reorderable {
			self.cold_mut().list.reorderable = true;
			self.non_default.set(PropId::ListReorderable);
		}
		self
	}

	/// These props for a list whose host reports each time it starts or stops scrolling if
	/// `reported`.
	pub(crate) fn with_list_scroll_state(mut self, reported: bool) -> Self {
		if reported {
			self.cold_mut().list.scroll_state_reported = true;
			self.non_default.set(PropId::ListScrollStateReported);
		}
		self
	}

	/// These props for a list that follows its end if `follows`.
	pub(crate) fn with_list_follows_end(mut self, follows: bool) -> Self {
		if follows {
			self.cold_mut().list.follows_end = true;
			self.non_default.set(PropId::ListFollowsEnd);
		}
		self
	}

	/// These props for a list that moves `values` as it is pulled to refresh and draws its own
	/// indicator as `indicator` says.
	pub(crate) fn with_list_refresh_display(
		mut self, values: NamedValues, indicator: RefreshIndicator,
	) -> Self {
		if !values.values().is_empty() {
			self.cold_mut().refresh_values = values;
			self.non_default.set(PropId::ListRefreshValues);
		}
		if indicator == RefreshIndicator::Hidden {
			self.cold_mut().list.refresh_indicator = false;
			self.non_default.set(PropId::ListRefreshIndicator);
		}
		self
	}

	/// These props for a node that can take input focus if `focusable`.
	pub(crate) fn with_focusable(mut self, focusable: bool) -> Self {
		if focusable {
			self.focusable = true;
			self.non_default.set(PropId::Focusable);
		}
		self
	}

	/// These props for a node that comes in the tab order at `place`.
	pub(crate) fn with_tab_place(mut self, place: TabPlace) -> Self {
		self.tab_place = place;
		if place.index() != 0 {
			self.non_default.set(PropId::TabIndex);
		}
		if place.group {
			self.non_default.set(PropId::TabGroup);
		}
		if place.stop == Some(false) {
			self.non_default.set(PropId::TabStop);
		}
		self
	}

	pub(crate) fn tab_place(&self) -> TabPlace {
		self.tab_place
	}

	/// These props for a node that tells accessibility services what `accessibility` says, and
	/// whose range they can set and move a step if `adjustable`.
	pub(crate) fn with_accessibility(
		mut self, accessibility: Option<Box<Accessibility>>, listeners: &Listeners,
	) -> Self {
		if let Some(mut a) = accessibility {
			if listeners.custom_action.is_empty() {
				a.custom_actions = SharedString::default();
			}
			let non_default = &mut self.non_default;
			if !a.label.is_empty() {
				non_default.set(PropId::AccessibilityLabel);
			}
			if a.role.is_some() {
				non_default.set(PropId::AccessibilityRole);
			}
			if a.checked.is_some() {
				non_default.set(PropId::Checked);
			}
			if a.selected.is_some() {
				non_default.set(PropId::Selected);
			}
			if a.expanded.is_some() {
				non_default.set(PropId::Expanded);
			}
			if a.disabled {
				non_default.set(PropId::Disabled);
			}
			if a.range.is_some() {
				non_default.set(PropId::ValueRange);
			}
			if a.live_region != wire::LiveRegion::Off {
				non_default.set(PropId::LiveRegion);
			}
			if !a.state_description.is_empty() {
				non_default.set(PropId::StateDescription);
			}
			if a.selectable_group {
				non_default.set(PropId::SelectableGroup);
			}
			if a.error.is_some() {
				non_default.set(PropId::AccessibilityError);
			}
			if a.hidden {
				non_default.set(PropId::AccessibilityHidden);
			}
			if !a.test_tag.is_empty() {
				non_default.set(PropId::TestTag);
			}
			if !a.click_label.is_empty() {
				non_default.set(PropId::ClickLabel);
			}
			if !a.long_press_label.is_empty() {
				non_default.set(PropId::LongPressLabel);
			}
			if !a.pane_title.is_empty() {
				non_default.set(PropId::PaneTitle);
			}
			if !a.custom_actions.is_empty() {
				non_default.set(PropId::CustomActions);
			}
			if !a.role_description.is_empty() {
				non_default.set(PropId::RoleDescription);
			}
			if a.merge_descendants {
				non_default.set(PropId::MergeDescendants);
			}
			if !a.traversal_before.is_empty() {
				non_default.set(PropId::TraversalBefore);
			}
			if !a.traversal_after.is_empty() {
				non_default.set(PropId::TraversalAfter);
			}
			if a.collection.is_some() {
				non_default.set(PropId::CollectionInfo);
			}
			if a.collection_item.is_some() {
				non_default.set(PropId::CollectionItemInfo);
			}
			self.cold.get_or_insert_default().accessibility = *a;
		}
		if !listeners.range_action.is_empty() {
			self.cold_mut().adjustable = true;
			self.non_default.set(PropId::Adjustable);
		}
		self
	}

	/// These props for a node that accessibility services can dismiss if `dismissable`.
	pub(crate) fn with_dismissable(mut self, dismissable: bool) -> Self {
		if dismissable {
			self.cold_mut().dismissable = true;
			self.non_default.set(PropId::Dismissable);
		}
		self
	}

	/// These props for a node whose frame the host reports if `reports_layout`.
	pub(crate) fn with_reports_layout(mut self, reports_layout: bool) -> Self {
		if reports_layout {
			self.cold_mut().reports_layout = true;
			self.non_default.set(PropId::ReportsLayout);
		}
		self
	}

	/// These props for a node whose place in the window the host reports if `reports`.
	pub(crate) fn with_reports_layout_in_window(mut self, reports: bool) -> Self {
		if reports {
			self.cold_mut().reports_layout_in_window = true;
			self.non_default.set(PropId::ReportsLayoutInWindow);
		}
		self
	}

	/// These props for a node that scrolls, whose layout and that of its children the host
	/// reports.
	pub(crate) fn with_reports_scroll_layout(mut self) -> Self {
		self.cold_mut().reports_scroll_layout = true;
		self.non_default.set(PropId::ReportsScrollLayout);
		self
	}

	/// These props for a text input whose cursor and selection the host reports if `reports`.
	pub(crate) fn with_reports_selection_layout(mut self, reports: bool) -> Self {
		if reports {
			self.cold_mut().reports_selection_layout = true;
			self.non_default.set(PropId::ReportsSelectionLayout);
		}
		self
	}

	/// These props for a node that the host draws in the place of the inline image whose run
	/// starts at `at`, if any, in UTF-16 code units of the text of its parent's first child.
	pub(crate) fn with_inline_at(mut self, at: Option<u32>) -> Self {
		if at.is_some() {
			self.cold_mut().inline_at = at;
			self.non_default.set(PropId::InlineAt);
		}
		self
	}

	/// These props for a canvas node that draws `list`.
	pub(crate) fn with_display_list(mut self, list: wire::DisplayListBuf) -> Self {
		if list.as_list() != wire::DisplayList::NONE {
			self.cold_mut().display_list = list;
			self.non_default.set(PropId::DisplayList);
		}
		self
	}

	/// These props for a node that `drawing` is drawn in place of, if any is.
	pub(crate) fn with_content_drawing(mut self, drawing: Option<wire::DisplayListBuf>) -> Self {
		if drawing.is_some() {
			self.cold_mut().content_drawing = drawing;
			self.non_default.set(PropId::ContentDrawing);
		}
		self
	}

	/// These props for a node whose back listeners come at `back_handler` in the order that the
	/// window's were given in, if it has any.
	pub(crate) fn with_back_handler(mut self, back_handler: Option<u32>) -> Self {
		if back_handler.is_some() {
			self.cold_mut().back_handler = back_handler;
			self.non_default.set(PropId::BackHandler);
		}
		self
	}

	pub(crate) fn back_handler(&self) -> Option<u32> {
		self.cold.as_deref().and_then(|cold| cold.back_handler)
	}

	/// These props for a node whose view takes touches in a box at least `touch_target` wide and
	/// tall.
	pub(crate) fn with_touch_target(mut self, touch_target: Option<Pixels>) -> Self {
		let target = touch_target.map_or(0., f32::from);
		if target != 0. {
			self.cold_mut().touch_target = target;
			self.non_default.set(PropId::TouchTarget);
		}
		self
	}

	/// These props for a node whose view takes touches `hit_slop` past its edges, if it does.
	pub(crate) fn with_hit_slop(mut self, hit_slop: Option<wire::HitSlop>) -> Self {
		if let Some(hit_slop) = hit_slop {
			self.cold_mut().hit_slop = hit_slop;
			self.non_default.set(PropId::HitSlop);
		}
		self
	}

	/// These props for a node whose host reports every pointer over its view as `raw_pointer` says.
	pub(crate) fn with_raw_pointer(mut self, raw_pointer: wire::RawPointer) -> Self {
		if raw_pointer != wire::RawPointer::Off {
			self.cold_mut().raw_pointer = raw_pointer;
			self.non_default.set(PropId::RawPointer);
		}
		self
	}

	/// These props for a node whose view the app's code on the host decorates and draws through
	/// an effect as `host_view` says.
	pub(crate) fn with_host_view(mut self, host_view: HostView) -> Self {
		let decorators = host_view.decorators_json();
		if !decorators.is_empty() {
			self.cold_mut().view_decorators = decorators;
			self.non_default.set(PropId::ViewDecorators);
		}
		if !host_view.render_effect.is_empty() {
			self.cold_mut().render_effect = host_view.render_effect;
			self.non_default.set(PropId::RenderEffect);
		}
		self
	}

	/// These props for a node whose view is cut to `clip_shape`, if it is cut.
	pub(crate) fn with_clip_shape(mut self, clip_shape: Option<wire::OutlineBuf>) -> Self {
		if clip_shape.is_some() {
			self.cold_mut().clip_shape = clip_shape;
			self.non_default.set(PropId::ClipShape);
		}
		self
	}

	/// These props for a node that the host pads by the safe area at the sides
	/// `safe_area_padding`.
	pub(crate) fn with_safe_area_padding(mut self, safe_area_padding: wire::Sides) -> Self {
		if safe_area_padding != wire::Sides::NONE {
			self.cold_mut().safe_area_padding = safe_area_padding;
			self.non_default.set(PropId::SafeAreaPadding);
		}
		self
	}

	/// These props for a node whose props move to each new value as `transitions` say, a later
	/// one for a prop replacing an earlier one.
	pub(crate) fn with_transitions(mut self, transitions: &[(Animated, Timing)]) -> Self {
		if transitions.is_empty() {
			return self;
		}
		let mut given: Vec<(Animated, Timing)> = Vec::new();
		for &(animated, timing) in transitions {
			match given.iter_mut().find(|(earlier, _)| *earlier == animated) {
				Some(earlier) => earlier.1 = timing,
				None => given.push((animated, timing)),
			}
		}
		given.sort_by_key(|&(animated, _)| animated);
		let mut lowered = wire::TransitionsBuf::default();
		let draws_around = self
			.cold
			.as_ref()
			.is_some_and(|c| c.content_drawing.is_some());
		for (animated, timing) in given {
			let timing = timing.to_wire();
			for &prop in animated.props() {
				if prop != PropId::ContentDrawing || draws_around {
					lowered.push(&wire::Transition { prop, timing });
				}
			}
		}
		if lowered.as_records() != wire::Transitions::NONE {
			self.cold_mut().transitions = lowered;
			self.non_default.set(PropId::Transitions);
		}
		self
	}

	/// These props for a node that the host pads by the keyboard if `avoids_keyboard`.
	pub(crate) fn with_avoids_keyboard(mut self, avoids_keyboard: bool) -> Self {
		if avoids_keyboard {
			self.cold_mut().avoids_keyboard = true;
			self.non_default.set(PropId::AvoidKeyboard);
		}
		self
	}

	/// These props for a node whose view takes what reaches it if `occludes`.
	pub(crate) fn with_occludes(mut self, occludes: bool) -> Self {
		if occludes {
			self.occludes = true;
			self.non_default.set(PropId::Occlude);
		}
		self
	}

	/// These props for a node that lifts the row of a reorderable list that it is in at a touch if
	/// `drag_handle`.
	pub(crate) fn with_drag_handle(mut self, drag_handle: bool) -> Self {
		if drag_handle {
			self.cold_mut().drag_handle = true;
			self.non_default.set(PropId::DragHandle);
		}
		self
	}

	/// The driven values that the props follow, the node's scrolls move, it presses, it drags, it
	/// pinches or its back gesture moves.
	pub(crate) fn values(&self) -> impl Iterator<Item = &Entity<DrivenValue>> {
		self.cold.iter().flat_map(|cold| {
			let bound = cold.bindings.iter().flat_map(NodeBinding::values);
			bound
				.chain(cold.scroll_link.values())
				.chain(cold.presses.values())
				.chain(cold.drag.iter().flat_map(NodeDrag::values))
				.chain(cold.pinch.iter().flat_map(NodePinch::values))
				.chain(cold.back_value.values())
				.chain(cold.refresh_values.values())
		})
	}

	/// These props with the props of `bindings` following driven values.
	pub(crate) fn with_bindings(mut self, bindings: Vec<NodeBinding>) -> Self {
		if bindings.is_empty() {
			return self;
		}
		for binding in &bindings {
			self.bound.set(binding.prop());
		}
		self.cold_mut().bindings = bindings;
		self
	}

	/// These props for a node whose frame is the one `tracked` names, if it names one, and whose
	/// props take their lengths from frames as `lengths` say.
	pub(crate) fn with_frames(
		mut self, tracked: Option<wire::FrameId>, lengths: &[wire::FrameLength],
	) -> Self {
		if tracked.is_some() {
			self.cold_mut().tracked_frame = tracked;
			self.non_default.set(PropId::TrackedFrame);
		}
		if !lengths.is_empty() {
			let mut buf = wire::FrameLengthsBuf::default();
			for length in lengths {
				buf.push(length);
			}
			self.cold_mut().frame_lengths = buf;
			self.non_default.set(PropId::FrameLengths);
		}
		self
	}

	/// The values that the node's scrolls move, or `None` when none are linked.
	pub(crate) fn scroll_link(&self) -> Option<&NamedValues> {
		self.cold
			.as_deref()
			.map(|cold| &cold.scroll_link)
			.filter(|link| !link.values().is_empty())
	}

	/// The props that only a list reads, but for its alignment.
	pub(crate) fn list(&self) -> ListProps {
		self.cold.as_deref().map_or(ListProps::DEFAULT, |c| c.list)
	}

	/// The rows that head the sections of a list.
	pub(crate) fn sticky_headers(&self) -> wire::RowIndices<'_> {
		self.cold
			.as_deref()
			.map_or(wire::RowIndices::NONE, |c| c.sticky_headers.as_records())
	}

	/// These props for a node whose scrolls move the values of `link`.
	pub(crate) fn with_scroll_link(mut self, link: NamedValues) -> Self {
		if !link.values().is_empty() {
			self.cold_mut().scroll_link = link;
			self.non_default.set(PropId::ScrollValues);
		}
		self
	}

	/// These props for a node that settles at `offsets` as it scrolls sideways.
	pub(crate) fn with_scroll_snap(mut self, offsets: &[f32]) -> Self {
		if offsets.is_empty() {
			return self;
		}
		let mut snap = wire::SnapPointsBuf::default();
		for offset in offsets {
			snap.push(offset);
		}
		self.cold_mut().scroll_snap = snap;
		self.non_default.set(PropId::ScrollSnapOffsets);
		self
	}

	/// These props for a node that the host reports the long presses and the double taps of that
	/// `listeners` are for, and the long presses of if it is a click target that takes none itself
	/// and `long_pressed_around` gives the label of the long presses of an element around it that
	/// takes them, which its long press then has.
	///
	/// A node that takes long presses and neither clicks nor double taps is not clickable unless
	/// `clicked_around`, a click on it going on to a click listener around it, as Android presses
	/// a view that it reports long presses on as it presses a clickable one. So services offer no
	/// click that would do nothing. It can take focus instead, which Android gives on its own only
	/// to a clickable view, so that Enter or Space held down long presses it.
	pub(crate) fn with_taps(
		mut self, listeners: &Listeners, long_pressed_around: Option<&SharedString>,
		clicked_around: bool,
	) -> Self {
		let own = !listeners.long_press.is_empty();
		let around = long_pressed_around.filter(|_| self.clickable && !own);
		if own || around.is_some() {
			self.long_pressable = if own {
				wire::LongPress::Own
			} else {
				wire::LongPress::Around
			};
			self.non_default.set(PropId::LongPressable);
		}
		if let Some(label) = around
			&& (!label.is_empty() || self.cold.is_some())
		{
			self.cold_mut().accessibility.long_press_label = label.clone();
			self.non_default.set(PropId::LongPressLabel);
		}
		self.double_tappable = !listeners.double_tap.is_empty();
		if self.double_tappable {
			self.non_default.set(PropId::DoubleTappable);
		}
		if own && listeners.click.is_empty() && !self.double_tappable && !clicked_around {
			self.clickable = false;
			self.focusable = true;
			self.non_default.set(PropId::Focusable);
		}
		self
	}

	/// These props for a node that declares `drag`, if it does.
	pub(crate) fn with_drag(mut self, drag: Option<NodeDrag>) -> Self {
		if let Some(drag) = drag {
			if drag.across().is_some() {
				self.non_default.set(PropId::DragAcross);
			}
			self.cold_mut().drag = Some(drag);
			self.non_default.set(PropId::Drag);
		}
		self
	}

	/// These props for a node that declares `pinch`, if it does.
	pub(crate) fn with_pinch(mut self, pinch: Option<NodePinch>) -> Self {
		if pinch.is_some() {
			self.cold_mut().pinch = pinch;
			self.non_default.set(PropId::Pinch);
		}
		self
	}

	/// These props for a node whose back gesture moves the value of `value`, if it names one.
	pub(crate) fn with_back_value(mut self, value: NamedValues) -> Self {
		if !value.values().is_empty() {
			self.cold_mut().back_value = value;
			self.non_default.set(PropId::BackValue);
		}
		self
	}

	/// The URI that the host loads the image of an image node from, which is empty if there is none.
	pub(crate) fn image_source(&self) -> &str {
		self.cold
			.as_deref()
			.map_or("", |cold| cold.image.source.uri())
	}

	/// These props for an image node that shows the image at `source` as `style` has it, and whose
	/// host reports how its load stands if `reports_load`.
	pub(crate) fn with_image(
		mut self, source: ImageLocation, style: &ImageStyle, reports_load: bool,
	) -> Self {
		let image = ImageProps {
			source,
			request: style.request.to_wire(),
			cache_policy: style.cache_policy,
			object_fit: object_fit(style.object_fit),
			grayscale: style.grayscale,
			source_rect: style.source_rect.map(|rect| wire::SourceRect {
				x: rect.origin.x.into(),
				y: rect.origin.y.into(),
				width: rect.size.width.into(),
				height: rect.size.height.into(),
			}),
			reports_load,
		};
		let non_default = &mut self.non_default;
		if !image.source.uri().is_empty() {
			non_default.set(PropId::ImageSource);
		}
		if !image.request.is_empty() {
			non_default.set(PropId::ImageRequest);
		}
		if image.cache_policy != wire::ImageCachePolicy::MemoryAndDisk {
			non_default.set(PropId::ImageCachePolicy);
		}
		if image.object_fit != wire::ObjectFit::Contain {
			non_default.set(PropId::ObjectFit);
		}
		if image.grayscale {
			non_default.set(PropId::Grayscale);
		}
		if image.source_rect.is_some() {
			non_default.set(PropId::ImageSourceRect);
		}
		if image.reports_load {
			non_default.set(PropId::ReportsImageLoad);
		}
		self.cold.get_or_insert_default().image = image;
		self
	}

	/// These props for an SVG node that renders `svg` as `fit` says: in `color` if there is one, or
	/// in the color that a binding gives it, or in the document's own colors.
	pub(crate) fn with_svg(mut self, svg: SvgContent, color: Option<Hsla>, fit: SvgFit) -> Self {
		match &svg {
			SvgContent::None => {}
			SvgContent::Document(doc) => {
				if !doc.is_empty() {
					self.non_default.set(PropId::SvgDocument);
				}
			}
			SvgContent::Path(_) => self.non_default.set(PropId::SvgPath),
		}
		if !matches!(svg, SvgContent::None) {
			self.cold_mut().svg = svg;
		}
		if fit.preserves_colors {
			self.non_default.set(PropId::SvgPreservesColors);
		}
		if fit.object_fit.is_some() {
			self.non_default.set(PropId::SvgObjectFit);
		}
		if fit != SvgFit::default() {
			self.cold_mut().svg_fit = fit;
		}
		if let Some(color) = color.map(rgba)
			&& color != wire::Rgba(0x0000_00ff)
		{
			self.text_mut().color = color;
			self.non_default.set(PropId::TextColor);
		}
		self
	}

	/// Updates `Text` and `AccessibilityLabel` in place for a live text node and writes only the
	/// changed wire props directly without cloning `NodeProps` or diffing all props.
	pub(crate) fn write_live_text(
		&mut self, id: wire::NodeId, text: SharedString, accessibility_label: SharedString,
		writer: &mut wire::BatchWriter,
	) {
		debug_assert!(
			!self.bound.contains_index(PropId::Text.index())
				&& !self
					.bound
					.contains_index(PropId::AccessibilityLabel.index()),
			"live text props are never bound to driven values"
		);
		let current_text = self.text.as_deref().map_or("", |t| t.text.as_str());
		let current_label = self
			.cold
			.as_deref()
			.map_or("", |c| c.accessibility.label.as_str());
		let text_changed = current_text != text.as_str();
		let label_changed = current_label != accessibility_label.as_str();
		if !text_changed && !label_changed {
			return;
		}
		if text_changed {
			self.text_mut().text = text;
			self.non_default.set(PropId::Text);
		}
		if label_changed {
			self.cold_mut().accessibility.label = accessibility_label;
			self.non_default.set(PropId::AccessibilityLabel);
		}
		let text_change = text_changed.then(|| {
			let shown = self.text.as_deref().map_or("", |t| t.text.as_str());
			if shown.is_empty() {
				PropChange::Reset(PropId::Text)
			} else {
				PropChange::Set(Prop::Text(shown))
			}
		});
		let label_change = label_changed.then(|| {
			let shown = self
				.cold
				.as_deref()
				.map_or("", |c| c.accessibility.label.as_str());
			if shown.is_empty() {
				PropChange::Reset(PropId::AccessibilityLabel)
			} else {
				PropChange::Set(Prop::AccessibilityLabel(shown))
			}
		});
		// `PropId::Text` precedes `PropId::AccessibilityLabel` in `PropId::ALL`.
		writer.set_props(id, [text_change, label_change].into_iter().flatten());
	}

	/// These props for a node that accessibility services read as `label` in place of its text,
	/// or as its text if `label` is empty.
	pub(crate) fn with_accessibility_label(mut self, label: SharedString) -> Self {
		if !label.is_empty() {
			self.cold_mut().accessibility.label = label;
			self.non_default.set(PropId::AccessibilityLabel);
		}
		self
	}

	/// These props for a text input that `input` describes, whose state has `text` and whose text
	/// is in `style`. The input's text itself reaches the host by `SetText`, and only its runs by
	/// these props, so it has no underline or strikethrough but those of its highlights: the user
	/// types text that is in no run yet.
	pub(crate) fn with_text_input(
		mut self, input: &TextInput, text: StyledText, style: &TextStyle, locate: LocateImage<'_>,
		rem_size: Pixels,
	) -> Self {
		let plain = TextStyle {
			color: letters(style.color, style.brush.as_ref()).0,
			brush: None,
			underline: None,
			strikethrough: None,
			..style.clone()
		};
		let mut lowered = TextProps::lower_with_mask(
			text,
			&TextPresses::default(),
			&plain,
			&mut self.non_default,
			locate,
			rem_size,
		);
		lowered.text = SharedString::default();
		lowered.line_clamp = input.max_lines.map(host_lines);
		if lowered.line_clamp.is_some() {
			self.non_default.set(PropId::LineClamp);
		}
		self.text = Some(Box::new(lowered));

		let input_props = InputProps {
			hint: input.hint.clone(),
			hint_color: input.hint_color.map(rgba),
			multi_line: input.multi_line,
			input_type: input.input_type,
			ime_action: input.ime_action,
			cursor_color: input.cursor_color.map(rgba),
			selection_color: input.selection_color.map(rgba),
			read_only: input.read_only,
			disabled: input.disabled,
			autofill_hints: input.autofill_hints.clone(),
			mask: input.mask.clone(),
			keyboard_flags: input.keyboard.flags,
			android_input_type_flags: input.keyboard.android_input_type_flags,
			android_ime_flags: input.keyboard.android_ime_flags,
			max_length: input.max_length,
			allowed_characters: input.allowed_characters.clone(),
			received_content_types: input.received_content_types.clone(),
			customizers: input.customizers_json(),
		};
		let non_default = &mut self.non_default;
		if !input_props.hint.is_empty() {
			non_default.set(PropId::Hint);
		}
		if input_props.hint_color.is_some() {
			non_default.set(PropId::HintColor);
		}
		if input_props.multi_line {
			non_default.set(PropId::MultiLine);
		}
		if input_props.input_type != wire::InputType::Text {
			non_default.set(PropId::InputType);
		}
		if input_props.ime_action != wire::ImeAction::Done {
			non_default.set(PropId::ImeAction);
		}
		if input_props.cursor_color.is_some() {
			non_default.set(PropId::CursorColor);
		}
		if input_props.selection_color.is_some() {
			non_default.set(PropId::SelectionColor);
		}
		if input_props.read_only {
			non_default.set(PropId::ReadOnly);
		}
		if input_props.disabled {
			non_default.set(PropId::InputDisabled);
		}
		if !input_props.autofill_hints.is_empty() {
			non_default.set(PropId::AutofillHints);
		}
		if !input_props.mask.is_empty() {
			non_default.set(PropId::InputMask);
		}
		if input_props.keyboard_flags != 0 {
			non_default.set(PropId::KeyboardFlags);
		}
		if input_props.android_input_type_flags != 0 {
			non_default.set(PropId::AndroidInputTypeFlags);
		}
		if input_props.android_ime_flags != 0 {
			non_default.set(PropId::AndroidImeFlags);
		}
		if input_props.max_length.is_some() {
			non_default.set(PropId::MaxLength);
		}
		if !input_props.allowed_characters.is_empty() {
			non_default.set(PropId::AllowedCharacters);
		}
		if !input_props.received_content_types.is_empty() {
			non_default.set(PropId::ReceivedContentTypes);
		}
		if !input_props.customizers.is_empty() {
			non_default.set(PropId::TextInputCustomizers);
		}
		self.cold.get_or_insert_default().input = input_props;
		self
	}

	/// These props for an overlay that behaves as `behavior` says, placed by `anchor` if it has
	/// one and moved by `offset` from there, `edge_margin` inside the area it is placed in, and
	/// stacked among the window's overlays as `stacking` says.
	pub(crate) fn with_overlay(
		mut self, behavior: OverlayBehavior, anchor: Option<Anchor>, offset: AnchorOffset,
		edge_margin: Size<Pixels>, stacking: Stacking,
	) -> Self {
		let overlay = OverlayProps {
			blocks_underneath: behavior.blocks_underneath,
			traps_focus: behavior.traps_focus,
			anchor_side: anchor.map(|anchor| anchor.side),
			anchor_align: anchor.map_or(wire::AnchorAlign::Start, |anchor| anchor.align),
			anchor_along: offset.along.into(),
			anchor_away: offset.away.into(),
			edge_margin_x: edge_margin.width.into(),
			edge_margin_y: edge_margin.height.into(),
			order: stacking.order,
			z_index: stacking.z_index,
		};
		let non_default = &mut self.non_default;
		if overlay.blocks_underneath {
			non_default.set(PropId::OverlayModal);
		}
		if overlay.traps_focus {
			non_default.set(PropId::OverlayTrapsFocus);
		}
		if overlay.anchor_side.is_some() {
			non_default.set(PropId::AnchorSide);
		}
		if overlay.anchor_align != wire::AnchorAlign::Start {
			non_default.set(PropId::AnchorAlign);
		}
		if overlay.anchor_along != 0. {
			non_default.set(PropId::AnchorOffsetAlong);
		}
		if overlay.anchor_away != 0. {
			non_default.set(PropId::AnchorOffsetAway);
		}
		if overlay.edge_margin_x != 0. {
			non_default.set(PropId::OverlayEdgeMarginX);
		}
		if overlay.edge_margin_y != 0. {
			non_default.set(PropId::OverlayEdgeMarginY);
		}
		if overlay.order != 0 {
			non_default.set(PropId::OverlayOrder);
		}
		if overlay.z_index != 0 {
			non_default.set(PropId::OverlayZIndex);
		}
		self.cold.get_or_insert_default().overlay = overlay;
		self
	}

	/// These props for a native view node of `native_view`.
	pub(crate) fn with_native_view(mut self, native_view: NativeViewProps) -> Self {
		let non_default = &mut self.non_default;
		if !native_view.name.is_empty() {
			non_default.set(PropId::NativeViewName);
		}
		if !native_view.arguments.is_empty() {
			non_default.set(PropId::NativeViewArguments);
		}
		if !native_view.key.is_empty() {
			non_default.set(PropId::NativeViewKey);
		}
		self.cold.get_or_insert_default().native_view = native_view;
		self
	}

	/// The key of the node's native view, which is empty for none.
	pub(crate) fn native_view_key(&self) -> &str {
		self.cold
			.as_deref()
			.map_or("", |cold| cold.native_view.key.as_str())
	}

	/// These props for a node that a developer knows as `name`.
	pub(crate) fn with_debug_name(mut self, name: SharedString) -> Self {
		if !name.is_empty() {
			self.cold_mut().debug_name = name;
			self.non_default.set(PropId::DebugName);
		}
		self
	}

	pub(crate) fn clickable(&self) -> bool {
		self.clickable
	}

	/// Whether Android presses the node's view itself, as it does one that is clickable or that it
	/// reports long presses on.
	pub(crate) fn pressed_itself(&self) -> bool {
		self.clickable || self.long_pressable != wire::LongPress::Off
	}

	/// The label of the node's long presses, if the host reports them.
	pub(crate) fn long_pressed_with(&self) -> Option<SharedString> {
		(self.long_pressable != wire::LongPress::Off).then(|| {
			self.cold
				.as_deref()
				.map_or_else(SharedString::default, |cold| {
					cold.accessibility.long_press_label.clone()
				})
		})
	}

	pub(crate) fn occludes(&self) -> bool {
		self.occludes
	}

	/// Whether the node is hidden or gone from the layout, and with it what is in it.
	pub(crate) fn hides(&self) -> bool {
		self.style.hidden || self.style.display == wire::Display::None
	}

	/// Props for a text node's content and resolved `style`.
	pub(crate) fn for_text(
		text: StyledText, presses: &TextPresses, style: &TextStyle, locate: LocateImage<'_>,
		rem_size: Pixels,
	) -> Self {
		let mut props = Self::default();
		let mask = &mut props.non_default;
		let lowered = TextProps::lower_with_mask(text, presses, style, mask, locate, rem_size);
		props.text = Some(Box::new(lowered));
		props
	}

	/// The text of these props, and what of them it is laid out by.
	pub(crate) fn laid_out_text(&self) -> LaidOutBy {
		let mut props = Vec::new();
		let mut placed_by = Vec::new();
		for &id in PropId::LAYS_OUT_TEXT {
			let prop = self.prop(id, &self.style);
			if prop == id.default_value() {
				continue;
			}
			prop.write_entry(&mut props);
			if let Prop::TextRuns(runs) = &prop {
				let placing = placing(runs);
				if placing.as_runs() != wire::TextRuns::NONE {
					Prop::TextRuns(placing.as_runs()).write_entry(&mut placed_by);
				}
			} else {
				prop.write_entry(&mut placed_by);
			}
		}
		let text = self.text.as_ref().map(|text| text.text.clone());
		LaidOutBy {
			text: text.unwrap_or_default(),
			props,
			placed_by,
		}
	}

	/// The entries of the `SetProps` that takes a node from `old` to these props, in prop id
	/// order, or `None` if no wire prop changes, as where only what decides how the node shows
	/// focus does. A prop that is back at its value in `default` is reset.
	pub(crate) fn changes_from<'a>(
		&'a self, old: &'a Self, default: &'a Self,
	) -> Option<impl Iterator<Item = PropChange<'a>>> {
		let _ = default;
		#[cfg(debug_assertions)]
		{
			self.assert_mask_covers_non_default();
			old.assert_mask_covers_non_default();
		}
		let mask = self
			.non_default
			.union(old.non_default)
			.union(self.bound)
			.union(old.bound);
		if mask.is_empty() {
			return None;
		}
		let mut changes = mask
			.iter_indices()
			.filter_map(move |idx| {
				let id = PropId::ALL[idx];
				let new_bound = self.bound.contains_index(idx);
				let old_bound = old.bound.contains_index(idx);
				match (new_bound, old_bound) {
					(true, true) => {
						let new_binding = self.binding(id);
						let old_binding = old.binding(id);
						(new_binding != old_binding).then(|| new_binding.change())
					}
					(true, false) => Some(self.binding(id).change()),
					(false, true) => {
						let new_prop = self.prop(id, &self.style);
						Some(if new_prop == id.default_value() {
							PropChange::Reset(id)
						} else {
							PropChange::Set(new_prop)
						})
					}
					(false, false) => {
						let new_prop = self.prop(id, &self.style);
						let old_prop = old.prop(id, &old.style);
						if new_prop == old_prop {
							return None;
						}
						Some(if new_prop == id.default_value() {
							PropChange::Reset(id)
						} else {
							PropChange::Set(new_prop)
						})
					}
				}
			})
			.peekable();
		changes.peek().is_some().then_some(changes)
	}

	#[cfg(debug_assertions)]
	fn assert_mask_covers_non_default(&self) {
		for (idx, &id) in PropId::ALL.iter().enumerate() {
			if !self.non_default.contains_index(idx) {
				debug_assert_eq!(
					self.prop(id, &self.style),
					id.default_value(),
					"prop {id:?} differs from default without its non_default bit set"
				);
			}
		}
	}

	fn binding(&self, id: PropId) -> &NodeBinding {
		self.cold
			.as_deref()
			.and_then(|cold| cold.bindings.iter().find(|binding| binding.prop() == id))
			.expect("every bit in `bound` has a matching binding in `cold.bindings`")
	}

	#[cfg(test)]
	fn props(&self) -> impl Iterator<Item = Prop<'_>> {
		PropId::ALL.iter().map(|&id| self.prop(id, &self.style))
	}

	/// The prop `id` of these props, with the ones of `style` in place of their own.
	#[expect(
		clippy::too_many_lines,
		reason = "the match names each prop of the wire on a line of its own"
	)]
	fn prop<'props>(&'props self, id: PropId, style: &'props StyleProps) -> Prop<'props> {
		let text = self.text.as_deref();
		let cold = self.cold.as_deref();
		match id {
			PropId::Display => Prop::Display(style.display),
			PropId::FlexDirection => Prop::FlexDirection(style.flex_direction),
			PropId::FlexGrow => Prop::FlexGrow(style.flex_grow),
			PropId::Width => Prop::Width(style.width),
			PropId::Height => Prop::Height(style.height),
			PropId::PaddingTop => Prop::PaddingTop(style.padding_top),
			PropId::PaddingRight => Prop::PaddingRight(style.padding_right),
			PropId::PaddingBottom => Prop::PaddingBottom(style.padding_bottom),
			PropId::PaddingLeft => Prop::PaddingLeft(style.padding_left),
			PropId::Background => Prop::Background(style.background),
			PropId::Text => Prop::Text(text.map_or("", |t| t.text.as_str())),
			PropId::TextColor => Prop::TextColor(text.map_or(wire::Rgba(0x0000_00ff), |t| t.color)),
			PropId::TextSize => Prop::TextSize(text.map_or(16., |t| t.size)),
			PropId::Clickable => Prop::Clickable(self.clickable),
			PropId::PointerEvents => Prop::PointerEvents(self.pointer_events),
			PropId::FlexShrink => Prop::FlexShrink(style.flex_shrink),
			PropId::ListAlignment => {
				Prop::ListAlignment(cold.map_or(wire::ListAlignment::Top, |c| c.list_alignment))
			}
			PropId::FontWeight => Prop::FontWeight(text.map_or(400., |t| t.weight)),
			PropId::FontItalic => Prop::FontItalic(text.is_some_and(|t| t.italic)),
			PropId::FontFamily => {
				Prop::FontFamily(text.map_or("sans-serif", |t| t.family.as_str()))
			}
			PropId::LineHeight => Prop::LineHeight(text.map_or(GOLDEN_RATIO, |t| t.line_height)),
			PropId::TextAlign => Prop::TextAlign(text.map_or(wire::TextAlign::Start, |t| t.align)),
			PropId::TextDirection => {
				Prop::TextDirection(text.map_or(wire::TextDirection::Content, |t| t.direction))
			}
			PropId::TextHyphens => Prop::TextHyphens(text.is_some_and(|t| t.hyphens)),
			PropId::TextLineBreak => {
				Prop::TextLineBreak(text.map_or(wire::LineBreak::Simple, |t| t.line_break))
			}
			PropId::TextWrap => Prop::TextWrap(text.is_none_or(|t| t.wrap)),
			PropId::TextEllipsis => Prop::TextEllipsis(text.is_some_and(|t| t.ellipsis)),
			PropId::EllipsisPlace => {
				Prop::EllipsisPlace(text.map_or(wire::EllipsisPlace::End, |t| t.ellipsis_place))
			}
			PropId::EllipsisText => {
				Prop::EllipsisText(text.map_or(ELLIPSIS, |t| t.ellipsis_text.as_str()))
			}
			PropId::ReportsTextLayout => {
				Prop::ReportsTextLayout(text.is_some_and(|t| t.reports_layout))
			}
			PropId::FontFeatureSettings => {
				Prop::FontFeatureSettings(text.map_or("", |t| t.font_features.as_str()))
			}
			PropId::FontVariationSettings => {
				Prop::FontVariationSettings(text.map_or("", |t| t.font_variations.as_str()))
			}
			PropId::LineClamp => Prop::LineClamp(text.and_then(|t| t.line_clamp)),
			PropId::Underline => Prop::Underline(text.and_then(|t| t.underline)),
			PropId::Strikethrough => Prop::Strikethrough(text.and_then(|t| t.strikethrough)),
			PropId::TextBackground => {
				Prop::TextBackground(text.map_or(wire::Rgba(0), |t| t.background))
			}
			PropId::TextRuns => {
				Prop::TextRuns(text.map_or(wire::TextRuns::NONE, |t| t.runs.as_runs()))
			}
			PropId::TextBrush => Prop::TextBrush(text.and_then(|t| t.brush.as_ref()?.to_wire())),
			PropId::ImageCachePolicy => {
				Prop::ImageCachePolicy(cold.map_or(wire::ImageCachePolicy::MemoryAndDisk, |c| {
					c.image.cache_policy
				}))
			}
			PropId::ImageRequest => {
				Prop::ImageRequest(cold.map_or("", |c| c.image.request.as_str()))
			}
			PropId::ImageSource => Prop::ImageSource(cold.map_or("", |c| c.image.source.uri())),
			PropId::ObjectFit => {
				Prop::ObjectFit(cold.map_or(wire::ObjectFit::Contain, |c| c.image.object_fit))
			}
			PropId::Grayscale => Prop::Grayscale(cold.is_some_and(|c| c.image.grayscale)),
			PropId::ImageSourceRect => {
				Prop::ImageSourceRect(cold.and_then(|c| c.image.source_rect))
			}
			PropId::SvgPreservesColors => {
				Prop::SvgPreservesColors(cold.is_some_and(|c| c.svg_fit.preserves_colors))
			}
			PropId::SvgObjectFit => {
				Prop::SvgObjectFit(cold.and_then(|c| c.svg_fit.object_fit.map(object_fit)))
			}
			PropId::SvgDocument => Prop::SvgDocument(match cold.map(|c| &c.svg) {
				Some(SvgContent::Document(document)) => document,
				None | Some(SvgContent::None | SvgContent::Path(_)) => "",
			}),
			PropId::SvgPath => Prop::SvgPath(match cold.map(|c| &c.svg) {
				Some(SvgContent::Path(path)) => Some(wire::SvgPath {
					min_x: path.min_x,
					min_y: path.min_y,
					width: path.width,
					height: path.height,
					data: &path.data,
				}),
				None | Some(SvgContent::None | SvgContent::Document(_)) => None,
			}),
			PropId::MarginTop => Prop::MarginTop(style.margin_top),
			PropId::MarginRight => Prop::MarginRight(style.margin_right),
			PropId::MarginBottom => Prop::MarginBottom(style.margin_bottom),
			PropId::MarginLeft => Prop::MarginLeft(style.margin_left),
			PropId::ColumnGap => Prop::ColumnGap(style.column_gap),
			PropId::RowGap => Prop::RowGap(style.row_gap),
			PropId::AlignItems => Prop::AlignItems(style.align_items),
			PropId::AlignSelf => Prop::AlignSelf(style.align_self),
			PropId::AlignContent => Prop::AlignContent(style.align_content),
			PropId::JustifyContent => Prop::JustifyContent(style.justify_content),
			PropId::FlexWrap => Prop::FlexWrap(style.flex_wrap),
			PropId::FlexBasis => Prop::FlexBasis(style.flex_basis),
			PropId::MinWidth => Prop::MinWidth(style.min_width),
			PropId::MinHeight => Prop::MinHeight(style.min_height),
			PropId::MaxWidth => Prop::MaxWidth(style.max_width),
			PropId::MaxHeight => Prop::MaxHeight(style.max_height),
			PropId::AspectRatio => Prop::AspectRatio(style.aspect_ratio),
			PropId::Position => Prop::Position(style.position),
			PropId::InsetTop => Prop::InsetTop(style.inset_top),
			PropId::InsetRight => Prop::InsetRight(style.inset_right),
			PropId::InsetBottom => Prop::InsetBottom(style.inset_bottom),
			PropId::InsetLeft => Prop::InsetLeft(style.inset_left),
			PropId::BorderTopWidth => Prop::BorderTopWidth(style.border_top_width),
			PropId::BorderRightWidth => Prop::BorderRightWidth(style.border_right_width),
			PropId::BorderBottomWidth => Prop::BorderBottomWidth(style.border_bottom_width),
			PropId::BorderLeftWidth => Prop::BorderLeftWidth(style.border_left_width),
			PropId::BorderColor => Prop::BorderColor(style.border_color),
			PropId::BorderBrush => {
				Prop::BorderBrush(style.border_brush.as_ref().and_then(|b| b.to_wire()))
			}
			PropId::Opacity => Prop::Opacity(style.opacity),
			PropId::BoxShadows => Prop::BoxShadows(style.box_shadows.as_records()),
			PropId::InsetShadows => Prop::InsetShadows(style.inset_shadows.as_records()),
			PropId::Hidden => Prop::Hidden(style.hidden),
			PropId::Focusable => Prop::Focusable(self.focusable),
			PropId::Hint => Prop::Hint(cold.map_or("", |c| c.input.hint.as_str())),
			PropId::MultiLine => Prop::MultiLine(cold.is_some_and(|c| c.input.multi_line)),
			PropId::InputType => {
				Prop::InputType(cold.map_or(wire::InputType::Text, |c| c.input.input_type))
			}
			PropId::ImeAction => {
				Prop::ImeAction(cold.map_or(wire::ImeAction::Done, |c| c.input.ime_action))
			}
			PropId::BackHandler => Prop::BackHandler(cold.and_then(|c| c.back_handler)),
			PropId::CursorColor => Prop::CursorColor(cold.and_then(|c| c.input.cursor_color)),
			PropId::SelectionColor => {
				Prop::SelectionColor(cold.and_then(|c| c.input.selection_color))
			}
			PropId::ReadOnly => Prop::ReadOnly(cold.is_some_and(|c| c.input.read_only)),
			PropId::InputDisabled => Prop::InputDisabled(cold.is_some_and(|c| c.input.disabled)),
			PropId::AvoidKeyboard => Prop::AvoidKeyboard(cold.is_some_and(|c| c.avoids_keyboard)),
			PropId::ScrollValues => {
				Prop::ScrollValues(cold.map_or(wire::ValueIds::NONE, |c| c.scroll_link.ids()))
			}
			PropId::PressValues => {
				Prop::PressValues(cold.map_or(wire::ValueIds::NONE, |c| c.presses.ids()))
			}
			PropId::Drag => Prop::Drag(cold.and_then(|c| c.drag.as_ref().map(NodeDrag::wire))),
			PropId::BackValue => {
				Prop::BackValue(cold.and_then(|c| c.back_value.ids().iter().next()))
			}
			PropId::StateDescription => Prop::StateDescription(
				cold.map_or("", |c| c.accessibility.state_description.as_str()),
			),
			PropId::SelectableGroup => {
				Prop::SelectableGroup(cold.is_some_and(|c| c.accessibility.selectable_group))
			}
			PropId::Focused => Prop::Focused(
				cold.map_or(wire::AnimatedValues::NONE, |c| c.focus_shown.as_records()),
			),
			PropId::DuplicatesParentState => {
				Prop::DuplicatesParentState(self.duplicates_parent_state())
			}
			PropId::DefaultFocusHighlight => {
				Prop::DefaultFocusHighlight(self.default_focus_highlight())
			}
			PropId::Occlude => Prop::Occlude(self.occludes),
			PropId::DragHandle => Prop::DragHandle(cold.is_some_and(|c| c.drag_handle)),
			PropId::LongPressable => Prop::LongPressable(self.long_pressable),
			PropId::DoubleTappable => Prop::DoubleTappable(self.double_tappable),
			PropId::DragAcross => Prop::DragAcross(cold.and_then(|c| {
				c.drag
					.as_ref()
					.and_then(NodeDrag::across)
					.map(NodeDrag::wire)
			})),
			PropId::TabIndex => Prop::TabIndex(self.tab_place.index()),
			PropId::TabGroup => Prop::TabGroup(self.tab_place.group),
			PropId::TabStop => Prop::TabStop(self.tab_place.stop.unwrap_or(true)),
			PropId::Pinch => Prop::Pinch(cold.and_then(|c| c.pinch.as_ref().map(NodePinch::wire))),
			PropId::Hovered => Prop::Hovered(
				cold.map_or(wire::AnimatedValues::NONE, |c| c.hover.shown.as_records()),
			),
			PropId::ReportsHover => Prop::ReportsHover(cold.is_some_and(|c| c.hover.reported)),
			PropId::GridColumns => Prop::GridColumns(style.grid_columns),
			PropId::GridRows => Prop::GridRows(style.grid_rows),
			PropId::GridColumnStart => Prop::GridColumnStart(style.grid_column.start),
			PropId::GridColumnEnd => Prop::GridColumnEnd(style.grid_column.end),
			PropId::GridRowStart => Prop::GridRowStart(style.grid_row.start),
			PropId::GridRowEnd => Prop::GridRowEnd(style.grid_row.end),
			PropId::TopLeftRadius => Prop::TopLeftRadius(style.top_left_radius),
			PropId::TopRightRadius => Prop::TopRightRadius(style.top_right_radius),
			PropId::BottomRightRadius => Prop::BottomRightRadius(style.bottom_right_radius),
			PropId::BottomLeftRadius => Prop::BottomLeftRadius(style.bottom_left_radius),
			PropId::SafeAreaPadding => {
				Prop::SafeAreaPadding(cold.map_or(wire::Sides::NONE, |c| c.safe_area_padding))
			}
			PropId::TranslateX => Prop::TranslateX(style.translate_x),
			PropId::TranslateY => Prop::TranslateY(style.translate_y),
			// An element gives these only through frame lengths.
			PropId::TranslateXRelativeTo => Prop::TranslateXRelativeTo(None),
			PropId::TranslateYRelativeTo => Prop::TranslateYRelativeTo(None),
			PropId::ScaleX => Prop::ScaleX(style.scale_x),
			PropId::ScaleY => Prop::ScaleY(style.scale_y),
			PropId::Rotation => Prop::Rotation(style.rotation),
			PropId::Transitions => Prop::Transitions(
				cold.map_or(wire::Transitions::NONE, |c| c.transitions.as_records()),
			),
			PropId::Pressed => {
				Prop::Pressed(cold.map_or(wire::AnimatedValues::NONE, |c| c.pressed.as_records()))
			}
			PropId::Exit => {
				Prop::Exit(cold.map_or(wire::AnimatedValues::NONE, |c| c.exit.as_records()))
			}
			PropId::TouchTarget => Prop::TouchTarget(cold.map_or(0., |c| c.touch_target)),
			PropId::HitSlop => Prop::HitSlop(cold.map_or(wire::HitSlop::NONE, |c| c.hit_slop)),
			PropId::RawPointer => {
				Prop::RawPointer(cold.map_or(wire::RawPointer::Off, |c| c.raw_pointer))
			}
			PropId::Elevation => Prop::Elevation(style.elevation),
			PropId::OverflowX => Prop::OverflowX(style.overflow_x),
			PropId::OverflowY => Prop::OverflowY(style.overflow_y),
			PropId::ScrollbarWidth => Prop::ScrollbarWidth(style.scrollbar_width),
			PropId::PointerIcon => Prop::PointerIcon(style.pointer_icon),
			PropId::BorderOverlay => Prop::BorderOverlay(style.border_overlay),
			PropId::BorderDashed => Prop::BorderDashed(style.border_dashed),
			PropId::AccessibilityError => Prop::AccessibilityError(
				cold.and_then(|c| c.accessibility.error.as_ref().map(SharedString::as_ref)),
			),
			PropId::AccessibilityHidden => {
				Prop::AccessibilityHidden(cold.is_some_and(|c| c.accessibility.hidden))
			}
			PropId::HintColor => Prop::HintColor(cold.and_then(|c| c.input.hint_color)),
			PropId::BorderGapEdge => Prop::BorderGapEdge(style.border_gap_edge),
			PropId::BorderGapStart => Prop::BorderGapStart(style.border_gap_start),
			PropId::BorderGapLength => Prop::BorderGapLength(style.border_gap_length),
			PropId::ReportsImageLoad => {
				Prop::ReportsImageLoad(cold.is_some_and(|c| c.image.reports_load))
			}
			PropId::AutoMirrored => Prop::AutoMirrored(style.auto_mirrored),
			PropId::BackgroundBrush => {
				Prop::BackgroundBrush(style.background_brush.as_ref().and_then(|b| b.to_wire()))
			}
			PropId::ClipShape => Prop::ClipShape(
				cold.and_then(|c| c.clip_shape.as_ref().map(wire::OutlineBuf::as_outline)),
			),
			PropId::Blur => Prop::Blur(style.blur),
			PropId::BlurTileMode => Prop::BlurTileMode(style.blur_tile_mode),
			PropId::MaskBrush => {
				Prop::MaskBrush(style.mask_brush.as_ref().and_then(|b| b.to_wire()))
			}
			PropId::Layer => Prop::Layer(style.layer),
			PropId::ColorMatrix => Prop::ColorMatrix(style.color_matrix.as_matrix()),
			PropId::BlendMode => Prop::BlendMode(style.blend_mode),
			PropId::AutofillHints => {
				Prop::AutofillHints(cold.map_or("", |c| c.input.autofill_hints.as_str()))
			}
			PropId::ClickableRanges => Prop::ClickableRanges(
				text.map_or(wire::TextRanges::NONE, |t| t.clickable.as_records()),
			),
			PropId::LongPressRanges => Prop::LongPressRanges(
				text.map_or(wire::TextRanges::NONE, |t| t.long_pressable.as_records()),
			),
			PropId::Selectable => Prop::Selectable(text.is_some_and(|t| t.selectable)),
			PropId::SelectionActions => {
				Prop::SelectionActions(text.map_or("", |t| t.selection_actions.as_str()))
			}
			PropId::TestTag => {
				Prop::TestTag(cold.map_or("", |c| c.accessibility.test_tag.as_str()))
			}
			PropId::InputMask => Prop::InputMask(cold.map_or("", |c| c.input.mask.as_str())),
			PropId::KeyboardFlags => {
				Prop::KeyboardFlags(cold.map_or(0, |c| c.input.keyboard_flags))
			}
			PropId::AndroidInputTypeFlags => {
				Prop::AndroidInputTypeFlags(cold.map_or(0, |c| c.input.android_input_type_flags))
			}
			PropId::AndroidImeFlags => {
				Prop::AndroidImeFlags(cold.map_or(0, |c| c.input.android_ime_flags))
			}
			PropId::MaxLength => Prop::MaxLength(cold.and_then(|c| c.input.max_length)),
			PropId::AllowedCharacters => {
				Prop::AllowedCharacters(cold.map_or("", |c| c.input.allowed_characters.as_str()))
			}
			PropId::ReceivedContentTypes => Prop::ReceivedContentTypes(
				cold.map_or("", |c| c.input.received_content_types.as_str()),
			),
			PropId::TextInputCustomizers => {
				Prop::TextInputCustomizers(cold.map_or("", |c| c.input.customizers.as_str()))
			}
			PropId::ReportsSelectionLayout => {
				Prop::ReportsSelectionLayout(cold.is_some_and(|c| c.reports_selection_layout))
			}
			PropId::InlineAt => Prop::InlineAt(cold.and_then(|c| c.inline_at)),
			PropId::DebugName => Prop::DebugName(cold.map_or("", |c| c.debug_name.as_str())),
			PropId::ScrollbarColor => Prop::ScrollbarColor(style.scrollbar_color),
			PropId::ClickLabel => {
				Prop::ClickLabel(cold.map_or("", |c| c.accessibility.click_label.as_str()))
			}
			PropId::LongPressLabel => {
				Prop::LongPressLabel(cold.map_or("", |c| c.accessibility.long_press_label.as_str()))
			}
			PropId::NativeViewName => {
				Prop::NativeViewName(cold.map_or("", |c| c.native_view.name.as_str()))
			}
			PropId::Ripple => Prop::Ripple(cold.and_then(|c| c.ripple)),
			PropId::RippleUnbounded => {
				Prop::RippleUnbounded(cold.is_some_and(|c| c.ripple_unbounded))
			}
			PropId::ViewDecorators => {
				Prop::ViewDecorators(cold.map_or("", |c| c.view_decorators.as_str()))
			}
			PropId::RenderEffect => {
				Prop::RenderEffect(cold.map_or("", |c| c.render_effect.as_str()))
			}
			PropId::OverlayModal => {
				Prop::OverlayModal(cold.is_some_and(|c| c.overlay.blocks_underneath))
			}
			PropId::OverlayTrapsFocus => {
				Prop::OverlayTrapsFocus(cold.is_some_and(|c| c.overlay.traps_focus))
			}
			PropId::AnchorSide => Prop::AnchorSide(cold.and_then(|c| c.overlay.anchor_side)),
			PropId::AnchorAlign => {
				Prop::AnchorAlign(cold.map_or(wire::AnchorAlign::Start, |c| c.overlay.anchor_align))
			}
			PropId::OverlayOrder => Prop::OverlayOrder(cold.map_or(0, |c| c.overlay.order)),
			PropId::OverlayZIndex => Prop::OverlayZIndex(cold.map_or(0, |c| c.overlay.z_index)),
			PropId::AnchorOffsetAlong => {
				Prop::AnchorOffsetAlong(cold.map_or(0., |c| c.overlay.anchor_along))
			}
			PropId::AnchorOffsetAway => {
				Prop::AnchorOffsetAway(cold.map_or(0., |c| c.overlay.anchor_away))
			}
			PropId::OverlayEdgeMarginX => {
				Prop::OverlayEdgeMarginX(cold.map_or(0., |c| c.overlay.edge_margin_x))
			}
			PropId::OverlayEdgeMarginY => {
				Prop::OverlayEdgeMarginY(cold.map_or(0., |c| c.overlay.edge_margin_y))
			}
			PropId::NativeViewArguments => {
				Prop::NativeViewArguments(cold.map_or("", |c| c.native_view.arguments.as_str()))
			}
			PropId::AccessibilityLabel => {
				Prop::AccessibilityLabel(cold.map_or("", |c| c.accessibility.label.as_str()))
			}
			PropId::AccessibilityRole => {
				Prop::AccessibilityRole(cold.and_then(|c| c.accessibility.role))
			}
			PropId::Checked => Prop::Checked(cold.and_then(|c| c.accessibility.checked)),
			PropId::Selected => Prop::Selected(cold.and_then(|c| c.accessibility.selected)),
			PropId::Expanded => Prop::Expanded(cold.and_then(|c| c.accessibility.expanded)),
			PropId::Disabled => Prop::Disabled(cold.is_some_and(|c| c.accessibility.disabled)),
			PropId::ValueRange => Prop::ValueRange(cold.and_then(|c| c.accessibility.range)),
			PropId::Adjustable => Prop::Adjustable(cold.is_some_and(|c| c.adjustable)),
			PropId::LiveRegion => Prop::LiveRegion(
				cold.map_or(wire::LiveRegion::Off, |c| c.accessibility.live_region),
			),
			PropId::ReportsLayout => Prop::ReportsLayout(cold.is_some_and(|c| c.reports_layout)),
			PropId::ReportsLayoutInWindow => {
				Prop::ReportsLayoutInWindow(cold.is_some_and(|c| c.reports_layout_in_window))
			}
			PropId::ReportsScrollLayout => {
				Prop::ReportsScrollLayout(cold.is_some_and(|c| c.reports_scroll_layout))
			}
			PropId::DisplayList => Prop::DisplayList(
				cold.map_or(wire::DisplayList::NONE, |c| c.display_list.as_list()),
			),
			PropId::ContentDrawing => Prop::ContentDrawing(cold.and_then(|c| {
				c.content_drawing
					.as_ref()
					.map(wire::DisplayListBuf::as_list)
			})),
			PropId::LetterSpacing => Prop::LetterSpacing(text.map_or(0., |t| t.letter_spacing)),
			PropId::PaneTitle => {
				Prop::PaneTitle(cold.map_or("", |c| c.accessibility.pane_title.as_str()))
			}
			PropId::CustomActions => {
				Prop::CustomActions(cold.map_or("", |c| c.accessibility.custom_actions.as_str()))
			}
			PropId::RoleDescription => Prop::RoleDescription(
				cold.map_or("", |c| c.accessibility.role_description.as_str()),
			),
			PropId::MergeDescendants => {
				Prop::MergeDescendants(cold.is_some_and(|c| c.accessibility.merge_descendants))
			}
			PropId::TraversalBefore => Prop::TraversalBefore(
				cold.map_or("", |c| c.accessibility.traversal_before.as_str()),
			),
			PropId::TraversalAfter => {
				Prop::TraversalAfter(cold.map_or("", |c| c.accessibility.traversal_after.as_str()))
			}
			PropId::CollectionInfo => {
				Prop::CollectionInfo(cold.and_then(|c| c.accessibility.collection))
			}
			PropId::CollectionItemInfo => {
				Prop::CollectionItemInfo(cold.and_then(|c| c.accessibility.collection_item))
			}
			PropId::Dismissable => Prop::Dismissable(cold.is_some_and(|c| c.dismissable)),
			PropId::TrackedFrame => Prop::TrackedFrame(cold.and_then(|c| c.tracked_frame)),
			PropId::FrameLengths => Prop::FrameLengths(
				cold.map_or(wire::FrameLengths::NONE, |c| c.frame_lengths.as_records()),
			),
			PropId::RowHeightEstimate => {
				Prop::RowHeightEstimate(cold.map_or(48., |c| c.list.row_height_estimate))
			}
			PropId::ListAxis => Prop::ListAxis(cold.map_or(wire::Axis::Vertical, |c| c.list.axis)),
			PropId::ListLanes => Prop::ListLanes(cold.map_or(1, |c| c.list.lanes)),
			PropId::ListLaneGap => Prop::ListLaneGap(cold.map_or(0., |c| c.list.lane_gap)),
			PropId::ListContentPaddingStart => {
				Prop::ListContentPaddingStart(cold.map_or(0., |c| c.list.content_padding_start))
			}
			PropId::ListContentPaddingEnd => {
				Prop::ListContentPaddingEnd(cold.map_or(0., |c| c.list.content_padding_end))
			}
			PropId::ListStaggered => Prop::ListStaggered(cold.is_some_and(|c| c.list.staggered)),
			PropId::ListRefreshable => {
				Prop::ListRefreshable(cold.is_some_and(|c| c.list.refreshable))
			}
			PropId::ListRefreshing => Prop::ListRefreshing(cold.is_some_and(|c| c.list.refreshing)),
			PropId::ListRefreshOffset => {
				Prop::ListRefreshOffset(cold.map_or(0., |c| c.list.refresh_offset))
			}
			PropId::ListRefreshColor => {
				Prop::ListRefreshColor(cold.and_then(|c| c.list.refresh_color))
			}
			PropId::ListRefreshContainerColor => {
				Prop::ListRefreshContainerColor(cold.and_then(|c| c.list.refresh_container_color))
			}
			PropId::ListStickyHeaders => Prop::ListStickyHeaders(
				cold.map_or(wire::RowIndices::NONE, |c| c.sticky_headers.as_records()),
			),
			PropId::ListFullSpanRows => Prop::ListFullSpanRows(
				cold.map_or(wire::RowIndices::NONE, |c| c.full_span_rows.as_records()),
			),
			PropId::NativeViewKey => {
				Prop::NativeViewKey(cold.map_or("", |c| c.native_view.key.as_str()))
			}
			PropId::ListPaged => Prop::ListPaged(cold.is_some_and(|c| c.list.paged)),
			PropId::ListAnimated => Prop::ListAnimated(cold.is_some_and(|c| c.list.animated)),
			PropId::ListReorderable => {
				Prop::ListReorderable(cold.is_some_and(|c| c.list.reorderable))
			}
			PropId::ListReorderableRows => Prop::ListReorderableRows(
				cold.map_or(wire::RowIndices::NONE, |c| c.reorderable_rows.as_records()),
			),
			PropId::ListRefreshLabel => {
				Prop::ListRefreshLabel(cold.map_or("", |c| c.refresh_label.as_str()))
			}
			PropId::ListScrollStateReported => {
				Prop::ListScrollStateReported(cold.is_some_and(|c| c.list.scroll_state_reported))
			}
			PropId::ListRefreshValues => Prop::ListRefreshValues(
				cold.map_or(wire::ValueIds::NONE, |c| c.refresh_values.ids()),
			),
			PropId::ListFollowsEnd => {
				Prop::ListFollowsEnd(cold.is_some_and(|c| c.list.follows_end))
			}
			PropId::ListRefreshIndicator => {
				Prop::ListRefreshIndicator(cold.is_none_or(|c| c.list.refresh_indicator))
			}
			PropId::ListContentPaddingAlongStart => Prop::ListContentPaddingAlongStart(
				cold.map_or(0., |c| c.list.content_padding_along_start),
			),
			PropId::ListContentPaddingAlongEnd => Prop::ListContentPaddingAlongEnd(
				cold.map_or(0., |c| c.list.content_padding_along_end),
			),
			PropId::ListItemGap => Prop::ListItemGap(cold.map_or(0., |c| c.list.item_gap)),
			PropId::ListOverscroll => Prop::ListOverscroll(cold.is_none_or(|c| c.list.overscroll)),
			PropId::ListNestedScrolling => {
				Prop::ListNestedScrolling(cold.is_none_or(|c| c.list.nested_scrolling))
			}
			PropId::ListSnap => Prop::ListSnap(cold.map_or(wire::ListSnap::None, |c| c.list.snap)),
			PropId::ScrollSnapOffsets => Prop::ScrollSnapOffsets(
				cold.map_or(wire::SnapPoints::NONE, |c| c.scroll_snap.as_records()),
			),
		}
	}
}

impl Default for NodeProps {
	/// The value each prop has on the host until it is set, and again after it is reset.
	fn default() -> Self {
		Self {
			non_default: PropMask::EMPTY,
			bound: PropMask::EMPTY,
			style: StyleProps::default(),
			clickable: false,
			long_pressable: wire::LongPress::Off,
			double_tappable: false,
			pointer_events: wire::PointerEvents::None,
			focusable: false,
			focus_target: false,
			focus_shown_inside: false,
			tab_place: TabPlace::default(),
			occludes: false,
			text: None,
			cold: None,
		}
	}
}

impl Default for StyleProps {
	fn default() -> Self {
		Self {
			display: wire::Display::Block,
			flex_direction: wire::FlexDirection::Row,
			flex_grow: 0.,
			flex_shrink: 1.,
			width: wire::Length::Auto,
			height: wire::Length::Auto,
			padding_top: wire::DefiniteLength::Dp(0.),
			padding_right: wire::DefiniteLength::Dp(0.),
			padding_bottom: wire::DefiniteLength::Dp(0.),
			padding_left: wire::DefiniteLength::Dp(0.),
			background: wire::Rgba(0),
			background_brush: None,
			margin_top: wire::Length::Dp(0.),
			margin_right: wire::Length::Dp(0.),
			margin_bottom: wire::Length::Dp(0.),
			margin_left: wire::Length::Dp(0.),
			column_gap: wire::DefiniteLength::Dp(0.),
			row_gap: wire::DefiniteLength::Dp(0.),
			align_items: None,
			align_self: None,
			align_content: None,
			justify_content: None,
			flex_wrap: wire::FlexWrap::NoWrap,
			flex_basis: wire::Length::Auto,
			min_width: wire::Length::Auto,
			min_height: wire::Length::Auto,
			max_width: wire::Length::Auto,
			max_height: wire::Length::Auto,
			aspect_ratio: None,
			grid_columns: None,
			grid_rows: None,
			grid_column: wire::GridPlacement::Auto..wire::GridPlacement::Auto,
			grid_row: wire::GridPlacement::Auto..wire::GridPlacement::Auto,
			position: wire::Position::Relative,
			inset_top: wire::Length::Auto,
			inset_right: wire::Length::Auto,
			inset_bottom: wire::Length::Auto,
			inset_left: wire::Length::Auto,
			border_top_width: 0.,
			border_right_width: 0.,
			border_bottom_width: 0.,
			border_left_width: 0.,
			border_color: wire::Rgba(0),
			border_brush: None,
			opacity: 1.,
			box_shadows: wire::BoxShadowsBuf::default(),
			inset_shadows: wire::BoxShadowsBuf::default(),
			hidden: false,
			top_left_radius: 0.,
			top_right_radius: 0.,
			bottom_right_radius: 0.,
			bottom_left_radius: 0.,
			translate_x: wire::DefiniteLength::Dp(0.),
			translate_y: wire::DefiniteLength::Dp(0.),
			scale_x: 1.,
			scale_y: 1.,
			rotation: 0.,
			elevation: 0.,
			blur: 0.,
			blur_tile_mode: wire::TileMode::Decal,
			mask_brush: None,
			layer: false,
			color_matrix: wire::ColorMatrixBuf::default(),
			blend_mode: wire::BlendMode::SourceOver,
			scrollbar_color: None,
			overflow_x: wire::Overflow::Visible,
			overflow_y: wire::Overflow::Visible,
			scrollbar_width: 0.,
			pointer_icon: None,
			border_overlay: false,
			border_dashed: false,
			border_gap_edge: wire::Edge::Top,
			border_gap_start: 0.,
			border_gap_length: 0.,
			auto_mirrored: false,
		}
	}
}

impl StyleProps {
	/// Lowers only the populated fields of `r` directly into `StyleProps` and records their bits
	/// in `mask`, skipping `Style::default()` materialization.
	#[expect(
		clippy::too_many_lines,
		reason = "lowers each optional field of StyleRefinement directly into its wire prop"
	)]
	fn lower_refinement(
		r: &StyleRefinement, mask: &mut PropMask, locate: LocateImage<'_>, rem_size: Pixels,
	) -> Self {
		let length = |of| length(of, rem_size);
		let definite_length = |of| definite_length(of, rem_size);
		let dp = |of| dp(of, rem_size);
		let mut s = Self::default();
		if let Some(display) = r.display {
			s.display = match display {
				Display::Block => wire::Display::Block,
				Display::Flex => wire::Display::Flex,
				Display::Grid => wire::Display::Grid,
				Display::None => wire::Display::None,
			};
			mask.set(PropId::Display);
		}
		if let Some(dir) = r.flex_direction {
			s.flex_direction = match dir {
				FlexDirection::Row => wire::FlexDirection::Row,
				FlexDirection::Column => wire::FlexDirection::Column,
				FlexDirection::RowReverse => wire::FlexDirection::RowReverse,
				FlexDirection::ColumnReverse => wire::FlexDirection::ColumnReverse,
			};
			mask.set(PropId::FlexDirection);
		}
		if let Some(grow) = r.flex_grow {
			s.flex_grow = grow;
			mask.set(PropId::FlexGrow);
		}
		if let Some(shrink) = r.flex_shrink {
			s.flex_shrink = shrink;
			mask.set(PropId::FlexShrink);
		}
		if let Some(w) = r.size.width {
			s.width = length(w);
			mask.set(PropId::Width);
		}
		if let Some(h) = r.size.height {
			s.height = length(h);
			mask.set(PropId::Height);
		}
		if let Some(top) = r.padding.top {
			s.padding_top = definite_length(top);
			mask.set(PropId::PaddingTop);
		}
		if let Some(right) = r.padding.right {
			s.padding_right = definite_length(right);
			mask.set(PropId::PaddingRight);
		}
		if let Some(bottom) = r.padding.bottom {
			s.padding_bottom = definite_length(bottom);
			mask.set(PropId::PaddingBottom);
		}
		if let Some(left) = r.padding.left {
			s.padding_left = definite_length(left);
			mask.set(PropId::PaddingLeft);
		}
		if let Some(fill) = &r.background {
			(s.background, s.background_brush) = background(fill, locate);
			mask.set(PropId::Background);
			if s.background_brush.is_some() {
				mask.set(PropId::BackgroundBrush);
			}
		}
		if let Some(top) = r.margin.top {
			s.margin_top = length(top);
			mask.set(PropId::MarginTop);
		}
		if let Some(right) = r.margin.right {
			s.margin_right = length(right);
			mask.set(PropId::MarginRight);
		}
		if let Some(bottom) = r.margin.bottom {
			s.margin_bottom = length(bottom);
			mask.set(PropId::MarginBottom);
		}
		if let Some(left) = r.margin.left {
			s.margin_left = length(left);
			mask.set(PropId::MarginLeft);
		}
		if let Some(w) = r.gap.width {
			s.column_gap = definite_length(w);
			mask.set(PropId::ColumnGap);
		}
		if let Some(h) = r.gap.height {
			s.row_gap = definite_length(h);
			mask.set(PropId::RowGap);
		}
		if let Some(align) = r.align_items {
			s.align_items = Some(align_items(align));
			mask.set(PropId::AlignItems);
		}
		if let Some(align) = r.align_self {
			s.align_self = Some(align_items(align));
			mask.set(PropId::AlignSelf);
		}
		if let Some(align) = r.align_content {
			s.align_content = Some(align_content(align));
			mask.set(PropId::AlignContent);
		}
		if let Some(align) = r.justify_content {
			s.justify_content = Some(align_content(align));
			mask.set(PropId::JustifyContent);
		}
		if let Some(wrap) = r.flex_wrap {
			s.flex_wrap = match wrap {
				FlexWrap::NoWrap => wire::FlexWrap::NoWrap,
				FlexWrap::Wrap => wire::FlexWrap::Wrap,
				FlexWrap::WrapReverse => wire::FlexWrap::WrapReverse,
			};
			mask.set(PropId::FlexWrap);
		}
		if let Some(basis) = r.flex_basis {
			s.flex_basis = length(basis);
			mask.set(PropId::FlexBasis);
		}
		if let Some(w) = r.min_size.width {
			s.min_width = length(w);
			mask.set(PropId::MinWidth);
		}
		if let Some(h) = r.min_size.height {
			s.min_height = length(h);
			mask.set(PropId::MinHeight);
		}
		if let Some(w) = r.max_size.width {
			s.max_width = length(w);
			mask.set(PropId::MaxWidth);
		}
		if let Some(h) = r.max_size.height {
			s.max_height = length(h);
			mask.set(PropId::MaxHeight);
		}
		if let Some(ratio) = r.aspect_ratio {
			s.aspect_ratio = Some(ratio);
			mask.set(PropId::AspectRatio);
		}
		if let Some(template) = r.grid_cols {
			s.grid_columns = Some(template.repeat);
			mask.set(PropId::GridColumns);
		}
		if let Some(template) = r.grid_rows {
			s.grid_rows = Some(template.repeat);
			mask.set(PropId::GridRows);
		}
		if let Some(loc) = &r.grid_location {
			s.grid_column = grid_line(Some(&loc.column));
			s.grid_row = grid_line(Some(&loc.row));
			mask.set(PropId::GridColumnStart);
			mask.set(PropId::GridColumnEnd);
			mask.set(PropId::GridRowStart);
			mask.set(PropId::GridRowEnd);
		}
		if let Some(pos) = r.position {
			s.position = match pos {
				Position::Relative => wire::Position::Relative,
				Position::Absolute => wire::Position::Absolute,
			};
			mask.set(PropId::Position);
		}
		if let Some(top) = r.inset.top {
			s.inset_top = length(top);
			mask.set(PropId::InsetTop);
		}
		if let Some(right) = r.inset.right {
			s.inset_right = length(right);
			mask.set(PropId::InsetRight);
		}
		if let Some(bottom) = r.inset.bottom {
			s.inset_bottom = length(bottom);
			mask.set(PropId::InsetBottom);
		}
		if let Some(left) = r.inset.left {
			s.inset_left = length(left);
			mask.set(PropId::InsetLeft);
		}
		if let Some(top) = r.border_widths.top {
			s.border_top_width = dp(top);
			mask.set(PropId::BorderTopWidth);
		}
		if let Some(right) = r.border_widths.right {
			s.border_right_width = dp(right);
			mask.set(PropId::BorderRightWidth);
		}
		if let Some(bottom) = r.border_widths.bottom {
			s.border_bottom_width = dp(bottom);
			mask.set(PropId::BorderBottomWidth);
		}
		if let Some(left) = r.border_widths.left {
			s.border_left_width = dp(left);
			mask.set(PropId::BorderLeftWidth);
		}
		if let Some(color) = r.border_color {
			s.border_color = rgba(color);
			mask.set(PropId::BorderColor);
		}
		if let Some(brush) = r
			.border_brush
			.as_ref()
			.and_then(|b| ShownBrush::new(b, locate))
		{
			s.border_brush = Some(Box::new(brush));
			mask.set(PropId::BorderBrush);
		}
		if let Some(value) = r.opacity {
			s.opacity = opacity(value);
			mask.set(PropId::Opacity);
		}
		if let Some(shadows) = &r.box_shadow
			&& !shadows.is_empty()
		{
			s.box_shadows = box_shadows(shadows, /* inset= */ false);
			s.inset_shadows = box_shadows(shadows, /* inset= */ true);
			mask.set(PropId::BoxShadows);
			mask.set(PropId::InsetShadows);
		}
		if let Some(vis) = r.visibility {
			s.hidden = vis == Visibility::Hidden;
			mask.set(PropId::Hidden);
		}
		if let Some(tl) = r.corner_radii.top_left {
			s.top_left_radius = dp(tl);
			mask.set(PropId::TopLeftRadius);
		}
		if let Some(tr) = r.corner_radii.top_right {
			s.top_right_radius = dp(tr);
			mask.set(PropId::TopRightRadius);
		}
		if let Some(br) = r.corner_radii.bottom_right {
			s.bottom_right_radius = dp(br);
			mask.set(PropId::BottomRightRadius);
		}
		if let Some(bl) = r.corner_radii.bottom_left {
			s.bottom_left_radius = dp(bl);
			mask.set(PropId::BottomLeftRadius);
		}
		if let Some(x) = r.translate.x {
			s.translate_x = definite_length(x);
			mask.set(PropId::TranslateX);
		}
		if let Some(y) = r.translate.y {
			s.translate_y = definite_length(y);
			mask.set(PropId::TranslateY);
		}
		if let Some(w) = r.scale.width {
			s.scale_x = finite_scale(w);
			mask.set(PropId::ScaleX);
		}
		if let Some(h) = r.scale.height {
			s.scale_y = finite_scale(h);
			mask.set(PropId::ScaleY);
		}
		if let Some(rot) = r.rotate {
			s.rotation = rot;
			mask.set(PropId::Rotation);
		}
		if let Some(elev) = r.elevation {
			s.elevation = elev.into();
			mask.set(PropId::Elevation);
		}
		if let Some(b) = r.blur {
			s.blur = b.into();
			mask.set(PropId::Blur);
		}
		if let Some(mode) = r.blur_tile_mode {
			s.blur_tile_mode = tile_mode(mode);
			mask.set(PropId::BlurTileMode);
		}
		if let Some(brush) = r
			.mask_brush
			.as_ref()
			.and_then(|b| ShownBrush::new(b, locate))
		{
			s.mask_brush = Some(Box::new(brush));
			mask.set(PropId::MaskBrush);
		}
		if let Some(layer) = r.layer {
			s.layer = layer;
			mask.set(PropId::Layer);
		}
		if let Some(filter) = r.color_filter {
			s.color_matrix = filter.to_wire();
			mask.set(PropId::ColorMatrix);
		}
		if let Some(mode) = r.blend_mode {
			s.blend_mode = mode.to_wire();
			mask.set(PropId::BlendMode);
		}
		if let Some(color) = r.scrollbar_color {
			s.scrollbar_color = Some(rgba(color));
			mask.set(PropId::ScrollbarColor);
		}
		if let Some(x) = r.overflow.x {
			s.overflow_x = overflow(x);
			mask.set(PropId::OverflowX);
		}
		if let Some(y) = r.overflow.y {
			s.overflow_y = overflow(y);
			mask.set(PropId::OverflowY);
		}
		if let Some(width) = r.scrollbar_width {
			s.scrollbar_width = dp(width);
			mask.set(PropId::ScrollbarWidth);
		}
		if let Some(cursor) = r.mouse_cursor {
			s.pointer_icon = Some(cursor.to_wire());
			mask.set(PropId::PointerIcon);
		}
		if let Some(style) = r.border_style {
			s.border_dashed = style == BorderStyle::Dashed;
			mask.set(PropId::BorderDashed);
		}
		if let Some(overlay) = r.border_overlay {
			s.border_overlay = overlay;
			mask.set(PropId::BorderOverlay);
		}
		if let Some(e) = r.border_gap_edge {
			s.border_gap_edge = edge(e);
			mask.set(PropId::BorderGapEdge);
		}
		if let Some(start) = r.border_gap_start {
			s.border_gap_start = dp(start);
			mask.set(PropId::BorderGapStart);
		}
		if let Some(len) = r.border_gap_length {
			s.border_gap_length = dp(len);
			mask.set(PropId::BorderGapLength);
		}
		if let Some(mirrored) = r.auto_mirrored {
			s.auto_mirrored = mirrored;
			mask.set(PropId::AutoMirrored);
		}
		s
	}

	#[expect(
		clippy::too_many_lines,
		reason = "lowers each field of Style and sets its PropMask bit when non-default"
	)]
	fn lower_with_mask(
		style: &Style, mask: &mut PropMask, locate: LocateImage<'_>, rem_size: Pixels,
	) -> Self {
		let s = Self::lower(style, locate, rem_size);
		if s.display != wire::Display::Block {
			mask.set(PropId::Display);
		}
		if s.flex_direction != wire::FlexDirection::Row {
			mask.set(PropId::FlexDirection);
		}
		if s.flex_grow != 0. {
			mask.set(PropId::FlexGrow);
		}
		if !is_default_f32(s.flex_shrink, 1.) {
			mask.set(PropId::FlexShrink);
		}
		if s.width != wire::Length::Auto {
			mask.set(PropId::Width);
		}
		if s.height != wire::Length::Auto {
			mask.set(PropId::Height);
		}
		if s.padding_top != wire::DefiniteLength::Dp(0.) {
			mask.set(PropId::PaddingTop);
		}
		if s.padding_right != wire::DefiniteLength::Dp(0.) {
			mask.set(PropId::PaddingRight);
		}
		if s.padding_bottom != wire::DefiniteLength::Dp(0.) {
			mask.set(PropId::PaddingBottom);
		}
		if s.padding_left != wire::DefiniteLength::Dp(0.) {
			mask.set(PropId::PaddingLeft);
		}
		if s.background != wire::Rgba(0) {
			mask.set(PropId::Background);
		}
		if s.background_brush.is_some() {
			mask.set(PropId::BackgroundBrush);
		}
		if s.margin_top != wire::Length::Dp(0.) {
			mask.set(PropId::MarginTop);
		}
		if s.margin_right != wire::Length::Dp(0.) {
			mask.set(PropId::MarginRight);
		}
		if s.margin_bottom != wire::Length::Dp(0.) {
			mask.set(PropId::MarginBottom);
		}
		if s.margin_left != wire::Length::Dp(0.) {
			mask.set(PropId::MarginLeft);
		}
		if s.column_gap != wire::DefiniteLength::Dp(0.) {
			mask.set(PropId::ColumnGap);
		}
		if s.row_gap != wire::DefiniteLength::Dp(0.) {
			mask.set(PropId::RowGap);
		}
		if s.align_items.is_some() {
			mask.set(PropId::AlignItems);
		}
		if s.align_self.is_some() {
			mask.set(PropId::AlignSelf);
		}
		if s.align_content.is_some() {
			mask.set(PropId::AlignContent);
		}
		if s.justify_content.is_some() {
			mask.set(PropId::JustifyContent);
		}
		if s.flex_wrap != wire::FlexWrap::NoWrap {
			mask.set(PropId::FlexWrap);
		}
		if s.flex_basis != wire::Length::Auto {
			mask.set(PropId::FlexBasis);
		}
		if s.min_width != wire::Length::Auto {
			mask.set(PropId::MinWidth);
		}
		if s.min_height != wire::Length::Auto {
			mask.set(PropId::MinHeight);
		}
		if s.max_width != wire::Length::Auto {
			mask.set(PropId::MaxWidth);
		}
		if s.max_height != wire::Length::Auto {
			mask.set(PropId::MaxHeight);
		}
		if s.aspect_ratio.is_some() {
			mask.set(PropId::AspectRatio);
		}
		if s.grid_columns.is_some() {
			mask.set(PropId::GridColumns);
		}
		if s.grid_rows.is_some() {
			mask.set(PropId::GridRows);
		}
		if s.grid_column.start != wire::GridPlacement::Auto {
			mask.set(PropId::GridColumnStart);
		}
		if s.grid_column.end != wire::GridPlacement::Auto {
			mask.set(PropId::GridColumnEnd);
		}
		if s.grid_row.start != wire::GridPlacement::Auto {
			mask.set(PropId::GridRowStart);
		}
		if s.grid_row.end != wire::GridPlacement::Auto {
			mask.set(PropId::GridRowEnd);
		}
		if s.position != wire::Position::Relative {
			mask.set(PropId::Position);
		}
		if s.inset_top != wire::Length::Auto {
			mask.set(PropId::InsetTop);
		}
		if s.inset_right != wire::Length::Auto {
			mask.set(PropId::InsetRight);
		}
		if s.inset_bottom != wire::Length::Auto {
			mask.set(PropId::InsetBottom);
		}
		if s.inset_left != wire::Length::Auto {
			mask.set(PropId::InsetLeft);
		}
		if s.border_top_width != 0. {
			mask.set(PropId::BorderTopWidth);
		}
		if s.border_right_width != 0. {
			mask.set(PropId::BorderRightWidth);
		}
		if s.border_bottom_width != 0. {
			mask.set(PropId::BorderBottomWidth);
		}
		if s.border_left_width != 0. {
			mask.set(PropId::BorderLeftWidth);
		}
		if s.border_color != wire::Rgba(0) {
			mask.set(PropId::BorderColor);
		}
		if s.border_brush.is_some() {
			mask.set(PropId::BorderBrush);
		}
		if !is_default_f32(s.opacity, 1.) {
			mask.set(PropId::Opacity);
		}
		if s.box_shadows.as_records() != wire::BoxShadows::NONE {
			mask.set(PropId::BoxShadows);
		}
		if s.inset_shadows.as_records() != wire::BoxShadows::NONE {
			mask.set(PropId::InsetShadows);
		}
		if s.hidden {
			mask.set(PropId::Hidden);
		}
		if s.top_left_radius != 0. {
			mask.set(PropId::TopLeftRadius);
		}
		if s.top_right_radius != 0. {
			mask.set(PropId::TopRightRadius);
		}
		if s.bottom_right_radius != 0. {
			mask.set(PropId::BottomRightRadius);
		}
		if s.bottom_left_radius != 0. {
			mask.set(PropId::BottomLeftRadius);
		}
		if s.translate_x != wire::DefiniteLength::Dp(0.) {
			mask.set(PropId::TranslateX);
		}
		if s.translate_y != wire::DefiniteLength::Dp(0.) {
			mask.set(PropId::TranslateY);
		}
		if !is_default_f32(s.scale_x, 1.) {
			mask.set(PropId::ScaleX);
		}
		if !is_default_f32(s.scale_y, 1.) {
			mask.set(PropId::ScaleY);
		}
		if s.rotation != 0. {
			mask.set(PropId::Rotation);
		}
		if s.elevation != 0. {
			mask.set(PropId::Elevation);
		}
		if s.blur != 0. {
			mask.set(PropId::Blur);
		}
		if s.blur_tile_mode != wire::TileMode::Decal {
			mask.set(PropId::BlurTileMode);
		}
		if s.mask_brush.is_some() {
			mask.set(PropId::MaskBrush);
		}
		if s.layer {
			mask.set(PropId::Layer);
		}
		if s.color_matrix != wire::ColorMatrixBuf::default() {
			mask.set(PropId::ColorMatrix);
		}
		if s.blend_mode != wire::BlendMode::SourceOver {
			mask.set(PropId::BlendMode);
		}
		if s.scrollbar_color.is_some() {
			mask.set(PropId::ScrollbarColor);
		}
		if s.overflow_x != wire::Overflow::Visible {
			mask.set(PropId::OverflowX);
		}
		if s.overflow_y != wire::Overflow::Visible {
			mask.set(PropId::OverflowY);
		}
		if s.scrollbar_width != 0. {
			mask.set(PropId::ScrollbarWidth);
		}
		if s.pointer_icon.is_some() {
			mask.set(PropId::PointerIcon);
		}
		if s.border_dashed {
			mask.set(PropId::BorderDashed);
		}
		if s.border_overlay {
			mask.set(PropId::BorderOverlay);
		}
		if s.border_gap_edge != wire::Edge::Top {
			mask.set(PropId::BorderGapEdge);
		}
		if s.border_gap_start != 0. {
			mask.set(PropId::BorderGapStart);
		}
		if s.border_gap_length != 0. {
			mask.set(PropId::BorderGapLength);
		}
		if s.auto_mirrored {
			mask.set(PropId::AutoMirrored);
		}
		s
	}

	#[expect(
		clippy::too_many_lines,
		reason = "lowers each field of Style into its wire prop"
	)]
	fn lower(style: &Style, locate: LocateImage<'_>, rem_size: Pixels) -> Self {
		let length = |of| length(of, rem_size);
		let definite_length = |of| definite_length(of, rem_size);
		let dp = |of| dp(of, rem_size);
		let (background, background_brush) = style.background.as_ref().map_or_else(
			|| (rgba(transparent_black()), None),
			|fill| background(fill, locate),
		);
		let shown = |brush: &Brush| ShownBrush::new(brush, locate).map(Box::new);
		Self {
			display: match style.display {
				Display::Block => wire::Display::Block,
				Display::Flex => wire::Display::Flex,
				Display::Grid => wire::Display::Grid,
				Display::None => wire::Display::None,
			},
			flex_direction: match style.flex_direction {
				FlexDirection::Row => wire::FlexDirection::Row,
				FlexDirection::Column => wire::FlexDirection::Column,
				FlexDirection::RowReverse => wire::FlexDirection::RowReverse,
				FlexDirection::ColumnReverse => wire::FlexDirection::ColumnReverse,
			},
			flex_grow: style.flex_grow,
			flex_shrink: style.flex_shrink,
			width: length(style.size.width),
			height: length(style.size.height),
			padding_top: definite_length(style.padding.top),
			padding_right: definite_length(style.padding.right),
			padding_bottom: definite_length(style.padding.bottom),
			padding_left: definite_length(style.padding.left),
			background,
			background_brush,
			margin_top: length(style.margin.top),
			margin_right: length(style.margin.right),
			margin_bottom: length(style.margin.bottom),
			margin_left: length(style.margin.left),
			column_gap: definite_length(style.gap.width),
			row_gap: definite_length(style.gap.height),
			align_items: style.align_items.map(align_items),
			align_self: style.align_self.map(align_items),
			align_content: style.align_content.map(align_content),
			justify_content: style.justify_content.map(align_content),
			flex_wrap: match style.flex_wrap {
				FlexWrap::NoWrap => wire::FlexWrap::NoWrap,
				FlexWrap::Wrap => wire::FlexWrap::Wrap,
				FlexWrap::WrapReverse => wire::FlexWrap::WrapReverse,
			},
			flex_basis: length(style.flex_basis),
			min_width: length(style.min_size.width),
			min_height: length(style.min_size.height),
			max_width: length(style.max_size.width),
			max_height: length(style.max_size.height),
			aspect_ratio: style.aspect_ratio,
			grid_columns: style.grid_cols.map(|template| template.repeat),
			grid_rows: style.grid_rows.map(|template| template.repeat),
			grid_column: grid_line(style.grid_location.as_ref().map(|at| &at.column)),
			grid_row: grid_line(style.grid_location.as_ref().map(|at| &at.row)),
			position: match style.position {
				Position::Relative => wire::Position::Relative,
				Position::Absolute => wire::Position::Absolute,
			},
			inset_top: length(style.inset.top),
			inset_right: length(style.inset.right),
			inset_bottom: length(style.inset.bottom),
			inset_left: length(style.inset.left),
			border_top_width: dp(style.border_widths.top),
			border_right_width: dp(style.border_widths.right),
			border_bottom_width: dp(style.border_widths.bottom),
			border_left_width: dp(style.border_widths.left),
			border_color: rgba(style.border_color.unwrap_or_else(transparent_black)),
			border_brush: style.border_brush.as_ref().and_then(shown),
			opacity: style.opacity.map_or(1., opacity),
			box_shadows: box_shadows(&style.box_shadow, /* inset= */ false),
			inset_shadows: box_shadows(&style.box_shadow, /* inset= */ true),
			hidden: style.visibility == Visibility::Hidden,
			top_left_radius: dp(style.corner_radii.top_left),
			top_right_radius: dp(style.corner_radii.top_right),
			bottom_right_radius: dp(style.corner_radii.bottom_right),
			bottom_left_radius: dp(style.corner_radii.bottom_left),
			translate_x: definite_length(style.translate.x),
			translate_y: definite_length(style.translate.y),
			scale_x: finite_scale(style.scale.width),
			scale_y: finite_scale(style.scale.height),
			rotation: style.rotate,
			elevation: style.elevation.into(),
			blur: style.blur.into(),
			blur_tile_mode: tile_mode(style.blur_tile_mode),
			mask_brush: style.mask_brush.as_ref().and_then(shown),
			layer: style.layer,
			color_matrix: style.color_filter.map_or_default(ColorFilter::to_wire),
			blend_mode: style.blend_mode.to_wire(),
			scrollbar_color: style.scrollbar_color.map(rgba),
			overflow_x: overflow(style.overflow.x),
			overflow_y: overflow(style.overflow.y),
			scrollbar_width: dp(style.scrollbar_width),
			pointer_icon: style.mouse_cursor.map(CursorStyle::to_wire),
			border_overlay: style.border_overlay,
			border_dashed: style.border_style == BorderStyle::Dashed,
			border_gap_edge: edge(style.border_gap_edge),
			border_gap_start: dp(style.border_gap_start),
			border_gap_length: dp(style.border_gap_length),
			auto_mirrored: style.auto_mirrored,
		}
	}
}

impl TextProps {
	fn lower_with_mask(
		text: StyledText, presses: &TextPresses, style: &TextStyle, mask: &mut PropMask,
		locate: LocateImage<'_>, rem_size: Pixels,
	) -> Self {
		let selectable = text.selectable;
		let selection_actions = text
			.selection()
			.map_or_else(String::new, SelectionConfig::labels);
		let reports_layout = text.layout_reports_to().is_some();
		let (text, runs, images) = text.into_runs(style);
		let clickable = ranges_to_utf16(&text, presses.clickable());
		let long_pressable = ranges_to_utf16(&text, presses.long_pressable());
		let size = dp(style.font_size, rem_size);
		let (color, brush) = letters(style.color, style.brush.as_ref());
		let brush = brush.and_then(|brush| ShownBrush::new(brush, locate));
		let runs = runs.or_else(|| (!images.is_empty()).then(|| vec![style.to_run(text.len())]));
		let mut props = Self {
			text,
			color: rgba(color),
			size,
			weight: style.font_weight.0,
			italic: style.font_style != FontStyle::Normal,
			family: style.font_family.clone(),
			line_height: times_size(style.line_height, size, rem_size),
			letter_spacing: times_size(style.letter_spacing, size, rem_size),
			align: match style.text_align {
				TextAlign::Left => wire::TextAlign::Start,
				TextAlign::Center => wire::TextAlign::Center,
				TextAlign::Right => wire::TextAlign::End,
				TextAlign::Justify => wire::TextAlign::Justify,
			},
			direction: match style.text_direction {
				TextDirection::Content => wire::TextDirection::Content,
				TextDirection::LeftToRight => wire::TextDirection::LeftToRight,
				TextDirection::RightToLeft => wire::TextDirection::RightToLeft,
				TextDirection::Layout => wire::TextDirection::Layout,
			},
			hyphens: style.hyphens == Hyphens::Auto,
			line_break: match style.line_break {
				LineBreak::Simple => wire::LineBreak::Simple,
				LineBreak::HighQuality => wire::LineBreak::HighQuality,
				LineBreak::Balanced => wire::LineBreak::Balanced,
			},
			wrap: style.white_space == WhiteSpace::Normal,
			ellipsis: style.text_overflow.is_some(),
			ellipsis_place: match style.text_overflow {
				Some(TextOverflow::TruncateStart(_)) => wire::EllipsisPlace::Start,
				Some(TextOverflow::TruncateMiddle(_)) => wire::EllipsisPlace::Middle,
				Some(TextOverflow::Truncate(_)) | None => wire::EllipsisPlace::End,
			},
			ellipsis_text: match &style.text_overflow {
				Some(
					TextOverflow::Truncate(ellipsis)
					| TextOverflow::TruncateStart(ellipsis)
					| TextOverflow::TruncateMiddle(ellipsis),
				) => ellipsis.clone(),
				None => SharedString::new_static(ELLIPSIS),
			},
			line_clamp: style.line_clamp.map(host_lines),
			underline: underline(style.underline.as_ref()),
			strikethrough: strikethrough(style.strikethrough.as_ref()),
			background: text_background(style.background_color),
			font_features: css_settings(style.font_features.tag_value_list()),
			font_variations: css_settings(style.font_variations.axes()),
			runs: wire::TextRunsBuf::default(),
			clickable,
			long_pressable,
			selectable,
			selection_actions,
			reports_layout,
			images: images
				.iter()
				.flat_map(|(_, image)| image.sources())
				.map(locate)
				.collect(),
			brush_images: runs
				.iter()
				.flatten()
				.filter_map(|run| run.brush.as_ref()?.image_source())
				.map(locate)
				.collect(),
			brush,
		};
		if let Some(runs) = runs {
			props.underline = None;
			props.strikethrough = None;
			props.runs = props.lower_runs(&runs, &images, rem_size);
		}
		props.mark_non_default(mask);
		props
	}

	fn mark_non_default(&self, mask: &mut PropMask) {
		if !self.text.is_empty() {
			mask.set(PropId::Text);
		}
		if self.color != wire::Rgba(0x0000_00ff) {
			mask.set(PropId::TextColor);
		}
		if !is_default_f32(self.size, 16.) {
			mask.set(PropId::TextSize);
		}
		if !is_default_f32(self.weight, 400.) {
			mask.set(PropId::FontWeight);
		}
		if self.italic {
			mask.set(PropId::FontItalic);
		}
		if self.family.as_str() != "sans-serif" {
			mask.set(PropId::FontFamily);
		}
		if !is_default_f32(self.line_height, GOLDEN_RATIO) {
			mask.set(PropId::LineHeight);
		}
		if self.letter_spacing != 0. {
			mask.set(PropId::LetterSpacing);
		}
		if self.align != wire::TextAlign::Start {
			mask.set(PropId::TextAlign);
		}
		if self.direction != wire::TextDirection::Content {
			mask.set(PropId::TextDirection);
		}
		if self.hyphens {
			mask.set(PropId::TextHyphens);
		}
		if self.line_break != wire::LineBreak::Simple {
			mask.set(PropId::TextLineBreak);
		}
		if !self.wrap {
			mask.set(PropId::TextWrap);
		}
		if self.ellipsis {
			mask.set(PropId::TextEllipsis);
		}
		if self.ellipsis_place != wire::EllipsisPlace::End {
			mask.set(PropId::EllipsisPlace);
		}
		if self.ellipsis_text != ELLIPSIS {
			mask.set(PropId::EllipsisText);
		}
		if !self.font_features.is_empty() {
			mask.set(PropId::FontFeatureSettings);
		}
		if !self.font_variations.is_empty() {
			mask.set(PropId::FontVariationSettings);
		}
		if self.line_clamp.is_some() {
			mask.set(PropId::LineClamp);
		}
		if self.underline.is_some() {
			mask.set(PropId::Underline);
		}
		if self.strikethrough.is_some() {
			mask.set(PropId::Strikethrough);
		}
		if self.background != wire::Rgba(0) {
			mask.set(PropId::TextBackground);
		}
		if self.runs.as_runs() != wire::TextRuns::NONE {
			mask.set(PropId::TextRuns);
		}
		if self.brush.is_some() {
			mask.set(PropId::TextBrush);
		}
		if self.clickable.as_records() != wire::TextRanges::NONE {
			mask.set(PropId::ClickableRanges);
		}
		if self.long_pressable.as_records() != wire::TextRanges::NONE {
			mask.set(PropId::LongPressRanges);
		}
		if self.selectable {
			mask.set(PropId::Selectable);
		}
		if self.reports_layout {
			mask.set(PropId::ReportsTextLayout);
		}
		if !self.selection_actions.is_empty() {
			mask.set(PropId::SelectionActions);
		}
	}

	/// The parts of `runs`, which are as long as the text together, that are not in the text's
	/// own style, each with what it has of another, and `images` in the place of the parts of the
	/// text they take, each at its location in the props. A part of a run that an image takes is not
	/// sent. A run's brush image is at its location in the props, and a solid brush is sent as the
	/// run's color, which in a text with a brush is a solid brush too.
	fn lower_runs(
		&self, runs: &[TextRun], images: &[(Range<usize>, InlineImage)], rem_size: Pixels,
	) -> wire::TextRunsBuf {
		let mut lowered = wire::TextRunsBuf::default();
		// A host counts a text in UTF-16 code units. The offsets are asked for in order.
		let mut counted = (0, 0);
		let mut units = |byte: usize| {
			let (from, units) = &mut counted;
			let counting = self.text.get(*from..byte).expect(
				"a `StyledText` checks its runs, its highlights and its inline images against its text",
			);
			*units += u32::try_from(counting.encode_utf16().count())
				.expect("a text on the wire is shorter than 4 GiB");
			*from = byte;
			*units
		};
		let mut images = images.iter().peekable();
		let mut sources = self
			.images
			.iter()
			.map(|location| -> &str { location.uri() });
		let mut brush_images = self.brush_images.iter();
		let mut start = 0;
		for run in runs {
			let end = start + run.len;
			let source = match run.brush.as_ref().and_then(Brush::image_source) {
				Some(_) => brush_images
					.next()
					.expect("the props keep the location of each brush's image")
					.uri(),
				None => "",
			};
			let (color, brush) = self.lower_letters(run, source);
			let shadows = wire_shadows(&run.shadows);
			let features = css_settings(run.font.features.tag_value_list());
			let size = run.font_size.map_or(self.size, |size| dp(size, rem_size));
			// A run of another size keeps the spacing of its text in pixels, as CSS inherits it.
			let text_size = other_than(&self.size, size);
			let letter_spacing = match (run.letter_spacing, text_size) {
				(Some(spacing), _) => times_size(spacing, size, rem_size),
				(None, Some(size)) => {
					times_size(px(self.letter_spacing * self.size).into(), size, rem_size)
				}
				(None, None) => self.letter_spacing,
			};
			let unstyled = wire::TextRun::new(0, 0);
			let style = wire::TextRun {
				text_color: other_than(&self.color, rgba(color)),
				text_background: other_than(
					&self.background,
					text_background(run.background_color),
				),
				font_weight: other_than(&self.weight, run.font.weight.0),
				font_italic: other_than(&self.italic, run.font.style != FontStyle::Normal),
				font_family: other_than(&self.family.as_str(), run.font.family.as_str()),
				underline: underline(run.underline.as_ref()),
				strikethrough: strikethrough(run.strikethrough.as_ref()),
				brush,
				shadows: shadows.as_records(),
				font_features: other_than(&self.font_features.as_str(), features.as_str()),
				text_size,
				baseline_shift: run
					.baseline_shift
					.and_then(|shift| other_than(&0., dp(shift, rem_size))),
				letter_spacing: other_than(&self.letter_spacing, letter_spacing),
				..unstyled
			};
			let mut from = start;
			while from < end {
				match images.peek() {
					Some((range, image)) if range.start <= from => {
						if range.start == from {
							let source = sources
								.next()
								.expect("the props keep the location of each image and layer");
							let layers = image.layers_to_wire(&mut sources);
							lowered.push(&wire::TextRun {
								image: Some(image.to_wire(source, &layers)),
								..wire::TextRun::new(units(range.start), units(range.end))
							});
						}
						if range.end > end {
							break;
						}
						from = range.end;
						images.next();
					}
					next => {
						let to = next.map_or(end, |(range, _)| range.start.min(end));
						if style != unstyled {
							lowered.push(&wire::TextRun {
								start: units(from),
								end: units(to),
								..style
							});
						}
						from = to;
					}
				}
			}
			start = end;
		}
		lowered
	}

	/// The color of the letters of `run`, whose brush image is at `source`, and what fills them if it
	/// is not what fills the text's.
	fn lower_letters<'a>(
		&self, run: &'a TextRun, source: &'a str,
	) -> (Hsla, Option<wire::Brush<'a>>) {
		let (color, own) = letters(run.color, run.brush.as_ref());
		if own == self.brush.as_ref().map(|text| &text.brush) {
			return (color, None);
		}
		let solid = self
			.brush
			.is_some()
			.then(|| wire::Brush::Solid(rgba(color)));
		(
			color,
			own.and_then(|own| own.to_wire(source, None)).or(solid),
		)
	}
}

/// The color of letters that are in `color` and filled with `brush`, and what fills them in its
/// place: a solid brush is a color.
fn letters(color: Hsla, brush: Option<&Brush>) -> (Hsla, Option<&Brush>) {
	match brush.and_then(Brush::solid) {
		Some(solid) => (solid.opacity(color.a), None),
		None => (color, brush),
	}
}

/// Converts UTF-8 byte ranges in `text` to UTF-16 code-unit ranges in linear time.
fn ranges_to_utf16(text: &str, ranges: &[Range<usize>]) -> wire::TextRangesBuf {
	let mut units_of = wire::TextRangesBuf::default();
	if ranges.is_empty() {
		return units_of;
	}
	if text.is_ascii() {
		for range in ranges {
			let _ = text
				.get(..range.start)
				.expect("an `InteractiveText` checks its pressable ranges against its text");
			let _ = text
				.get(..range.end)
				.expect("an `InteractiveText` checks its pressable ranges against its text");
			units_of.push(&wire::TextRange {
				start: u32::try_from(range.start)
					.expect("a text on the wire is shorter than 4 GiB"),
				end: u32::try_from(range.end).expect("a text on the wire is shorter than 4 GiB"),
			});
		}
		return units_of;
	}
	// Monotonic non-overlapping ranges (the common case) scan `text` once without allocating.
	let mut prev_byte = 0;
	let mut prev_units = 0u32;
	let mut monotonic = true;
	for range in ranges {
		if range.start < prev_byte || range.end < range.start {
			monotonic = false;
			break;
		}
		prev_units += utf16_len(text, prev_byte, range.start);
		let start = prev_units;
		prev_byte = range.start;
		prev_units += utf16_len(text, prev_byte, range.end);
		let end = prev_units;
		prev_byte = range.end;
		units_of.push(&wire::TextRange { start, end });
	}
	if monotonic {
		return units_of;
	}
	// Unsorted or overlapping ranges: sort unique endpoints and scan `text` once.
	let mut offsets = Vec::with_capacity(ranges.len() * 2);
	for range in ranges {
		offsets.push(range.start);
		offsets.push(range.end);
	}
	offsets.sort_unstable();
	offsets.dedup();
	let mut mapped = Vec::with_capacity(offsets.len());
	let mut cur_byte = 0;
	let mut cur_units = 0u32;
	for &byte in &offsets {
		cur_units += utf16_len(text, cur_byte, byte);
		cur_byte = byte;
		mapped.push(cur_units);
	}
	let mut units_of = wire::TextRangesBuf::default();
	for range in ranges {
		let start_idx = offsets
			.binary_search(&range.start)
			.expect("every range start was collected into offsets");
		let end_idx = offsets
			.binary_search(&range.end)
			.expect("every range end was collected into offsets");
		units_of.push(&wire::TextRange {
			start: mapped[start_idx],
			end: mapped[end_idx],
		});
	}
	units_of
}

fn utf16_len(text: &str, from: usize, to: usize) -> u32 {
	let slice = text
		.get(from..to)
		.expect("an `InteractiveText` checks its pressable ranges against its text");
	u32::try_from(slice.encode_utf16().count()).expect("a text on the wire is shorter than 4 GiB")
}

/// `of_run` if it is not what the text has, and `None` if it is, which leaves the run to the
/// text's own.
fn other_than<T: PartialEq>(own: &T, of_run: T) -> Option<T> {
	(of_run != *own).then_some(of_run)
}

/// `values` by their tags as CSS's `font-feature-settings` and `font-variation-settings` write
/// them, such as `'tnum' 1, 'wdth' 75`.
fn css_settings(values: &[(String, impl fmt::Display)]) -> String {
	let mut settings = String::new();
	for (tag, value) in values {
		let separator = if settings.is_empty() { "" } else { ", " };
		write!(settings, "{separator}'{tag}' {value}").expect("a `String` takes any text");
	}
	settings
}

fn underline(style: Option<&UnderlineStyle>) -> Option<wire::TextDecoration> {
	style.and_then(|style| decoration(style.thickness, style.color, style.wavy))
}

fn strikethrough(style: Option<&StrikethroughStyle>) -> Option<wire::TextDecoration> {
	style.and_then(|style| decoration(style.thickness, style.color, false))
}

/// The line that a host draws for a decoration of `thickness`, or `None` for one of no thickness,
/// which GPUI does not draw.
fn decoration(thickness: Pixels, color: Option<Hsla>, wavy: bool) -> Option<wire::TextDecoration> {
	(thickness > Pixels::ZERO).then(|| wire::TextDecoration {
		thickness: thickness.into(),
		color: color.map(rgba),
		wavy,
	})
}

fn text_background(color: Option<Hsla>) -> wire::Rgba {
	rgba(color.unwrap_or_else(transparent_black))
}

/// A count of `lines` as a host takes it, which counts lines in a signed integer.
fn host_lines(lines: usize) -> u32 {
	i32::try_from(lines).unwrap_or(i32::MAX).cast_unsigned()
}

/// `opacity`, kept from 0 to 1.
pub(crate) fn opacity(opacity: f32) -> f32 {
	opacity.clamp(0., 1.)
}

/// `scale`, or 0 if it is not a finite number, which an Android view throws on.
pub(crate) fn finite_scale(scale: f32) -> f32 {
	if scale.is_finite() { scale } else { 0. }
}

fn overflow(overflow: Overflow) -> wire::Overflow {
	match overflow {
		Overflow::Visible => wire::Overflow::Visible,
		Overflow::Clip => wire::Overflow::Clip,
		Overflow::Hidden => wire::Overflow::Hidden,
		Overflow::Scroll => wire::Overflow::Scroll,
	}
}

pub(crate) fn tile_mode(mode: TileMode) -> wire::TileMode {
	match mode {
		TileMode::Decal => wire::TileMode::Decal,
		TileMode::Clamp => wire::TileMode::Clamp,
		TileMode::Repeat => wire::TileMode::Repeat,
		TileMode::Mirror => wire::TileMode::Mirror,
	}
}

fn edge(edge: Edge) -> wire::Edge {
	match edge {
		Edge::Top => wire::Edge::Top,
		Edge::Right => wire::Edge::Right,
		Edge::Bottom => wire::Edge::Bottom,
		Edge::Left => wire::Edge::Left,
	}
}

fn length(length: Length, rem_size: Pixels) -> wire::Length {
	match length {
		Length::Auto => wire::Length::Auto,
		Length::Definite(length) => definite_length(length, rem_size).into(),
	}
}

pub(crate) fn definite_length(length: DefiniteLength, rem_size: Pixels) -> wire::DefiniteLength {
	match length {
		DefiniteLength::Absolute(length) => wire::DefiniteLength::Dp(dp(length, rem_size)),
		DefiniteLength::Fraction(fraction) => wire::DefiniteLength::Fraction(fraction),
	}
}

fn align_items(align: AlignItems) -> wire::AlignItems {
	match align {
		AlignItems::Start => wire::AlignItems::Start,
		AlignItems::End => wire::AlignItems::End,
		AlignItems::FlexStart => wire::AlignItems::FlexStart,
		AlignItems::FlexEnd => wire::AlignItems::FlexEnd,
		AlignItems::Center => wire::AlignItems::Center,
		AlignItems::Baseline => wire::AlignItems::Baseline,
		AlignItems::Stretch => wire::AlignItems::Stretch,
	}
}

fn align_content(align: AlignContent) -> wire::AlignContent {
	match align {
		AlignContent::Start => wire::AlignContent::Start,
		AlignContent::End => wire::AlignContent::End,
		AlignContent::FlexStart => wire::AlignContent::FlexStart,
		AlignContent::FlexEnd => wire::AlignContent::FlexEnd,
		AlignContent::Center => wire::AlignContent::Center,
		AlignContent::Stretch => wire::AlignContent::Stretch,
		AlignContent::SpaceBetween => wire::AlignContent::SpaceBetween,
		AlignContent::SpaceEvenly => wire::AlignContent::SpaceEvenly,
		AlignContent::SpaceAround => wire::AlignContent::SpaceAround,
	}
}

/// Where an element starts and ends along one axis of its grid, auto at both ends if it has no
/// grid location.
fn grid_line(line: Option<&Range<GridPlacement>>) -> Range<wire::GridPlacement> {
	let placement = |placement| match placement {
		GridPlacement::Line(line) => wire::GridPlacement::Line(line),
		GridPlacement::Span(span) => wire::GridPlacement::Span(span),
		GridPlacement::Auto => wire::GridPlacement::Auto,
	};
	line.map_or(
		wire::GridPlacement::Auto..wire::GridPlacement::Auto,
		|line| placement(line.start)..placement(line.end),
	)
}

/// Those of `shadows` that are inset, or those that are not.
fn box_shadows(shadows: &[BoxShadow], inset: bool) -> wire::BoxShadowsBuf {
	let mut lowered = wire::BoxShadowsBuf::default();
	for shadow in shadows.iter().filter(|shadow| shadow.inset == inset) {
		lowered.push(&wire::BoxShadow {
			color: rgba(shadow.color),
			offset_x: shadow.offset.x.into(),
			offset_y: shadow.offset.y.into(),
			blur: shadow.blur_radius.into(),
			spread: shadow.spread_radius.into(),
		});
	}
	lowered
}

pub(crate) fn object_fit(fit: ObjectFit) -> wire::ObjectFit {
	match fit {
		ObjectFit::Fill => wire::ObjectFit::Fill,
		ObjectFit::Contain => wire::ObjectFit::Contain,
		ObjectFit::Cover => wire::ObjectFit::Cover,
		ObjectFit::ScaleDown => wire::ObjectFit::ScaleDown,
		ObjectFit::None => wire::ObjectFit::None,
	}
}

/// How many times `size`, in dp, `length` is: a fraction as it is, and an absolute length 0 for a
/// size of 0.
pub(crate) fn times_size(length: DefiniteLength, size: f32, rem_size: Pixels) -> f32 {
	match length {
		DefiniteLength::Fraction(fraction) => fraction,
		DefiniteLength::Absolute(_) if size == 0. => 0.,
		DefiniteLength::Absolute(length) => dp(length, rem_size) / size,
	}
}

pub(crate) fn dp(length: AbsoluteLength, rem_size: Pixels) -> f32 {
	length.to_pixels(rem_size).into()
}

pub(crate) fn rgba(color: Hsla) -> wire::Rgba {
	let Rgba { r, g, b, a } = color.into();
	wire::Rgba(u32::from_be_bytes([r, g, b, a].map(channel)))
}

/// Rounds to the nearest of a channel's 256 steps. GPUI's `u32::from(Rgba)` truncates, which
/// darkens a color that was converted through `Hsla` by a step.
pub(crate) fn channel(value: f32) -> u8 {
	#[expect(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "the value is clamped to 0..=255 first"
	)]
	let step = (value.clamp(0., 1.) * 255.).round() as u8;
	step
}

/// The color of `fill`, and the brush that fills the box if it is not solid, which has no color.
fn background(fill: &Fill, locate: LocateImage<'_>) -> (wire::Rgba, Option<Box<ShownBrush>>) {
	let brush = match fill {
		Fill::Color(background) => &Brush::from(*background),
		Fill::Brush(brush) => brush,
	};
	match brush.solid() {
		Some(color) => (rgba(color), None),
		None => (
			rgba(transparent_black()),
			ShownBrush::new(brush, locate).map(Box::new),
		),
	}
}

/// The color of `background`. One that is not solid has no color, which is the same on the wire as
/// a transparent one.
pub(crate) fn solid(background: &Background) -> wire::Rgba {
	if background.tag == BackgroundTag::Solid {
		rgba(background.solid)
	} else {
		rgba(transparent_black())
	}
}

#[cfg(test)]
mod tests {
	use std::iter;

	use super::*;
	use crate::android::BlendMode;

	#[test]
	fn the_default_style_lowers_to_the_wire_defaults() {
		let defaults = NodeProps::default();
		let props: Vec<Prop<'_>> = defaults.props().collect();
		let wire_defaults: Vec<Prop<'_>> =
			PropId::ALL.iter().map(|id| id.default_value()).collect();
		assert_eq!(
			props, wire_defaults,
			"a host gives a new node the wire defaults, so the engine sends only what differs"
		);
	}

	#[test]
	fn each_alignment_lowers_to_the_one_of_its_name() {
		for align in [
			AlignItems::Start,
			AlignItems::End,
			AlignItems::FlexStart,
			AlignItems::FlexEnd,
			AlignItems::Center,
			AlignItems::Baseline,
			AlignItems::Stretch,
		] {
			assert_eq!(format!("{:?}", align_items(align)), format!("{align:?}"));
		}
		for align in [
			AlignContent::Start,
			AlignContent::End,
			AlignContent::FlexStart,
			AlignContent::FlexEnd,
			AlignContent::Center,
			AlignContent::Stretch,
			AlignContent::SpaceBetween,
			AlignContent::SpaceEvenly,
			AlignContent::SpaceAround,
		] {
			assert_eq!(format!("{:?}", align_content(align)), format!("{align:?}"));
		}
	}

	#[test]
	fn ranges_to_utf16_matches_reference_for_ascii_monotonic_and_unsorted_multibyte_ranges() {
		let reference = |text: &str, ranges: &[Range<usize>]| {
			let mut expected = wire::TextRangesBuf::default();
			for range in ranges {
				expected.push(&wire::TextRange {
					start: u32::try_from(text[..range.start].encode_utf16().count()).unwrap(),
					end: u32::try_from(text[..range.end].encode_utf16().count()).unwrap(),
				});
			}
			expected
		};

		let ascii = "hello world, foo bar baz";
		for ranges in [vec![], vec![0..5, 6..11, 13..16], vec![
			13..20,
			0..11,
			6..16,
			0..0,
		]] {
			assert_eq!(
				ranges_to_utf16(ascii, &ranges),
				reference(ascii, &ranges),
				"ASCII ranges {ranges:?}"
			);
		}

		// Mix of 1-byte ASCII, 2-byte accented, 3-byte CJK, and 4-byte emoji (2 UTF-16 units).
		let unicode = "a\u{e9}\u{4e2d}\u{1f600}b\u{1f680}c\u{e9}d";
		let boundaries: Vec<usize> = unicode
			.char_indices()
			.map(|(i, _)| i)
			.chain(iter::once(unicode.len()))
			.collect();
		let monotonic = vec![
			boundaries[0]..boundaries[2],
			boundaries[2]..boundaries[4],
			boundaries[4]..boundaries[4],
			boundaries[5]..boundaries[8],
		];
		assert_eq!(
			ranges_to_utf16(unicode, &monotonic),
			reference(unicode, &monotonic),
			"monotonic unicode ranges"
		);

		let overlapping_unsorted = vec![
			boundaries[4]..boundaries[8],
			boundaries[1]..boundaries[5],
			boundaries[0]..boundaries[3],
			boundaries[2]..boundaries[6],
			boundaries[8]..boundaries[8],
		];
		assert_eq!(
			ranges_to_utf16(unicode, &overlapping_unsorted),
			reference(unicode, &overlapping_unsorted),
			"overlapping/unsorted unicode ranges"
		);
	}

	/// Pre-bitmask reference implementation scanning all `PropId::ALL` and linearly scanning
	/// bindings.
	fn linear_changes_from<'a>(new: &'a NodeProps, old: &'a NodeProps) -> Vec<PropChange<'a>> {
		let entry_of = |props: &'a NodeProps, id: PropId| {
			if let Some(binding) = props
				.cold
				.as_deref()
				.and_then(|c| c.bindings.iter().find(|b| b.prop() == id))
			{
				(Some(binding), None)
			} else {
				(None, Some(props.prop(id, &props.style)))
			}
		};
		let mut out = Vec::new();
		for &id in PropId::ALL {
			let new_entry = entry_of(new, id);
			let old_entry = entry_of(old, id);
			if new_entry == old_entry {
				continue;
			}
			match new_entry {
				(Some(binding), None) => out.push(binding.change()),
				(None, Some(prop)) if prop == id.default_value() => out.push(PropChange::Reset(id)),
				(None, Some(prop)) => out.push(PropChange::Set(prop)),
				_ => unreachable!(),
			}
		}
		out
	}

	fn assert_diff_matches_linear(new: &NodeProps, old: &NodeProps, default: &NodeProps) {
		let actual: Vec<PropChange<'_>> = new
			.changes_from(old, default)
			.into_iter()
			.flatten()
			.collect();
		let expected = linear_changes_from(new, old);
		assert_eq!(actual, expected);
	}

	fn full_style_refinement() -> StyleRefinement {
		use crate::{
			FontWeight, GridLocation, GridTemplate, GridTemplateMinSize, Styled, linear_color_stop,
			linear_gradient, point, red, rgb,
		};

		let mut r = StyleRefinement::default()
			.flex()
			.flex_col()
			.flex_grow(1.)
			.flex_shrink_0()
			.flex_wrap()
			.flex_basis(px(24.))
			.w(px(120.))
			.h(px(80.))
			.min_w(px(10.))
			.min_h(px(12.))
			.max_w(px(300.))
			.max_h(px(200.))
			.pt(px(1.))
			.pr(px(2.))
			.pb(px(3.))
			.pl(px(4.))
			.mt(px(5.))
			.mr(px(6.))
			.mb(px(7.))
			.ml(px(8.))
			.gap_x(px(9.))
			.gap_y(px(10.))
			.items_center()
			.self_end()
			.content_between()
			.justify_around()
			.aspect_ratio(1.5)
			.absolute()
			.top(px(11.))
			.right(px(12.))
			.bottom(px(13.))
			.left(px(14.))
			.border_t(px(1.))
			.border_r(px(2.))
			.border_b(px(3.))
			.border_l(px(4.))
			.border_color(red())
			.opacity(0.6)
			.invisible()
			.rounded_tl(px(2.))
			.rounded_tr(px(4.))
			.rounded_br(px(6.))
			.rounded_bl(px(8.))
			.overflow_x_hidden()
			.overflow_y_hidden()
			.bg(linear_gradient(
				45.,
				linear_color_stop(rgb(0x11_2233), 0.),
				linear_color_stop(rgb(0x44_5566), 1.),
			))
			.shadow(vec![BoxShadow {
				color: red(),
				offset: point(px(1.), px(2.)),
				blur_radius: px(3.),
				spread_radius: px(4.),
				inset: false,
			}]);
		r.border_brush = Some(Brush::from(linear_gradient(
			45.,
			linear_color_stop(rgb(0x11_2233), 0.),
			linear_color_stop(rgb(0x44_5566), 1.),
		)));
		r.grid_cols = Some(GridTemplate {
			repeat: 3,
			min_size: GridTemplateMinSize::Zero,
		});
		r.grid_rows = Some(GridTemplate {
			repeat: 2,
			min_size: GridTemplateMinSize::Zero,
		});
		r.grid_location = Some(GridLocation {
			column: GridPlacement::Line(1)..GridPlacement::Span(2),
			row: GridPlacement::Line(2)..GridPlacement::Line(4),
		});
		r.translate.x = Some(DefiniteLength::Absolute(px(10.).into()));
		r.translate.y = Some(DefiniteLength::Fraction(0.5));
		r.scale.width = Some(1.25);
		r.scale.height = Some(0.75);
		r.rotate = Some(30.);
		r.elevation = Some(px(6.));
		r.blur = Some(px(8.));
		r.blur_tile_mode = Some(TileMode::Mirror);
		r.mask_brush = Some(Brush::from(red()));
		r.layer = Some(true);
		r.color_filter = Some(ColorFilter::tint(red()));
		r.blend_mode = Some(BlendMode::Multiply);
		r.scrollbar_color = Some(red());
		r.border_overlay = Some(true);
		r.border_gap_edge = Some(Edge::Bottom);
		r.border_gap_start = Some(px(4.).into());
		r.border_gap_length = Some(px(12.).into());
		r.auto_mirrored = Some(true);
		let _ = FontWeight::BOLD;
		r
	}

	#[test]
	fn lower_refinement_matches_materialized_style_for_every_style_field() {
		let refinement = full_style_refinement();
		let mut direct_mask = PropMask::EMPTY;
		let direct = StyleProps::lower_refinement(
			&refinement,
			&mut direct_mask,
			&ImageSource::location,
			DEFAULT_REM_SIZE,
		);
		let materialized_style = Style::default().refined(refinement);
		let mut materialized_mask = PropMask::EMPTY;
		let materialized = StyleProps::lower_with_mask(
			&materialized_style,
			&mut materialized_mask,
			&ImageSource::location,
			DEFAULT_REM_SIZE,
		);
		assert_eq!(direct, materialized);
		// Every bit set by lower_with_mask must also be set by lower_refinement.
		assert_eq!(direct_mask.union(materialized_mask), direct_mask);
	}

	#[test]
	fn bitmask_changes_from_matches_linear_scan_for_style_and_text() {
		use crate::{FontWeight, StrikethroughStyle, TextOverflow, UnderlineStyle, red};

		let default = NodeProps::default();

		// 1. Style refinement: default -> full -> solid bg -> default.
		let full_ref = full_style_refinement();
		let full_container = NodeProps::for_container_refinement(
			Some(&full_ref),
			wire::PointerEvents::All,
			&ImageSource::location,
			DEFAULT_REM_SIZE,
		);
		let partial_ref = StyleRefinement {
			display: Some(Display::Grid),
			background: Some(Fill::Color(red().into())),
			opacity: Some(1.0), // explicitly equal to default
			..StyleRefinement::default()
		};
		let partial_container = NodeProps::for_container_refinement(
			Some(&partial_ref),
			wire::PointerEvents::Edges,
			&ImageSource::location,
			DEFAULT_REM_SIZE,
		);

		assert_diff_matches_linear(&default, &default, &default);
		assert_diff_matches_linear(&full_container, &default, &default);
		assert_diff_matches_linear(&partial_container, &full_container, &default);
		assert_diff_matches_linear(&default, &full_container, &default);
		assert_diff_matches_linear(&partial_container, &partial_container, &default);

		// 2. Text + write_live_text in-place updates & resets.
		let text_style = TextStyle {
			color: red(),
			font_size: px(20.).into(),
			font_weight: FontWeight::BOLD,
			font_style: FontStyle::Italic,
			font_family: "serif".into(),
			line_height: DefiniteLength::Fraction(1.4),
			letter_spacing: DefiniteLength::Fraction(0.1),
			text_align: TextAlign::Center,
			white_space: WhiteSpace::Nowrap,
			text_overflow: Some(TextOverflow::Truncate("...".into())),
			line_clamp: Some(2),
			underline: Some(UnderlineStyle::default()),
			strikethrough: Some(StrikethroughStyle::default()),
			background_color: Some(red()),
			..TextStyle::default()
		};
		let styled = StyledText::new("hello world");
		let mut text_props = NodeProps::for_text(
			styled,
			&TextPresses::default(),
			&text_style,
			&ImageSource::location,
			DEFAULT_REM_SIZE,
		)
		.with_accessibility_label("greeting".into());
		assert_diff_matches_linear(&text_props, &default, &default);

		let before_live = text_props.clone();
		let mut writer = wire::BatchWriter::new(Vec::new(), wire::Header {
			attachment: wire::AttachmentId(1),
			seq: wire::BatchSeq(1),
		});
		text_props.write_live_text(
			wire::NodeId(0),
			"updated".into(),
			"new label".into(),
			&mut writer,
		);
		assert_diff_matches_linear(&text_props, &before_live, &default);
		assert_diff_matches_linear(&default, &text_props, &default);

		let before_clear = text_props.clone();
		text_props.write_live_text(wire::NodeId(0), "".into(), "".into(), &mut writer);
		assert_diff_matches_linear(&text_props, &before_clear, &default);
		assert_diff_matches_linear(&default, &text_props, &default);
	}

	fn full_accessibility() -> Accessibility {
		Accessibility {
			label: "label".into(),
			role: Some(wire::Role::Button),
			checked: Some(wire::Toggled::True),
			selected: Some(true),
			expanded: Some(false),
			disabled: true,
			range: Some(wire::ValueRange {
				min: 0.,
				max: 10.,
				value: 5.,
			}),
			live_region: wire::LiveRegion::Polite,
			state_description: "half".into(),
			selectable_group: true,
			error: Some("bad".into()),
			hidden: true,
			test_tag: "tag".into(),
			click_label: "tap".into(),
			long_press_label: "hold".into(),
			pane_title: "pane".into(),
			custom_actions: "archive".into(),
			role_description: "card".into(),
			merge_descendants: true,
			traversal_before: "next".into(),
			traversal_after: "previous".into(),
			collection: Some(wire::CollectionInfo {
				rows: 2,
				columns: 3,
			}),
			collection_item: Some(wire::CollectionItemInfo {
				row: 1,
				row_span: 1,
				column: 2,
				column_span: 1,
				heading: false,
			}),
		}
	}

	fn full_cold_props() -> NodeProps {
		use std::time::Duration;

		use crate::android::{CubicBezier, CustomAction, ListLayout, RangeAction};
		use crate::elements::SvgPathData;
		use crate::listeners::ElementListener;
		use crate::{red, size};

		let list_layout = ListLayout {
			row_height_estimate: Some(px(64.)),
			axis: wire::Axis::Horizontal,
			lanes: 2,
			staggered: true,
			refreshing: true,
			refresh_offset: px(12.),
			refresh_color: Some(red()),
			refresh_container_color: Some(red()),
			paged: true,
			animated: true,
			refresh_label: "loading".into(),
			..ListLayout::default()
		};

		let mut tab = TabPlace::default();
		tab.set_index(3);
		tab.group = true;
		tab.stop = Some(false);

		let mut listeners = Listeners::default();
		listeners
			.range_action
			.push(ElementListener::new(|_: &RangeAction, _, _| {}));
		listeners
			.custom_action
			.push(ElementListener::new(|_: &CustomAction, _, _| {}));
		NodeProps::default()
			.with_accessibility(Some(Box::new(full_accessibility())), &listeners)
			.with_dismissable(true)
			.with_reports_layout(true)
			.with_reports_layout_in_window(true)
			.with_reports_scroll_layout()
			.with_inline_at(Some(2))
			.with_back_handler(Some(1))
			.with_safe_area_padding(wire::Sides::TOP)
			.with_touch_target(Some(px(48.)))
			.with_transitions(&[(
				Animated::Opacity,
				Timing::tween(Duration::from_millis(100), CubicBezier::LINEAR),
			)])
			.with_avoids_keyboard(true)
			.with_occludes(true)
			.with_drag_handle(true)
			.with_focusable(true)
			.with_tab_place(tab)
			.with_list_alignment(wire::ListAlignment::Bottom)
			.with_list_layout(list_layout, true)
			.with_list_reorderable(true)
			.with_scroll_snap(&[0., 100., 200.])
			.with_frames(Some(wire::FrameId(1)), &[wire::FrameLength {
				prop: PropId::Width,
				frame: wire::FrameId(1),
				quantity: wire::FrameQuantity::Width,
				scale: 0.5,
				offset: 4.,
			}])
			.with_overlay(
				OverlayBehavior::MODAL,
				Some(Anchor {
					side: wire::AnchorSide::Bottom,
					align: wire::AnchorAlign::End,
				}),
				AnchorOffset {
					along: px(4.),
					away: px(-2.),
				},
				size(px(8.), px(12.)),
				Stacking {
					z_index: -1,
					order: 2,
				},
			)
			.with_native_view(NativeViewProps {
				name: "video".into(),
				arguments: "{}".into(),
				key: "k1".into(),
			})
			.with_svg(
				SvgContent::Path(SvgPathData {
					min_x: 0.,
					min_y: 0.,
					width: 24.,
					height: 24.,
					data: "M0 0 L24 24".into(),
				}),
				Some(red()),
				SvgFit {
					preserves_colors: true,
					object_fit: Some(ObjectFit::Cover),
				},
			)
			.with_debug_name("Screen #1".into())
			.with_focus_shown_inside(true)
	}

	#[test]
	fn bitmask_changes_from_matches_linear_scan_for_cold_props() {
		let default = NodeProps::default();
		let full_ref = full_style_refinement();
		let full_container = NodeProps::for_container_refinement(
			Some(&full_ref),
			wire::PointerEvents::All,
			&ImageSource::location,
			DEFAULT_REM_SIZE,
		);
		let cold_props = full_cold_props();

		assert_diff_matches_linear(&cold_props, &default, &default);
		assert_diff_matches_linear(&default, &cold_props, &default);
		assert_diff_matches_linear(&cold_props, &full_container, &default);

		let cleared_focus = cold_props.clone().with_focus_shown_inside(false);
		assert_diff_matches_linear(&cleared_focus, &cold_props, &default);
	}

	#[cfg(feature = "test-support")]
	#[test]
	fn bitmask_changes_from_matches_linear_scan_with_bindings() {
		use std::iter;

		use crate::android::{Bound, DrivenElement, DrivenValue, TestApp};
		use crate::{AppContext, InteractiveElement, div};

		let mut app = TestApp::new();
		let (binding_a, binding_b) = app.update(|cx| {
			let v1 = cx.new(|cx| DrivenValue::free(0., cx));
			let v2 = cx.new(|cx| DrivenValue::free(1., cx));
			let mut d1 = div().bind(&v1, Bound::opacity([(0., 0.), (1., 1.)]));
			let mut d2 = div().bind(&v2, Bound::opacity([(0., 0.2), (1., 0.8)]));
			let b1 = d1
				.interactivity()
				.extras_mut()
				.bindings
				.pop()
				.expect("binding added above");
			let b2 = d2
				.interactivity()
				.extras_mut()
				.bindings
				.pop()
				.expect("binding added above");
			let empty = StyleRefinement::default();
			(
				b1.lower(
					&empty,
					iter::empty(),
					None,
					None,
					&[],
					&[],
					DEFAULT_REM_SIZE,
					cx,
				),
				b2.lower(
					&empty,
					iter::empty(),
					None,
					None,
					&[],
					&[],
					DEFAULT_REM_SIZE,
					cx,
				),
			)
		});

		let default = NodeProps::default();
		let fixed_opacity = NodeProps::for_container_refinement(
			Some(&StyleRefinement {
				opacity: Some(0.5),
				..StyleRefinement::default()
			}),
			wire::PointerEvents::None,
			&ImageSource::location,
			DEFAULT_REM_SIZE,
		);
		let bound_a = NodeProps::default().with_bindings(vec![binding_a]);
		let bound_b = NodeProps::default().with_bindings(vec![binding_b]);

		// Cover all 6 binding transition cases against the linear reference.
		assert_diff_matches_linear(&bound_a, &default, &default);
		assert_diff_matches_linear(&bound_a, &fixed_opacity, &default);
		assert_diff_matches_linear(&bound_a, &bound_a, &default);
		assert_diff_matches_linear(&bound_b, &bound_a, &default);
		assert_diff_matches_linear(&default, &bound_a, &default);
		assert_diff_matches_linear(&fixed_opacity, &bound_a, &default);
	}
}
