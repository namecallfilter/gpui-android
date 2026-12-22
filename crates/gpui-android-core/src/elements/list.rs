// `list`, `List`, `ListState`, `ListAlignment`, `ListSizingBehavior`, `FollowMode`, `ListOffset`
// and `ListScrollEvent` take their names, their signatures and parts of their doc comments from gpui 0.3.0,
// `src/elements/list.rs`, `ScrollTop::after_splice` does what `ListState::splice` does there to
// where a list is scrolled to, and `ListState::item_is_above_viewport` and
// `ListState::item_is_below_viewport` answer as they do there.
// The rest is written for this engine.

use std::cell::RefCell;
use std::fmt::{self, Debug, Formatter};
use std::mem;
use std::ops::Range;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_android_wire::{self as wire, ValueId};
use serde::Serialize;

use crate::android::{
	DrivenValue, FrameLength, ListElement, ListLayout, ListScrollState, ListStateExt, NamedValues,
	RefreshEvent, RefreshIndicator, ReorderEvent, ScrollConfig, ScrollSnap, follow_in,
};
use crate::element::seal::Sealed;
use crate::element::{
	ElementKind, ListNodeElement, NodeElement, RenderRows, RowChange, RowCount, Splice, index,
	row_count,
};
use crate::listeners::ElementListener;
use crate::{
	AnyElement, App, Bounds, Element, ElementId, Entity, Hsla, Interactivity, Pixels, SharedString,
	StyleRefinement, Styled, Window,
};

/// Construct a new list element.
///
/// The list becomes an Android `RecyclerView`, as a [`uniform_list`](crate::uniform_list) does,
/// and what is said there of when items are rendered, how they are laid out and what stands in
/// for one whose views have yet to arrive holds for it. `render_item` is called for each item
/// that the host asks for or still has views for when the enclosing view renders, and only for
/// newly requested items when the host scrolls while that view is up to date.
///
/// The view that renders the list is rendered again at the end of a turn that
/// [spliced](ListState::splice) its state, whether or not it was notified. Where that leaves the
/// host wanting none of the items it will show, as a [reset](ListState::reset) does, or the turn
/// asks the list to scroll, `render_item` is called for those items, as many as the host wanted,
/// and their views come with the splice.
///
/// A list is told apart from the elements beside it by its state: it stays where it is scrolled
/// to and keeps the views of its items as those elements come and go, and a list that is given
/// another state is another list, which starts with no views. A list that starts to show a state
/// is scrolled to where the state [says](ListState::logical_scroll_top) it is.
#[must_use]
pub fn list(
	state: ListState,
	mut render_item: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
) -> List {
	let render_items = move |range: Range<usize>, window: &mut Window, cx: &mut App| {
		range.map(|item| render_item(item, window, cx)).collect()
	};
	let interactivity = Interactivity {
		element_id: Some(state.element_id()),
		..Interactivity::default()
	};
	List {
		state,
		render_items: RenderRows::new(render_items),
		interactivity,
		layout: ListLayout::default(),
	}
}

/// A list element.
#[derive(Debug)]
pub struct List {
	state: ListState,
	render_items: RenderRows,
	interactivity: Interactivity,
	layout: ListLayout,
}

impl List {
	/// Set the sizing behavior for the list.
	///
	/// # Panics
	///
	/// When the list is rendered with [`ListSizingBehavior::Infer`], panics if it has more than one
	/// [lane](ListElement::lanes) or is [paged](ListElement::paged).
	#[must_use]
	pub fn with_sizing_behavior(mut self, behavior: ListSizingBehavior) -> Self {
		self.layout.sizing = behavior;
		self
	}
}

/// The sizing behavior to apply during layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListSizingBehavior {
	/// The list should calculate its size based on the size of its items.
	///
	/// It is as long as its items, the [gaps](ListElement::item_gap) between them and its
	/// [padding along it](ListElement::content_padding_along) where its style and the elements
	/// around it leave its length open, and scrolls where they leave it less, as in a sheet with a
	/// largest height. It is laid out again as items come, go and change size. Only the items that
	/// have views, and those around them that the host has asked for, are measured. The others are
	/// taken to be as long as those are on average, or as long as the list
	/// [estimates](ListElement::row_height_estimate) while none is measured. Give a list of many
	/// items a largest length: one as long as all of them has them all in sight, so each of them
	/// gets views.
	///
	/// Across it, the list takes the room that there is where its style and the elements around it
	/// leave its size open.
	Infer,
	/// The list should not calculate a fixed size.
	#[default]
	Auto,
}

impl Styled for List {
	fn style(&mut self) -> &mut StyleRefinement {
		self.interactivity.style_mut()
	}
}

impl Sealed for List {}

impl ListElement for List {
	fn row_height_estimate(mut self, height: Pixels) -> Self {
		self.layout.estimate(height);
		self
	}

	fn horizontal(mut self) -> Self {
		self.layout.axis = wire::Axis::Horizontal;
		self
	}

	fn lanes(mut self, lanes: u16) -> Self {
		self.layout.lanes(lanes);
		self
	}

	fn lane_gap(mut self, gap: Pixels) -> Self {
		self.layout.lane_gap(gap);
		self
	}

	fn content_padding_across(mut self, start: Pixels, end: Pixels) -> Self {
		self.layout.content_padding_across(start, end);
		self
	}

	fn content_padding_along(mut self, start: Pixels, end: Pixels) -> Self {
		self.layout.content_padding_along(start, end);
		self
	}

