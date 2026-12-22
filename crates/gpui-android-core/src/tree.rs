mod canvas;
mod inherited_text;
mod list;
mod old_children;
mod overlay;
mod tab_stops;
mod values;

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;
use std::{iter, mem, vec};

use canvas::Canvas;
use gpui_android_wire::{
	AnimatedValues, Axis, BatchWriter, DisplayListBuf, ImageLoad, ListAlignment, NodeId, NodeKind,
	PointerEvents, Rows,
};
use gpui_util::collections::FxHashSet;
use inherited_text::InheritedText;
pub(crate) use list::ListScrolled;
use list::{List, OwnedAround, OwnedNearest, RowContext};
use old_children::{Key, OldChildren};
use overlay::{FocusMoves, Overlay};
use refineable::Refineable;
use values::HostValues;

use crate::android::{
	Base, DrawingAround, DrivenValue, FrameHandle, InputNode, ListLayout, LiveText, NamedValues,
	NodeBinding, Notification, Overlay as OverlayElement, RenderCause, ReportedMetrics, ScrollSnap,
	TextBinding, TextInputState, Timing, ViewRender,
};
use crate::element::{
	CanvasNodeElement, ElementKind, ImgNodeElement, ListNodeElement, NativeViewNodeElement,
	NodeElement, PaintCanvas, RenderRows, RowCount, SvgNodeElement, index,
};
use crate::elements::{
	InteractivityExtras, PressedRanges, ScrollItem, ScrollLayout, SvgSource, TextPresses,
};
use crate::event_targets::{AddedFocus, EventTarget, EventTargets};
use crate::listeners::{ElementListener, Listeners};
use crate::node_props::{Focus, NodeProps, SvgContent};
use crate::tab_order::{Stacking, TabOrder};
use crate::text_layout::LaidText;
use crate::window::ElementStates;
use crate::{
	AnyElement, AnyView, App, Bounds, ElementId, Entity, EntityId, FocusHandle, ImageSource,
	ImageStyle, Interactivity, ListScrollEvent, ListState, Pixels, Point, ScrollAnchor,
	ScrollHandle, SharedString, Size, Style, StyleRefinement, StyledText, Window,
};

/// Pending row-release deletes accumulate until the next batch, or flush once this many nodes
/// await deletion so host memory stays bounded during rapid downward-only shrinking.
const DEFERRED_DELETE_HIGH_WATER: usize = 256;

/// What a list-only delta update changed that affects window focus, keys, or in-flight events.
#[derive(Debug, Default)]
pub(crate) struct ListDelta {
	/// Event targets before the delta update, only when a new row added a target
	/// with listeners for a mouse outside it.
	pub(crate) shown: Option<EventTargets>,
	pub(crate) focus_changed: bool,
	pub(crate) keys_changed: bool,
}

/// The node tree as the host has it after the last batch.
///
/// On every render the views that are out of date are rendered and what they return is compared
/// with it, and only the difference is written as ops.
#[derive(Debug)]
pub(crate) struct Tree {
	nodes: Nodes,
	/// The roots of the subtrees that the update in progress took out of the tree.
	removed: Vec<NodeId>,
	/// Lists whose wanted range has missing rows or whose `focus_shown_inside` needs rechecking.
	dirty_lists: Vec<NodeId>,
	/// Nodes already torn down in Rust (in parent-before-children order) awaiting wire `Delete`
	/// ops before their ids return to `nodes.free`.
	pending_deletes: Vec<NodeId>,
	/// Whether `pending_deletes` must flush in this turn rather than waiting for the next batch.
	urgent_deletes: bool,
	roots: Roots,
	default_props: NodeProps,
	/// The text style the root inherits.
	text: InheritedText,
	/// The nodes that the host reports events on, and the listeners the last update gave them.
	event_targets: EventTargets,
	/// How many times an element was given back listeners where its node had none.
	back_handlers: u32,
	values: HostValues,
	/// How many overlays were mounted.
	overlays: u32,
	/// Incremented whenever `update_lists` or `row_released` mutates a list's rows so cached
	/// subtrees containing lists know to refresh on the next `Commit::keep`.
	list_generation: u64,
}

/// The nodes that no node is around.
#[derive(Debug, Clone, Copy, Default)]
struct Roots {
	/// The place of the window's root view.
	view: Option<NodeId>,
	/// The overlay that holds the view of the window's prompt over everything else.
	prompt: Option<NodeId>,
}

#[derive(Debug, Default)]
struct Nodes {
	/// Indexed by [`NodeId`], as the host's registry is.
	slots: Vec<Option<Node>>,
	free: Vec<NodeId>,
	/// The nodes that scroll.
	scrolling: Vec<NodeId>,
	/// The nodes that are lists.
	lists: Vec<NodeId>,
	/// The nodes that are overlays.
	overlays: Vec<NodeId>,
	/// The nodes that show live texts.
	live_texts: BTreeSet<NodeId>,
	/// Nodes that hold at least one [`RenderedView`].
	views: FxHashSet<NodeId>,
	/// Number of live nodes with `tab_place().stop == Some(true)`.
	tab_stops: u32,
}

#[derive(Debug)]
struct Node {
	kind: NodeKind,
	/// The id of the element the node shows, if the element has one.
	element_id: Option<ElementId>,
	props: NodeProps,
	children: Vec<NodeId>,
	/// The views whose place in the tree the node has, from the innermost out: the node shows
	/// the element the first rendered, and each view after it rendered the one before.
	views: Vec<RenderedView>,
	/// Present on a node that scrolls.
	scroll: Option<Scroll>,
	/// Present on a list.
	list: Option<List>,
	/// Present on a canvas.
	canvas: Option<Canvas>,
	/// Present on a node that draws around what it shows.
	drawn_around: Option<Box<Canvas>>,
	/// How the load of the image at an image's source stands while something can take the image's
	/// place: none before the host tells of it and once the image is loaded.
	image_load: Option<ImageLoad>,
	/// Present on a text input once it shows a state.
	input: Option<InputNode>,
	/// Present on a text that shows a live text.
	live_text: Option<TextBinding>,
	/// Present on a text whose layout the host reports.
	laid_text: Option<Rc<LaidText>>,
	/// Present on an overlay.
	overlay: Option<Overlay>,
	/// The handle that the element is focused by if it can be focused and tracks none.
	focus_handle: Option<FocusHandle>,
	/// The anchor that scrolls to the element.
	scroll_anchor: Option<ScrollAnchor>,
	/// The group that the element names.
	group: Option<SharedString>,
	/// The groups whose feedback the element left out at a commit, which a warning named.
	warned_groups: Vec<SharedString>,
	/// The group whose focus style the element left out at a commit, which a warning named.
	warned_focus_group: Option<SharedString>,
	/// Cached subtree summary for O(1) skipping of unchanged view/row subtrees in `Commit::keep`.
	subtree_cache: Option<Box<SubtreeCache>>,
}

/// Cached summary of a kept subtree so `Commit::keep` can skip traversing unchanged descendants.
#[derive(Debug)]
struct SubtreeCache {
	/// Every descendant node (strictly below the cached root) that holds at least one view.
	descendant_views: Vec<NodeId>,
	/// All event targets in this subtree in paint order.
	targets: Vec<CachedTarget>,
	/// Whether this subtree contains any list node.
	has_list: bool,
	/// `Tree::list_generation` when this cache was recorded (checked when `has_list` is true).
	list_generation: u64,
	/// `around.event_target` passed into `Commit::keep` when this cache was recorded.
	around_event_target: Option<NodeId>,
}

#[derive(Debug)]
struct CachedTarget {
	node: NodeId,
	target: Rc<EventTarget>,
	/// `Some(parent)` when the target's parent is inside the cached subtree; `None` when its
	/// parent is the `around.event_target` supplied to `Commit::keep`.
	internal_parent: Option<NodeId>,
}

/// Recording frame for building a [`SubtreeCache`] during a cache-miss `Commit::keep`.
struct KeepFrame {
	targets_start: usize,
	descendant_views: Vec<NodeId>,
	has_list: bool,
	/// Set when any descendant re-renders during this walk, avoiding wasted cache allocation on
	/// ancestors along a dirty path.
	had_dirty_descendant: bool,
}

/// A view as it was last rendered.
#[derive(Debug)]
struct RenderedView {
	view: AnyView,
	/// The text style the view inherited, which the text it shows was resolved with.
	text: InheritedText,
	/// The group that Android presses the elements of the view with, which decided whether they
	/// show their group's press.
	pressed_group: Option<SharedString>,
	/// The group of the element that Android focuses in place of the elements of the view, which
	/// decided whether they show their group's focus.
	focused_group: Option<SharedString>,
	/// The label of the long presses of the element around the view that took them, if one did,
	/// which decided whether its click targets are long pressable, and with what label.
	long_pressed_with: Option<SharedString>,
	/// Whether a click in the view went on to a click listener around it, which decided whether
	/// its elements that take only long presses are clickable.
	clicked_around: bool,
	/// The entities that rendering the view read or updated, its own among them. The view is
	/// rendered again when one of them notifies.
	accessed_entities: FxHashSet<EntityId>,
	/// Those of `accessed_entities` that rendering the view read, which the app observes while
	/// the view is shown.
	read_entities: FxHashSet<EntityId>,
	/// Whether rendering the view asked about focus or the window's activation. The view is
	/// rendered again when either changes.
	reads_focus: bool,
	/// The states that the elements of the view keep.
	states: ElementStates,
}

/// What the tree keeps of a node that scrolls.
#[derive(Debug, Default)]
struct Scroll {
	/// The offset the host last reported, or was asked for since, which is where a host that
	/// attaches later is told to scroll the node.
	offset: Point<Pixels>,
	/// Where the host last said that it laid out the node's element, if it has.
	layout: Option<Rc<ScrollLayout>>,
	/// The handle that the node's element was given to track it.
	handle: Option<ScrollHandle>,
	/// Whether the last render asked its new handle for a layout that it only had once it tracked
	/// the node, which has the view rendered again. The render after that does not ask for another,
	/// or a view that makes a handle in each render would never stop.
	outdated: bool,
}

/// One update's borrows of the tree and of the batch it writes.
struct Commit<'update> {
	nodes: &'update mut Nodes,
	removed: &'update mut Vec<NodeId>,
	default_props: &'update NodeProps,
	writer: &'update mut BatchWriter,
	/// The event targets of the tree as it was, which those of the nodes that are kept are
	/// taken from.
	shown: &'update EventTargets,
	event_targets: &'update mut EventTargets,
	back_handlers: &'update mut u32,
	values: &'update mut HostValues,
	overlays: &'update mut u32,
	focus_moves: &'update mut FocusMoves,
	/// For the views and components in the element tree, which are rendered as they are
	/// reached.
	window: &'update mut Window,
	cx: &'update mut App,
	/// Whether focus or the window's activation changed since the last update.
	focus_changed: bool,
	/// Whether a node created now runs its entrance, which one in a list's row that the list had no
	/// node for does not.
	entering: bool,
	/// Node whose `views[0]` is the innermost view currently being placed.
	current_view_node: Option<NodeId>,
	/// Whether newly rendered child views should extend the window's `read_entities` directly
	/// (used in delta list updates, which do not rescan the whole tree).
	extend_reads: bool,
	/// Current `Tree::list_generation`, checked by cached subtrees that contain lists.
	list_generation: u64,
	/// Active recording frames for cache-miss `Commit::keep` calls.
	keep_frames: Vec<KeepFrame>,
}

/// What an element takes from the elements around it.
#[derive(Clone, Copy)]
struct Inherited<'update> {
	text: &'update InheritedText,
	around: Around<'update>,
}

/// The nodes around an element that it takes something from other than its text style.
#[derive(Clone, Copy, Default)]
struct Around<'update> {
	/// The nearest node around the element that the host reports events on.
	event_target: Option<NodeId>,
	/// What Android presses the element with if the element is not clickable.
	pressed_with: Nearest<'update>,
	/// What Android focuses in the element's place if it does not focus the element, whose state
	/// the element's view can take.
	focused_with: Nearest<'update>,
	/// The label of the long presses of the nearest element around the element that takes them,
	/// out to the overlay it is in or the nearest one that occludes, if one does, which a long
	/// press on the element goes to if it takes none and does not occlude.
	long_pressed_with: Option<&'update SharedString>,
}

impl<'update> Around<'update> {
	/// What is around an element of `kind`, if this is what is around its place. Android presses
	/// the view of an overlay or a text input with nothing around it: the host mounts an overlay's
	/// view in a layer of its own, and keeps a text input's view clickable, and a long press in a
	/// text input selects its text.
	fn at(self, kind: NodeKind) -> Self {
		if matches!(kind, NodeKind::Overlay | NodeKind::TextInput) {
			return Self {
				pressed_with: Nearest::Nothing,
				focused_with: Nearest::Nothing,
				long_pressed_with: None,
				..self
			};
		}
		self
	}

	/// What is around the elements inside an element whose node has `props`, that names `group`
	/// and whose long presses have the label `long_pressed`, if it takes them, if this is what is
	/// around that element.
	fn inside(
		self, props: &NodeProps, group: Option<&'update SharedString>,
		long_pressed: Option<&'update SharedString>,
	) -> Self {
		Self {
			pressed_with: self.pressed_with.inside(props.pressed_itself(), group),
			focused_with: self.focused_with.inside(props.focus_target(), group),
			long_pressed_with: long_pressed
				.or(self.long_pressed_with.filter(|_| !props.occludes())),
			..self
		}
	}
}

/// The nearest element around an element that Android presses, or focuses, in its place if it
/// does not press or focus the element itself.
#[derive(Clone, Copy, Default, PartialEq)]
enum Nearest<'update> {
	/// Nothing: no such element is around it.
	#[default]
	Nothing,
	/// The nearest such element around it, which is in the `group` given if it is the nearest
	/// element of that group.
	Target {
		group: Option<&'update SharedString>,
	},
}

impl<'update> Nearest<'update> {
	/// What this is for the elements inside an element that is a `target` or not and names
	/// `group`, if this is what it is for that element.
	fn inside(self, target: bool, group: Option<&'update SharedString>) -> Self {
		match self {
			_ if target => Self::Target { group },
			Self::Target { group: nearest } if nearest == group => Self::Target { group: None },
			nearest => nearest,
		}
	}

	/// The group of the element that Android presses or focuses in the element's place.
	fn group(self) -> Option<&'update SharedString> {
		match self {
			Self::Nothing => None,
			Self::Target { group } => group,
		}
	}
}

