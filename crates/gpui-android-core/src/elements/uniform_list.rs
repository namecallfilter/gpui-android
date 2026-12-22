// `uniform_list`, `UniformList`, `UniformListScrollHandle` and `ScrollStrategy` take their names,
// their signatures and parts of their doc comments from gpui 0.3.0, `src/elements/uniform_list.rs`.
// The rest is written for this engine.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui_android_wire as wire;
use serde::Serialize;

use crate::android::{
	DrivenValue, FrameLength, ListElement, ListLayout, ListScrollState, RefreshEvent,
	RefreshIndicator, ReorderEvent, ScrollConfig, ScrollSnap, UniformListScrollHandleExt,
	follow_in,
};
use crate::element::seal::Sealed;
use crate::element::{
	ElementKind, ListNodeElement, NodeElement, RenderRows, RowCount, index, row_count,
};
use crate::elements::ScrollRequest;
use crate::listeners::ElementListener;
use crate::{
	AnyElement, App, Element, ElementId, Entity, Hsla, InteractiveElement, Interactivity,
	IntoElement, ListSizingBehavior, Pixels, SharedString, StyleRefinement, Styled, Window,
};

/// `uniform_list` provides lazy rendering for a set of items that are of uniform height.
///
/// The list becomes an Android `RecyclerView`, which scrolls it without the app taking part and
/// asks for the items it shows and some around them. `f` is called with those, and each element
/// it returns becomes the views of one item. Until an item's views arrive the list shows a blank
/// in its place, as tall as its items are on average, or as tall as
/// [`row_height_estimate`](crate::android::ListElement::row_height_estimate) says before it has
/// shown any.
///
/// Where the host has yet to ask, as when the list is first shown or gets its first items, `f` is
/// called for the items that the list will show first: those that fill the window at that
/// estimate, and as many again after them. Their views come with the list, so its first frame
/// shows them.
///
/// Every item is laid out on its own, as wide as the list, or as one of its
/// [lanes](crate::android::ListElement::lanes), unless its style gives it a width, and as tall as
/// its content, so items of different heights are shown as they are. A
/// [horizontal](crate::android::ListElement::horizontal) list swaps the width and the height. The
/// list itself takes the size its style gives it and none from its items, unless
/// [`with_sizing_behavior`](UniformList::with_sizing_behavior) has it do so.
///
/// `f` is called again for every item the host has views for each time the view that renders the
/// list is rendered. When the host asks for additional items while that view is up to date, `f` is
/// called only for the newly requested items without re-rendering the view.
///
/// # Panics
///
/// When the list is rendered, panics if `item_count` is more than `i32::MAX`, the most items an
/// Android list has, or if `f` does not return an element for each item of the range it is given.
#[must_use]
pub fn uniform_list<R>(
	id: impl Into<ElementId>, item_count: usize,
	f: impl 'static + Fn(Range<usize>, &mut Window, &mut App) -> Vec<R>,
) -> UniformList
where
	R: IntoElement,
{
	let render_items = move |range: Range<usize>, window: &mut Window, cx: &mut App| {
		let items = f(range, window, cx).into_iter();
		items.map(IntoElement::into_any_element).collect()
	};
	UniformList {
		item_count,
		render_items: RenderRows::new(render_items),
		interactivity: Interactivity {
			element_id: Some(id.into()),
			..Interactivity::default()
		},
		layout: ListLayout::default(),
		scroll_handle: None,
	}
}

/// A list element for efficiently laying out and displaying a list of uniform-height elements.
#[derive(Debug)]
pub struct UniformList {
	item_count: usize,
	render_items: RenderRows,
	interactivity: Interactivity,
	layout: ListLayout,
	scroll_handle: Option<UniformListScrollHandle>,
}

/// A handle for controlling the scroll position of a uniform list.
/// This should be stored in your view and passed to the `uniform_list` on each frame.
#[derive(Clone, Debug, Default)]
pub struct UniformListScrollHandle(Rc<RefCell<HandleState>>);

#[derive(Debug, Default)]
struct HandleState {
	/// What a list that tracks the handle was last asked to scroll to and has yet to take.
	request: Option<ItemRequest>,
	/// Whether the end of the last item of a list that tracks the handle is at the list's end, as
	/// the host last told, or `None` while all its items fit in it.
	at_end: Option<bool>,
}

/// Where to place the element scrolled to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollStrategy {
	/// Place the element at the top of the list's viewport.
	Top,
	/// Attempt to place the element in the middle of the list's viewport.
	/// May not be possible if there's not enough list items above the item scrolled to:
	/// in this case, the element will be placed at the closest possible position.
	Center,
	/// Attempt to place the element at the bottom of the list's viewport.
	/// May not be possible if there's not enough list items above the item scrolled to:
	/// in this case, the element will be placed at the closest possible position.
	Bottom,
	/// If the element is not visible, place it at the top of the list's viewport if it is above
	/// the visible elements, and at the bottom if it is below them.
	Nearest,
}