	fn item_gap(mut self, gap: Pixels) -> Self {
		self.layout.item_gap(gap);
		self
	}

	fn scroll_config(mut self, config: ScrollConfig) -> Self {
		self.layout.scroll_config = config;
		self
	}

	fn scroll_snap(mut self, snap: ScrollSnap) -> Self {
		self.layout.snap = snap;
		self
	}

	fn customize(mut self, name: impl Into<String>, arguments: &impl Serialize) -> Self {
		self.interactivity.extras_mut().host_view.decorate(
			name.into(),
			arguments,
			"a list customizer",
		);
		self
	}

	fn staggered(mut self) -> Self {
		self.layout.staggered = true;
		self
	}

	fn on_refresh(
		mut self, listener: impl Fn(&RefreshEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity.listeners_mut().list_mut().refresh =
			Some(ElementListener::new(listener));
		self
	}

	fn refresh_indicator(mut self, indicator: RefreshIndicator) -> Self {
		self.layout.refresh_indicator = indicator;
		self
	}

	fn refresh_pull(mut self, value: &Entity<DrivenValue>) -> Self {
		self.layout.refresh_pulls.push(value.clone());
		self
	}

	fn on_scroll_state(
		mut self, listener: impl Fn(&ListScrollState, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity.listeners_mut().list_mut().scroll_state =
			Some(ElementListener::new(listener));
		self
	}

	fn refreshing(mut self, refreshing: bool) -> Self {
		self.layout.refreshing = refreshing;
		self
	}

	fn refresh_offset(mut self, offset: Pixels) -> Self {
		self.layout.refresh_offset = offset;
		self
	}

	fn refresh_offset_frame(mut self, offset: FrameLength) -> Self {
		follow_in(
			&mut self.interactivity,
			wire::PropId::ListRefreshOffset,
			offset,
		);
		self
	}

	fn refresh_color(mut self, color: impl Into<Hsla>) -> Self {
		self.layout.refresh_color = Some(color.into());
		self
	}

	fn refresh_container_color(mut self, color: impl Into<Hsla>) -> Self {
		self.layout.refresh_container_color = Some(color.into());
		self
	}

	fn refresh_label(mut self, label: impl Into<SharedString>) -> Self {
		self.layout.refresh_label = label.into();
		self
	}

	fn sticky_headers(mut self, items: impl IntoIterator<Item = usize>) -> Self {
		self.layout.stick(items);
		self
	}

	fn full_span_items(mut self, items: impl IntoIterator<Item = usize>) -> Self {
		self.layout.span(items);
		self
	}

	fn paged(mut self) -> Self {
		self.layout.paged = true;
		self
	}

	fn animated(mut self) -> Self {
		self.layout.animated = true;
		self
	}

	fn on_reorder(
		mut self, listener: impl Fn(&ReorderEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity.listeners_mut().list_mut().reorder =
			Some(ElementListener::new(listener));
		self
	}

	fn reorderable_items(mut self, items: Range<usize>) -> Self {
		self.layout.reorderable(items);
		self
	}
}

impl Element for List {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::List(Box::new(
			ListNodeElement {
				interactivity: self.interactivity,
				rows: RowCount::Tracked(self.state),
				render: self.render_items,
				layout: self.layout,
			},
		))))
	}
}

/// The list state that views must hold on behalf of the list element.
///
/// It says how many items the list has and where items come and go. Android scrolls the list and
/// tells the app where to, so what the state says of that is what the host last told.
#[derive(Clone)]
pub struct ListState(Rc<RefCell<StateInner>>);

impl Debug for ListState {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.write_str("ListState")
	}
}

struct StateInner {
	/// Tells this state apart from every other.
	id: u64,
	item_count: usize,
	alignment: ListAlignment,
	/// Where the host last said a list that shows this state is scrolled to, as each splice
	/// since [left](ScrollTop::after) it. `None` for a list at its start.
	scroll_top: Option<ScrollTop>,
	/// The row that the state was last asked to reveal, as each splice since moved it, until a
	/// host tells where a list that shows the state is or the state is asked to scroll elsewhere.
	/// A list that starts to show the state meanwhile reveals it.
	reveal: Option<u32>,
	follow: FollowState,
	/// Where a host last laid out a list that shows this state, as each change of the items since
	/// left that. `None` until a host lays one out with length.
	laid_out: Option<LaidOut>,
	scroll_handler: Option<ScrollHandler>,
	/// What each list that shows this state has yet to make of what was asked of the state.
	/// Nothing is kept for a state that no list shows: a list that starts to show one takes all
	/// of its items as new, and is scrolled to where the state is.
	lists: Vec<Weak<RefCell<Changes>>>,
	link: NamedValues,
}

type ScrollHandler = Box<dyn FnMut(&ListScrollEvent, &mut Window, &mut App)>;

/// What a list has yet to make of what was asked of the state it shows.
#[derive(Debug, Default)]
struct Changes {
	/// Oldest first.
	rows: Vec<RowChange>,
	/// Where the list was last asked to scroll to, as each change of its rows since left that.
	scroll: Option<ScrollRequest>,
	/// How far the list was asked to scroll toward its end from there, or from where it is.
	by: Pixels,
	/// Where the list was before that, if it was at an end that it [stays at](StateInner::held).
	from: Option<ScrollTop>,
}

impl Changes {
	fn scroll_to(&mut self, request: ScrollRequest) {
		self.scroll = Some(request);
		self.take_distance();
	}