impl Around<'_> {
	fn to_owned(self) -> OwnedAround {
		OwnedAround {
			event_target: self.event_target,
			pressed_with: self.pressed_with.to_owned(),
			focused_with: self.focused_with.to_owned(),
			long_pressed_with: self.long_pressed_with.cloned(),
		}
	}

	fn from_owned(owned: &OwnedAround) -> Around<'_> {
		Around {
			event_target: owned.event_target,
			pressed_with: Nearest::from_owned(&owned.pressed_with),
			focused_with: Nearest::from_owned(&owned.focused_with),
			long_pressed_with: owned.long_pressed_with.as_ref(),
		}
	}
}

impl Nearest<'_> {
	fn to_owned(self) -> OwnedNearest {
		match self {
			Self::Nothing => OwnedNearest::Nothing,
			Self::Target { group } => OwnedNearest::Target {
				group: group.cloned(),
			},
		}
	}

	fn from_owned(owned: &OwnedNearest) -> Nearest<'_> {
		match owned {
			OwnedNearest::Nothing => Nearest::Nothing,
			OwnedNearest::Target { group } => Nearest::Target {
				group: group.as_ref(),
			},
		}
	}
}

/// An element that no component stands for.
enum Lowered {
	Node(NodeElement),
	View(AnyView),
}

/// What an element holds, which is placed in the element's node once the node is made.
enum Held {
	Nothing,
	Children(Vec<AnyElement>),
	Rows(RowCount, RenderRows),
	/// The state of a text input, whose text the node is given.
	Input(Entity<TextInputState>),
	/// What a text keeps of the live text it shows, if it shows one.
	Text(Option<TextBinding>),
	/// An overlay's children, and where the overlay is stacked and the handle that it keeps once
	/// they are placed.
	Overlay {
		children: Vec<AnyElement>,
		stacking: Stacking,
		handle: Option<FocusHandle>,
	},
}

/// A node made for an element, with what the element holds still to be placed in it. A node is
/// made apart from the recursion that places what it holds, whose every level would otherwise
/// hold the props made for the node.
struct Made<'update> {
	id: NodeId,
	held: Held,
	/// The group that the element names.
	group: Option<SharedString>,
	/// The text style that the element gives what it holds: its own, or the one it inherits.
	text: Cow<'update, InheritedText>,
	/// What is around the element itself.
	around: Around<'update>,
}

/// A place's content with the views it is in rendered and the node for the element they render
/// made, or kept, and what is in the node still to be placed. Content is opened apart from the
/// recursion that places what is in the nodes, whose every level would otherwise hold the
/// element and the views.
struct Opened<'update> {
	inside: Inside<'update>,
	/// The node that the place had, which is removed if the content is not placed in it.
	existing: Option<NodeId>,
	/// The views that the node is in, from the outermost in.
	views: Vec<PlacedView>,
	/// What is around the place.
	around: Around<'update>,
}

/// What is still to be placed in an opened node.
#[expect(
	clippy::large_enum_variant,
	reason = "an `Inside` is on the stack for one level of the recursion, and a box would allocate \
	          for each element"
)]
enum Inside<'update> {
	/// What a node made for an element holds.
	Made(Made<'update>),
	/// What is in a node whose content is kept.
	Kept(NodeId),
}

/// A view that a node is placed in, as what is in the node is placed.
enum PlacedView {
	/// A view that is not rendered again.
	Kept(RenderedView),
	/// A view that is rendered again, whose record ends once what is in the node is placed: with
	/// the text style it inherits and whether what is around it reads focus.
	Rendered {
		view: AnyView,
		text: InheritedText,
		reads_around: bool,
	},
}

/// What a place in the tree is to show.
enum Content<'update> {
	/// An element, and the text style it inherits.
	Element(Lowered, &'update InheritedText),
	/// What the node in that place showed, with the text style it inherited then.
	Kept,
}

/// One snapshot's borrows: the tree as it was numbered, and what is built from it.
struct Renumber<'snapshot> {
	numbered_before: Vec<Option<Node>>,
	event_targets_before: EventTargets,
	nodes: &'snapshot mut Nodes,
	event_targets: &'snapshot mut EventTargets,
	default_props: &'snapshot NodeProps,
	writer: &'snapshot mut BatchWriter,
	/// For the states that the text inputs show.
	cx: &'snapshot App,
}

impl Roots {
	fn iter(self) -> impl DoubleEndedIterator<Item = NodeId> {
		self.view.into_iter().chain(self.prompt)
	}
}

impl Tree {
	pub(crate) fn new() -> Self {
		Self {
			nodes: Nodes::default(),
			removed: Vec::new(),
			dirty_lists: Vec::new(),
			pending_deletes: Vec::new(),
			urgent_deletes: false,
			roots: Roots::default(),
			default_props: NodeProps::default(),
			text: InheritedText::default(),
			event_targets: EventTargets::default(),
			back_handlers: 0,
			values: HostValues::default(),
			overlays: 0,
			list_generation: 0,
		}
	}

	pub(crate) fn has_dirty_lists(&self) -> bool {
		!self.dirty_lists.is_empty()
	}

	pub(crate) fn has_deferred_deletes(&self) -> bool {
		!self.pending_deletes.is_empty()
	}

	pub(crate) fn has_urgent_deletes(&self) -> bool {
		self.urgent_deletes
	}

	/// Writes wire `Delete` ops for torn-down nodes and frees their ids.
	pub(crate) fn write_pending_deletes(&mut self, writer: &mut BatchWriter) {
		self.urgent_deletes = false;
		if self.pending_deletes.is_empty() {
			return;
		}
		for &id in &self.pending_deletes {
			writer.delete(id);
		}
		self.nodes.free.append(&mut self.pending_deletes);
	}

	/// Makes the tree show `root`, and the window's prompt over it, as they now render, and writes
	/// the ops that do the same to the host's tree.
	///
	/// A view that the tree already shows in its place is rendered only if an entity that its
	/// last render read or updated has notified since, its last render asked about focus or the
	/// window's activation and `focus_changed` says that changed, or the text style it inherits
	/// or the group that Android presses its elements with is no longer the one it was rendered
	/// with. Otherwise the nodes that show it are kept as they are, and so is each view inside it
	/// that is not to be rendered for one of those reasons.
	///
	/// A view reuses the node its parent had for that view, and an element with an id the node
	/// its parent had for that id, wherever the node was among its siblings. The elements with
	/// neither are matched in order with the nodes that have neither, and each reuses its node
	/// if that is of its kind. A node nothing reuses is deleted with its subtree.
	///
	/// Returns the event targets of the tree as it was, which a host shows until it applies those
	/// ops.
	pub(crate) fn update(
		&mut self, root: AnyView, window: &mut Window, cx: &mut App, writer: &mut BatchWriter,
		focus_changed: bool, base: Base,
	) -> EventTargets {
		let mut event_targets = EventTargets::with_capacity(self.event_targets.len());
		let mut focus_moves = FocusMoves::default();
		let prompt = window.prompts().element();
		let mut commit = Commit {
			nodes: &mut self.nodes,
			removed: &mut self.removed,
			default_props: &self.default_props,
			writer: &mut *writer,
			shown: &self.event_targets,
			event_targets: &mut event_targets,
			back_handlers: &mut self.back_handlers,
			values: &mut self.values,
			overlays: &mut self.overlays,
			focus_moves: &mut focus_moves,
			window: &mut *window,
			cx,
			focus_changed,
			entering: base == Base::LastBatch,
			current_view_node: None,
			extend_reads: false,
			list_generation: self.list_generation,
			keep_frames: Vec::new(),
		};
		let root = Content::Element(Lowered::View(root), &self.text);
		let root = commit.open(self.roots.view, root, Around::default());
		let root = commit.place(root);
		let prompt = prompt.map(|prompt| {
			let content = Content::Element(commit.lower(prompt), &self.text);
			let prompt = commit.open(self.roots.prompt, content, Around::default());
			commit.place(prompt)
		});
		if self.roots.view != Some(root) {
			self.roots.view = Some(root);
			writer.set_root(root);
		}
		if self.roots.prompt != prompt {
			match prompt {
				Some(prompt) => writer.show_overlay(prompt),
				None => self.removed.extend(self.roots.prompt),
			}
			self.roots.prompt = prompt;
		}
		self.nodes.teardown(
			&mut self.removed,
			&mut self.pending_deletes,
			&mut focus_moves,
		);
		let shown = mem::replace(&mut self.event_targets, event_targets);
		let dirty = mem::take(&mut self.dirty_lists);
		if !dirty.is_empty() {
			let before_targets = self.event_targets.len();
			let empty_targets = EventTargets::default();
			for id in dirty {
				self.update_dirty_list(id, window, cx, writer, &mut focus_moves, &empty_targets);
			}
			if !self.removed.is_empty() {
				self.nodes.teardown(
					&mut self.removed,
					&mut self.pending_deletes,
					&mut focus_moves,
				);
			}
			let added = self.event_targets.tail_summary(before_targets);
			if self.event_targets.len() > before_targets
				&& (self.event_targets.has_outside() || added.focus == AddedFocus::Duplicate)
			{
				self.reorder_event_targets();
			}
		}
		cx.windows[window.id()].set_read_entities(self.nodes.read_entities());
		focus_moves.apply(
			&mut self.nodes,
			self.roots.iter(),
			&shown,
			&self.event_targets,
			window,
			cx,
		);
		shown
	}

	/// Renders only missing rows (or rechecks `focus_shown_inside`) for lists marked dirty by
	/// `list_range` or `row_released`, without re-rendering enclosing views or kept rows.
	pub(crate) fn update_lists(
		&mut self, window: &mut Window, cx: &mut App, writer: &mut BatchWriter,
	) -> ListDelta {
		let dirty = mem::take(&mut self.dirty_lists);
		if dirty.is_empty() {
			return ListDelta::default();
		}
		let before_targets = self.event_targets.len();
		let before_overlays = self.nodes.overlays.len();
		let mut focus_moves = FocusMoves::default();
		let empty_targets = EventTargets::default();

		for id in dirty {
			self.update_dirty_list(id, window, cx, writer, &mut focus_moves, &empty_targets);
		}

		if !self.removed.is_empty() {
			self.nodes.teardown(
				&mut self.removed,
				&mut self.pending_deletes,
				&mut focus_moves,
			);
		}

		let added = self.event_targets.tail_summary(before_targets);
		let shown = added
			.has_outside
			.then(|| self.event_targets.clone_prefix(before_targets));
		if self.event_targets.len() > before_targets
			&& (self.event_targets.has_outside() || added.focus == AddedFocus::Duplicate)
		{
			self.reorder_event_targets();
		}

		let added_overlay = self.nodes.overlays.len() > before_overlays;
		if added_overlay || !focus_moves.is_empty() {
			focus_moves.apply(
				&mut self.nodes,
				self.roots.iter(),
				&empty_targets,
				&self.event_targets,
				window,
				cx,
			);
		}

		ListDelta {
			shown,
			focus_changed: added.focus != AddedFocus::None || added_overlay,
			keys_changed: added.has_keys,
		}
	}

	fn update_dirty_list(
		&mut self, id: NodeId, window: &mut Window, cx: &mut App, writer: &mut BatchWriter,
		focus_moves: &mut FocusMoves, empty_targets: &EventTargets,
	) {
		let Some(node) = self
			.nodes
			.slots
			.get_mut(slot_index(id))
			.and_then(Option::as_mut)
		else {
			return;
		};
		let sticky = node.props.sticky_headers();
		let Some(list) = node.list.as_mut() else {
			return;
		};
		let range_dirty = mem::take(&mut list.range_dirty);
		let focus_dirty = mem::take(&mut list.focus_dirty);
		if !range_dirty && !focus_dirty {
			return;
		}
		let missing = if range_dirty {
			list.missing_rows(sticky)
		} else {
			Vec::new()
		};
		if missing.is_empty() {
			if focus_dirty {
				follow_focus_inside(
					&mut self.nodes,
					id,
					&self.default_props,
					&mut self.values,
					writer,
					cx,
				);
			}
			return;
		}
		// Nothing reads `render` or `row_context` on this list while its missing rows render.
		let mut render = list
			.render
			.take()
			.expect("a reconciled list retains its row renderer");
		let row_context = list
			.row_context
			.take()
			.expect("a reconciled list retains its row context");

		let owner_node = row_context.owner_node;
		let (reads_around, saved_ids) = start_owner_delta_render(
			&mut self.nodes,
			owner_node,
			&row_context.element_ids,
			window,
			cx,
		);

		let list_generation = self.list_generation;
		{
			let inherited = Inherited {
				text: &row_context.text,
				around: Around::from_owned(&row_context.around),
			};
			let mut commit = Commit {
				nodes: &mut self.nodes,
				removed: &mut self.removed,
				default_props: &self.default_props,
				writer: &mut *writer,
				shown: empty_targets,
				event_targets: &mut self.event_targets,
				back_handlers: &mut self.back_handlers,
				values: &mut self.values,
				overlays: &mut self.overlays,
				focus_moves,
				window: &mut *window,
				cx: &mut *cx,
				focus_changed: false,
				entering: false,
				current_view_node: Some(owner_node),
				extend_reads: true,
				list_generation,
				keep_frames: Vec::new(),
			};
			commit.reconcile_missing_rows(id, &missing, &mut render, inherited);
		}
		self.list_generation = self.list_generation.wrapping_add(1);

		finish_owner_delta_render(
			&mut self.nodes,
			owner_node,
			reads_around,
			saved_ids,
			window,
			cx,
		);

		let list = self.nodes.get_mut(id).list_mut();
		list.render = Some(render);
		list.row_context = Some(row_context);
		follow_focus_inside(
			&mut self.nodes,
			id,
			&self.default_props,
			&mut self.values,
			writer,
			cx,
		);
	}

	fn reorder_event_targets(&mut self) {
		let mut order = Vec::with_capacity(self.event_targets.len());
		let mut stack = Vec::from_iter(self.roots.iter().rev());
		while let Some(id) = stack.pop() {
			if self.event_targets.contains(id) {
				order.push(id);
			}
			let node = self.nodes.get(id);
			let before = stack.len();
			stack.extend(node.inside());
			stack[before..].reverse();
		}
		self.event_targets.reorder(order.into_iter());
	}

	/// The order that the app moves focus in through the elements that the last update placed.
	pub(crate) fn tab_order(&self) -> TabOrder {
		tab_stops::tab_order(&self.nodes, self.roots.iter(), &self.event_targets)
	}

