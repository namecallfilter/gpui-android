use std::iter;
use std::ops::Range;

use gpui_android_wire::{self as wire, Prop, PropChange, PropId};
use refineable::Refineable;

use crate::android::{
	Accessibility, Anchor, Animated, DrivenValue, Edge, InlineImage, ListLayout, NamedValues,
	NodeBinding, NodeDrag, NodePinch, TextInput, TextPaint, Timing, wire_shadows,
};
use crate::color::BackgroundTag;
use crate::elements::{SvgPathData, TextPresses};
use crate::image_location::ImageLocation;
use crate::listeners::Listeners;
use crate::tab_order::TabPlace;
use crate::{
	AbsoluteLength, AlignContent, AlignItems, App, Background, BoxShadow, DefiniteLength, Display,
	Entity, Fill, FlexDirection, FlexWrap, FontStyle, GridPlacement, Hsla, ImageSource, ImageStyle,
	Length, ObjectFit, Overflow, Pixels, Position, Rgba, SharedString, Size, Style,
	StyleRefinement, StyledText, TextAlign, TextRun, TextStyle, Visibility, WhiteSpace, px,
	transparent_black,
};

/// Geometry in rems does not follow the system font scale. Text sizes do, because they are sent in
/// sp.
pub(crate) const REM_SIZE: Pixels = px(16.);

/// The value of every wire prop of one node, and what decides how it shows focus.
///
/// A node of any kind has every prop, as it does on the host: the ones its element does not set
/// stay at their defaults.
#[derive(Debug, Clone, PartialEq)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is the value of a wire prop that is a bool"
)]
pub(crate) struct NodeProps {
	style: StyleProps,
	text: TextProps,
	clickable: bool,
	long_pressable: bool,
	double_tappable: bool,
	ripple: Option<wire::Rgba>,
	pointer_events: wire::PointerEvents,
	list_alignment: wire::ListAlignment,
	list: ListProps,
	image: ImageProps,
	focusable: bool,
	/// What an SVG node draws: an SVG document, a single vector path, or nothing.
	svg: SvgContent,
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
	/// Where in the text of its parent's first child the node is drawn, as the `InlineAt` prop says.
	inline_at: Option<u32>,
	/// What the host draws on a canvas node, which is no commands on a node of another kind and
	/// on a canvas whose size is not known yet.
	display_list: wire::DisplayListBuf,
	/// Where the node's back listeners come in the order that the window's were given in.
	back_handler: Option<u32>,
	/// The sides at which the host pads the node by the safe area.
	safe_area_padding: wire::Sides,
	/// The least width and height of the box in which the node's view takes touches, in dp.
	touch_target: f32,
	/// The shape that everything the node's view shows is cut to.
	clip_shape: Option<wire::OutlineBuf>,
	transitions: wire::TransitionsBuf,
	/// What the node's props that a transition can move show while it is pressed, where that is
	/// not their own value.
	pressed: wire::AnimatedValuesBuf,
	focus: FocusProps,
	hover: HoverProps,
	tab_place: TabPlace,
	/// Where the node's props that are drawn and not laid out go when it is removed, where that is
	/// not their own value.
	exit: wire::AnimatedValuesBuf,
	avoids_keyboard: bool,
	/// Whether the node's view takes every touch that starts on it, and the hover and the wheel of a
	/// pointer over it.
	occludes: bool,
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

#[derive(Debug, Clone, Default, PartialEq)]
struct FocusProps {
	/// What the node's props that a transition can move show while focus is visible, where that
	/// is not their own value: its own focus if it is a `target`, and the focus of the target it
	/// is in if not.
	shown: wire::AnimatedValuesBuf,
	/// Whether Android focuses the node's view itself.
	target: bool,
	/// Whether a node inside this one shows focus through this one's view: that of this node if
	/// it is a target, and that of the target it is in if not.
	shown_inside: bool,
}

impl FocusProps {
	fn shows(&self) -> bool {
		self.shown.as_records() != wire::AnimatedValues::NONE || self.shown_inside
	}

	/// Whether the node's view takes its parent's state, as a view between the one that shows
	/// focus and the target whose focus it shows does.
	fn duplicates_parent_state(&self) -> bool {
		!self.target && self.shows()
	}

	/// Whether Android draws its default highlight over the node's view while it has focus,
	/// which it does unless the view's focus is shown otherwise.
	fn default_highlight(&self) -> bool {
		!self.target || !self.shows()
	}
}

/// What the host shows of an overlay node, which is the defaults on a node of another kind.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OverlayProps {
	modal: bool,
	anchor_side: Option<wire::AnchorSide>,
	anchor_align: wire::AnchorAlign,
	edge_margin_x: f32,
	edge_margin_y: f32,
	/// Where the overlay comes in the order the window's overlays were mounted in.
	order: u32,
}

#[derive(PartialEq)]
enum Entry<'props> {
	Fixed(Prop<'props>),
	Bound(&'props NodeBinding),
}

#[derive(Debug, Clone, PartialEq)]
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
	background_gradient: Option<wire::Gradient>,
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
	opacity: f32,
	box_shadows: wire::BoxShadowsBuf,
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
	scrollbar_color: Option<wire::Rgba>,
	overflow_x: wire::Overflow,
	overflow_y: wire::Overflow,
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
	wrap: bool,
	ellipsis: bool,
	line_clamp: Option<u32>,
	underline: bool,
	strikethrough: bool,
	background: wire::Rgba,
	runs: wire::TextRunsBuf,
	/// The parts of the text that a host reports taps on.
	clickable: wire::TextRangesBuf,
	/// The parts of the text that a host reports long presses on.
	long_pressable: wire::TextRangesBuf,
	selectable: bool,
	/// Where the host loads the images in `runs` from.
	images: Vec<ImageLocation>,
	/// Where the host loads the images that the paints in `runs` fill letters with from.
	paint_images: Vec<ImageLocation>,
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
}

#[derive(Debug, Clone, PartialEq)]
struct ImageProps {
	/// Where the host loads the image from, which is nowhere on a node that is not an image and on
	/// one whose image the host is given nowhere to load from.
	source: ImageLocation,
	cache_policy: wire::ImageCachePolicy,
	object_fit: wire::ObjectFit,
	grayscale: bool,
	source_rect: Option<wire::SourceRect>,
	reports_load: bool,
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

/// How an element is pressed: the style it has while it is, the color of the ripple drawn over it
/// then, the driven values it presses, and the style and ripple it has while its group is pressed.
#[derive(Debug, Default)]
pub(crate) struct Press {
	pub(crate) active_style: Option<Box<StyleRefinement>>,
	pub(crate) ripple: Option<Hsla>,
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
		ripple: Option<Hsla>,
		presses: Vec<Entity<DrivenValue>>,
		has_click_listeners: bool,
	},
	/// Its group's, which Android shows while it presses the click target that the element is
	/// in, the group's element.
	Group {
		style: Option<Box<StyleRefinement>>,
		ripple: Option<Hsla>,
	},
}