	fn take_distance(&mut self) -> Pixels {
		self.from = None;
		mem::take(&mut self.by)
	}

	/// Adds `change` of the list's rows.
	///
	/// The host changes the rows before it scrolls the list by a distance. A list at an end that
	/// it stays at would then start from the rows that come there, so it is asked to scroll to
	/// where the distance takes it from the rows it has.
	fn change_rows(&mut self, change: RowChange) {
		if let (Some(from), None | Some(ScrollRequest::Hold)) = (self.from, self.scroll) {
			let top = ScrollTop {
				offset: from.offset + self.by,
				..from
			};
			self.scroll_to(ScrollRequest::To {
				top,
				animated: false,
			});
		}
		self.rows.push(change);
		self.scroll = self.scroll.map(|scroll| scroll.after(change));
	}
}

/// Where a list is asked to scroll to.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ScrollRequest {
	/// Its top, or its bottom if it is [aligned](ListAlignment::Bottom) there, which no splice
	/// moves: rows put before the first of a list at its top come into sight. The `ListScrollTo`
	/// op says which asks a splice moves.
	Start,
	/// The top of the row `top.row` `top.offset` above the top of the list, from where it is a
	/// frame at a time if `animated`.
	To { top: ScrollTop, animated: bool },
	/// Bring the row `row` into full sight at `at`, unless it is in full sight already, where the
	/// host lays it out: the app does not know how long the rows are. A `row` past the last row
	/// stands for the last. From where the list is a frame at a time if `animated`.
	Reveal {
		row: u32,
		at: wire::RevealAt,
		animated: bool,
	},
	/// Where it is: the host keeps the rows in sight where it has them, and a list that follows
	/// its end stops following it until it is at its end again.
	Hold,
}

impl ScrollRequest {
	/// Where the list is asked to scroll to once `change` is made of it: a row that the list is
	/// asked for moves as [`ScrollTop::after`] moves it.
	fn after(self, change: RowChange) -> Self {
		match self {
			Self::Start => Self::Start,
			Self::Hold => Self::Hold,
			Self::To { top, animated } => Self::To {
				top: top.after(change),
				animated,
			},
			Self::Reveal { row, at, animated } => Self::Reveal {
				row: row_after(row, change),
				at,
				animated,
			},
		}
	}

	/// Whether the list is asked to scroll elsewhere than where it is.
	pub(crate) fn moves(self) -> bool {
		!matches!(self, Self::Hold)
	}
}

fn row_after(row: u32, change: RowChange) -> u32 {
	let top = ScrollTop {
		row,
		offset: Pixels::ZERO,
	};
	top.after(change).row
}

impl StateInner {
	/// Records `change` of the items: moves where the state says a list is, and has each list
	/// that shows the state make it.
	fn change_rows(&mut self, change: RowChange) {
		self.scroll_top = self.scroll_top.map(|top| top.after(change));
		self.reveal = self.reveal.map(|row| row_after(row, change));
		if let Some(laid_out) = &mut self.laid_out {
			laid_out.first = laid_out.first.after(change);
			laid_out.rows = None;
		}
		self.each_list(|changes| changes.change_rows(change));
	}

	/// Where the host last had a list that is at an end that it stays at as its rows change: the
	/// one it is aligned to, or the one it follows. `None` for a list that is not, or whose rows
	/// have changed since.
	fn held(&self) -> Option<ScrollTop> {
		let laid_out = self.laid_out.as_ref()?;
		let stays = self.scroll_top.is_none() || self.follow.is_following();
		let is_current = laid_out.rows.as_ref().is_some_and(|rows| !rows.is_empty());
		(stays && is_current).then_some(laid_out.first)
	}

	fn logical_scroll_top(&self) -> ListOffset {
		match (self.scroll_top, self.alignment) {
			(Some(top), _) => ListOffset {
				item_ix: index(top.row),
				offset_in_item: top.offset,
			},
			(None, ListAlignment::Top) => ListOffset::default(),
			(None, ListAlignment::Bottom) => ListOffset {
				item_ix: self.item_count,
				offset_in_item: Pixels::ZERO,
			},
		}
	}

	fn each_list(&mut self, change: impl Fn(&mut Changes)) {
		self.lists.retain(|changes| {
			let shown = changes.upgrade();
			if let Some(changes) = &shown {
				change(&mut changes.borrow_mut());
			}
			shown.is_some()
		});
	}
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Whether the list is scrolling from top to bottom or bottom to top.
///
/// A list starts at the end it is aligned to. While it is there it stays there, so items that
/// come before the first one of a list at its top, or after the last one of a list at its bottom,
/// come in sight. A list that is scrolled away from there keeps the items it shows where they
/// are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListAlignment {
	/// The list is scrolling from top to bottom, like most lists.
	Top,
	/// The list is scrolling from bottom to top, like a chat log.
	Bottom,
}

/// Controls whether the list automatically follows new content at the end.
///
/// A list follows its end while the end of its last item is at its own end, or all its items are
/// in sight. The host keeps it there each time it lays the list out: as items come or go, as an
/// item changes length and as the list does, in the same update of the screen. A list that is
/// aligned to its [top](ListAlignment::Top) starts its items at its top while they do not fill
/// it. A list with more than one [lane](crate::android::ListElement::lanes) cannot follow its
/// end.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FollowMode {
	/// Normal scrolling — no automatic following.
	#[default]
	Normal,
	/// The list should auto-scroll along with the tail, when scrolled to bottom.
	Tail,
}