	pub(crate) fn event_targets(&self) -> &EventTargets {
		&self.event_targets
	}

	pub(crate) fn root(&self) -> Option<NodeId> {
		self.roots.view
	}

	/// The driven values that the host has.
	pub(crate) fn values_mut(&mut self) -> &mut HostValues {
		&mut self.values
	}

	/// Whether a live text that a node shows changed since the node was given its text.
	pub(crate) fn has_live_text_changes(&self, cx: &App) -> bool {
		let mut bound = self.nodes.live_texts.iter();
		bound.any(|&id| self.nodes.get(id).live_text().is_outdated(cx))
	}

	/// Gives each node the text of the live text it shows if that changed since the node was given
	/// its text, and writes the op that does the same on the host.
	pub(crate) fn write_live_texts(&mut self, writer: &mut BatchWriter, cx: &App) {
		let Nodes {
			slots, live_texts, ..
		} = &mut self.nodes;
		for &id in &*live_texts {
			let node = slots[slot_index(id)].as_mut();
			let node = node.expect("a node that shows a live text is in the tree");
			let Some(shown) = node.live_text_mut().take_change(cx) else {
				continue;
			};
			node.props
				.write_live_text(id, shown.text, shown.accessibility_label, writer);
		}
	}

	/// Records that the host has `node` scrolled by `scrolled`: its children are that far left
	/// and up of where they start. If that moves a handle, returns the view that gave the node
	/// its element, which can show what depends on the handle's offset.
	///
	/// The node can be gone: a host reports on the views it has, which are without the last batch
	/// until it applies it.
	pub(crate) fn scrolled(&mut self, node: NodeId, scrolled: Point<Pixels>) -> Option<EntityId> {
		let slot = self.nodes.slots.get_mut(slot_index(node));
		let scroll = slot.and_then(Option::as_mut)?.scroll.as_mut()?;
		scroll.offset = flipped(scrolled);
		let moved = scroll.handle.as_ref()?.observe(scroll.offset);
		if moved { self.rendered_by(node) } else { None }
	}

	/// Records where the host has laid out the scrolled element of `node` and its children. If that
	/// changes what a handle was asked for, returns the view that gave the node its element.
	///
	/// The node can be gone, as in [`scrolled`](Self::scrolled).
	pub(crate) fn scroll_laid_out(
		&mut self, node: NodeId, layout: ScrollLayout,
	) -> Option<EntityId> {
		let slot = self.nodes.slots.get_mut(slot_index(node));
		let scroll = slot.and_then(Option::as_mut)?.scroll.as_mut()?;
		let layout = Rc::new(layout);
		scroll.layout = Some(Rc::clone(&layout));
		if scroll.handle.as_ref()?.lay_out(layout) {
			self.rendered_by(node)
		} else {
			None
		}
	}

	/// Records that the host wants the rows `wanted` of the list `node`, which it has as of
	/// `version`: those it shows and some around them. If any wanted row (or its sticky header) is
	/// not yet held, marks the list dirty so only missing rows are rendered.
	///
	/// A host tells of the list as it has it, which is without the last batch until it applies
	/// it. The node can be gone.
	///
	/// # Panics
	///
	/// Panics if the list has fewer rows than the host asks for, which is a bug in the host.
	pub(crate) fn list_range(&mut self, node: NodeId, version: u32, wanted: Range<u32>) {
		let Some(node_ref) = self
			.nodes
			.slots
			.get_mut(slot_index(node))
			.and_then(Option::as_mut)
		else {
			return;
		};
		let sticky = node_ref.props.sticky_headers();
		let Some(list) = node_ref.list.as_mut() else {
			return;
		};
		if list.want(version, wanted) && list.has_missing_rows(sticky) {
			list.range_dirty = true;
			if !self.dirty_lists.contains(&node) {
				self.dirty_lists.push(node);
			}
		}
	}

	/// Records where the host has the list `node`. Returns the state that the list shows, if it
	/// shows one, and what the state's scroll handler is told.
	///
	/// A host tells of the list as it has it, which is without the last batch until it applies
	/// it. The node can be gone.
	///
	/// # Panics
	///
	/// Panics if the list has fewer rows than the host has in sight, which is a bug in the host.
	pub(crate) fn list_scrolled(
		&mut self, node: NodeId, scrolled: ListScrolled,
	) -> Option<(&ListState, ListScrollEvent)> {
		let slot = self.nodes.slots.get_mut(slot_index(node));
		let list = slot.and_then(Option::as_mut)?.list.as_mut()?;
		list.scrolled(scrolled)
	}

	/// Records that the host has let go of `row`, a node that showed a row of the list `node`,
	/// tearing down its Rust subtree immediately and queuing wire `Delete` ops to piggyback on the
	/// next batch (or flush promptly for overlays, native views, or high pending count).
	///
	/// A host tells of the nodes it has, which are without the last batch until it applies it.
	/// The list can be gone, and so can the row, with the node that showed it. The id of a node
	/// that is gone names no other node here: an id is used again only in the batch after the
	/// one that deletes its node, which is written once the host has applied that one.
	pub(crate) fn row_released(
		&mut self, node: NodeId, row: NodeId, window: &mut Window, cx: &mut App,
	) {
		let (still_wanted, list_focus_shown) = {
			let Some(list_node) = self
				.nodes
				.slots
				.get_mut(slot_index(node))
				.and_then(Option::as_mut)
			else {
				return;
			};
			let sticky = list_node.props.sticky_headers();
			let list_focus_shown = list_node.props.focus_shown_inside();
			let Some(list) = list_node.list.as_mut() else {
				return;
			};
			let Some(row_index) = list.rows.remove(row) else {
				return;
			};
			(list.wants_row(sticky, row_index), list_focus_shown)
		};

		let row_duplicates_focus = self
			.nodes
			.slots
			.get(slot_index(row))
			.and_then(Option::as_ref)
			.is_some_and(|node| node.props.duplicates_parent_state());
		let needs_focus_recheck = list_focus_shown && row_duplicates_focus;
		if still_wanted || needs_focus_recheck {
			let list = self.nodes.get_mut(node).list_mut();
			list.range_dirty |= still_wanted;
			list.focus_dirty |= needs_focus_recheck;
			if !self.dirty_lists.contains(&node) {
				self.dirty_lists.push(node);
			}
		}

		let mut focus_moves = FocusMoves::default();
		let (start, has_views_with_reads, urgent) =
			self.teardown_released_row(row, &mut focus_moves);
		self.list_generation = self.list_generation.wrapping_add(1);

		let before_targets = (!focus_moves.is_empty()).then(|| self.event_targets.clone());
		let mut removed_focus = false;
		let mut removed_keys = false;
		for &id in &self.pending_deletes[start..] {
			if let Some(removed) = self.event_targets.remove(id) {
				removed_focus |= removed.had_focus;
				removed_keys |= removed.had_keys;
			}
		}
		if let Some(before) = before_targets {
			focus_moves.apply(
				&mut self.nodes,
				self.roots.iter(),
				&before,
				&self.event_targets,
				window,
				cx,
			);
		}
		if removed_focus {
			window
				.focus_state_mut()
				.rendered(self.event_targets.focusables(), self.tab_order());
		}
		if removed_keys {
			cx.keys
				.rendered(window.id(), self.event_targets.listen_to_keys());
		}
		if has_views_with_reads {
			cx.windows[window.id()].set_read_entities(self.nodes.read_entities());
		}
		if urgent || self.pending_deletes.len() >= DEFERRED_DELETE_HIGH_WATER {
			self.urgent_deletes = true;
		}
	}

	fn teardown_released_row(
		&mut self, row: NodeId, focus_moves: &mut FocusMoves,
	) -> (usize, bool, bool) {
		let start = self.pending_deletes.len();
		self.pending_deletes.push(row);
		let mut next = start;
		let mut has_views_with_reads = false;
		let mut urgent = false;
		while let Some(&id) = self.pending_deletes.get(next) {
			next += 1;
			let torn = self.nodes.take_for_teardown(id, focus_moves);
			if matches!(torn.kind, NodeKind::Overlay | NodeKind::NativeView) {
				urgent = true;
			}
			if torn.list.is_some() {
				self.dirty_lists.retain(|&other| other != id);
			}
			if torn.views.iter().any(|view| !view.read_entities.is_empty()) {
				has_views_with_reads = true;
			}
			self.pending_deletes.extend(torn.inside());
		}
		(start, has_views_with_reads, urgent)
	}

	/// Records that the host laid `node`, a canvas or a node that draws around what it shows, out at
	/// `size`. If it was drawn at another size, returns the view that gave the node its element, whose
	/// render draws it again at that size.
	///
	/// The node can be gone: a host reports on the views it has, which are without the last batch
	/// until it applies it.
	pub(crate) fn canvas_sized(&mut self, node: NodeId, size: Size<Pixels>) -> Option<EntityId> {
		let slot = self.nodes.slots.get_mut(slot_index(node));
		let Node {
			canvas,
			drawn_around,
			..
		} = slot.and_then(Option::as_mut)?;
		let mut redrawn = false;
		for canvas in canvas.iter_mut().chain(drawn_around.as_deref_mut()) {
			redrawn |= canvas.laid_out(size);
		}
		redrawn.then(|| self.rendered_by(node)).flatten()
	}

	/// Whether `node` is an image node that shows the image at `source`. A host tells of the views
	/// it has, which are without the last batch until it applies it, so a node that it tells of
	/// can be gone, and can have another source.
	pub(crate) fn shows_image(&self, node: NodeId, source: &str) -> bool {
		let slot = self.nodes.slots.get(slot_index(node));
		slot.and_then(Option::as_ref).is_some_and(|image| {
			image.kind == NodeKind::Image && image.props.image_source() == source
		})
	}

	/// Records that the host's load of the image at `source` for the image `node` stands as
	/// `load`. If that changes what takes the image's place, returns the view that gave the image
	/// its element, whose render shows it.
	///
	/// A host tells of the views it has, which are without the last batch until it applies it. The
	/// node can be gone, and can have another source.
	pub(crate) fn image_load(
		&mut self, node: NodeId, source: &str, load: ImageLoad,
	) -> Option<EntityId> {
		if !self.shows_image(node, source) {
			return None;
		}
		let image = self.nodes.get_mut(node);
		let load = Some(load).filter(|&load| load != ImageLoad::Loaded);
		if mem::replace(&mut image.image_load, load) == load {
			None
		} else {
			self.rendered_by(node)
		}
	}

	/// The text input `node`, unless it is gone or shows no state. A host tells of the nodes it
	/// has, which are without the last batch until it applies it.
	pub(crate) fn text_input(&mut self, node: NodeId) -> Option<&mut InputNode> {
		let slot = self.nodes.slots.get_mut(slot_index(node));
		slot.and_then(Option::as_mut)?.input.as_mut()
	}

	/// The views that gave their elements to the lists whose states were spliced, and to the
	/// nodes whose scroll handle or list state was given a value to move, since those views were
	/// rendered. A render of each makes the splices of its list and names the values.
	pub(crate) fn views_to_render(&self) -> impl Iterator<Item = EntityId> {
		let nodes = &self.nodes;
		let list_changed = |&&id: &&NodeId| {
			let node = nodes.get(id);
			node.list()
				.has_changes(node.props.scroll_link(), node.props.list().follows_end)
		};
		let relinked = |&&id: &&NodeId| {
			let node = nodes.get(id);
			let handle = node
				.scroll
				.as_ref()
				.and_then(|scroll| scroll.handle.as_ref());
			handle.is_some_and(|handle| handle.has_unnamed_values(node.props.scroll_link()))
		};
		let lists = nodes.lists.iter().filter(list_changed);
		let scrolling = nodes.scrolling.iter().filter(relinked);
		lists
			.chain(scrolling)
			.filter_map(|&id| self.rendered_by(id))
	}

	/// The view whose render gave `target` its element: the innermost of the views that have
	/// the place of `target` or, if none has, of the nearest node around it that one has.
	///
	/// Returns `None` if `target` is in a row that the host let go of, which no view renders:
	/// the next update deletes it.
	fn rendered_by(&self, target: NodeId) -> Option<EntityId> {
		let mut inside = Vec::from_iter(self.roots.iter().map(|root| (root, None)));
		loop {
			let (id, around) = inside.pop()?;
			let node = self.nodes.get(id);
			let innermost = node.views.first().map(|shown| shown.view.entity_id());
			let view = innermost.or(around);
			if id == target {
				return Some(view.expect("the root view has the place of the root"));
			}
			inside.extend(node.inside().map(|inside| (inside, view)));
		}
	}

	/// Whether a handle was asked for an offset or an item, or the state of a list to scroll to
	/// somewhere, that the host has not been sent.
	pub(crate) fn has_scroll_requests(&self) -> bool {
		let mut lists = self.nodes.lists.iter();
		self.scroll_handles()
			.any(|(id, handle)| handle.has_request(self.nodes.get(id).children.len()))
			|| lists.any(|&id| self.nodes.get(id).list().has_scroll_request())
	}

	/// Writes the op that scrolls a node for each offset or item that a handle was asked for, and
	/// a list for where its state was asked to scroll to. A host that attaches before this one
	/// says where an offset left the node is asked for the same.
	pub(crate) fn take_scroll_requests(&mut self, writer: &mut BatchWriter) {
		let Nodes {
			slots,
			scrolling,
			lists,
			..
		} = &mut self.nodes;
		for &id in &*lists {
			let node = slots[slot_index(id)].as_mut();
			let node = node.expect("a list is in the tree");
			node.list_mut().take_scroll_request(id, writer);
		}
		for &id in &*scrolling {
			let node = slots[slot_index(id)].as_mut();
			let node = node.expect("a node that scrolls is in the tree");
			let scroll = node.scroll.as_mut();
			let scroll = scroll.expect("a node that scrolls has its scroll");
			let Some(handle) = &scroll.handle else {
				continue;
			};
			let item = handle.take_item_request(node.children.len());
			if let Some(request) = handle.take_request() {
				// A glide is where the host says it is: a new host is scrolled to where the last
				// one had the element, as a jump will have it.
				if request.timing.is_none() {
					scroll.offset = request.offset;
				}
				scroll_to(writer, id, request.offset, request.timing);
			}
			if let Some(request) = item
				&& let Some(target) = scrolled_to(slots, id, &request.item)
			{
				writer.scroll_to_node(id, target, request.x, request.y);
			}
		}
	}