/// The item that a list was last asked to scroll to, where to place it, and whether to scroll
/// there a frame at a time.
#[derive(Clone, Copy, Debug)]
struct ItemRequest {
	ix: usize,
	strategy: ScrollStrategy,
	animated: bool,
}

impl UniformListScrollHandle {
	/// Create a new scroll handle to bind to a uniform list.
	#[must_use]
	pub fn new() -> Self {
		Self::default()
	}

	/// Scroll the list so that the given item index is visible.
	///
	/// This uses non-strict scrolling: if the item is already fully visible, no scrolling occurs.
	/// If the item is out of view, it scrolls the minimum amount to bring it into view according
	/// to the strategy.
	///
	/// The host scrolls the list that tracks this handle with the next update of the screen, once
	/// it has the views of the item, and places the item at the start, the middle or the end of a
	/// [horizontal](crate::android::ListElement::horizontal) list for `Top`, `Center` and `Bottom`.
	/// An index past the last item scrolls to the last. A request that no list has taken yet is
	/// taken by the first that is rendered tracking the handle.
	pub fn scroll_to_item(&self, ix: usize, strategy: ScrollStrategy) {
		self.0.borrow_mut().request = Some(ItemRequest {
			ix,
			strategy,
			animated: false,
		});
	}

	/// Whether the list's items are longer than the list, as the host last told of a list that
	/// tracks this handle. It is `false` until a host has laid out such a list with length.
	#[must_use]
	pub fn is_scrollable(&self) -> bool {
		self.0.borrow().at_end.is_some()
	}

	/// Whether the list is scrolled to the end, or `None` if the list is
	/// not scrollable.
	///
	/// This is what the host last told of a list that tracks this handle: whether the end of its
	/// last item is at the end of the list, past the list's padding there. It is `None` until a
	/// host has laid out such a list with length, and while all the list's items fit in it.
	#[must_use]
	pub fn is_scrolled_to_end(&self) -> Option<bool> {
		self.0.borrow().at_end
	}

	/// Scroll to the bottom of the list.
	pub fn scroll_to_bottom(&self) {
		self.scroll_to_item(usize::MAX, ScrollStrategy::Bottom);
	}

	/// What the list, of `rows` rows, was last asked to scroll to and has yet to be sent.
	pub(crate) fn request(&self, rows: u32) -> Option<ScrollRequest> {
		let request = self.0.borrow().request;
		request.map(|request| request.reveal(rows))
	}

	/// Takes what the list, of `rows` rows, was last asked to scroll to.
	pub(crate) fn take_request(&self, rows: u32) -> Option<ScrollRequest> {
		let request = self.0.borrow_mut().request.take();
		request.map(|request| request.reveal(rows))
	}

	/// Records whether the end of the last item of a list that tracks the handle is at its end,
	/// as the host told.
	pub(crate) fn scrolled(&self, at_end: Option<bool>) {
		self.0.borrow_mut().at_end = at_end;
	}
}

impl ItemRequest {
	/// Asks a list of `rows` rows to reveal the item, the last row if it has no such item.
	fn reveal(self, rows: u32) -> ScrollRequest {
		let at = match self.strategy {
			ScrollStrategy::Top => wire::RevealAt::Start,
			ScrollStrategy::Center => wire::RevealAt::Center,
			ScrollStrategy::Bottom => wire::RevealAt::End,
			ScrollStrategy::Nearest => wire::RevealAt::Nearest,
		};
		ScrollRequest::Reveal {
			row: row_count(self.ix.min(index(rows))),
			at,
			animated: self.animated,
		}
	}
}

impl Sealed for UniformListScrollHandle {}

impl UniformListScrollHandleExt for UniformListScrollHandle {
	fn animate_scroll_to_item(&self, ix: usize, strategy: ScrollStrategy) {
		self.0.borrow_mut().request = Some(ItemRequest {
			ix,
			strategy,
			animated: true,
		});
	}

	fn animate_scroll_to_bottom(&self) {
		self.animate_scroll_to_item(usize::MAX, ScrollStrategy::Bottom);
	}
}

impl UniformList {
	/// Sets the sizing behavior, similar to the `List` element.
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

	/// Track and render scroll state of this list with reference to the given scroll handle.
	#[must_use]
	pub fn track_scroll(mut self, handle: &UniformListScrollHandle) -> Self {
		self.scroll_handle = Some(handle.clone());
		self
	}
}

impl Styled for UniformList {
	fn style(&mut self) -> &mut StyleRefinement {
		self.interactivity.style_mut()
	}
}

impl InteractiveElement for UniformList {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl Sealed for UniformList {}

impl ListElement for UniformList {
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

impl Element for UniformList {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::List(Box::new(
			ListNodeElement {
				interactivity: self.interactivity,
				rows: RowCount::Fixed {
					count: self.item_count,
					handle: self.scroll_handle,
				},
				render: self.render_items,
				layout: self.layout,
			},
		))))
	}
}