/// The follow mode of a state, and in [`FollowMode::Tail`] whether a list that shows the state
/// follows its end, as the host last told or the app since asked.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum FollowState {
	#[default]
	Normal,
	Tail {
		is_following: bool,
	},
}

impl FollowState {
	fn is_following(self) -> bool {
		self == Self::Tail { is_following: true }
	}

	/// Records whether a list that shows the state follows its end. A list in normal mode
	/// follows nothing.
	fn set_following(&mut self, following: bool) {
		if let Self::Tail { is_following } = self {
			*is_following = following;
		}
	}
}

/// A scroll event that has been converted to be in terms of the list's items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListScrollEvent {
	/// The range of items currently visible in the list, after applying the scroll event.
	pub visible_range: Range<usize>,

	/// The number of items that the list has.
	pub count: usize,

	/// Whether the list has been scrolled: it is away from its start, which is its top, or its
	/// bottom if it is [aligned](ListAlignment::Bottom) there.
	pub is_scrolled: bool,

	/// Whether the list is currently in follow-tail mode (auto-scrolling to end): its
	/// [follow mode](ListState::set_follow_mode) is [`FollowMode::Tail`] and it follows its end.
	pub is_following_tail: bool,
}

/// Where a host last laid out a list that shows a state.
#[derive(Debug)]
struct LaidOut {
	/// The list's bounds in the window.
	viewport: Bounds<Pixels>,
	/// Whether the end of the list's last item is at the end of the list, or `None` while all its
	/// items fit in it.
	at_end: Option<bool>,
	/// The first row in sight past the padding at the start of the list, and how far its top is
	/// above the top of the list.
	first: ScrollTop,
	/// The bounds in the window of the rows in sight from `first` on, each `None` if the host had
	/// yet to lay it out. `None` once the rows have changed since.
	rows: Option<Vec<Option<Bounds<Pixels>>>>,
}

impl LaidOut {
	/// Where `row` is: before the rows in sight, after them, or among them with its bounds if the
	/// host laid it out. `None` where that is not known.
	fn place(&self, row: u32) -> Option<RowPlace> {
		if row < self.first.row {
			return Some(RowPlace::Before);
		}
		let rows = self.rows.as_ref()?;
		let ix = index(row - self.first.row);
		match rows.get(ix) {
			Some(bounds) => bounds.map(RowPlace::InSight),
			None => Some(RowPlace::After),
		}
	}
}

/// Where a row is among the rows in sight of a list.
#[derive(Clone, Copy, Debug)]
enum RowPlace {
	Before,
	InSight(Bounds<Pixels>),
	After,
}

/// An offset into the list's items, in terms of the item index and the number
/// of pixels off the top left of the item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ListOffset {
	/// The index of an item in the list.
	pub item_ix: usize,
	/// The number of pixels to offset from the item index.
	pub offset_in_item: Pixels,
}

/// Where a list is scrolled to, when it is away from its start: the top of the row `row` is
/// `offset` above the top of the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScrollTop {
	pub(crate) row: u32,
	pub(crate) offset: Pixels,
}

impl ScrollTop {
	/// Where a list that was scrolled to here is once `change` is made of it, as each of its
	/// [splices](RowChange::splices) leaves it.
	///
	/// A host moves where a `ListScrollTo` op asked it to scroll the same way, as the ops say, and
	/// `ListTarget` in the Android host does.
	pub(crate) fn after(self, change: RowChange) -> Self {
		change.splices().fold(self, Self::after_splice)
	}

	/// Where a list that was scrolled to here is once `splice` is made of it: at the top of the
	/// first row that takes the place of this one if the splice removes it, and otherwise where
	/// it was in this row, which is another row by number if the splice comes before it.
	fn after_splice(self, splice: Splice) -> Self {
		let Splice {
			start,
			removed,
			inserted,
		} = splice;
		if self.row < start {
			self
		} else if self.row - start < removed {
			Self {
				row: start,
				offset: Pixels::ZERO,
			}
		} else {
			Self {
				row: self.row - removed + inserted,
				..self
			}
		}
	}
}

impl ListState {
	/// Construct a new list state, for storage on a view.
	///
	/// `overdraw` has no effect: the host decides how far around the items in sight it asks for
	/// items.
	///
	/// # Panics
	///
	/// Panics if `item_count` is more than `i32::MAX`, the most items an Android list has.
	#[must_use]
	pub fn new(item_count: usize, alignment: ListAlignment, _overdraw: Pixels) -> Self {
		let state = Self(Rc::new(RefCell::new(StateInner {
			id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
			item_count: 0,
			alignment,
			scroll_top: None,
			reveal: None,
			follow: FollowState::default(),
			laid_out: None,
			scroll_handler: None,
			lists: Vec::new(),
			link: NamedValues::default(),
		})));
		state.splice(0..0, item_count);
		state
	}

	/// Reset this instantiation of the list state.
	///
	/// Every item is replaced, and the list shows the new ones from its start: its top, or its
	/// bottom if it is [aligned](ListAlignment::Bottom) there. A list that
	/// [follows its end](Self::is_following_tail) shows them from its end.
	///
	/// # Panics
	///
	/// Panics if `element_count` is more than `i32::MAX`.
	pub fn reset(&self, element_count: usize) {
		self.splice(0..self.item_count(), element_count);
		if self.is_following_tail() {
			self.scroll_to_end();
			return;
		}
		let mut state = self.0.borrow_mut();
		state.scroll_top = None;
		state.reveal = None;
		state.each_list(|changes| changes.scroll_to(ScrollRequest::Start));
	}