impl Press {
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
		let ripple = GroupFeedback::shown(group_ripple, pressed_group, &mut dropped);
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
	/// These props with the ones a container decides replaced: those of its `style`, and which of
	/// a pointer's events it reports.
	pub(crate) fn with_container(
		&self, style: &Style, pointer_events: wire::PointerEvents,
	) -> Self {
		Self {
			style: StyleProps::lower(style),
			clickable: self.clickable,
			long_pressable: self.long_pressable,
			double_tappable: self.double_tappable,
			ripple: self.ripple,
			pressed: self.pressed.clone(),
			focus: self.focus.clone(),
			hover: self.hover.clone(),
			tab_place: self.tab_place,
			exit: wire::AnimatedValuesBuf::default(),
			text: self.text.clone(),
			pointer_events,
			list_alignment: self.list_alignment,
			list: self.list,
			image: self.image.clone(),
			focusable: self.focusable,
			svg: self.svg.clone(),
			input: self.input.clone(),
			native_view: self.native_view.clone(),
			accessibility: self.accessibility.clone(),
			adjustable: self.adjustable,
			dismissable: self.dismissable,
			reports_layout: self.reports_layout,
			reports_layout_in_window: self.reports_layout_in_window,
			inline_at: self.inline_at,
			display_list: self.display_list.clone(),
			back_handler: self.back_handler,
			safe_area_padding: self.safe_area_padding,
			touch_target: self.touch_target,
			clip_shape: self.clip_shape.clone(),
			transitions: self.transitions.clone(),
			avoids_keyboard: self.avoids_keyboard,
			occludes: self.occludes,
			drag_handle: self.drag_handle,
			bindings: self.bindings.clone(),
			scroll_link: self.scroll_link.clone(),
			scroll_snap: self.scroll_snap.clone(),
			presses: self.presses.clone(),
			drag: self.drag.clone(),
			pinch: self.pinch.clone(),
			back_value: self.back_value.clone(),
			overlay: self.overlay,
			tracked_frame: self.tracked_frame,
			frame_lengths: self.frame_lengths.clone(),
			sticky_headers: self.sticky_headers.clone(),
			full_span_rows: self.full_span_rows.clone(),
			reorderable_rows: self.reorderable_rows.clone(),
			refresh_label: self.refresh_label.clone(),
			debug_name: self.debug_name.clone(),
		}
	}

	/// These props for a node with the `style` that shows `feedback` of a press: what its props
	/// that a transition can move show while it is pressed, the ripple drawn over it then, the
	/// values it presses, and whether the host reports clicks on it.
	///
	/// A node with click listeners is clickable, and one with none is clickable all the same if it
	/// shows its own press or presses a value, because Android presses only a view that is
	/// clickable. One that shows its group's press is not, so that Android presses it with the
	/// click target it is in.
	pub(crate) fn with_press(mut self, feedback: Feedback, style: &Style, cx: &App) -> Self {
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
		self.pressed = pressed_style
			.map_or_default(|pressed| self.shown_values(&style.clone().refined(*pressed)));
		self.ripple = ripple.map(rgba);
		self.presses = NamedValues::pressed(presses, cx);
		self.clickable = has_click_listeners
			|| own
				&& (self.ripple.is_some()
					|| self.pressed.as_records() != wire::AnimatedValues::NONE
					|| !self.presses.values().is_empty());
		self
	}

	/// What these props that a transition can move show while the node has the style `shown`,
	/// where that is not their own value.
	fn shown_values(&self, shown: &Style) -> wire::AnimatedValuesBuf {
		let mut values = wire::AnimatedValuesBuf::default();
		let shown = self.lower_shown(shown);
		for (own, there) in iter::zip(self.props(), self.props_with_style(&shown)) {
			if let Some(value) = wire::AnimatedProp::new(there).filter(|_| own != there) {
				values.push(&value);
			}
		}
		values
	}

	/// The props of `style`, which the node shows for a while in place of its own. No transition
	/// moves a gradient, so where `style` has one, the node keeps the background it has.
	fn lower_shown(&self, style: &Style) -> StyleProps {
		let mut shown = StyleProps::lower(style);
		if shown.background_gradient.is_some() {
			shown.background = self.style.background;
		}
		shown
	}

	/// These props for a node of `kind` whose element has the style `style` and shows `focus`,
	/// where Android focuses the element of `focused_group` in its place if it does not focus the
	/// node's view. Android focuses the view if the node is clickable, can take input focus or
	/// scrolls, or is a list or a text input. A node inside it shows focus through its view if one
	/// did in the node it had before, `kept`, and Android focuses both or neither. Also returns the
	/// name of the group whose focus style it leaves out.
	pub(crate) fn with_focus(
		mut self, focus: Focus, kind: wire::NodeKind, focused_group: Option<&SharedString>,
		style: &Style, kept: Option<&Self>,
	) -> (Self, Option<SharedString>) {
		let target = self.clickable
			|| self.focusable
			|| kind.scrolls()
			|| matches!(kind, wire::NodeKind::List | wire::NodeKind::TextInput);
		let (focused, dropped) = focus.settle(target, focused_group);
		self.focus = FocusProps {
			shown: focused
				.map_or_default(|focused| self.shown_values(&style.clone().refined(*focused))),
			target,
			shown_inside: kept
				.is_some_and(|kept| kept.focus.target == target && kept.focus.shown_inside),
		};
		(self, dropped)
	}

	/// These props for a node with the `style` that has `hovered` over it while a mouse or a stylus
	/// hovers over it, and whose hover the host reports if `reported`.
	pub(crate) fn with_hover(
		mut self, hovered: Option<Box<StyleRefinement>>, style: &Style, reported: bool,
	) -> Self {
		self.hover = HoverProps {
			shown: hovered
				.map_or_default(|hovered| self.shown_values(&style.clone().refined(*hovered))),
			reported,
		};
		self
	}

	/// These props for a node in which a node shows focus through its view if `shown_inside`.
	pub(crate) fn with_focus_shown_inside(mut self, shown_inside: bool) -> Self {
		self.focus.shown_inside = shown_inside;
		self
	}

	/// Whether Android focuses the node's view itself, rather than a view around it whose focus
	/// it can show.
	pub(crate) fn focus_target(&self) -> bool {
		self.focus.target
	}

	/// Whether a node inside this one shows focus through this one's view.
	pub(crate) fn focus_shown_inside(&self) -> bool {
		self.focus.shown_inside
	}

	/// Whether the node's view takes its parent's state, through which it or a node inside it
	/// shows the focus of the target it is in.
	pub(crate) fn duplicates_parent_state(&self) -> bool {
		self.focus.duplicates_parent_state()
	}

	/// The values in `style` of these props that are drawn and not laid out, where those are not
	/// their own: where an entrance starts them from, or where an exit takes them.
	pub(crate) fn drawn_values(&self, style: &Style) -> wire::AnimatedValuesBuf {
		let mut values = wire::AnimatedValuesBuf::default();
		let style = self.lower_shown(style);
		for (own, there) in iter::zip(self.props(), self.props_with_style(&style)) {
			if own != there && wire::AnimatedProp::DRAWN.contains(&there.id()) {
				values.push(
					&wire::AnimatedProp::new(there).expect("a transition moves each drawn prop"),
				);
			}
		}
		values
	}