	/// Records that the app handled a pull of the list `node` to refresh it, which the next batch
	/// answers. A list that is gone has no view to answer.
	pub(crate) fn list_refreshed(&mut self, node: NodeId) {
		let slot = self.nodes.slots.get_mut(slot_index(node));
		if let Some(list) = slot
			.and_then(Option::as_mut)
			.and_then(|node| node.list.as_mut())
		{
			list.refreshed = true;
		}
	}

	/// Moves the item `from` of the list `node` to `to`, as the user dragged it on a host whose
	/// list was as of `version`, if the list can take the move. Returns whether it did. See
	/// [`List::reorder`](list::List::reorder).
	pub(crate) fn reorder_list(&self, node: NodeId, version: u32, from: u32, to: u32) -> bool {
		let slot = self.nodes.slots.get(slot_index(node));
		let list = slot
			.and_then(Option::as_ref)
			.and_then(|node| node.list.as_ref());
		list.is_some_and(|list| list.reorder(version, from, to))
	}

	/// Whether the app handled a pull of a list to refresh it that the host has not been answered.
	pub(crate) fn has_refreshes_to_answer(&self) -> bool {
		let mut lists = self.nodes.lists.iter();
		lists.any(|&id| self.nodes.get(id).list().refreshed)
	}

	/// Writes the op that answers each pull of a list to refresh it that the app handled.
	pub(crate) fn answer_refreshes(&mut self, writer: &mut BatchWriter) {
		let Nodes { slots, lists, .. } = &mut self.nodes;
		for &id in &*lists {
			let node = slots[slot_index(id)].as_mut();
			let list = node.expect("a list is in the tree").list_mut();
			if mem::take(&mut list.refreshed) {
				writer.list_refreshed(id);
			}
		}
	}

	fn scroll_handles(&self) -> impl Iterator<Item = (NodeId, &ScrollHandle)> {
		let handle = |&id: &NodeId| {
			let scroll = self.nodes.get(id).scroll.as_ref();
			Some((id, scroll?.handle.as_ref()?))
		};
		self.nodes.scrolling.iter().filter_map(handle)
	}

	/// Writes the ops that build the tree on a host that has none of it. They are the ops a
	/// first update to this tree would have written: the nodes are renumbered from 0 in that
	/// order, so the new host's ids are as dense as a first host's. Every driven value that the
	/// last host had and the app has not dropped is created first, at the app's number.
	pub(crate) fn snapshot(&mut self, writer: &mut BatchWriter, cx: &App) {
		self.pending_deletes.clear();
		self.urgent_deletes = false;
		self.dirty_lists.clear();
		self.values.snapshot(writer, cx);
		let Some(root) = self.roots.view else {
			return;
		};
		let numbered_before = mem::take(&mut self.nodes).slots;
		let mut renumber = Renumber {
			numbered_before,
			event_targets_before: mem::take(&mut self.event_targets),
			nodes: &mut self.nodes,
			event_targets: &mut self.event_targets,
			default_props: &self.default_props,
			writer: &mut *writer,
			cx,
		};
		let root = renumber.subtree(root, None, None);
		let prompt = self.roots.prompt;
		let prompt = prompt.map(|prompt| renumber.subtree(prompt, None, None));
		self.roots = Roots {
			view: Some(root),
			prompt,
		};
		writer.set_root(root);
		if let Some(prompt) = prompt {
			writer.show_overlay(prompt);
		}
	}
}