	/// The number of items in this list.
	#[must_use]
	pub fn item_count(&self) -> usize {
		self.0.borrow().item_count
	}

	/// Inform the list state that the items in `old_range` have been replaced
	/// by `count` new items that must be recalculated.
	///
	/// The views of the replaced items go, and the items around them keep their views. New items
	/// that come among the ones the list shows, or right after them, get their views in the same
	/// update of the screen, and the list asks for the others as it comes to show them.
	///
	/// # Panics
	///
	/// Panics if `old_range` is not a range of items that the list has, or if the list would have
	/// more than `i32::MAX` items.
	pub fn splice(&self, old_range: Range<usize>, count: usize) {
		let mut state = self.0.borrow_mut();
		assert!(
			old_range.start <= old_range.end && old_range.end <= state.item_count,
			"a list of {} items has no items {old_range:?} to replace",
			state.item_count
		);
		let kept = state.item_count - old_range.len();
		let item_count = kept.checked_add(count);
		let item_count = item_count.filter(|&items| i32::try_from(items).is_ok());
		state.item_count = item_count.expect("a list has at most `i32::MAX` items");
		if old_range.is_empty() && count == 0 {
			return;
		}
		state.change_rows(RowChange::Splice(Splice {
			start: row_count(old_range.start),
			removed: row_count(old_range.len()),
			inserted: row_count(count),
		}));
	}

	/// Set a handler that will be called when the list is scrolled.
	///
	/// The host scrolls the list and tells the app of it. The handler is called each time the
	/// app comes to hear where a list that shows this state is, or which of its items are in
	/// sight: after a scroll, and after anything else that moves the items, such as a splice. Of
	/// several such changes that the app hears of at once, the handler is told only the last.
	pub fn set_scroll_handler(
		&self, handler: impl FnMut(&ListScrollEvent, &mut Window, &mut App) + 'static,
	) {
		self.0.borrow_mut().scroll_handler = Some(Box::new(handler));
	}

	/// Scroll the list to the given offset.
	///
	/// The host scrolls each list that shows this state with the next update of the screen,
	/// until the top of the item is that far above the top of the list or as near that as the
	/// items go. An offset at an item that the list does not have is the end of the list. An
	/// offset at an item that it has stops a list in [`FollowMode::Tail`] following its end, until
	/// the host lays it out at its end.
	pub fn scroll_to(&self, scroll_top: ListOffset) {
		self.ask_to_scroll_to(scroll_top, /* animated= */ false);
	}

	fn ask_to_scroll_to(&self, scroll_top: ListOffset, animated: bool) {
		let mut state = self.0.borrow_mut();
		let top = if scroll_top.item_ix < state.item_count {
			state.follow.set_following(false);
			ScrollTop {
				row: row_count(scroll_top.item_ix),
				offset: scroll_top.offset_in_item,
			}
		} else {
			ScrollTop {
				row: row_count(state.item_count),
				offset: Pixels::ZERO,
			}
		};
		state.scroll_top = Some(top);
		state.reveal = None;
		state.each_list(|changes| changes.scroll_to(ScrollRequest::To { top, animated }));
	}

	/// Scroll the list to the very end (past the last item).
	///
	/// The host shows the end of the last item, even of one that is longer than the list.
	pub fn scroll_to_end(&self) {
		self.scroll_to(ListOffset {
			item_ix: self.item_count(),
			offset_in_item: Pixels::ZERO,
		});
	}

	/// Set the follow mode for the list. In `Tail` mode, the list
	/// will auto-scroll to the end and re-engage after the user
	/// scrolls back to the bottom. In `Normal` mode, no automatic
	/// following occurs.
	///
	/// `Tail` [scrolls](Self::scroll_to_end) each list that shows this state to its end with the
	/// next update of the screen, and the list follows its end from there, as [`FollowMode`]
	/// says, until it is scrolled away from it, by the user or the app. It follows it again once
	/// it is back there. `Normal` leaves the list where it is.
	pub fn set_follow_mode(&self, mode: FollowMode) {
		match mode {
			FollowMode::Normal => self.0.borrow_mut().follow = FollowState::Normal,
			FollowMode::Tail => {
				self.0.borrow_mut().follow = FollowState::Tail { is_following: true };
				self.scroll_to_end();
			}
		}
	}

	/// Pause tail-following, freezing the list at its current scroll
	/// position. Unlike [`Self::set_follow_mode`] with [`FollowMode::Normal`],
	/// this keeps the list in `Tail` mode, so it will resume following
	/// automatically once the view returns to the bottom. No-op when the list
	/// isn't currently following.
	///
	/// Useful when something other than the user grows an item (e.g. zooming a
	/// diagram) and the current position should stay put rather than snapping
	/// to the end.
	///
	/// With the next update of the screen, the host keeps the items in sight of each list that
	/// shows this state where it has them, unless the app asked it to scroll the list elsewhere
	/// since it was last told. A list that is still at its end once the host lays it out follows
	/// it again.
	pub fn pause_following_tail(&self) {
		let mut state = self.0.borrow_mut();
		if state.follow.is_following() {
			state.follow.set_following(false);
			state.each_list(|changes| {
				changes.scroll.get_or_insert(ScrollRequest::Hold);
			});
		}
	}