	/// These props for a node that has the style `exit` where its exit goes, if it has an exit.
	pub(crate) fn with_exit(mut self, exit: Option<&Style>) -> Self {
		self.exit = exit.map_or_default(|exit| self.drawn_values(exit));
		self
	}

	/// These props for a list that lays its rows out from the end `alignment`.
	pub(crate) fn with_list_alignment(mut self, alignment: wire::ListAlignment) -> Self {
		self.list_alignment = alignment;
		self
	}

	/// These props for a list that lays its rows out and shows that it refreshes as `layout` says,
	/// and that the user can pull to refresh if `refreshable`.
	pub(crate) fn with_list_layout(mut self, layout: ListLayout, refreshable: bool) -> Self {
		if let Some(estimate) = layout.row_height_estimate {
			self.list.row_height_estimate = estimate.into();
		}
		self.list.axis = layout.axis;
		self.list.lanes = layout.lanes;
		self.list.staggered = layout.staggered;
		self.list.refreshable = refreshable;
		self.list.refreshing = layout.refreshing;
		self.list.refresh_offset = layout.refresh_offset.into();
		self.list.refresh_color = layout.refresh_color.map(rgba);
		self.list.refresh_container_color = layout.refresh_container_color.map(rgba);
		self.list.paged = layout.paged;
		self.list.animated = layout.animated;
		self.sticky_headers = layout.sticky_headers;
		self.full_span_rows = layout.full_span_items;
		self.reorderable_rows = layout.reorderable_items;
		self.refresh_label = layout.refresh_label;
		self
	}

	/// These props for a list whose items the user can drag to reorder it if `reorderable`.
	pub(crate) fn with_list_reorderable(mut self, reorderable: bool) -> Self {
		self.list.reorderable = reorderable;
		self
	}

	/// These props for a node that can take input focus if `focusable`.
	pub(crate) fn with_focusable(mut self, focusable: bool) -> Self {
		self.focusable = focusable;
		self
	}

	/// These props for a node that comes in the tab order at `place`.
	pub(crate) fn with_tab_place(mut self, place: TabPlace) -> Self {
		self.tab_place = place;
		self
	}

	pub(crate) fn tab_place(&self) -> TabPlace {
		self.tab_place
	}

	/// These props for a node that tells accessibility services what `accessibility` says, and
	/// whose range they can set and move a step if `adjustable`.
	pub(crate) fn with_accessibility(
		mut self, accessibility: Accessibility, adjustable: bool,
	) -> Self {
		self.accessibility = accessibility;
		self.adjustable = adjustable;
		self
	}

	/// These props for a node that accessibility services can dismiss if `dismissable`.
	pub(crate) fn with_dismissable(mut self, dismissable: bool) -> Self {
		self.dismissable = dismissable;
		self
	}

	/// These props for a node whose frame the host reports if `reports_layout`.
	pub(crate) fn with_reports_layout(mut self, reports_layout: bool) -> Self {
		self.reports_layout = reports_layout;
		self
	}

	/// These props for a node whose place in the window the host reports if `reports`.
	pub(crate) fn with_reports_layout_in_window(mut self, reports: bool) -> Self {
		self.reports_layout_in_window = reports;
		self
	}

	/// These props for a node that the host draws in the place of the inline image whose run
	/// starts at `at`, if any, in UTF-16 code units of the text of its parent's first child.
	pub(crate) fn with_inline_at(mut self, at: Option<u32>) -> Self {
		self.inline_at = at;
		self
	}

	/// These props for a canvas node that draws `list`.
	pub(crate) fn with_display_list(mut self, list: wire::DisplayListBuf) -> Self {
		self.display_list = list;
		self
	}

	/// These props for a node whose back listeners come at `back_handler` in the order that the
	/// window's were given in, if it has any.
	pub(crate) fn with_back_handler(mut self, back_handler: Option<u32>) -> Self {
		self.back_handler = back_handler;
		self
	}

	pub(crate) fn back_handler(&self) -> Option<u32> {
		self.back_handler
	}

	/// These props for a node whose view takes touches in a box at least `touch_target` wide and
	/// tall.
	pub(crate) fn with_touch_target(mut self, touch_target: Option<Pixels>) -> Self {
		self.touch_target = touch_target.map_or(0., f32::from);
		self
	}

	/// These props for a node whose view is cut to `clip_shape`, if it is cut.
	pub(crate) fn with_clip_shape(mut self, clip_shape: Option<wire::OutlineBuf>) -> Self {
		self.clip_shape = clip_shape;
		self
	}

	/// These props for a node that the host pads by the safe area at the sides
	/// `safe_area_padding`.
	pub(crate) fn with_safe_area_padding(mut self, safe_area_padding: wire::Sides) -> Self {
		self.safe_area_padding = safe_area_padding;
		self
	}

	/// These props for a node whose props move to each new value as `transitions` say, a later
	/// one for a prop replacing an earlier one.
	pub(crate) fn with_transitions(mut self, transitions: &[(Animated, Timing)]) -> Self {
		let mut given: Vec<(Animated, Timing)> = Vec::new();
		for &(animated, timing) in transitions {
			match given.iter_mut().find(|(earlier, _)| *earlier == animated) {
				Some(earlier) => earlier.1 = timing,
				None => given.push((animated, timing)),
			}
		}
		given.sort_by_key(|&(animated, _)| animated);
		self.transitions = wire::TransitionsBuf::default();
		for (animated, timing) in given {
			let timing = timing.to_wire();
			for &prop in animated.props() {
				self.transitions.push(&wire::Transition { prop, timing });
			}
		}
		self
	}

	/// These props for a node that the host pads by the keyboard if `avoids_keyboard`.
	pub(crate) fn with_avoids_keyboard(mut self, avoids_keyboard: bool) -> Self {
		self.avoids_keyboard = avoids_keyboard;
		self
	}

	/// These props for a node whose view takes what reaches it if `occludes`.
	pub(crate) fn with_occludes(mut self, occludes: bool) -> Self {
		self.occludes = occludes;
		self
	}

	/// These props for a node that lifts the row of a reorderable list that it is in at a touch if
	/// `drag_handle`.
	pub(crate) fn with_drag_handle(mut self, drag_handle: bool) -> Self {
		self.drag_handle = drag_handle;
		self
	}

	/// The driven values that the props follow, the node's scrolls move, it presses, it drags, it
	/// pinches or its back gesture moves.
	pub(crate) fn values(&self) -> impl Iterator<Item = &Entity<DrivenValue>> {
		let bound = self.bindings.iter().flat_map(NodeBinding::values);
		bound
			.chain(self.scroll_link.values())
			.chain(self.presses.values())
			.chain(self.drag.iter().flat_map(NodeDrag::values))
			.chain(self.pinch.iter().flat_map(NodePinch::values))
			.chain(self.back_value.values())
	}