impl Commit<'_> {
	/// Renders the components that stand for `element` until one returns an element that is
	/// not a component.
	fn lower(&mut self, mut element: AnyElement) -> Lowered {
		loop {
			match element.0 {
				ElementKind::Node(node) => return Lowered::Node(node),
				ElementKind::View(view) => return Lowered::View(view),
				ElementKind::Component(render) => element = render.render(self.window, self.cx),
				ElementKind::Animation(animation) => {
					element = self.window.render_animation(animation);
				}
			}
		}
	}

	/// Renders the views that `content` is in that are not up to date, and makes the node for the
	/// element they render, in the place of `existing`: `existing` itself, or a new node, and then
	/// `existing` is removed once the content is placed. Content that is kept keeps `existing`.
	///
	/// `existing` is a node the caller found to [show](Node::shows) the element, if there is one.
	/// For [`Content::Kept`] it is the node whose content is kept.
	#[inline(never)]
	fn open<'update>(
		&mut self, existing: Option<NodeId>, content: Content<'update>, around: Around<'update>,
	) -> Opened<'update> {
		// Nothing reads the views of a node while it is placed: its parent passes over the nodes
		// it has reused, and what is placed inside the node reads those of the nodes in it.
		let shown = existing.map(|id| mem::take(&mut self.nodes.get_mut(id).views));
		let mut shown = shown.unwrap_or_default().into_iter().rev();
		let mut views = Vec::with_capacity(shown.len());
		let mut content = match content {
			Content::Element(element, text) => Some((element, Cow::Borrowed(text))),
			Content::Kept => None,
		};
		loop {
			// The view that the content is: as the node shows it, or as it is to be rendered
			// because the node does not show it with the text style it now inherits or with the
			// group it is now pressed with, with the states that its elements keep if the node
			// shows it.
			let view = match content {
				Some((Lowered::Node(element), text)) => {
					let fits = existing.filter(|&id| self.nodes.get(id).fits(&element));
					let inside = Inside::Made(self.reconcile(fits, element, text, around));
					return Opened {
						inside,
						existing,
						views,
						around,
					};
				}
				Some((Lowered::View(view), text)) => {
					// Two apps number their entities alike, so a view of another app would pass
					// for one of this app's.
					self.cx.assert_valid_context(&view.entity);
					match shown.next() {
						Some(shown)
							if shown.view == view
								&& shown.text == *text
								&& shown.pressed_group.as_ref() == around.pressed_with.group()
								&& shown.focused_group.as_ref() == around.focused_with.group()
								&& shown.long_pressed_with.as_ref() == around.long_pressed_with
								&& shown.clicked_around
									== self.event_targets.clicked(around.event_target) =>
						{
							Ok(shown)
						}
						Some(shown) if shown.view == view => {
							let cause = self.render_cause(&shown);
							let cause = cause.unwrap_or(RenderCause::Inherited);
							Err((view, text, shown.states, cause))
						}
						_ => Err((view, text, ElementStates::default(), RenderCause::Mounted)),
					}
				}
				None => {
					let Some(shown) = shown.next() else {
						let id = existing.expect("content that is kept is that of a node");
						return Opened {
							inside: Inside::Kept(id),
							existing,
							views,
							around,
						};
					};
					Ok(shown)
				}
			};
			let (view, text, states, cause) = match view {
				Ok(shown) => {
					if self.is_up_to_date(&shown) {
						views.push(PlacedView::Kept(shown));
						content = None;
						continue;
					}
					let cause = self
						.render_cause(&shown)
						.expect("an out-of-date view has a render cause");
					(shown.view, Cow::Owned(shown.text), shown.states, cause)
				}
				Err(rendered) => rendered,
			};
			self.cx.record_render(ViewRender {
				view: view.entity_id(),
				view_type: view.type_name,
				cause,
			});

			// The record is of the view's render and of the components in what it rendered,
			// which are rendered as they are placed. A view in there keeps a record of its own.
			self.cx.record_accessed_entities();
			let reads_around = self.window.focus_state().start_reads();
			// A view rendered on its own, in a view that is kept, is placed in none of the nodes
			// it is in, so the window keys its elements' states by the ids within it, which are
			// the same in each render.
			self.window.start_render(&view, states);
			let element = view.render(self.window, self.cx);
			let element = self.lower(element);
			views.push(PlacedView::Rendered {
				view,
				text: (*text).clone(),
				reads_around,
			});
			content = Some((element, text));
		}
	}

	/// Places what is still to be placed in the node that `opened` is in its place, and returns
	/// the node.
	fn place(&mut self, opened: Opened<'_>) -> NodeId {
		let node_id = match &opened.inside {
			Inside::Made(made) => made.id,
			Inside::Kept(id) => *id,
		};
		let has_views = !opened.views.is_empty();
		if has_views
			&& let Some(frame) = self.keep_frames.last_mut()
			&& !frame.had_dirty_descendant
		{
			frame.descendant_views.push(node_id);
		}
		let previous_view_node = has_views.then(|| self.current_view_node.replace(node_id));
		let id = match opened.inside {
			Inside::Made(made) => self.place_held(made),
			Inside::Kept(id) => {
				self.keep(id, opened.around, has_views);
				id
			}
		};
		if let Some(previous) = previous_view_node {
			self.current_view_node = previous;
		}
		self.close(id, opened.existing, opened.views, opened.around);
		id
	}

	/// Gives `id` the views it is in, `views`, whose records of what is in it end now that it is
	/// placed, and removes `existing` if it is another node.
	#[inline(never)]
	fn close(
		&mut self, id: NodeId, existing: Option<NodeId>, views: Vec<PlacedView>, around: Around<'_>,
	) {
		let mut rendered = Vec::with_capacity(views.len());
		for view in views.into_iter().rev() {
			rendered.push(match view {
				PlacedView::Kept(view) => view,
				PlacedView::Rendered {
					view,
					text,
					reads_around,
				} => {
					let states = self.window.end_render();
					let reads_focus = self.window.focus_state().end_reads(reads_around);
					let accessed = self.cx.take_accessed_entities(self.window.window_handle());
					if self.extend_reads && !accessed.read.is_empty() {
						self.cx.windows[self.window.id()]
							.extend_read_entities(accessed.read.iter().copied());
					}
					RenderedView {
						view,
						text,
						pressed_group: around.pressed_with.group().cloned(),
						focused_group: around.focused_with.group().cloned(),
						long_pressed_with: around.long_pressed_with.cloned(),
						clicked_around: self.event_targets.clicked(around.event_target),
						accessed_entities: accessed.entities,
						read_entities: accessed.read,
						reads_focus,
						states,
					}
				}
			});
		}
		self.nodes.set_views(id, rendered);
		if let Some(existing) = existing
			&& existing != id
		{
			self.removed.push(existing);
		}
	}

	/// Does what [`open`](Self::open) and [`place`](Self::place) do for the content of `id`,
	/// which its place keeps.
	fn place_kept(&mut self, id: NodeId, around: Around<'_>, is_list_row: bool) -> NodeId {
		let node = self.nodes.get(id);
		if node.views.iter().all(|view| self.is_up_to_date(view)) {
			let has_views = !node.views.is_empty();
			if has_views
				&& let Some(frame) = self.keep_frames.last_mut()
				&& !frame.had_dirty_descendant
			{
				frame.descendant_views.push(id);
			}
			let previous_view_node = has_views.then(|| self.current_view_node.replace(id));
			self.keep(id, around, has_views || is_list_row);
			if let Some(previous) = previous_view_node {
				self.current_view_node = previous;
			}
			return id;
		}
		for frame in &mut self.keep_frames {
			frame.had_dirty_descendant = true;
		}
		let opened = self.open_kept(id, around);
		self.place(opened)
	}

	/// Opens the content of `id`, which its place keeps, apart from the recursion of
	/// [`place_kept`](Self::place_kept), whose every level would otherwise hold a [`Content`].
	#[inline(never)]
	fn open_kept<'update>(&mut self, id: NodeId, around: Around<'update>) -> Opened<'update> {
		self.open(Some(id), Content::Kept, around)
	}

	/// Whether `view` would render what it rendered last.
	fn is_up_to_date(&self, view: &RenderedView) -> bool {
		if self.focus_changed && view.reads_focus {
			return false;
		}
		let notified = &self.cx.windows[self.window.id()].notified;
		if notified.is_empty() {
			return true;
		}
		if notified.len() < view.accessed_entities.len() {
			!notified
				.keys()
				.any(|entity| view.accessed_entities.contains(entity))
		} else {
			!view
				.accessed_entities
				.iter()
				.any(|entity| notified.contains_key(entity))
		}
	}

	/// Why `view` is out of date, or `None` if it would render what it rendered last.
	fn render_cause(&self, view: &RenderedView) -> Option<RenderCause> {
		let notified = &self.cx.windows[self.window.id()].notified;
		let mut notifications: Vec<Notification> = view
			.accessed_entities
			.iter()
			.filter_map(|&entity| {
				let source = *notified.get(&entity)?;
				Some(Notification { entity, source })
			})
			.collect();
		if !notifications.is_empty() {
			notifications.sort_unstable_by_key(|notification| notification.entity);
			Some(RenderCause::Notified(notifications))
		} else if self.focus_changed && view.reads_focus {
			Some(RenderCause::FocusChanged)
		} else {
			None
		}
	}

	/// Keeps the node and what is in it as they are, apart from the views in it that are to be
	/// rendered again. Skips unchanged subtrees in O(targets) via [`SubtreeCache`].
	fn keep(&mut self, id: NodeId, around: Around<'_>, cacheable: bool) {
		if let Some(cache) = self.nodes.get(id).subtree_cache.as_deref()
			&& self.can_skip_subtree(cache, around.event_target)
		{
			self.event_targets.reserve(cache.targets.len());
			for cached in &cache.targets {
				let parent = cached.internal_parent.or(around.event_target);
				self.event_targets
					.insert_rc(cached.node, Rc::clone(&cached.target), parent);
			}
			if let Some(parent_frame) = self.keep_frames.last_mut()
				&& !parent_frame.had_dirty_descendant
			{
				parent_frame
					.descendant_views
					.extend(cache.descendant_views.iter().copied());
				parent_frame.has_list |= cache.has_list;
			}
			return;
		}
		if self.nodes.get(id).subtree_cache.is_some() {
			self.nodes.get_mut(id).subtree_cache = None;
		}

		let outer_event_target = around.event_target;
		if cacheable {
			self.keep_frames.push(KeepFrame {
				targets_start: self.event_targets.len(),
				descendant_views: Vec::new(),
				has_list: false,
				had_dirty_descendant: false,
			});
		}

		let (kind, has_children, has_list) = {
			let node = self.nodes.get(id);
			(node.kind, !node.children.is_empty(), node.list.is_some())
		};
		if has_list && let Some(frame) = self.keep_frames.last_mut() {
			frame.has_list = true;
		}
		let mut around = around.at(kind);
		if self
			.event_targets
			.insert_shared(id, self.shown, id, around.event_target)
		{
			around.event_target = Some(id);
		}
		if has_list {
			self.nodes
				.get_mut(id)
				.list_mut()
				.refresh_event_target(around.event_target);
		}
		if has_children || has_list {
			self.keep_descendants(id, around);
		}

		if cacheable {
			let frame = self
				.keep_frames
				.pop()
				.expect("keep_frames matches cacheable push");
			if !frame.had_dirty_descendant {
				let targets = self
					.event_targets
					.entries_from(frame.targets_start)
					.map(|(node, target, parent)| CachedTarget {
						node,
						target: Rc::clone(target),
						internal_parent: (parent != outer_event_target).then_some(parent).flatten(),
					})
					.collect();
				if let Some(parent_frame) = self.keep_frames.last_mut()
					&& !parent_frame.had_dirty_descendant
				{
					parent_frame
						.descendant_views
						.extend(frame.descendant_views.iter().copied());
					parent_frame.has_list |= frame.has_list;
				}
				self.nodes.get_mut(id).subtree_cache = Some(Box::new(SubtreeCache {
					descendant_views: frame.descendant_views,
					targets,
					has_list: frame.has_list,
					list_generation: self.list_generation,
					around_event_target: outer_event_target,
				}));
			}
		}
	}

	fn can_skip_subtree(&self, cache: &SubtreeCache, around_event_target: Option<NodeId>) -> bool {
		if cache.has_list
			&& (cache.list_generation != self.list_generation
				|| cache.around_event_target != around_event_target)
		{
			return false;
		}
		cache.descendant_views.iter().all(|&view_node| {
			self.nodes
				.get(view_node)
				.views
				.iter()
				.all(|view| self.is_up_to_date(view))
		})
	}

	fn keep_descendants(&mut self, id: NodeId, around: Around<'_>) {
		let (group, long_pressed) = {
			let node = self.nodes.get(id);
			(node.group.clone(), node.props.long_pressed_with())
		};
		let around = around.inside(
			&self.nodes.get(id).props,
			group.as_ref(),
			long_pressed.as_ref(),
		);
		let children = self.nodes.get(id).children.len();
		if children > 0 {
			let mut changed = false;
			for index in 0..children {
				let child = self.nodes.get(id).children[index];
				let placed = self.place_kept(child, around, false);
				if placed != child {
					self.nodes.get_mut(id).children[index] = placed;
					changed = true;
				}
			}
			if changed {
				self.writer.set_children(id, &self.nodes.get(id).children);
			}
		}
		let rows = self
			.nodes
			.get(id)
			.list
			.as_ref()
			.map_or(0, |list| list.rows.iter().len());
		for at in 0..rows {
			let held = self.nodes.get(id).list().rows.iter().nth(at);
			let (row, node) = held.expect("a list that is kept keeps its rows");
			let placed = self.place_kept(node, around, true);
			if placed != node {
				self.nodes.get_mut(id).list_mut().rows.set(row, placed);
				self.writer.list_rows(id, row, &[placed]);
			}
		}
		self.follow_focus_inside(id);
	}

	/// Makes the node that now shows `element`: `existing`, which the caller found to be a node
	/// that [`fits`](Node::fits) it, or a new one.
	fn reconcile<'update>(
		&mut self, existing: Option<NodeId>, element: NodeElement,
		text: Cow<'update, InheritedText>, around: Around<'update>,
	) -> Made<'update> {
		let kind = element.kind();
		match element {
			NodeElement::Div {
				interactivity,
				children,
				inline_at,
			} => {
				let placed = |props: NodeProps, _: &InheritedText| props.with_inline_at(inline_at);
				let made = self.interactive(existing, kind, interactivity, placed, text, around);
				Made {
					held: Held::Children(children),
					..made
				}
			}
			NodeElement::Text(styled) => {
				let presses = TextPresses::default();
				self.reconcile_text(existing, None, styled, presses, text, around)
			}
			NodeElement::InteractiveText(interactive) => {
				let (element_id, styled, presses) = interactive.into_parts();
				self.reconcile_text(existing, Some(element_id), styled, presses, text, around)
			}
			NodeElement::LiveText(live) => self.reconcile_live_text(existing, live, text, around),
			NodeElement::List(list) => {
				let ListNodeElement {
					interactivity,
					rows,
					render,
					layout,
				} = *list;
				let made =
					self.reconcile_list(existing, interactivity, &rows, layout, text, around);
				Made {
					held: Held::Rows(rows, render),
					..made
				}
			}
			NodeElement::Img(img) => {
				let ImgNodeElement {
					interactivity,
					source,
					style,
				} = *img;
				self.reconcile_image(existing, interactivity, &source, style, text, around)
			}
			NodeElement::Svg(svg) => self.reconcile_svg(existing, *svg, text, around),
			NodeElement::TextInput(mut input) => {
				let mut interactivity = mem::take(&mut input.interactivity);
				let state = input.state.read(self.cx);
				interactivity
					.extras_mut()
					.tracked_focus_handle
					.get_or_insert_with(|| state.focus_handle().clone());
				let highlighted = StyledText::new(state.text().clone())
					.with_highlights(mem::take(&mut input.highlights));
				let images = Rc::clone(&self.cx.embedded_images);
				let rem_size = self.window.rem_size();
				let shown = |props: NodeProps, text: &InheritedText| {
					let locate = |source: &ImageSource| images.location(source);
					props.with_text_input(&input, highlighted, &text.style, &locate, rem_size)
				};
				let made = self.interactive(existing, kind, interactivity, shown, text, around);
				Made {
					held: Held::Input(input.state),
					..made
				}
			}
			NodeElement::NativeView(native) => {
				let NativeViewNodeElement {
					interactivity,
					view,
				} = *native;
				let shown = |props: NodeProps, _: &InheritedText| props.with_native_view(view);
				self.interactive(existing, kind, interactivity, shown, text, around)
			}
			NodeElement::Overlay(element) => {
				self.reconcile_overlay(existing, *element, text, around)
			}
			NodeElement::Canvas(canvas) => {
				let CanvasNodeElement {
					interactivity,
					paint,
				} = *canvas;
				self.reconcile_canvas(existing, interactivity, paint, text, around)
			}
		}
	}

	/// Does what [`reconcile`](Self::reconcile) does for a text, which holds no live text, and is
	/// the target of the taps and long presses on its ranges if `presses` gives it any.
	fn reconcile_text<'update>(
		&mut self, existing: Option<NodeId>, element_id: Option<ElementId>, styled: StyledText,
		presses: TextPresses, text: Cow<'update, InheritedText>, mut around: Around<'update>,
	) -> Made<'update> {
		let selection_action = styled.selection_listener();
		let reports_to = styled.layout_reports_to();
		let mut props = self.text_props(styled, &presses, &text);
		let laid_text = reports_to.is_some().then(|| {
			let before = existing.and_then(|id| self.nodes.get(id).laid_text.as_ref());
			let host = self.window.text_layouts();
			LaidText::after(
				before,
				props.laid_out_text(),
				host,
				self.window.environment(),
			)
		});
		let mut listeners = Listeners::default();
		if let Some((laid, reports_to)) = laid_text.as_ref().zip(reports_to) {
			if let Some(layout) = reports_to.layout {
				layout.shows(Rc::clone(laid));
				props = props.with_reports_layout_in_window(true);
				let laid = Rc::clone(laid);
				let placed = move |bounds: &Bounds<Pixels>, _: &mut Window, _: &mut App| {
					laid.placed(*bounds);
				};
				listeners
					.layout_in_window
					.push(ElementListener::new(placed));
			}
			let laid = Rc::clone(laid);
			let listener = reports_to.listener;
			let laid_out = move |reported: &ReportedMetrics, window: &mut Window, cx: &mut App| {
				if let Some(metrics) = laid.report(reported)
					&& let Some(listener) = &listener
				{
					listener.call(&metrics, window, cx);
				}
			};
			listeners.text_layout = Some(ElementListener::new(laid_out));
		}
		let id = self.node(existing, NodeKind::Text, element_id, props);
		self.nodes.get_mut(id).laid_text = laid_text;
		let TextPresses {
			clicks,
			long_presses,
		} = presses;
		if clicks.is_some()
			|| long_presses.is_some()
			|| selection_action.is_some()
			|| listeners.text_layout.is_some()
		{
			let listener = |pressed: Option<PressedRanges>| pressed.map(|pressed| pressed.listener);
			let target = EventTarget {
				listeners: Listeners {
					text_click: listener(clicks),
					text_long_press: listener(long_presses),
					selection_action,
					..listeners
				},
				clickable: false,
				focus: None,
				key_context: None,
				holds_events: false,
			};
			self.target(id, target, &mut around);
		}
		Made {
			id,
			held: Held::Text(None),
			group: None,
			text,
			around,
		}
	}

	/// Does what [`reconcile`](Self::reconcile) does for a text that shows `live`, which holds what
	/// its node keeps of it.
	fn reconcile_live_text<'update>(
		&mut self, existing: Option<NodeId>, live: LiveText, text: Cow<'update, InheritedText>,
		around: Around<'update>,
	) -> Made<'update> {
		let (binding, shown) = TextBinding::new(live, self.cx);
		let props = self
			.text_props(StyledText::new(shown.text), &TextPresses::default(), &text)
			.with_accessibility_label(shown.accessibility_label);
		let id = self.node(existing, NodeKind::Text, None, props);
		Made {
			id,
			held: Held::Text(Some(binding)),
			group: None,
			text,
			around,
		}
	}

	/// The props of a text node that shows `styled`, whose ranges `presses` presses, in what
	/// `text` has it inherit.
	fn text_props(
		&self, styled: StyledText, presses: &TextPresses, text: &InheritedText,
	) -> NodeProps {
		let mut transitions = Vec::new();
		let mut bindings = Vec::new();
		text.move_node(NodeKind::Text, &mut transitions, &mut bindings);
		let images = &self.cx.embedded_images;
		let locate = |source: &ImageSource| images.location(source);
		let rem_size = self.window.rem_size();
		let mut props = NodeProps::for_text(styled, presses, &text.style, &locate, rem_size);
		if !transitions.is_empty() {
			props = props.with_transitions(&transitions);
		}
		if !bindings.is_empty() {
			props = props.with_bindings(bindings);
		}
		props
	}

	/// Does what [`reconcile`](Self::reconcile) does for an image, which holds what is shown in its
	/// place while the host loads it, or once the host cannot.
	fn reconcile_image<'update>(
		&mut self, existing: Option<NodeId>, mut interactivity: Interactivity,
		source: &ImageSource, mut style: ImageStyle, text: Cow<'update, InheritedText>,
		around: Around<'update>,
	) -> Made<'update> {
		let reports_load = style.reports_load();
		if let Some(listener) = style.on_load.take() {
			interactivity.listeners_mut().image_load = Some(listener);
		}
		let source = self.cx.embedded_images.location(source);
		let load = if source.uri().is_empty() {
			Some(ImageLoad::Failed)
		} else {
			existing
				.map(|id| self.nodes.get(id))
				.filter(|node| node.props.image_source() == source.uri().as_str())
				.and_then(|node| node.image_load)
		};
		let shown =
			|props: NodeProps, _: &InheritedText| props.with_image(source, &style, reports_load);
		let kind = NodeKind::Image;
		let made = self.interactive(existing, kind, interactivity, shown, text, around);
		self.nodes.get_mut(made.id).image_load = load;
		let replacement = load.and_then(|load| style.replacement(load));
		Made {
			held: Held::Children(replacement.into_iter().collect()),
			..made
		}
	}

	/// Does what [`reconcile`](Self::reconcile) does for an SVG, which is shown in the text's color
	/// unless it is a document that keeps its own colors.
	fn reconcile_svg<'update>(
		&mut self, existing: Option<NodeId>, svg: SvgNodeElement,
		text: Cow<'update, InheritedText>, around: Around<'update>,
	) -> Made<'update> {
		let SvgNodeElement {
			interactivity,
			source,
			fit,
		} = svg;
		let content = source.and_then(|source| match source {
			SvgSource::Asset(path) => self.cx.svg_document(path).map(SvgContent::Document),
			SvgSource::Document(document) => Some(SvgContent::Document(document)),
			SvgSource::Path(path) => Some(SvgContent::Path(path)),
		});
		let shown = |props: NodeProps, text: &InheritedText| {
			let color = text.svg_color();
			match content {
				Some(content @ SvgContent::Document(_)) if fit.preserves_colors => {
					props.with_svg(content, color, fit)
				}
				Some(content) if color.is_some() => props.with_svg(content, color, fit),
				_ => props,
			}
		};
		self.interactive(existing, NodeKind::Svg, interactivity, shown, text, around)
	}

	/// Does what [`reconcile`](Self::reconcile) does for a list, which has `rows`, but leaves
	/// what it holds to the caller.
	///
	/// # Panics
	///
	/// Panics if the list has more than one lane and is aligned to its bottom or follows its end,
	/// refreshes and is horizontal, or is reordered and has no state.
	fn reconcile_list<'update>(
		&mut self, existing: Option<NodeId>, interactivity: Interactivity, rows: &RowCount,
		mut layout: ListLayout, text: Cow<'update, InheritedText>, around: Around<'update>,
	) -> Made<'update> {
		let (alignment, follows_end, link) = match rows {
			RowCount::Fixed { .. } => (ListAlignment::Top, false, NamedValues::default()),
			RowCount::Tracked(state) => {
				(state.alignment(), state.follows_end(), state.scroll_link())
			}
		};
		assert!(
			layout.lanes == 1 || alignment == ListAlignment::Top,
			"a list aligned to its bottom has one lane"
		);
		assert!(
			layout.lanes == 1 || !follows_end,
			"a list that follows its end has one lane"
		);
		let listeners = interactivity
			.extras
			.as_deref()
			.and_then(|extras| extras.listeners.list.as_deref());
		let refreshable = listeners.is_some_and(|listeners| listeners.refresh.is_some());
		assert!(
			layout.axis == Axis::Vertical || !(refreshable || layout.refreshing),
			"a list that refreshes is vertical"
		);
		let sticky = layout.sticky_headers.as_records().iter().len() > 0;
		assert!(
			!sticky || (layout.axis == Axis::Vertical && !layout.staggered),
			"a list with sticky headers is vertical and not staggered"
		);
		assert!(
			!layout.paged || (layout.lanes == 1 && !sticky),
			"a pager is in one lane and has no sticky headers"
		);
		assert!(
			!layout.paged || layout.snap == ScrollSnap::None,
			"a pager settles on its pages and not as a scroll snap says"
		);
		assert!(
			!layout.paged || layout.item_gap == Pixels::ZERO,
			"a pager has no gap between its items"
		);
		assert!(
			!layout.paged
				|| (layout.content_padding_along_start == Pixels::ZERO
					&& layout.content_padding_along_end == Pixels::ZERO),
			"a pager has no padding along it"
		);
		let reorderable = listeners.is_some_and(|listeners| listeners.reorder.is_some());
		assert!(
			!reorderable || matches!(rows, RowCount::Tracked(_)),
			"a list that is reordered has a `ListState` to move its items in"
		);
		let scroll_state = listeners.is_some_and(|listeners| listeners.scroll_state.is_some());
		let pulled = NamedValues::refresh_pulled(mem::take(&mut layout.refresh_pulls), self.cx);
		let indicator = layout.refresh_indicator;
		let aligned = |props: NodeProps, _: &InheritedText| {
			props
				.with_list_alignment(alignment)
				.with_list_follows_end(follows_end)
				.with_list_layout(layout, refreshable)
				.with_list_reorderable(reorderable)
				.with_list_scroll_state(scroll_state)
				.with_list_refresh_display(pulled, indicator)
				.with_scroll_link(link)
		};
		if let Some(frame) = self.keep_frames.last_mut() {
			frame.has_list = true;
		}
		let kind = NodeKind::List;
		self.interactive(existing, kind, interactivity, aligned, text, around)
	}

	/// Does what [`reconcile`](Self::reconcile) does for a canvas, which is drawn once its size is
	/// known.
	fn reconcile_canvas<'update>(
		&mut self, existing: Option<NodeId>, mut interactivity: Interactivity, paint: PaintCanvas,
		text: Cow<'update, InheritedText>, around: Around<'update>,
	) -> Made<'update> {
		let styled = interactivity
			.base_style
			.as_deref()
			.and_then(|style| canvas::styled_size(style, self.window.rem_size()));
		let shown = existing.map(|id| self.nodes.get(id).canvas());
		let size = shown.map_or(styled, |canvas| canvas.size(styled));
		let list = match (size, paint) {
			(Some(size), PaintCanvas::Once(paint)) => self.window.record(size, paint, self.cx),
			(None, PaintCanvas::Once(_)) => DisplayListBuf::default(),
			(size, PaintCanvas::Driven(paint)) => {
				let binding = paint.bind(size, self.window, self.cx);
				interactivity.extras_mut().bindings.push(binding);
				DisplayListBuf::default()
			}
		};
		let images = self.window.take_canvas_images();
		let drawn = |props: NodeProps, _: &InheritedText| props.with_display_list(list);
		let kind = NodeKind::Canvas;
		let made = self.interactive(existing, kind, interactivity, drawn, text, around);
		self.nodes
			.get_mut(made.id)
			.canvas_mut()
			.drawn(styled, size, images);
		made
	}

	/// Does what [`reconcile`](Self::reconcile) does for an overlay, which keeps the order it was
	/// mounted in and, while it traps focus, the handle it tracks.
	fn reconcile_overlay<'update>(
		&mut self, existing: Option<NodeId>, element: OverlayElement,
		text: Cow<'update, InheritedText>, around: Around<'update>,
	) -> Made<'update> {
		let OverlayElement {
			mut interactivity,
			children,
			behavior,
			dismiss,
			anchor,
			anchor_offset,
			edge_margin,
			z_index,
		} = element;
		if let Some(dismiss) = dismiss {
			behavior.listen_for_dismissal(dismiss, interactivity.listeners_mut());
		}
		let kept = existing.and_then(|id| self.nodes.get(id).overlay.as_ref());
		let kept_order = kept.map(Overlay::order);
		let kept_handle = kept.and_then(Overlay::trap_handle).cloned();
		let stacking = Stacking {
			z_index,
			order: kept_order.unwrap_or_else(|| overlay::next_order(self.overlays)),
		};
		let handle = behavior.traps_focus.then(|| {
			let tracked = &mut interactivity.extras_mut().tracked_focus_handle;
			tracked
				.get_or_insert_with(|| kept_handle.unwrap_or_else(FocusHandle::new))
				.clone()
		});
		let shown = |props: NodeProps, _: &InheritedText| {
			props.with_overlay(behavior, anchor, anchor_offset, edge_margin, stacking)
		};
		let kind = NodeKind::Overlay;
		let made = self.interactive(existing, kind, interactivity, shown, text, around);
		Made {
			held: Held::Overlay {
				children,
				stacking,
				handle,
			},
			..made
		}
	}

	/// Makes `existing`, or a new node of `kind`, show what `interactivity` decides of a node and
	/// what `of_kind` adds to those props for an element of that kind, given the text style the
	/// element has. The element inherits `text` and has `around` around it. The node is made
	/// holding nothing, which the caller changes.
	#[expect(
		clippy::too_many_lines,
		reason = "it lowers each field of the element's interactivity, which the destructuring \
		          names one to a line"
	)]
	fn interactive<'update>(
		&mut self, existing: Option<NodeId>, kind: NodeKind, interactivity: Interactivity,
		of_kind: impl FnOnce(NodeProps, &InheritedText) -> NodeProps,
		text: Cow<'update, InheritedText>, around: Around<'update>,
	) -> Made<'update> {
		let Interactivity {
			element_id,
			mut base_style,
			extras,
		} = interactivity;
		let Some(extras) = extras else {
			return self.interactive_plain(
				existing,
				kind,
				element_id,
				base_style.as_deref(),
				of_kind,
				text,
				around,
			);
		};
		let InteractivityExtras {
			group,
			press,
			hover_style,
			listeners,
			tracked_scroll_handle,
			scroll_anchor,
			snap_offsets,
			tracked_focus_handle,
			focusable,
			tab_place,
			key_context,
			accessibility,
			safe_area_padding,
			mut transitions,
			entrance_style,
			exit_style,
			avoids_keyboard,
			occludes,
			drag_handle,
			touch_target,
			hit_slop,
			clip_shape,
			drawings,
			host_view,
			bindings,
			drag,
			pinch,
			back_value,
			mut focus,
			tracked_frame,
			frame_lengths,
		} = *extras;
		let own_focus_handle = (focusable && tracked_focus_handle.is_none()).then(|| {
			let kept = existing.and_then(|id| self.nodes.get(id).focus_handle.clone());
			kept.unwrap_or_else(FocusHandle::new)
		});
		let focus_handle = tracked_focus_handle.as_ref().or(own_focus_handle.as_ref());
		if let Some(handle) = focus_handle {
			self.focus_styles(handle, &mut focus, around.event_target)
				.into_iter()
				.flatten()
				.for_each(|shown| base_style.get_or_insert_default().refine(&shown));
		}
		let rem_size = self.window.rem_size();
		let (drawing, drawn_around) = self
			.draw_around(existing, drawings, base_style.as_deref())
			.unzip();
		let mut bindings: Vec<NodeBinding> = if bindings.is_empty() {
			Vec::new()
		} else {
			let empty_style = base_style.is_none().then(StyleRefinement::default);
			let base_ref = base_style
				.as_deref()
				.or(empty_style.as_ref())
				.expect("either base_style or empty_style is present");
			let states = [
				press.pressed_style(),
				hover_style.as_deref(),
				focus.focused_style(),
			];
			bindings
				.into_iter()
				.map(|binding| {
					binding.lower(
						base_ref,
						states.into_iter().flatten(),
						entrance_style.as_deref(),
						exit_style.as_deref(),
						&transitions,
						&frame_lengths,
						rem_size,
						self.cx,
					)
				})
				.collect()
		};
		let refined = text.refined(base_style.as_deref(), &transitions, &bindings);
		let text = refined.map_or(text, Cow::Owned);
		text.move_node(kind, &mut transitions, &mut bindings);
		let entrance_style = entrance_style.filter(|_| existing.is_none() && self.entering);
		let needs_style = press.pressed_style().is_some()
			|| hover_style.is_some()
			|| focus.focused_style().is_some()
			|| entrance_style.is_some()
			|| exit_style.is_some();
		let pointer_events = listeners.pointer_events();
		let images = &self.cx.embedded_images;
		let locate = |source: &ImageSource| images.location(source);
		let (style, props) = if needs_style {
			let style = match base_style {
				Some(base) => Style::default().refined(*base),
				None => Style::default(),
			};
			let props = NodeProps::for_container(&style, pointer_events, &locate, rem_size);
			(Some(style), props)
		} else {
			let base = base_style.as_deref();
			let props =
				NodeProps::for_container_refinement(base, pointer_events, &locate, rem_size);
			(None, props)
		};
		let entrance_style = entrance_style.map(|entrance| {
			style
				.as_ref()
				.expect("entrance style materializes base style")
				.clone()
				.refined(*entrance)
		});
		let exit_style = exit_style.map(|exit| {
			style
				.as_ref()
				.expect("exit style materializes base style")
				.clone()
				.refined(*exit)
		});
		let mut around = around.at(kind);
		let (feedback, dropped) =
			press.settle(listeners.make_click_target(), around.pressed_with.group());
		let props = props.with_press(feedback, style.as_ref(), rem_size, self.cx);
		let props = match &tracked_scroll_handle {
			Some(handle) if kind.scrolls() => props
				.with_scroll_link(handle.scroll_link())
				.with_reports_scroll_layout(),
			_ => props,
		};
		assert!(
			snap_offsets.is_empty() || kind == NodeKind::ScrollX,
			"only an element that scrolls sideways and not up and down has snap offsets"
		);
		let props = props.with_scroll_snap(&snap_offsets);
		let tab_place = focus_handle.map_or(tab_place, |handle| handle.tab_place().or(tab_place));
		let holds_events = kind == NodeKind::Overlay || occludes;
		let props = of_kind(props, &text)
			.with_focusable(focus_handle.is_some())
			.with_tab_place(tab_place)
			.with_accessibility(accessibility, &listeners)
			.with_dismissable(!listeners.dismiss_action.is_empty())
			.with_taps(
				&listeners,
				around.long_pressed_with.filter(|_| !occludes),
				!holds_events && self.event_targets.clicked(around.event_target),
			)
			.with_reports_layout(!listeners.layout.is_empty())
			.with_reports_layout_in_window(!listeners.layout_in_window.is_empty())
			.with_reports_selection_layout(listeners.selection_layout.is_some())
			.with_safe_area_padding(safe_area_padding)
			.with_touch_target(touch_target)
			.with_hit_slop(hit_slop)
			.with_raw_pointer(listeners.raw_pointer())
			.with_clip_shape(clip_shape)
			.with_content_drawing(drawing)
			.with_host_view(host_view)
			.with_transitions(&transitions)
			.with_avoids_keyboard(avoids_keyboard)
			.with_occludes(occludes)
			.with_drag_handle(drag_handle)
			.with_bindings(bindings)
			.with_drag(drag.map(|drag| drag.lower(kind, rem_size, self.cx)))
			.with_pinch(pinch.map(|pinch| pinch.lower(self.cx)))
			.with_back_handler(self.back_handler(existing, &listeners))
			.with_back_value(self.back_value(back_value, &listeners))
			.with_frames(tracked_frame.map(FrameHandle::id), &frame_lengths)
			.with_exit(exit_style.as_ref(), rem_size);
		let focused_group = around.focused_with.group();
		let kept = existing.map(|id| &self.nodes.get(id).props);
		let (props, dropped_focus) = props
			.with_hover(
				hover_style,
				style.as_ref(),
				rem_size,
				!listeners.hover.is_empty(),
			)
			.with_focus(focus, kind, focused_group, style.as_ref(), rem_size, kept);
		let entrance = entrance_style.map(|entrance| props.drawn_values(&entrance, rem_size));
		let id = self.node(existing, kind, element_id, props);
		if let Some(entrance) = entrance
			&& entrance.as_records() != AnimatedValues::NONE
		{
			self.writer.enter(id, entrance.as_records());
		}
		if let Some(scroll) = &mut self.nodes.get_mut(id).scroll
			&& scroll.track(tracked_scroll_handle)
		{
			self.window.request_animation_frame();
		}
		let target = EventTarget {
			listeners,
			clickable: self.nodes.get(id).props.clickable(),
			focus: focus_handle.map(FocusHandle::downgrade),
			key_context,
			holds_events,
		};
		let node = self.nodes.get_mut(id);
		node.focus_handle = own_focus_handle;
		node.scroll_anchor = scroll_anchor;
		node.drawn_around = drawn_around;
		self.target(id, target, &mut around);
		self.grouped(id, group.clone(), dropped, dropped_focus, around);
		Made {
			id,
			held: Held::Nothing,
			group,
			text,
			around,
		}
	}

	/// Records `drawings`, if there are any, around what `existing` or a new node of `style` shows,
	/// at the size that it has as far as is known, which the node keeps.
	fn draw_around(
		&mut self, existing: Option<NodeId>, drawings: Vec<DrawingAround>,
		style: Option<&StyleRefinement>,
	) -> Option<(DisplayListBuf, Box<Canvas>)> {
		if drawings.is_empty() {
			return None;
		}
		let shown = existing.and_then(|id| self.nodes.get_mut(id).drawn_around.take());
		let mut canvas = shown.unwrap_or_default();
		let rem_size = self.window.rem_size();
		let styled = style.and_then(|style| canvas::styled_size(style, rem_size));
		let size = canvas.size(styled);
		let list = DrawingAround::record(drawings, size, self.window, self.cx);
		canvas.drawn(styled, size, self.window.take_canvas_images());
		Some((list, canvas))
	}

	/// The styles of `focus` that the element that tracks `handle` has now, inside `around`, the
	/// nearest target around it, in the order they refine its own.
	fn focus_styles(
		&self, handle: &FocusHandle, focus: &mut Focus, around: Option<NodeId>,
	) -> [Option<Box<StyleRefinement>>; 2] {
		if focus.style.is_none() && focus.in_style.is_none() {
			return [None, None];
		}
		let Some(focused) = self.window.focus_state().focused() else {
			return [None, None];
		};
		let is_focused = handle == focused;
		let in_focus = is_focused || self.event_targets.tracked_around(around, focused);
		[
			focus.in_style.take().filter(|_| in_focus),
			focus.style.take().filter(|_| is_focused),
		]
	}

	/// Fast path for [`interactive`](Self::interactive) when the element has no cold interactivity
	/// extras (no listeners, animations, press/hover/focus styles, accessibility, or gestures).
	#[expect(
		clippy::too_many_arguments,
		reason = "takes the reconciliation context plus unpacked element_id and base_style when \
		          InteractivityExtras is absent"
	)]
	fn interactive_plain<'update>(
		&mut self, existing: Option<NodeId>, kind: NodeKind, element_id: Option<ElementId>,
		base_style: Option<&StyleRefinement>,
		of_kind: impl FnOnce(NodeProps, &InheritedText) -> NodeProps,
		text: Cow<'update, InheritedText>, around: Around<'update>,
	) -> Made<'update> {
		let refined = base_style.and_then(|style| text.refined(Some(style), &[], &[]));
		let text = refined.map_or(text, Cow::Owned);
		let mut around = around.at(kind);
		let images = &self.cx.embedded_images;
		let locate = |source: &ImageSource| images.location(source);
		let rem_size = self.window.rem_size();
		let props =
			NodeProps::for_container_refinement(base_style, PointerEvents::None, &locate, rem_size);
		let mut props = of_kind(props, &text);
		if matches!(kind, NodeKind::Text | NodeKind::TextInput | NodeKind::Svg) {
			let mut transitions = Vec::new();
			let mut bindings = Vec::new();
			text.move_node(kind, &mut transitions, &mut bindings);
			if !transitions.is_empty() {
				props = props.with_transitions(&transitions);
			}
			if !bindings.is_empty() {
				props = props.with_bindings(bindings);
			}
		}
		let kept = existing.map(|id| &self.nodes.get(id).props);
		let props = props.with_default_focus(kind, kept);
		let id = self.node(existing, kind, element_id, props);
		if let Some(scroll) = &mut self.nodes.get_mut(id).scroll {
			scroll.track(None);
		}
		if kind == NodeKind::Overlay {
			let target = EventTarget {
				listeners: Listeners::default(),
				clickable: false,
				focus: None,
				key_context: None,
				holds_events: true,
			};
			self.target(id, target, &mut around);
		}
		let node = self.nodes.get_mut(id);
		node.focus_handle = None;
		node.scroll_anchor = None;
		node.drawn_around = None;
		node.group = None;
		if around.focused_with != Nearest::Nothing {
			node.warned_focus_group = None;
		}
		Made {
			id,
			held: Held::Nothing,
			group: None,
			text,
			around,
		}
	}

	/// Places what `made` holds in its node, in the element's scope. Returns the node.
	fn place_held(&mut self, made: Made<'_>) -> NodeId {
		let Made {
			id,
			held,
			group,
			text,
			around,
		} = made;
		self.nodes.get_mut(id).subtree_cache = None;
		let node = self.nodes.get(id);
		let long_pressed = node.props.long_pressed_with();
		let inherited = Inherited {
			text: &text,
			around: around.inside(&node.props, group.as_ref(), long_pressed.as_ref()),
		};
		self.window.start_element(node.element_id.clone());
		match held {
			Held::Nothing => {}
			Held::Children(children) => self.reconcile_children(id, children, inherited),
			Held::Rows(rows, render) => self.reconcile_rows(id, rows, render, inherited),
			Held::Input(state) => {
				let node = &mut self.nodes.get_mut(id).input;
				InputNode::reconcile(node, id, &state, self.writer, self.cx);
			}
			Held::Text(binding) => self.nodes.bind_text(id, binding),
			Held::Overlay {
				children,
				stacking,
				handle,
			} => {
				self.reconcile_children(id, children, inherited);
				let overlay = &mut self.nodes.get_mut(id).overlay;
				Overlay::update(overlay, id, stacking, handle, self.focus_moves);
			}
		}
		self.window.end_element();
		self.follow_focus_inside(id);
		id
	}

	/// Has the node `id` show focus through its view if a node in it does, now that what is in it
	/// is placed: its view then takes its parent's state, or goes without Android's default
	/// highlight if Android focuses it.
	fn follow_focus_inside(&mut self, id: NodeId) {
		follow_focus_inside(
			self.nodes,
			id,
			self.default_props,
			self.values,
			self.writer,
			self.cx,
		);
	}

	/// Has the host report events on `id` as `target` says, and the elements inside it find it as
	/// the nearest target around them, if `target` takes any event: if it has listeners, is
	/// clickable, tracks focus, has a key context or is an overlay.
	fn target(&mut self, id: NodeId, target: EventTarget, around: &mut Around<'_>) {
		if target.clickable
			|| target.focus.is_some()
			|| target.key_context.is_some()
			|| !target.listeners.is_empty()
			|| target.holds_events
		{
			self.event_targets.insert(id, target, around.event_target);
			around.event_target = Some(id);
		}
	}

	/// Records on the node `id` the `group` that its element names, and warns once of each group
	/// whose feedback the element leaves out: each in `dropped` if Android presses the element
	/// with another click target, and `dropped_focus` if Android focuses another element in its
	/// place, as `around` says.
	fn grouped(
		&mut self, id: NodeId, group: Option<SharedString>, dropped: Vec<SharedString>,
		dropped_focus: Option<SharedString>, around: Around<'_>,
	) {
		let node = self.nodes.get_mut(id);
		node.group = group;
		if around.focused_with != Nearest::Nothing && dropped_focus != node.warned_focus_group {
			if let Some(name) = &dropped_focus {
				log::warn!(
					"an element is sent without its focus style for the group `{name}`: Android \
					 focuses the nearest element around it that it can focus, and that is not \
					 the nearest element of the group"
				);
			}
			node.warned_focus_group = dropped_focus;
		}
		if around.pressed_with == Nearest::Nothing {
			return;
		}
		for name in dropped {
			if !node.warned_groups.contains(&name) {
				log::warn!(
					"an element is sent without its feedback for the group `{name}`: Android \
					 presses it with the nearest click target around it, and that is not the \
					 nearest element of the group"
				);
				node.warned_groups.push(name);
			}
		}
	}

	/// Where the back listeners of an element whose node is `existing` come in the order that the
	/// window's were given in, if it has any: as they came if the node had them, and last if not.
	fn back_handler(&mut self, existing: Option<NodeId>, listeners: &Listeners) -> Option<u32> {
		if listeners.back.is_empty() {
			return None;
		}
		let kept = existing.and_then(|id| self.nodes.get(id).props.back_handler());
		Some(kept.unwrap_or_else(|| {
			*self.back_handlers = self
				.back_handlers
				.checked_add(1)
				.expect("an app gives fewer than 2^32 elements a back listener");
			*self.back_handlers
		}))
	}

	/// The value that the back gesture of an element whose listeners are `listeners` moves, if it
	/// names one.
	///
	/// # Panics
	///
	/// Panics if it names one but has no back listener.
	fn back_value(&self, value: Option<Entity<DrivenValue>>, listeners: &Listeners) -> NamedValues {
		assert!(
			value.is_none() || !listeners.back.is_empty(),
			"an element's back gesture moves a value only if the element has a back listener"
		);
		NamedValues::back(value, self.cx)
	}

	/// Gives the list `id` the rows that `rows` says it has, and has `render` render each row
	/// that the host has a node for or has asked for, and the header of the section that the
	/// first row it asked for is in.
	fn reconcile_rows(
		&mut self, id: NodeId, rows: RowCount, mut render: RenderRows, inherited: Inherited<'_>,
	) {
		let window = self.window.viewport_size();
		let node = self.nodes.get_mut(id);
		let in_sight = list::rows_in_sight(window, node.props.list());
		let list = node.list_mut();
		list.splice(id, rows, in_sight, self.removed, self.writer);
		// Nothing reads the rows of the list while they are rendered: what is placed is in them.
		let before = mem::take(&mut list.rows);
		let Range { start, end } = list.wanted;
		let header = list::header_before(self.nodes.get(id).props.sticky_headers(), start..end);
		let unasked = before.iter().map(|(row, _)| row);
		let unasked = unasked.filter(|row| !(start..end).contains(row) && Some(*row) != header);
		let mut shown: Vec<u32> = unasked.chain(header).chain(start..end).collect();
		shown.sort_unstable();

		let mut rows = Rows::default();
		// The nodes that the rows just before the next one are given and the host has yet to be.
		let mut given = Vec::new();
		for run in shown.chunk_by(|row, next| row + 1 == *next) {
			let first = run[0];
			let range = index(first)..index(first) + run.len();
			let mut elements = render.render(range, self.window, self.cx).into_iter();
			let mut row = first;
			while !elements.as_slice().is_empty() {
				let had = before.get(row);
				let entering = self.entering;
				self.entering &= had.is_some();
				let opened = self.open_row(&mut elements, had, inherited);
				let node = self.place(opened);
				self.entering = entering;
				rows.set(row, node);
				if had == Some(node) {
					self.give_rows(id, row, &mut given);
				} else {
					given.push(node);
				}
				row += 1;
			}
			self.give_rows(id, row, &mut given);
		}
		let list = self.nodes.get_mut(id).list_mut();
		list.rows = rows;
		list.render = Some(render);
		list.row_context = Some(RowContext {
			text: inherited.text.clone(),
			around: inherited.around.to_owned(),
			owner_node: self
				.current_view_node
				.expect("a list is rendered inside a view"),
			element_ids: self.window.current_view_element_ids(),
		});
		list.range_dirty = false;
		list.focus_dirty = false;
	}

	/// Renders only the missing row indices in `missing` (which must be strictly ascending) and
	/// inserts their new nodes into list `id`.
	fn reconcile_missing_rows(
		&mut self, id: NodeId, missing: &[u32], render: &mut RenderRows, inherited: Inherited<'_>,
	) {
		let mut given = Vec::new();
		for run in missing.chunk_by(|row, next| row + 1 == *next) {
			let first = run[0];
			let range = index(first)..index(first) + run.len();
			let mut elements = render.render(range, self.window, self.cx).into_iter();
			let mut row = first;
			while !elements.as_slice().is_empty() {
				let opened = self.open_row(&mut elements, None, inherited);
				let placed = self.place(opened);
				self.nodes.get_mut(id).list_mut().rows.set(row, placed);
				given.push(placed);
				row += 1;
			}
			self.give_rows(id, row, &mut given);
		}
	}

	/// Opens the next of `elements`, which are rows of a list, in the place of the node that its
	/// row had, `had`, if it fits it. A row is opened apart from the recursion of
	/// [`reconcile_rows`](Self::reconcile_rows), whose every level would otherwise hold it.
	#[inline(never)]
	fn open_row<'update>(
		&mut self, elements: &mut vec::IntoIter<AnyElement>, had: Option<NodeId>,
		inherited: Inherited<'update>,
	) -> Opened<'update> {
		let element = elements
			.next()
			.expect("rows are opened while elements are left");
		let element = self.lower(element);
		let existing = had.filter(|&node| self.nodes.get(node).shows(&element));
		if existing.is_none() {
			self.removed.extend(had);
		}
		let content = Content::Element(element, inherited.text);
		self.open(existing, content, inherited.around)
	}

	/// Writes the op that gives the host `nodes` for the rows of the list `id` that end before
	/// the row `end`, and leaves `nodes` empty.
	fn give_rows(&mut self, id: NodeId, end: u32, nodes: &mut Vec<NodeId>) {
		if nodes.is_empty() {
			return;
		}
		let count = u32::try_from(nodes.len()).expect("a list has fewer than 2^32 rows");
		self.writer.list_rows(id, end - count, nodes);
		nodes.clear();
	}

	/// Gives `props` to `existing`, or to a new node of `kind` if there is none.
	fn node(
		&mut self, existing: Option<NodeId>, kind: NodeKind, element_id: Option<ElementId>,
		mut props: NodeProps,
	) -> NodeId {
		if self.cx.debugging.name_nodes {
			let view = self.window.rendering_view_type();
			props = props.with_debug_name(debug_name(view, element_id.as_ref()));
		}
		if let Some(id) = existing {
			self.update_props(id, props);
			return id;
		}

		let id = self.nodes.insert(Node {
			kind,
			element_id,
			props,
			children: Vec::new(),
			views: Vec::new(),
			scroll: kind.scrolls().then(Scroll::default),
			list: (kind == NodeKind::List).then(List::default),
			canvas: (kind == NodeKind::Canvas).then(Canvas::default),
			drawn_around: None,
			image_load: None,
			input: None,
			live_text: None,
			laid_text: None,
			overlay: None,
			focus_handle: None,
			scroll_anchor: None,
			group: None,
			warned_groups: Vec::new(),
			warned_focus_group: None,
			subtree_cache: None,
		});
		let props = &self.nodes.get(id).props;
		if let Some(changes) = props.changes_from(self.default_props, self.default_props) {
			self.values.create(props.values(), self.writer, self.cx);
			self.writer.create(id, kind);
			self.writer.set_props(id, changes);
		} else {
			self.writer.create(id, kind);
		}
		id
	}

	/// Gives the node `id` `props`, and sends the host what changed.
	fn update_props(&mut self, id: NodeId, props: NodeProps) {
		let node = self.nodes.get_mut(id);
		if node.props != props {
			let was_stop = node.props.tab_place().stop == Some(true);
			let is_stop = props.tab_place().stop == Some(true);
			if let Some(changes) = props.changes_from(&node.props, self.default_props) {
				self.values.create(props.values(), self.writer, self.cx);
				self.writer.set_props(id, changes);
			}
			node.props = props;
			if was_stop != is_stop {
				if is_stop {
					self.nodes.tab_stops += 1;
				} else {
					self.nodes.tab_stops -= 1;
				}
			}
		}
	}

	fn reconcile_children(
		&mut self, parent: NodeId, children: Vec<AnyElement>, inherited: Inherited<'_>,
	) {
		let mut old = OldChildren::new(mem::take(&mut self.nodes.get_mut(parent).children));
		let mut new = Vec::with_capacity(children.len());
		let mut children = children.into_iter().enumerate();
		while let Some(child) = self.open_child(&mut children, &mut old, inherited) {
			new.push(self.place(child));
		}
		self.removed.extend(old.unused());
		if new != old.nodes {
			self.writer.set_children(parent, &new);
		}
		self.nodes.get_mut(parent).children = new;
	}

	/// Opens the next of `children` in the place of the node of `old` it is given, if it fits
	/// one. A child is opened apart from the recursion of
	/// [`reconcile_children`](Self::reconcile_children), whose every level would otherwise hold it.
	#[inline(never)]
	fn open_child<'update>(
		&mut self, children: &mut iter::Enumerate<vec::IntoIter<AnyElement>>,
		old: &mut OldChildren, inherited: Inherited<'update>,
	) -> Option<Opened<'update>> {
		let (index, child) = children.next()?;
		let child = self.lower(child);
		let existing = old.give(self.nodes, index, &child);
		let content = Content::Element(child, inherited.text);
		Some(self.open(existing, content, inherited.around))
	}
}