	/// Returns whether the list is currently actively following the
	/// tail (snapping to the end on each layout).
	///
	/// This is what the host last told of a list that shows this state, or what the app made of
	/// the list since: [`set_follow_mode`](Self::set_follow_mode) with [`FollowMode::Tail`] starts
	/// it following, and [`pause_following_tail`](Self::pause_following_tail) and a
	/// [scroll](Self::scroll_to) to an item stop it.
	#[must_use]
	pub fn is_following_tail(&self) -> bool {
		self.0.borrow().follow.is_following()
	}

	/// Scroll the list to the given item, such that the item is fully visible.
	///
	/// The host scrolls each list that shows this state with the next update of the screen, as
	/// little as that takes, once it has the views of the item: an item that comes before the
	/// items in sight, is cut off at the list's start or is longer than the list comes to its
	/// start, one that comes after them or is cut off at the end comes to its end, and one in full
	/// sight stays where it is. An index past the last item reveals the last.
	/// [`logical_scroll_top`](Self::logical_scroll_top) says where the list was until the host
	/// tells where that took it. A list that [follows its end](Self::is_following_tail) stays
	/// there.
	pub fn scroll_to_reveal_item(&self, ix: usize) {
		self.ask_to_reveal(ix, /* animated= */ false);
	}

	fn ask_to_reveal(&self, ix: usize, animated: bool) {
		let mut state = self.0.borrow_mut();
		if state.follow.is_following() {
			return;
		}
		let row = row_count(ix.min(state.item_count));
		state.reveal = Some(row);
		state.each_list(|changes| changes.scroll_to(Self::reveal(row, animated)));
	}

	/// Get the current scroll offset, in terms of the list's items.
	///
	/// This is where the host last said a list that shows this state is scrolled to, or where
	/// the list was asked to [scroll to](Self::scroll_to) since, as each splice since has left
	/// it. The offset of a list at its start is its first item, or the number of its items if it
	/// is [aligned](ListAlignment::Bottom) to its bottom.
	#[must_use]
	pub fn logical_scroll_top(&self) -> ListOffset {
		self.0.borrow().logical_scroll_top()
	}

	/// Scroll the list by the given offset.
	///
	/// The host scrolls each list that shows this state `distance` toward its end, or toward its
	/// start if `distance` is less than zero, with the next update of the screen, as far as the
	/// items go. It scrolls from where it has the list then, or from where the list was asked to
	/// [scroll to](Self::scroll_to) before this. Until the host tells where that took the list,
	/// [`logical_scroll_top`](Self::logical_scroll_top) is `distance` past where it was, with an
	/// offset that can be above the item or past its end. A distance less than zero stops a list
	/// in [`FollowMode::Tail`] following its end, and a list that follows its end stays there.
	pub fn scroll_by(&self, distance: Pixels) {
		let mut state = self.0.borrow_mut();
		if distance == Pixels::ZERO || distance > Pixels::ZERO && state.follow.is_following() {
			return;
		}
		let held = state.held();
		state.follow.set_following(false);
		let from = match (state.scroll_top, &state.laid_out, state.alignment) {
			(Some(top), ..) => top,
			(None, Some(laid_out), ListAlignment::Bottom) => laid_out.first,
			(None, ..) => ScrollTop {
				row: row_count(state.logical_scroll_top().item_ix),
				offset: Pixels::ZERO,
			},
		};
		state.scroll_top = Some(ScrollTop {
			offset: from.offset + distance,
			..from
		});
		state.each_list(|changes| {
			if changes.by == Pixels::ZERO {
				changes.from = held;
			}
			changes.by += distance;
		});
	}

	/// Whether the list is scrolled to the end, or `None` if the list is
	/// not scrollable or the total content height is not yet known.
	///
	/// This is what the host last told of a list that shows this state: whether the end of its
	/// last item is at the end of the list, past the list's padding there. It is `None` until a
	/// host has laid out such a list with length, and while all the list's items fit in it.
	#[must_use]
	pub fn is_scrolled_to_end(&self) -> Option<bool> {
		self.0.borrow().laid_out.as_ref()?.at_end
	}

	/// Get the bounds for the given item in window coordinates, if it's
	/// been rendered.
	///
	/// These are where the host last told an item in sight of a list that shows this state is,
	/// until the items change. Their left is from the left of the window, or from its right in a
	/// right-to-left layout. They are where the item is laid out: a transform that moves or scales
	/// what is drawn, as that of an item that slides to its place, does not change them, and nor
	/// does where an [overlay](crate::android::overlay) around the list is anchored. The
	/// host tells that each time it scrolls the list or lays it out, and not as an element that
	/// the list is in is scrolled. While an animation lays the list out in every frame, as one
	/// of an item's size does, it tells that as the items start to move and once they are at rest.
	///
	/// `None` for an item out of sight, all in the
	/// [padding](crate::android::ListElement::content_padding_along) at the start of the list or
	/// yet to be laid out with its views, and after a splice until the host tells where the items
	/// are. While the user drags an item to [reorder](crate::android::ListElement::on_reorder)
	/// the list, `None` too for the items before it that it passed at the start of the list.
	#[must_use]
	pub fn bounds_for_item(&self, ix: usize) -> Option<Bounds<Pixels>> {
		match self.place(ix)? {
			(RowPlace::InSight(bounds), _) => Some(bounds),
			(RowPlace::Before | RowPlace::After, _) => None,
		}
	}