	/// These props with the props of `bindings` following driven values.
	pub(crate) fn with_bindings(mut self, bindings: Vec<NodeBinding>) -> Self {
		self.bindings = bindings;
		self
	}

	/// These props for a node whose frame is the one `tracked` names, if it names one, and whose
	/// props take their lengths from frames as `lengths` say.
	pub(crate) fn with_frames(
		mut self, tracked: Option<wire::FrameId>, lengths: &[wire::FrameLength],
	) -> Self {
		self.tracked_frame = tracked;
		self.frame_lengths = wire::FrameLengthsBuf::default();
		for length in lengths {
			self.frame_lengths.push(length);
		}
		self
	}

	/// The values that the node's scrolls move.
	pub(crate) fn scroll_link(&self) -> &NamedValues {
		&self.scroll_link
	}

	/// The props that only a list reads, but for its alignment.
	pub(crate) fn list(&self) -> ListProps {
		self.list
	}

	/// The rows that head the sections of a list.
	pub(crate) fn sticky_headers(&self) -> wire::RowIndices<'_> {
		self.sticky_headers.as_records()
	}

	/// These props for a node whose scrolls move the values of `link`.
	pub(crate) fn with_scroll_link(mut self, link: NamedValues) -> Self {
		self.scroll_link = link;
		self
	}

	/// These props for a node that settles at `offsets` as it scrolls sideways.
	pub(crate) fn with_scroll_snap(mut self, offsets: &[f32]) -> Self {
		let mut snap = wire::SnapPointsBuf::default();
		for offset in offsets {
			snap.push(offset);
		}
		self.scroll_snap = snap;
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
		self.long_pressable = own || around.is_some();
		if let Some(label) = around {
			self.accessibility.long_press_label = label.clone();
		}
		self.double_tappable = !listeners.double_tap.is_empty();
		if own && listeners.click.is_empty() && !self.double_tappable && !clicked_around {
			self.clickable = false;
			self.focusable = true;
		}
		self
	}

	/// These props for a node that declares `drag`, if it does.
	pub(crate) fn with_drag(mut self, drag: Option<NodeDrag>) -> Self {
		self.drag = drag;
		self
	}

	/// These props for a node that declares `pinch`, if it does.
	pub(crate) fn with_pinch(mut self, pinch: Option<NodePinch>) -> Self {
		self.pinch = pinch;
		self
	}

	/// These props for a node whose back gesture moves the value of `value`, if it names one.
	pub(crate) fn with_back_value(mut self, value: NamedValues) -> Self {
		self.back_value = value;
		self
	}

	/// The URI that the host loads the image of an image node from, which is empty if there is none.
	pub(crate) fn image_source(&self) -> &SharedString {
		self.image.source.uri()
	}

	/// These props for an image node that shows the image at `source` as `style` has it.
	pub(crate) fn with_image(mut self, source: ImageLocation, style: &ImageStyle) -> Self {
		self.image = ImageProps {
			source,
			cache_policy: style.cache_policy,
			object_fit: object_fit(style.object_fit),
			grayscale: style.grayscale,
			source_rect: style.source_rect.map(|rect| wire::SourceRect {
				x: rect.origin.x.into(),
				y: rect.origin.y.into(),
				width: rect.size.width.into(),
				height: rect.size.height.into(),
			}),
			reports_load: style.has_replacement(),
		};
		self
	}

	/// These props for an SVG node that renders `svg` in `color`, or in the color that a binding
	/// gives it.
	pub(crate) fn with_svg(mut self, svg: SvgContent, color: Hsla) -> Self {
		self.svg = svg;
		self.text.color = rgba(color);
		self
	}

	/// Updates `Text` and `AccessibilityLabel` in place for a live text node and writes only the
	/// changed wire props directly without cloning `NodeProps` or diffing all props.
	pub(crate) fn write_live_text(
		&mut self, id: wire::NodeId, text: SharedString, accessibility_label: SharedString,
		writer: &mut wire::BatchWriter,
	) {
		debug_assert!(
			self.bindings
				.iter()
				.all(|b| b.prop() != PropId::Text && b.prop() != PropId::AccessibilityLabel),
			"live text props are never bound to driven values"
		);
		let text_changed = self.text.text != text;
		let label_changed = self.accessibility.label != accessibility_label;
		if !text_changed && !label_changed {
			return;
		}
		if text_changed {
			self.text.text = text;
		}
		if label_changed {
			self.accessibility.label = accessibility_label;
		}
		let text_change = text_changed.then(|| {
			if self.text.text.is_empty() {
				PropChange::Reset(PropId::Text)
			} else {
				PropChange::Set(Prop::Text(&self.text.text))
			}
		});
		let label_change = label_changed.then(|| {
			if self.accessibility.label.is_empty() {
				PropChange::Reset(PropId::AccessibilityLabel)
			} else {
				PropChange::Set(Prop::AccessibilityLabel(&self.accessibility.label))
			}
		});
		// `PropId::Text` precedes `PropId::AccessibilityLabel` in `PropId::ALL`.
		writer.set_props(id, [text_change, label_change].into_iter().flatten());
	}

	/// These props for a node that accessibility services read as `label` in place of its text,
	/// or as its text if `label` is empty.
	pub(crate) fn with_accessibility_label(mut self, label: SharedString) -> Self {
		self.accessibility.label = label;
		self
	}

	/// These props for a text input that `input` describes, whose state has `text` and whose text
	/// is in `style`. The input's text itself reaches the host by `SetText`, and only its runs by
	/// these props.
	pub(crate) fn with_text_input(
		mut self, input: &TextInput, text: StyledText, style: &TextStyle,
	) -> Self {
		self.text = TextProps::lower(text, &TextPresses::default(), style);
		self.text.text = SharedString::default();
		self.text.line_clamp = input.max_lines.map(host_lines);
		self.input = InputProps {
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
		};
		self
	}

	/// These props for an overlay that takes all input if `modal`, placed by `anchor` if it has
	/// one, `edge_margin` inside the area it is placed in, and mounted as the `order`th of the
	/// window's overlays.
	pub(crate) fn with_overlay(
		mut self, modal: bool, anchor: Option<Anchor>, edge_margin: Size<Pixels>, order: u32,
	) -> Self {
		self.overlay = OverlayProps {
			modal,
			anchor_side: anchor.map(|anchor| anchor.side),
			anchor_align: anchor.map_or(wire::AnchorAlign::Start, |anchor| anchor.align),
			edge_margin_x: edge_margin.width.into(),
			edge_margin_y: edge_margin.height.into(),
			order,
		};
		self
	}

	/// These props for a native view node of `native_view`.
	pub(crate) fn with_native_view(mut self, native_view: NativeViewProps) -> Self {
		self.native_view = native_view;
		self
	}

	/// The key of the node's native view, which is empty for none.
	pub(crate) fn native_view_key(&self) -> &str {
		&self.native_view.key
	}

	/// These props for a node that a developer knows as `name`.
	pub(crate) fn with_debug_name(mut self, name: SharedString) -> Self {
		self.debug_name = name;
		self
	}

	pub(crate) fn clickable(&self) -> bool {
		self.clickable
	}

	/// Whether Android presses the node's view itself, as it does one that is clickable or that it
	/// reports long presses on.
	pub(crate) fn pressed_itself(&self) -> bool {
		self.clickable || self.long_pressable
	}

	/// The label of the node's long presses, if the host reports them.
	pub(crate) fn long_pressed_with(&self) -> Option<&SharedString> {
		self.long_pressable
			.then_some(&self.accessibility.long_press_label)
	}

	pub(crate) fn occludes(&self) -> bool {
		self.occludes
	}

	/// Whether the node is hidden or gone from the layout, and with it what is in it.
	pub(crate) fn hides(&self) -> bool {
		self.style.hidden || self.style.display == wire::Display::None
	}

	/// These props with the ones a text node's content and resolved `style` decide replaced.
	pub(crate) fn with_text(
		&self, text: StyledText, presses: &TextPresses, style: &TextStyle,
	) -> Self {
		Self {
			style: self.style.clone(),
			text: TextProps::lower(text, presses, style),
			clickable: self.clickable,
			long_pressable: self.long_pressable,
			double_tappable: self.double_tappable,
			ripple: self.ripple,
			pointer_events: self.pointer_events,
			list_alignment: self.list_alignment,
			list: self.list,
			image: self.image.clone(),
			focusable: self.focusable,
			svg: self.svg.clone(),
			input: self.input.clone(),
			native_view: self.native_view.clone(),
			accessibility: self.accessibility.clone(),
			adjustable: self.adjustable,
			dismissable: self.dismissable,
			reports_layout: self.reports_layout,
			reports_layout_in_window: self.reports_layout_in_window,
			inline_at: self.inline_at,
			display_list: self.display_list.clone(),
			back_handler: self.back_handler,
			safe_area_padding: self.safe_area_padding,
			touch_target: self.touch_target,
			clip_shape: self.clip_shape.clone(),
			transitions: self.transitions.clone(),
			pressed: self.pressed.clone(),
			focus: self.focus.clone(),
			hover: self.hover.clone(),
			tab_place: self.tab_place,
			exit: self.exit.clone(),
			avoids_keyboard: self.avoids_keyboard,
			occludes: self.occludes,
			drag_handle: self.drag_handle,
			bindings: self.bindings.clone(),
			scroll_link: self.scroll_link.clone(),
			scroll_snap: self.scroll_snap.clone(),
			presses: self.presses.clone(),
			drag: self.drag.clone(),
			pinch: self.pinch.clone(),
			back_value: self.back_value.clone(),
			overlay: self.overlay,
			tracked_frame: self.tracked_frame,
			frame_lengths: self.frame_lengths.clone(),
			sticky_headers: self.sticky_headers.clone(),
			full_span_rows: self.full_span_rows.clone(),
			reorderable_rows: self.reorderable_rows.clone(),
			refresh_label: self.refresh_label.clone(),
			debug_name: self.debug_name.clone(),
		}
	}

	/// The entries of the `SetProps` that takes a node from `old` to these props, in prop id
	/// order, or `None` if no wire prop changes, as where only what decides how the node shows
	/// focus does. A prop that is back at its value in `default` is reset.
	pub(crate) fn changes_from<'new>(
		&'new self, old: &Self, default: &Self,
	) -> Option<impl Iterator<Item = PropChange<'new>>> {
		let others = iter::zip(old.entries(), default.props());
		let mut changes = iter::zip(self.entries(), others)
			.filter(|(new, (old, _))| new != old)
			.map(|(new, (_, default))| match new {
				Entry::Bound(binding) => binding.change(),
				Entry::Fixed(new) if new == default => PropChange::Reset(new.id()),
				Entry::Fixed(new) => PropChange::Set(new),
			})
			.peekable();
		changes.peek().is_some().then_some(changes)
	}

	/// What gives each wire prop its value, in prop id order.
	fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
		self.props().map(|prop| {
			let id = prop.id();
			match self.bindings.iter().find(|binding| binding.prop() == id) {
				Some(binding) => Entry::Bound(binding),
				None => Entry::Fixed(prop),
			}
		})
	}

	fn props(&self) -> impl Iterator<Item = Prop<'_>> {
		self.props_with_style(&self.style)
	}

	/// These props with the ones of `style` in place of their own, in prop id order. They are
	/// made one at a time: an array of them all takes tens of kilobytes, which a debug build
	/// copies into each frame that the array or an iterator holding it is moved through.
	fn props_with_style<'props>(
		&'props self, style: &'props StyleProps,
	) -> impl Iterator<Item = Prop<'props>> {
		PropId::ALL.iter().map(move |&id| self.prop(id, style))
	}

	/// The prop `id` of these props, with the ones of `style` in place of their own.
	#[expect(
		clippy::too_many_lines,
		reason = "the match names each prop of the wire on a line of its own"
	)]
	fn prop<'props>(&'props self, id: PropId, style: &'props StyleProps) -> Prop<'props> {
		let Self {
			style: _,
			text,
			clickable,
			long_pressable,
			double_tappable,
			ripple,
			pointer_events,
			list_alignment,
			list,
			image,
			focusable,
			svg,
			input,
			native_view,
			accessibility,
			adjustable,
			dismissable,
			reports_layout,
			reports_layout_in_window,
			inline_at,
			display_list,
			back_handler,
			safe_area_padding,
			touch_target,
			clip_shape,
			transitions,
			pressed,
			focus,
			hover,
			tab_place,
			exit,
			avoids_keyboard,
			occludes,
			drag_handle,
			bindings: _,
			scroll_link,
			scroll_snap,
			presses,
			drag,
			pinch,
			back_value,
			overlay,
			tracked_frame,
			frame_lengths,
			sticky_headers,
			full_span_rows,
			reorderable_rows,
			refresh_label,
			debug_name,
		} = self;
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
			PropId::Text => Prop::Text(&text.text),
			PropId::TextColor => Prop::TextColor(text.color),
			PropId::TextSize => Prop::TextSize(text.size),
			PropId::Clickable => Prop::Clickable(*clickable),
			PropId::PointerEvents => Prop::PointerEvents(*pointer_events),
			PropId::FlexShrink => Prop::FlexShrink(style.flex_shrink),
			PropId::ListAlignment => Prop::ListAlignment(*list_alignment),
			PropId::FontWeight => Prop::FontWeight(text.weight),
			PropId::FontItalic => Prop::FontItalic(text.italic),
			PropId::FontFamily => Prop::FontFamily(&text.family),
			PropId::LineHeight => Prop::LineHeight(text.line_height),
			PropId::TextAlign => Prop::TextAlign(text.align),
			PropId::TextWrap => Prop::TextWrap(text.wrap),
			PropId::TextEllipsis => Prop::TextEllipsis(text.ellipsis),
			PropId::LineClamp => Prop::LineClamp(text.line_clamp),
			PropId::Underline => Prop::Underline(text.underline),
			PropId::Strikethrough => Prop::Strikethrough(text.strikethrough),
			PropId::TextBackground => Prop::TextBackground(text.background),
			PropId::TextRuns => Prop::TextRuns(text.runs.as_runs()),
			PropId::ImageCachePolicy => Prop::ImageCachePolicy(image.cache_policy),
			PropId::ImageSource => Prop::ImageSource(image.source.uri()),
			PropId::ObjectFit => Prop::ObjectFit(image.object_fit),
			PropId::Grayscale => Prop::Grayscale(image.grayscale),
			PropId::ImageSourceRect => Prop::ImageSourceRect(image.source_rect),
			PropId::SvgDocument => Prop::SvgDocument(match svg {
				SvgContent::Document(document) => document,
				SvgContent::None | SvgContent::Path(_) => "",
			}),
			PropId::SvgPath => Prop::SvgPath(match svg {
				SvgContent::Path(path) => Some(wire::SvgPath {
					min_x: path.min_x,
					min_y: path.min_y,
					width: path.width,
					height: path.height,
					data: &path.data,
				}),
				SvgContent::None | SvgContent::Document(_) => None,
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
			PropId::Opacity => Prop::Opacity(style.opacity),
			PropId::BoxShadows => Prop::BoxShadows(style.box_shadows.as_records()),
			PropId::Hidden => Prop::Hidden(style.hidden),
			PropId::Focusable => Prop::Focusable(*focusable),
			PropId::Hint => Prop::Hint(&input.hint),
			PropId::MultiLine => Prop::MultiLine(input.multi_line),
			PropId::InputType => Prop::InputType(input.input_type),
			PropId::ImeAction => Prop::ImeAction(input.ime_action),
			PropId::BackHandler => Prop::BackHandler(*back_handler),
			PropId::CursorColor => Prop::CursorColor(input.cursor_color),
			PropId::SelectionColor => Prop::SelectionColor(input.selection_color),
			PropId::ReadOnly => Prop::ReadOnly(input.read_only),
			PropId::InputDisabled => Prop::InputDisabled(input.disabled),
			PropId::AvoidKeyboard => Prop::AvoidKeyboard(*avoids_keyboard),
			PropId::ScrollValues => Prop::ScrollValues(scroll_link.ids()),
			PropId::PressValues => Prop::PressValues(presses.ids()),
			PropId::Drag => Prop::Drag(drag.as_ref().map(NodeDrag::wire)),
			PropId::BackValue => Prop::BackValue(back_value.ids().iter().next()),
			PropId::StateDescription => Prop::StateDescription(&accessibility.state_description),
			PropId::SelectableGroup => Prop::SelectableGroup(accessibility.selectable_group),
			PropId::Focused => Prop::Focused(focus.shown.as_records()),
			PropId::DuplicatesParentState => {
				Prop::DuplicatesParentState(focus.duplicates_parent_state())
			}
			PropId::DefaultFocusHighlight => Prop::DefaultFocusHighlight(focus.default_highlight()),
			PropId::Occlude => Prop::Occlude(*occludes),
			PropId::DragHandle => Prop::DragHandle(*drag_handle),
			PropId::LongPressable => Prop::LongPressable(*long_pressable),
			PropId::DoubleTappable => Prop::DoubleTappable(*double_tappable),
			PropId::DragAcross => {
				Prop::DragAcross(drag.as_ref().and_then(NodeDrag::across).map(NodeDrag::wire))
			}
			PropId::TabIndex => Prop::TabIndex(tab_place.index()),
			PropId::TabGroup => Prop::TabGroup(tab_place.group),
			PropId::TabStop => Prop::TabStop(tab_place.stop.unwrap_or(true)),
			PropId::Pinch => Prop::Pinch(pinch.as_ref().map(NodePinch::wire)),
			PropId::Hovered => Prop::Hovered(hover.shown.as_records()),
			PropId::ReportsHover => Prop::ReportsHover(hover.reported),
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
			PropId::SafeAreaPadding => Prop::SafeAreaPadding(*safe_area_padding),
			PropId::TranslateX => Prop::TranslateX(style.translate_x),
			PropId::TranslateY => Prop::TranslateY(style.translate_y),
			// An element gives these only through frame lengths.
			PropId::TranslateXRelativeTo => Prop::TranslateXRelativeTo(None),
			PropId::TranslateYRelativeTo => Prop::TranslateYRelativeTo(None),
			PropId::ScaleX => Prop::ScaleX(style.scale_x),
			PropId::ScaleY => Prop::ScaleY(style.scale_y),
			PropId::Rotation => Prop::Rotation(style.rotation),
			PropId::Transitions => Prop::Transitions(transitions.as_records()),
			PropId::Pressed => Prop::Pressed(pressed.as_records()),
			PropId::Exit => Prop::Exit(exit.as_records()),
			PropId::TouchTarget => Prop::TouchTarget(*touch_target),
			PropId::Elevation => Prop::Elevation(style.elevation),
			PropId::OverflowX => Prop::OverflowX(style.overflow_x),
			PropId::OverflowY => Prop::OverflowY(style.overflow_y),
			PropId::BorderOverlay => Prop::BorderOverlay(style.border_overlay),
			PropId::AccessibilityError => {
				Prop::AccessibilityError(accessibility.error.as_ref().map(SharedString::as_ref))
			}
			PropId::AccessibilityHidden => Prop::AccessibilityHidden(accessibility.hidden),
			PropId::HintColor => Prop::HintColor(input.hint_color),
			PropId::BorderGapEdge => Prop::BorderGapEdge(style.border_gap_edge),
			PropId::BorderGapStart => Prop::BorderGapStart(style.border_gap_start),
			PropId::BorderGapLength => Prop::BorderGapLength(style.border_gap_length),
			PropId::ReportsImageLoad => Prop::ReportsImageLoad(image.reports_load),
			PropId::AutoMirrored => Prop::AutoMirrored(style.auto_mirrored),
			PropId::BackgroundGradient => Prop::BackgroundGradient(style.background_gradient),
			PropId::ClipShape => {
				Prop::ClipShape(clip_shape.as_ref().map(wire::OutlineBuf::as_outline))
			}
			PropId::Blur => Prop::Blur(style.blur),
			PropId::AutofillHints => Prop::AutofillHints(&input.autofill_hints),
			PropId::ClickableRanges => Prop::ClickableRanges(text.clickable.as_records()),
			PropId::LongPressRanges => Prop::LongPressRanges(text.long_pressable.as_records()),
			PropId::Selectable => Prop::Selectable(text.selectable),
			PropId::TestTag => Prop::TestTag(&accessibility.test_tag),
			PropId::InputMask => Prop::InputMask(&input.mask),
			PropId::InlineAt => Prop::InlineAt(*inline_at),
			PropId::DebugName => Prop::DebugName(debug_name),
			PropId::ScrollbarColor => Prop::ScrollbarColor(style.scrollbar_color),
			PropId::ClickLabel => Prop::ClickLabel(&accessibility.click_label),
			PropId::LongPressLabel => Prop::LongPressLabel(&accessibility.long_press_label),
			PropId::NativeViewName => Prop::NativeViewName(&native_view.name),
			PropId::Ripple => Prop::Ripple(*ripple),
			PropId::OverlayModal => Prop::OverlayModal(overlay.modal),
			PropId::AnchorSide => Prop::AnchorSide(overlay.anchor_side),
			PropId::AnchorAlign => Prop::AnchorAlign(overlay.anchor_align),
			PropId::OverlayOrder => Prop::OverlayOrder(overlay.order),
			PropId::OverlayEdgeMarginX => Prop::OverlayEdgeMarginX(overlay.edge_margin_x),
			PropId::OverlayEdgeMarginY => Prop::OverlayEdgeMarginY(overlay.edge_margin_y),
			PropId::NativeViewArguments => Prop::NativeViewArguments(&native_view.arguments),
			PropId::AccessibilityLabel => Prop::AccessibilityLabel(&accessibility.label),
			PropId::AccessibilityRole => Prop::AccessibilityRole(accessibility.role),
			PropId::Checked => Prop::Checked(accessibility.checked),
			PropId::Selected => Prop::Selected(accessibility.selected),
			PropId::Expanded => Prop::Expanded(accessibility.expanded),
			PropId::Disabled => Prop::Disabled(accessibility.disabled),
			PropId::ValueRange => Prop::ValueRange(accessibility.range),
			PropId::Adjustable => Prop::Adjustable(*adjustable),
			PropId::LiveRegion => Prop::LiveRegion(accessibility.live_region),
			PropId::ReportsLayout => Prop::ReportsLayout(*reports_layout),
			PropId::ReportsLayoutInWindow => Prop::ReportsLayoutInWindow(*reports_layout_in_window),
			PropId::DisplayList => Prop::DisplayList(display_list.as_list()),
			PropId::LetterSpacing => Prop::LetterSpacing(text.letter_spacing),
			PropId::PaneTitle => Prop::PaneTitle(&accessibility.pane_title),
			PropId::Dismissable => Prop::Dismissable(*dismissable),
			PropId::TrackedFrame => Prop::TrackedFrame(*tracked_frame),
			PropId::FrameLengths => Prop::FrameLengths(frame_lengths.as_records()),
			PropId::RowHeightEstimate => Prop::RowHeightEstimate(list.row_height_estimate),
			PropId::ListAxis => Prop::ListAxis(list.axis),
			PropId::ListLanes => Prop::ListLanes(list.lanes),
			PropId::ListStaggered => Prop::ListStaggered(list.staggered),
			PropId::ListRefreshable => Prop::ListRefreshable(list.refreshable),
			PropId::ListRefreshing => Prop::ListRefreshing(list.refreshing),
			PropId::ListRefreshOffset => Prop::ListRefreshOffset(list.refresh_offset),
			PropId::ListRefreshColor => Prop::ListRefreshColor(list.refresh_color),
			PropId::ListRefreshContainerColor => {
				Prop::ListRefreshContainerColor(list.refresh_container_color)
			}
			PropId::ListStickyHeaders => Prop::ListStickyHeaders(sticky_headers.as_records()),
			PropId::ListFullSpanRows => Prop::ListFullSpanRows(full_span_rows.as_records()),
			PropId::NativeViewKey => Prop::NativeViewKey(&native_view.key),
			PropId::ListPaged => Prop::ListPaged(list.paged),
			PropId::ListAnimated => Prop::ListAnimated(list.animated),
			PropId::ListReorderable => Prop::ListReorderable(list.reorderable),
			PropId::ListReorderableRows => Prop::ListReorderableRows(reorderable_rows.as_records()),
			PropId::ListRefreshLabel => Prop::ListRefreshLabel(refresh_label),
			PropId::ScrollSnapOffsets => Prop::ScrollSnapOffsets(scroll_snap.as_records()),
		}
	}
}