impl Renumber<'_> {
	/// Moves the subtree at `id` out of the tree as it was numbered, giving each node the next
	/// id, and writes the ops that create it under its new ids. `event_target` is the new id of
	/// the nearest node around it that is an event target. `view_node` is the new id of the
	/// nearest node around it that holds a view. Returns the new id of `id`.
	fn subtree(
		&mut self, id: NodeId, mut event_target: Option<NodeId>, view_node: Option<NodeId>,
	) -> NodeId {
		let mut node = self.numbered_before[slot_index(id)]
			.take()
			.expect("a node is in the tree once");
		node.subtree_cache = None;
		let new_id = self.nodes.insert_slot();
		let current_view_node = if node.views.is_empty() {
			view_node
		} else {
			Some(new_id)
		};
		self.create(new_id, &node);
		let is_target =
			self.event_targets
				.insert_shared(new_id, &self.event_targets_before, id, event_target);
		if is_target {
			event_target = Some(new_id);
		}
		if let Some(scroll) = &node.scroll
			&& scroll.offset != Point::default()
		{
			scroll_to(self.writer, new_id, scroll.offset, None);
		}
		if let Some(list) = &mut node.list {
			list.refresh_context(
				current_view_node.expect("a list is inside a view"),
				event_target,
			);
			let header = list::header_before(node.props.sticky_headers(), list.wanted.clone());
			let rows = list.snapshot(new_id, header, self.writer);
			self.rows(new_id, list, &rows, event_target, current_view_node);
		}
		if let Some(input) = &mut node.input {
			input.snapshot(new_id, self.writer, self.cx);
		}
		for child in &mut node.children {
			*child = self.subtree(*child, event_target, current_view_node);
		}
		if !node.children.is_empty() {
			self.writer.set_children(new_id, &node.children);
		}
		self.nodes.fill(new_id, node);
		new_id
	}

	/// Moves the nodes of `rows`, the rows that the list `id` gives a new host, out of the tree as
	/// it was numbered as [`subtree`](Self::subtree) does, gives them to `list` and writes the ops
	/// that give them to the host. `event_target` is the new id of the nearest node around them
	/// that is an event target.
	fn rows(
		&mut self, id: NodeId, list: &mut List, rows: &Rows, event_target: Option<NodeId>,
		view_node: Option<NodeId>,
	) {
		let mut given = Vec::with_capacity(rows.iter().len());
		for (row, node) in rows.iter() {
			given.push((row, self.subtree(node, event_target, view_node)));
		}
		for run in given.chunk_by(|(row, _), (next, _)| row + 1 == *next) {
			let nodes: Vec<NodeId> = run.iter().map(|&(_, node)| node).collect();
			self.writer.list_rows(id, run[0].0, &nodes);
			for &(row, node) in run {
				list.rows.set(row, node);
			}
		}
	}

	/// Writes the ops that create `node` as `id`, with its props. The props' changes take over a
	/// hundred kilobytes of stack in a debug build, which would otherwise be in each level of
	/// [`subtree`](Self::subtree)'s recursion.
	#[inline(never)]
	fn create(&mut self, id: NodeId, node: &Node) {
		self.writer.create(id, node.kind);
		if let Some(changes) = node
			.props
			.changes_from(self.default_props, self.default_props)
		{
			self.writer.set_props(id, changes);
		}
	}
}