	/// Return the bounds of the viewport in pixels.
	///
	/// These are the bounds in the window of a list that shows this state, as
	/// [`bounds_for_item`](Self::bounds_for_item) has them, or empty bounds until a host has laid
	/// such a list out with length.
	#[must_use]
	pub fn viewport_bounds(&self) -> Bounds<Pixels> {
		let state = self.0.borrow();
		state
			.laid_out
			.as_ref()
			.map_or_else(Bounds::default, |laid_out| laid_out.viewport)
	}

	/// Returns whether the item is entirely above the viewport, or `None` if
	/// the list has not measured enough layout to know.
	///
	/// Items before the first in sight are above it, as items all in the
	/// [padding](crate::android::ListElement::content_padding_along) at the start of the list are,
	/// and items after the last in sight are not. Of the items in sight, as the host last told
	/// them, those whose [bounds](Self::bounds_for_item) end above the list's are above it, which
	/// none of a [horizontal](crate::android::ListElement::horizontal) list is. `None` for an item
	/// that the list does not have, until a host has laid out a list that shows this state with
	/// length, and after a splice until the host tells where the items are. A list laid out with
	/// no length, as a hidden one is, keeps the answers it had.
	#[must_use]
	pub fn item_is_above_viewport(&self, ix: usize) -> Option<bool> {
		Some(match self.place(ix)? {
			(RowPlace::Before, _) => true,
			(RowPlace::After, _) => false,
			(RowPlace::InSight(bounds), viewport) => bounds.bottom() <= viewport.top(),
		})
	}

	/// Returns whether the item is entirely below the viewport, or `None` if
	/// the list has not measured enough layout to know.
	///
	/// Items after the last in sight are below it, and items before the first in sight are not.
	/// Of the items in sight, those whose [bounds](Self::bounds_for_item) start below the list's
	/// are below it, which none of a [horizontal](crate::android::ListElement::horizontal) list
	/// is. It is `None` where [`item_is_above_viewport`](Self::item_is_above_viewport) is.
	#[must_use]
	pub fn item_is_below_viewport(&self, ix: usize) -> Option<bool> {
		Some(match self.place(ix)? {
			(RowPlace::Before, _) => false,
			(RowPlace::After, _) => true,
			(RowPlace::InSight(bounds), viewport) => bounds.top() >= viewport.bottom(),
		})
	}

	/// Where the item `ix` is among the items in sight of a list that shows this state, as the host
	/// last told, and the list's bounds.
	fn place(&self, ix: usize) -> Option<(RowPlace, Bounds<Pixels>)> {
		let state = self.0.borrow();
		if ix >= state.item_count {
			return None;
		}
		let laid_out = state.laid_out.as_ref()?;
		Some((laid_out.place(row_count(ix))?, laid_out.viewport))
	}

	fn element_id(&self) -> ElementId {
		ElementId::NamedInteger("gpui::ListState".into(), self.0.borrow().id)
	}

	pub(crate) fn alignment(&self) -> wire::ListAlignment {
		match self.0.borrow().alignment {
			ListAlignment::Top => wire::ListAlignment::Top,
			ListAlignment::Bottom => wire::ListAlignment::Bottom,
		}
	}

	pub(crate) fn row_count(&self) -> u32 {
		row_count(self.0.borrow().item_count)
	}

	/// Whether a list that shows this state follows its end while it is there: whether its
	/// follow mode is [`FollowMode::Tail`].
	pub(crate) fn follows_end(&self) -> bool {
		matches!(self.0.borrow().follow, FollowState::Tail { .. })
	}

	/// Has the scrolls of a list that shows this state move `value`, whose id is `id`.
	pub(crate) fn link(&self, value: Entity<DrivenValue>, id: ValueId) {
		self.0.borrow_mut().link.push(value, id);
	}

	/// The values that the scrolls of a list that shows this state move.
	pub(crate) fn scroll_link(&self) -> NamedValues {
		self.0.borrow().link.clone()
	}

	/// Whether the state has a value to move that `named`, the link of a list that shows the
	/// state, does not name.
	pub(crate) fn has_unnamed_values(&self, named: Option<&NamedValues>) -> bool {
		let state = self.0.borrow();
		named.map_or(!state.link.values().is_empty(), |named| {
			state.link != *named
		})
	}

	fn reveal(row: u32, animated: bool) -> ScrollRequest {
		ScrollRequest::Reveal {
			row,
			at: wire::RevealAt::Nearest,
			animated,
		}
	}

	/// Keeps what is asked of this state from here on for a list that starts to show it, which
	/// reveals the row that the state was asked to reveal, if a host has yet to tell where that
	/// took a list, and is otherwise asked to scroll to its end if the state follows that, or to
	/// where the state is unless that is its start.
	pub(crate) fn shown(self) -> Shown {
		let mut state = self.0.borrow_mut();
		let end = ScrollTop {
			row: row_count(state.item_count),
			offset: Pixels::ZERO,
		};
		let top = if state.follow.is_following() {
			Some(end)
		} else {
			state.scroll_top
		};
		let changes = Rc::new(RefCell::new(Changes {
			scroll: state
				.reveal
				.map(|row| Self::reveal(row, /* animated= */ false))
				.or(top.map(|top| ScrollRequest::To {
					top,
					animated: false,
				})),
			..Changes::default()
		}));
		state.lists.push(Rc::downgrade(&changes));
		drop(state);
		Shown {
			state: self,
			changes,
		}
	}