impl Default for NodeProps {
	/// The value each prop has on the host until it is set, and again after it is reset.
	fn default() -> Self {
		Self {
			style: StyleProps::lower(&Style::default()),
			text: TextProps::lower(
				StyledText::new(""),
				&TextPresses::default(),
				&TextStyle::default(),
			),
			clickable: false,
			long_pressable: false,
			double_tappable: false,
			ripple: None,
			pointer_events: wire::PointerEvents::None,
			list_alignment: wire::ListAlignment::Top,
			list: ListProps {
				row_height_estimate: 48.,
				axis: wire::Axis::Vertical,
				lanes: 1,
				staggered: false,
				refreshable: false,
				refreshing: false,
				refresh_offset: 0.,
				refresh_color: None,
				refresh_container_color: None,
				paged: false,
				animated: false,
				reorderable: false,
			},
			image: ImageProps {
				source: ImageLocation::default(),
				cache_policy: wire::ImageCachePolicy::MemoryAndDisk,
				object_fit: wire::ObjectFit::Contain,
				grayscale: false,
				source_rect: None,
				reports_load: false,
			},
			focusable: false,
			svg: SvgContent::None,
			input: InputProps {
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
			},
			native_view: NativeViewProps::default(),
			accessibility: Accessibility::default(),
			adjustable: false,
			dismissable: false,
			reports_layout: false,
			reports_layout_in_window: false,
			inline_at: None,
			display_list: wire::DisplayListBuf::default(),
			back_handler: None,
			safe_area_padding: wire::Sides::NONE,
			touch_target: 0.,
			clip_shape: None,
			transitions: wire::TransitionsBuf::default(),
			pressed: wire::AnimatedValuesBuf::default(),
			focus: FocusProps::default(),
			hover: HoverProps::default(),
			tab_place: TabPlace::default(),
			exit: wire::AnimatedValuesBuf::default(),
			avoids_keyboard: false,
			occludes: false,
			drag_handle: false,
			bindings: Vec::new(),
			scroll_link: NamedValues::default(),
			scroll_snap: wire::SnapPointsBuf::default(),
			presses: NamedValues::default(),
			drag: None,
			pinch: None,
			back_value: NamedValues::default(),
			overlay: OverlayProps {
				modal: false,
				anchor_side: None,
				anchor_align: wire::AnchorAlign::Start,
				edge_margin_x: 0.,
				edge_margin_y: 0.,
				order: 0,
			},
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

impl StyleProps {
	fn lower(style: &Style) -> Self {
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
			background: background(style.background.as_ref()),
			background_gradient: style
				.background
				.as_ref()
				.and_then(|Fill::Color(background)| gradient(background)),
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
			opacity: style.opacity.map_or(1., opacity),
			box_shadows: box_shadows(&style.box_shadow),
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
			scrollbar_color: style.scrollbar_color.map(rgba),
			overflow_x: overflow(style.overflow.x),
			overflow_y: overflow(style.overflow.y),
			border_overlay: style.border_overlay,
			border_gap_edge: edge(style.border_gap_edge),
			border_gap_start: dp(style.border_gap_start),
			border_gap_length: dp(style.border_gap_length),
			auto_mirrored: style.auto_mirrored,
		}
	}
}

impl TextProps {
	fn lower(text: StyledText, presses: &TextPresses, style: &TextStyle) -> Self {
		let selectable = text.selectable;
		let (text, runs, images) = text.into_runs(style);
		let clickable = ranges_to_utf16(&text, presses.clickable());
		let long_pressable = ranges_to_utf16(&text, presses.long_pressable());
		let size = dp(style.font_size);
		let mut props = Self {
			text,
			color: rgba(style.color),
			size,
			weight: style.font_weight.0,
			italic: style.font_style != FontStyle::Normal,
			family: style.font_family.clone(),
			line_height: times_size(style.line_height, size),
			letter_spacing: times_size(style.letter_spacing, size),
			align: match style.text_align {
				TextAlign::Left => wire::TextAlign::Start,
				TextAlign::Center => wire::TextAlign::Center,
				TextAlign::Right => wire::TextAlign::End,
			},
			wrap: style.white_space == WhiteSpace::Normal,
			ellipsis: style.text_overflow.is_some(),
			line_clamp: style.line_clamp.map(host_lines),
			underline: style.underline.is_some(),
			strikethrough: style.strikethrough.is_some(),
			background: text_background(style.background_color),
			runs: wire::TextRunsBuf::default(),
			clickable,
			long_pressable,
			selectable,
			images: images
				.iter()
				.map(|(_, image)| image.source.location())
				.collect(),
			paint_images: runs
				.iter()
				.flatten()
				.filter_map(|run| run.paint.as_ref()?.image_source())
				.map(ImageSource::location)
				.collect(),
		};
		let own = [style.to_run(props.text.len())];
		props.runs = props.lower_runs(runs.as_deref().unwrap_or(&own), &images);
		props
	}

	/// The parts of `runs`, which are as long as the text together, that are not in the text's
	/// own style, each with what it has of another, and `images` in the place of the parts of the
	/// text they take, each at its location in the props. A part of a run that an image takes is not
	/// sent. A run's paint image is at its location in the props.
	fn lower_runs(
		&self, runs: &[TextRun], images: &[(Range<usize>, InlineImage)],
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
		let mut images = images.iter().zip(&self.images).peekable();
		let mut paint_images = self.paint_images.iter();
		let mut start = 0;
		for run in runs {
			let end = start + run.len;
			let stops = run.paint.as_ref().map(TextPaint::wire_stops);
			let paint = run
				.paint
				.as_ref()
				.zip(stops.as_ref())
				.map(|(paint, stops)| {
					let source = match paint.image_source() {
						Some(_) => paint_images
							.next()
							.expect("the props keep the location of each paint's image")
							.uri(),
						None => "",
					};
					paint.to_wire(stops, source)
				});
			let shadows = wire_shadows(&run.shadows);
			let unstyled = wire::TextRun::new(0, 0);
			let style = wire::TextRun {
				text_color: other_than(&self.color, rgba(run.color)),
				text_background: other_than(
					&self.background,
					text_background(run.background_color),
				),
				font_weight: other_than(&self.weight, run.font.weight.0),
				font_italic: other_than(&self.italic, run.font.style != FontStyle::Normal),
				font_family: other_than(&self.family.as_str(), run.font.family.as_str()),
				underline: other_than(&self.underline, run.underline.is_some()),
				strikethrough: other_than(&self.strikethrough, run.strikethrough.is_some()),
				paint,
				shadows: shadows.as_records(),
				..unstyled
			};
			let mut from = start;
			while from < end {
				match images.peek() {
					Some(((range, image), location)) if range.start <= from => {
						if range.start == from {
							lowered.push(&wire::TextRun {
								image: Some(image.to_wire(location.uri())),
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
						let to = next.map_or(end, |((range, _), _)| range.start.min(end));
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

/// What a node does with what is past its edges along an axis. An axis that scrolls is sent as
/// hidden, which it is to layout and to drawing: the node's kind is what has it scroll.
fn overflow(overflow: Overflow) -> wire::Overflow {
	match overflow {
		Overflow::Visible => wire::Overflow::Visible,
		Overflow::Clip => wire::Overflow::Clip,
		Overflow::Hidden | Overflow::Scroll => wire::Overflow::Hidden,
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

fn length(length: Length) -> wire::Length {
	match length {
		Length::Auto => wire::Length::Auto,
		Length::Definite(length) => definite_length(length).into(),
	}
}

pub(crate) fn definite_length(length: DefiniteLength) -> wire::DefiniteLength {
	match length {
		DefiniteLength::Absolute(length) => wire::DefiniteLength::Dp(dp(length)),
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

fn box_shadows(shadows: &[BoxShadow]) -> wire::BoxShadowsBuf {
	let mut lowered = wire::BoxShadowsBuf::default();
	for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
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
pub(crate) fn times_size(length: DefiniteLength, size: f32) -> f32 {
	match length {
		DefiniteLength::Fraction(fraction) => fraction,
		DefiniteLength::Absolute(_) if size == 0. => 0.,
		DefiniteLength::Absolute(length) => dp(length) / size,
	}
}

pub(crate) fn dp(length: AbsoluteLength) -> f32 {
	length.to_pixels(REM_SIZE).into()
}

pub(crate) fn rgba(color: Hsla) -> wire::Rgba {
	let Rgba { r, g, b, a } = color.into();
	wire::Rgba(u32::from_be_bytes([r, g, b, a].map(channel)))
}

/// Rounds to the nearest of a channel's 256 steps. GPUI's `u32::from(Rgba)` truncates, which
/// darkens a color that was converted through `Hsla` by a step.
fn channel(value: f32) -> u8 {
	#[expect(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "the value is clamped to 0..=255 first"
	)]
	let step = (value.clamp(0., 1.) * 255.).round() as u8;
	step
}

fn background(fill: Option<&Fill>) -> wire::Rgba {
	fill.map_or(rgba(transparent_black()), |Fill::Color(background)| {
		solid(background)
	})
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

/// The gradient that `background` is, if it is one, with the stop nearer its start first. One that
/// a number of is not finite, which Android throws on, fills nothing.
pub(crate) fn gradient(background: &Background) -> Option<wire::Gradient> {
	let angle_or_radius = background.gradient_angle_or_pattern_height;
	let (kind, angle, radius) = match background.tag {
		BackgroundTag::Solid | BackgroundTag::PatternSlash | BackgroundTag::Checkerboard => {
			return None;
		}
		BackgroundTag::LinearGradient => (wire::GradientKind::Linear, angle_or_radius, 0.),
		BackgroundTag::RadialGradient => (wire::GradientKind::Radial, 0., angle_or_radius),
	};
	let center = background.gradient_center;
	let [from, to] = background.colors;
	let (start, end) = if from.percentage <= to.percentage {
		(from, to)
	} else {
		(to, from)
	};
	let numbers = [
		angle_or_radius,
		center.x,
		center.y,
		start.percentage,
		end.percentage,
	];
	numbers
		.into_iter()
		.all(f32::is_finite)
		.then(|| wire::Gradient {
			kind,
			angle,
			center_x: center.x,
			center_y: center.y,
			radius,
			start: start.percentage,
			start_color: rgba(start.color),
			end: end.percentage,
			end_color: rgba(end.color),
		})
}

#[cfg(test)]
mod tests {
	use super::*;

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
}