impl Scroll {
	/// Makes `handle` the one that tracks the node, and returns whether the view that gave the
	/// node its element is to be rendered again. A handle that did not track the node before
	/// brings it to its own offset, and has the node's layout from then on.
	fn track(&mut self, handle: Option<ScrollHandle>) -> bool {
		let tracking = self.handle.as_ref();
		let mut outdated = false;
		if let Some(handle) = &handle
			&& !tracking.is_some_and(|tracking| tracking.is(handle))
		{
			handle.track(self.offset);
			let layout = self.layout.as_ref().map(Rc::clone);
			outdated = layout.is_some_and(|layout| handle.lay_out(layout));
		}
		self.handle = handle;
		let renders_again = outdated && !self.outdated;
		self.outdated = outdated;
		renders_again
	}
}

impl Node {
	fn inside(&self) -> impl Iterator<Item = NodeId> {
		let rows = self.list.iter().flat_map(|list| list.rows.iter());
		self.children
			.iter()
			.copied()
			.chain(rows.map(|(_, row)| row))
	}

	fn list(&self) -> &List {
		self.list.as_ref().expect("a node of the kind is a list")
	}

	fn list_mut(&mut self) -> &mut List {
		self.list.as_mut().expect("a node of the kind is a list")
	}

	fn canvas(&self) -> &Canvas {
		self.canvas
			.as_ref()
			.expect("a node of the kind is a canvas")
	}