	/// Tells the scroll handler, if there is one, of `event`.
	pub(crate) fn scrolled(&self, event: &ListScrollEvent, window: &mut Window, cx: &mut App) {
		// The handler is out of the state while it runs, because it can read the state and
		// splice it. Nothing else calls a handler meanwhile: the app handles one event of the
		// host at a time.
		let handler = self.0.borrow_mut().scroll_handler.take();
		if let Some(mut handler) = handler {
			handler(event, window, cx);
			// A handler that the first one set while it ran takes its place.
			self.0.borrow_mut().scroll_handler.get_or_insert(handler);
		}
	}
}

impl Sealed for ListState {}

impl ListStateExt for ListState {
	fn move_item(&self, from: usize, to: usize) {
		let mut state = self.0.borrow_mut();
		assert!(
			from < state.item_count && to < state.item_count,
			"a list of {} items has no item {from} to move to {to}",
			state.item_count
		);
		if from != to {
			state.change_rows(RowChange::Move {
				from: row_count(from),
				to: row_count(to),
			});
		}
	}

	fn animate_scroll_to(&self, scroll_top: ListOffset) {
		self.ask_to_scroll_to(scroll_top, /* animated= */ true);
	}

	fn animate_scroll_to_end(&self) {
		self.animate_scroll_to(ListOffset {
			item_ix: self.item_count(),
			offset_in_item: Pixels::ZERO,
		});
	}

	fn animate_scroll_to_reveal_item(&self, ix: usize) {
		self.ask_to_reveal(ix, /* animated= */ true);
	}
}

/// What a list keeps of the state it shows: the state, and what the list has yet to make of what
/// was asked of it. The state keeps none of that once the list is gone.
#[derive(Debug)]
pub(crate) struct Shown {
	state: ListState,
	changes: Rc<RefCell<Changes>>,
}

impl Shown {
	pub(crate) fn state(&self) -> &ListState {
		&self.state
	}

	pub(crate) fn has_row_changes(&self) -> bool {
		!self.changes.borrow().rows.is_empty()
	}

	/// The changes of its rows that the list has yet to make, oldest first.
	pub(crate) fn take_row_changes(&self) -> Vec<RowChange> {
		mem::take(&mut self.changes.borrow_mut().rows)
	}

	/// Where the list was last asked to scroll to and has yet to be, as the splices that it has
	/// made leave that.
	pub(crate) fn scroll_request(&self) -> Option<ScrollRequest> {
		self.changes.borrow().scroll
	}

	/// Where the list was last asked to scroll to and has yet to be, as the splices that it has
	/// made leave that.
	pub(crate) fn take_scroll_request(&self) -> Option<ScrollRequest> {
		self.changes.borrow_mut().scroll.take()
	}

	/// Whether the list was asked to scroll by a distance that it has yet to.
	pub(crate) fn has_scroll_distance(&self) -> bool {
		self.changes.borrow().by != Pixels::ZERO
	}

	/// How far the list was asked to scroll toward its end and has yet to, and where that takes
	/// it as far as the state knows.
	pub(crate) fn take_scroll_distance(&self) -> Option<(Pixels, Option<ScrollTop>)> {
		let by = self.changes.borrow_mut().take_distance();
		(by != Pixels::ZERO).then(|| (by, self.state.0.borrow().scroll_top))
	}

	/// Records in the state that the host has the list where `sight` says, as the splices that the
	/// list has yet to make leave that. Returns what the state's scroll handler is told.
	///
	/// Returns `None`, and records nothing, for a list that has yet to be asked to scroll to
	/// where the state was: the host says where the list is once it has scrolled it there.
	pub(crate) fn scrolled(&self, sight: Sight) -> Option<ListScrollEvent> {
		let mut changes = self.changes.borrow_mut();
		if changes.scroll.is_some() {
			return None;
		}
		let rows = changes.rows.iter();
		let first = rows.fold(sight.first, |first, &change| first.after(change));
		let mut state = self.state.0.borrow_mut();
		state.reveal = None;
		state.scroll_top = (!sight.at_start).then_some(first);
		state.follow.set_following(sight.following);
		let start = index(first.row);
		state.laid_out = Some(LaidOut {
			viewport: sight.viewport,
			at_end: sight.at_end,
			first,
			rows: sight.row_bounds.filter(|_| changes.rows.is_empty()),
		});
		changes.from = state.held().filter(|_| changes.by != Pixels::ZERO);
		Some(ListScrollEvent {
			visible_range: start..state.item_count.min(start + sight.rows),
			count: state.item_count,
			is_scrolled: !sight.at_start,
			is_following_tail: state.follow.is_following(),
		})
	}
}

/// Where the host has a list that shows a state.
#[derive(Debug)]
pub(crate) struct Sight {
	/// The first row in sight, and how far its top is above the top of the list.
	pub(crate) first: ScrollTop,
	/// How many rows are in sight.
	pub(crate) rows: usize,
	/// The bounds in the window of each row in sight, `None` for one the host has yet to lay out,
	/// or `None` if they are not known by the rows' numbers in the state.
	pub(crate) row_bounds: Option<Vec<Option<Bounds<Pixels>>>>,
	/// Whether the list is at its start, which is its end if it is aligned to its bottom.
	pub(crate) at_start: bool,
	/// Whether the end of the list's last row is at the end of the list, or `None` while all its
	/// rows fit in it.
	pub(crate) at_end: Option<bool>,
	/// Whether the list follows its end.
	pub(crate) following: bool,
	/// The list's bounds in the window.
	pub(crate) viewport: Bounds<Pixels>,
}