	fn canvas_mut(&mut self) -> &mut Canvas {
		self.canvas
			.as_mut()
			.expect("a node of the kind is a canvas")
	}

	fn live_text(&self) -> &TextBinding {
		self.live_text
			.as_ref()
			.expect("a node is listed as showing a live text while it does")
	}

	fn live_text_mut(&mut self) -> &mut TextBinding {
		self.live_text
			.as_mut()
			.expect("a node is listed as showing a live text while it does")
	}

	/// The view that the node has the place of, or else the id of the element it shows.
	fn key(&self) -> Option<Key<'_>> {
		match self.views.last() {
			Some(outermost) => Some(Key::View(outermost.view.entity_id())),
			None => self.element_id.as_ref().map(Key::Id),
		}
	}

	/// Whether this node can be given `element` to show: it has the place of that view, or of
	/// no view and it [`fits`](Self::fits) the element.
	fn shows(&self, element: &Lowered) -> bool {
		match (self.views.last(), element) {
			(Some(outermost), Lowered::View(view)) => outermost.view == *view,
			(None, Lowered::Node(element)) => self.fits(element),
			(Some(_), Lowered::Node(_)) | (None, Lowered::View(_)) => false,
		}
	}

	/// Whether this node is of the element's kind and native view key, and the two have the same
	/// id, or neither has one. A native view of another key is given a new node, so that the host
	/// can hand this node's view to the element of this node's key.
	fn fits(&self, element: &NodeElement) -> bool {
		self.kind == element.kind()
			&& self.element_id.as_ref() == element.id()
			&& self.props.native_view_key() == element.native_view_key()
	}
}

impl Nodes {
	fn get(&self, id: NodeId) -> &Node {
		self.slots[slot_index(id)]
			.as_ref()
			.expect("an id the tree holds names a live node")
	}

	fn get_mut(&mut self, id: NodeId) -> &mut Node {
		self.slots[slot_index(id)]
			.as_mut()
			.expect("an id the tree holds names a live node")
	}

	fn read_entities(&self) -> impl Iterator<Item = EntityId> {
		let views = self.views.iter().flat_map(|&id| &self.get(id).views);
		views.flat_map(|view| view.read_entities.iter().copied())
	}

	fn set_views(&mut self, id: NodeId, views: Vec<RenderedView>) {
		if views.is_empty() {
			self.views.remove(&id);
		} else {
			self.views.insert(id);
		}
		self.get_mut(id).views = views;
	}

	fn insert(&mut self, node: Node) -> NodeId {
		let id = self.free.pop().unwrap_or_else(|| self.insert_slot());
		self.fill(id, node);
		id
	}

	fn fill(&mut self, id: NodeId, node: Node) {
		if node.scroll.is_some() {
			self.scrolling.push(id);
		}
		if node.list.is_some() {
			self.lists.push(id);
		}
		if node.kind == NodeKind::Overlay {
			self.overlays.push(id);
		}
		if node.live_text.is_some() {
			self.live_texts.insert(id);
		}
		if !node.views.is_empty() {
			self.views.insert(id);
		}
		if node.props.tab_place().stop == Some(true) {
			self.tab_stops += 1;
		}
		self.slots[slot_index(id)] = Some(node);
	}

	/// Has the text `id` show the live text of `binding`, or none.
	fn bind_text(&mut self, id: NodeId, binding: Option<TextBinding>) {
		if binding.is_some() {
			self.live_texts.insert(id);
		} else {
			self.live_texts.remove(&id);
		}
		self.get_mut(id).live_text = binding;
	}

	fn insert_slot(&mut self) -> NodeId {
		let id = u32::try_from(self.slots.len()).expect("a tree has fewer than 2^32 nodes");
		self.slots.push(None);
		NodeId(id)
	}

	fn take_for_teardown(&mut self, id: NodeId, focus_moves: &mut FocusMoves) -> Node {
		let mut node = self.slots[slot_index(id)]
			.take()
			.expect("a node is removed once, by the one parent that held it");
		if let Some(overlay) = node.overlay.take() {
			overlay.deleted(id, focus_moves);
			self.overlays.retain(|&other| other != id);
		}
		if node.scroll.is_some() {
			self.scrolling.retain(|&scrolling| scrolling != id);
		}
		if node.list.is_some() {
			self.lists.retain(|&list| list != id);
		}
		if node.live_text.is_some() {
			self.live_texts.remove(&id);
		}
		// Unconditional because `Commit::open` may have taken `node.views` before replacing `id`.
		self.views.remove(&id);
		if node.props.tab_place().stop == Some(true) {
			self.tab_stops -= 1;
		}
		node
	}

	/// Tears down the subtrees rooted at `removed`, leaving it empty, records in `focus_moves`
	/// the overlays that go, and appends the torn-down ids to `pending_deletes` in
	/// parent-before-children order.
	///
	/// Wire `Delete` ops and id freeing happen later in `Tree::write_pending_deletes`, after every
	/// `Create` of the batch has been written, so no batch can both delete and create the same id.
	fn teardown(
		&mut self, removed: &mut Vec<NodeId>, pending_deletes: &mut Vec<NodeId>,
		focus_moves: &mut FocusMoves,
	) {
		// `removed` grows while it is walked, because tearing down a node removes its children.
		let mut next = 0;
		while let Some(&id) = removed.get(next) {
			next += 1;
			let node = self.take_for_teardown(id, focus_moves);
			removed.extend(node.inside());
		}
		pending_deletes.append(removed);
	}
}

fn start_owner_delta_render(
	nodes: &mut Nodes, owner_node: NodeId, element_ids: &[ElementId], window: &mut Window,
	cx: &mut App,
) -> (bool, usize) {
	cx.record_accessed_entities();
	let reads_around = window.focus_state().start_reads();
	let owner = nodes
		.get_mut(owner_node)
		.views
		.first_mut()
		.expect("a list's owner node keeps its rendered view");
	let states = mem::take(&mut owner.states);
	window.start_render(&owner.view, states);
	let saved_ids = window.push_element_ids(element_ids);
	(reads_around, saved_ids)
}

fn finish_owner_delta_render(
	nodes: &mut Nodes, owner_node: NodeId, reads_around: bool, saved_ids: usize,
	window: &mut Window, cx: &mut App,
) {
	window.truncate_element_ids(saved_ids);
	let states = window.end_delta_render();
	let reads_focus = window.focus_state().end_reads(reads_around);
	let accessed = cx.take_accessed_entities(window.window_handle());
	let owner = nodes
		.get_mut(owner_node)
		.views
		.first_mut()
		.expect("a list's owner node keeps its rendered view");
	owner.states = states;
	owner.reads_focus |= reads_focus;
	owner.accessed_entities.extend(accessed.entities);
	if !accessed.read.is_empty() {
		owner.read_entities.extend(accessed.read.iter().copied());
		cx.windows[window.id()].extend_read_entities(accessed.read);
	}
}

fn follow_focus_inside(
	nodes: &mut Nodes, id: NodeId, default_props: &NodeProps, values: &mut HostValues,
	writer: &mut BatchWriter, cx: &App,
) {
	let node = nodes.get(id);
	let shown_inside = node
		.inside()
		.any(|inner| nodes.get(inner).props.duplicates_parent_state());
	if shown_inside == node.props.focus_shown_inside() {
		return;
	}
	let props = node.props.clone().with_focus_shown_inside(shown_inside);
	let node = nodes.get_mut(id);
	if node.props != props {
		if let Some(changes) = props.changes_from(&node.props, default_props) {
			values.create(props.values(), writer, cx);
			writer.set_props(id, changes);
		}
		node.props = props;
	}
}

fn scroll_to(
	writer: &mut BatchWriter, node: NodeId, offset: Point<Pixels>, timing: Option<Timing>,
) {
	let scrolled = flipped(offset);
	let (x, y) = (scrolled.x.into(), scrolled.y.into());
	match timing {
		Some(timing) => writer.animate_scroll_to(node, x, y, timing.to_wire()),
		None => writer.scroll_to(node, x, y),
	}
}

/// The node of `item` in the element that `scrolled` shows, if the node is laid out with it.
fn scrolled_to(slots: &[Option<Node>], scrolled: NodeId, item: &ScrollItem) -> Option<NodeId> {
	let node = |id: NodeId| {
		let node = slots[slot_index(id)].as_ref();
		node.expect("a node's children are in the tree")
	};
	match item {
		&ScrollItem::Child(ix) => {
			let child = node(scrolled).children[ix];
			(node(child).kind != NodeKind::Overlay).then_some(child)
		}
		ScrollItem::Anchored(anchor) => {
			let mut inside = node(scrolled).children.clone();
			while let Some(id) = inside.pop() {
				let node = node(id);
				if node.kind == NodeKind::Overlay {
					continue;
				}
				if let Some(scroll_anchor) = &node.scroll_anchor
					&& scroll_anchor.is(anchor)
				{
					return Some(id);
				}
				inside.extend(&node.children);
			}
			None
		}
	}
}

/// Translates between an offset as GPUI has it, which grows more negative as the content moves
/// up and left, and how far the host has the node scrolled, which grows. Subtracting from zero
/// keeps a zero positive.
fn flipped(offset: Point<Pixels>) -> Point<Pixels> {
	Point::default() - offset
}

fn slot_index(id: NodeId) -> usize {
	index(id.0)
}

/// What a developer knows a node by: the type of the view that rendered it, then its element's id
/// after a `#`.
fn debug_name(view: Option<&str>, id: Option<&ElementId>) -> SharedString {
	let id = id.map(|id| match id {
		ElementId::Integer(integer) => format!("#{integer}"),
		ElementId::Name(name) => format!("#{name}"),
		ElementId::NamedInteger(name, integer) => format!("#{name}-{integer}"),
		ElementId::CodeLocation(location) => format!("#{location}"),
	});
	let parts = [view.map(str::to_owned), id];
	let name: Vec<String> = parts.into_iter().flatten().collect();
	name.join(" ").into()
}
