use std::ops::Range;

use gpui_android_wire as wire;
use serde::Serialize;

use super::{DrivenValue, FrameLength, Timing};
use crate::element::seal::Sealed;
use crate::{App, Entity, Hsla, ListOffset, Pixels, ScrollStrategy, SharedString, Window};

/// What this engine adds to [`list`](crate::list) and [`uniform_list`](crate::uniform_list): which
/// way the list lays its items out, in how many lanes and with what gap and padding across them,
/// how long a blank is that the list shows for an item whose views have yet to come, whether the user can pull it to refresh it and where and
/// in which colors it shows that it refreshes, which items head its sections, whether it is a
/// pager, whether it animates its items, and whether and which of them the user can drag to reorder
/// it.
pub trait ListElement: Sealed {
	/// Have the list show a blank `height` tall, or `height` wide if the list is
	/// [horizontal](Self::horizontal), for each item whose views have yet to come, until it has
	/// laid out an item with its views. From then on a blank is as long as the items the list
	/// shows are on average. The default is 48 dp.
	///
	/// # Panics
	///
	/// Panics if `height` is not more than zero: a list of blanks of no height would have every
	/// item in sight at once.
	#[must_use]
	fn row_height_estimate(self, height: Pixels) -> Self;

	/// Have the list lay its items out side by side and scroll sideways, from the side that a line
	/// of text starts at in the user's locale: the first item is at the right in a right-to-left
	/// locale. Each item is laid out in the height of the list, which its style can take with
	/// `h_full`, and is as wide as its content unless its style gives it a width.
	#[must_use]
	fn horizontal(self) -> Self;

	/// Have the list lay its items out in `lanes` columns, or rows if it is
	/// [horizontal](Self::horizontal), which share its width, or its height, evenly. The items
	/// fill a line of the lanes at a time, in order, each at the start of its lane, and each line
	/// is as tall, or as wide, as its tallest item, unless the list is
	/// [staggered](Self::staggered). The default is one lane.
	///
	/// # Panics
	///
	/// Panics if `lanes` is zero. When the list is rendered, panics if it has more than one lane
	/// and its [`ListState`](crate::ListState) aligns it to its bottom: Android lays the lines of
	/// lanes out only from the start. Panics too if it has more than one lane and its state is in
	/// [`FollowMode::Tail`](crate::FollowMode::Tail).
	#[must_use]
	fn lanes(self, lanes: u16) -> Self;

	/// Have the list put `gap` of space between neighboring [lanes](Self::lanes) across it: between
	/// columns in a vertical list, or between rows in a horizontal one. All lanes share the
	/// remaining room across the list evenly, while [full-span items](Self::full_span_items) and
	/// [sticky headers](Self::sticky_headers) span across all lanes without interior gaps. A list
	/// in one lane is the same either way. The default is zero.
	///
	/// # Panics
	///
	/// Panics if `gap` is negative or not finite.
	#[must_use]
	fn lane_gap(self, gap: Pixels) -> Self;

	/// Pad the content across the list by `start` before the first lane and `end` after the last:
	/// at the left and right of a vertical list (mirrored in a right-to-left locale), or at the
	/// top and bottom of a [horizontal](Self::horizontal) list. All [lanes](Self::lanes) share the
	/// remaining room evenly, and [full-span items](Self::full_span_items) and
	/// [sticky headers](Self::sticky_headers) align to the same outer edges. The default is zero on
	/// both sides.
	///
	/// # Panics
	///
	/// Panics if `start` or `end` is negative or not finite.
	#[must_use]
	fn content_padding_across(self, start: Pixels, end: Pixels) -> Self;

	/// Pad the content along the list by `start` before its first item and `end` after its last:
	/// at the top and bottom of a vertical list, or at the left and right of a
	/// [horizontal](Self::horizontal) list (mirrored in a right-to-left locale). The items scroll
	/// through the padding, so the list starts with its first item `start` from its start and ends
	/// with its last item `end` from its end, and what scrolls past the padding is still drawn
	/// there, as under a bar that floats over the list. The offsets that the list's
	/// [`ListState`](crate::ListState) reports and scrolls to are from past `start`, and a
	/// [sticky header](Self::sticky_headers) sticks `start` below the top. The default is zero at
	/// both ends.
	///
	/// # Panics
	///
	/// Panics if `start` or `end` is negative or not finite. When the list is rendered, panics if it
	/// has padding along it and is [paged](Self::paged).
	#[must_use]
	fn content_padding_along(self, start: Pixels, end: Pixels) -> Self;

	/// Have the list put `gap` of space along it between neighboring items, or between neighboring
	/// lines of its [lanes](Self::lanes), and none before its first line or after its last. A
	/// [staggered](Self::staggered) list puts it between neighboring items in a lane. A scroll to
	/// an item puts the item itself where it was asked to be, not the gap before it. The default is
	/// zero.
	///
	/// # Panics
	///
	/// Panics if `gap` is negative or not finite. When the list is rendered, panics if it has a
	/// gap and is [paged](Self::paged).
	#[must_use]
	fn item_gap(self, gap: Pixels) -> Self;

	/// Have the list scroll as `config` says, where it differs from Android's default for a
	/// `RecyclerView`.
	#[must_use]
	fn scroll_config(self, config: ScrollConfig) -> Self;

	/// Have the list settle an item as `snap` says once a finger lets it go, after a fling or a
	/// drag, as Android's `SnapHelper` does. A fling settles on the item that the speed of the
	/// fling reaches, and a release with no fling on the item nearest where `snap` aligns it. A
	/// list at an end where no item can be aligned, as at its end for [`ScrollSnap::Start`], rests
	/// at that end. The host settles the list as it scrolls it, whether or not the app's thread is
	/// busy. The default is [`ScrollSnap::None`].
	///
	/// # Panics
	///
	/// When the list is rendered, panics if it snaps and is [paged](Self::paged), which settles on
	/// its pages.
	#[must_use]
	fn scroll_snap(self, snap: ScrollSnap) -> Self;

	/// Gives the list's `RecyclerView` to the customizer that the app's code on the host
	/// registered as `name` with `GpuiHost.registerListCustomizer`, with `arguments` as a JSON
	/// object, to set on it what the list's own props do not say, such as an `OnScrollListener` or
	/// an `ItemDecoration` of its own. The host calls it after it applies the list's props, each
	/// time it applies any, in the order of the customizers' names. What the list's props set, such
	/// as its padding, layout manager, item animator, edge effects and snap helper, the host sets
	/// again when they change, and a list that [snaps](Self::scroll_snap) or is
	/// [paged](Self::paged) has an `OnFlingListener` of its own. What a customizer set stays when
	/// the list no longer names it.
	///
	/// # Panics
	///
	/// Panics if `arguments` are not serialized as a JSON object, as a struct or a map with string
	/// keys is.
	#[must_use]
	fn customize(self, name: impl Into<String>, arguments: &impl Serialize) -> Self;

	/// Have the list put each item in the lane that ends nearest its start, right after the last
	/// item in that lane, rather than fill a line of its [lanes](Self::lanes) at a time: the lanes
	/// are not lined up, and an item takes only its own length along its lane. Android may move
	/// items to other lanes when one before them changes its length, or when the list is scrolled
	/// back to its start and its lanes do not start in line there. A list in one lane is the same
	/// either way.
	#[must_use]
	fn staggered(self) -> Self;

	/// Let the user pull the list down from its top to refresh it. When the user lets go of a pull
	/// far enough down, the list shows at its top that it refreshes, and `listener` is called. It
	/// shows that until the app has handled the call, and then for as long as the list is
	/// [refreshing](Self::refreshing). A list that shows it is not pulled again.
	///
	/// The list shows it with Material's loading indicator on a circle, as a contained
	/// `gpui::components::LoadingIndicator` draws it: a pull morphs a circle into a soft burst and
	/// turns it back, and while the list refreshes, it morphs through Material's shapes and turns.
	///
	/// # Panics
	///
	/// When the list is rendered, panics if it is [horizontal](Self::horizontal): the host pulls
	/// only a vertical list to refresh it.
	#[must_use]
	fn on_refresh(self, listener: impl Fn(&RefreshEvent, &mut Window, &mut App) + 'static) -> Self;

	/// Have the list show at its top that it refreshes while `refreshing`, as it does from a pull
	/// to [refresh](Self::on_refresh) it until the app has handled the pull. The default is
	/// false.
	///
	/// # Panics
	///
	/// When the list is rendered, panics if it is refreshing and [horizontal](Self::horizontal).
	#[must_use]
	fn refreshing(self, refreshing: bool) -> Self;

	/// Have the indicator that the list [refreshes](Self::on_refresh) come down from `offset`
	/// below the top of the list as it is pulled, rather than from its top, and rest that much
	/// lower while the list refreshes, as it would below a header that floats over the list. The
	/// indicator is not drawn above that. The default is zero.
	#[must_use]
	fn refresh_offset(self, offset: Pixels) -> Self;

	/// Have the indicator that the list [refreshes](Self::on_refresh) come down from `offset`, as
	/// [`refresh_offset`](Self::refresh_offset) has it, where `offset` follows a frame, as
	/// [`FrameHandle`](super::FrameHandle) says: as the height of a header that floats over the
	/// list grows with the system's font scale, the indicator comes down from lower. Until `offset`
	/// has a length, and while it follows no frame, the indicator comes down from where
	/// `refresh_offset` says.
	#[must_use]
	fn refresh_offset_frame(self, offset: FrameLength) -> Self;

	/// Have the indicator that the list [refreshes](Self::on_refresh) draw its shape in `color`.
	/// The default is the on primary container color of the default `gpui::components` theme, in
	/// its light or dark scheme as the system's theme is: from the system's palette, or Material's
	/// baseline where the device has none.
	#[must_use]
	fn refresh_color(self, color: impl Into<Hsla>) -> Self;

	/// Have the indicator that the list [refreshes](Self::on_refresh) draw the circle that its
	/// shape is on in `color`. The default is the primary container color of the default
	/// `gpui::components` theme, in its light or dark scheme as the system's theme is: from the
	/// system's palette, or Material's baseline where the device has none.
	#[must_use]
	fn refresh_container_color(self, color: impl Into<Hsla>) -> Self;

	/// Have the list draw its indicator that it [refreshes](Self::on_refresh) as `indicator` says.
	/// A list that draws [none](RefreshIndicator::Hidden) still refreshes as it is pulled, moves
	/// its [refresh pull](Self::refresh_pull) values and tells accessibility services that it
	/// refreshes, for the app to draw an indicator of its own. The default is
	/// [`RefreshIndicator::Material`].
	#[must_use]
	fn refresh_indicator(self, indicator: RefreshIndicator) -> Self;

	/// Have the host move `value`, which [`DrivenValue::refresh_pull`] made, as the user pulls the
	/// list to [refresh](Self::on_refresh) it and as the list shows that it refreshes, whether or
	/// not the app's thread is busy, for the app to draw an indicator of its own from it. A list
	/// moves each value that it is given.
	///
	/// # Panics
	///
	/// When the list is rendered, panics if `value` is not one that `DrivenValue::refresh_pull`
	/// made.
	#[must_use]
	fn refresh_pull(self, value: &Entity<DrivenValue>) -> Self;

	/// Have a pull [refresh](Self::on_refresh) the list from `distance` on, where its
	/// [refresh pull](Self::refresh_pull) is at 1. It is how far the finger goes on the screen, so
	/// the pull can move the list too, or an indicator as much slower than the finger as the app
	/// binds it to. The default is 128 dp.
	///
	/// # Panics
	///
	/// Panics unless `distance` is a finite length above zero.
	#[must_use]
	fn refresh_distance(self, distance: Pixels) -> Self;

	/// Have the list's [refresh pull](Self::refresh_pull) go no higher than `limit`, however far
	/// the user pulls the list. The default is 1.5.
	///
	/// # Panics
	///
	/// Panics unless `limit` is a finite number of at least 1.
	#[must_use]
	fn refresh_limit(self, limit: f32) -> Self;

	/// Have the list's [refresh pull](Self::refresh_pull) move with `timing` once no finger pulls
	/// the list: to 1 as the list starts to show that it [refreshes](Self::on_refresh), and to 0 as
	/// it stops, or after a pull that does not refresh it. A finger that pulls the list again
	/// meanwhile does so from where the refresh pull is. The default takes 200 ms.
	#[must_use]
	fn refresh_settle(self, timing: Timing) -> Self;

	/// Have the list press `value`, which [`DrivenValue::pressed`] made, while it shows that it
	/// [refreshes](Self::on_refresh), whether or not the app's thread is busy: from when the user
	/// lets go of a pull that refreshes it, for an indicator of the app's own to start to spin
	/// then. A list presses each value that it is given.
	///
	/// # Panics
	///
	/// When the list is rendered, panics if `value` is not one that `DrivenValue::pressed` made.
	#[must_use]
	fn refresh_presses(self, value: &Entity<DrivenValue>) -> Self;

	/// Have accessibility services told `label`, wherever their focus is, each time the list starts
	/// to show that it [refreshes](Self::on_refresh). The default is the host's localized "In
	/// progress", which services are told of an indeterminate progress indicator.
	#[must_use]
	fn refresh_label(self, label: impl Into<SharedString>) -> Self;

	/// Have the items `items`, which are in ascending order, head the sections of the list, which
	/// each run up to the next. The header of the section that the first item in sight is in
	/// stays at the top of the list, over the items that scroll under it, until the next header
	/// pushes it out. The host keeps it there as the list scrolls, whether or not the app's
	/// thread is busy. In a list in more than one [lane](Self::lanes), a header takes a line of
	/// the lanes to itself.
	///
	/// # Panics
	///
	/// Panics if `items` are not in ascending order. When the list is rendered, panics if it has
	/// sticky headers and is [horizontal](Self::horizontal) or [staggered](Self::staggered).
	#[must_use]
	fn sticky_headers(self, items: impl IntoIterator<Item = usize>) -> Self;

	/// Have the items `items`, which are in ascending order, each take a line of the list's
	/// [lanes](Self::lanes) to itself, across all of them, as a banner or a section title that does
	/// not stick would. The items after one fill the lanes from the first again. In a
	/// [staggered](Self::staggered) list, such an item comes after the end of the longest lane, and
	/// the lanes start in line after it. A [sticky header](Self::sticky_headers) takes a line to
	/// itself whether or not it is among them. A list in one lane is the same either way.
	///
	/// # Panics
	///
	/// Panics if `items` are not in ascending order.
	#[must_use]
	fn full_span_items(self, items: impl IntoIterator<Item = usize>) -> Self;

	/// Make the list a pager: each item is laid out in the size of the list, which its style can
	/// take with `size_full`, and has the list's length along it to itself, at its start, however
	/// long the item is. A swipe or a fling settles the list with one item filling it. A
	/// fling goes on to the next or the previous item, the way the finger went, and a swipe that
	/// is let go of slowly settles on the item that fills more of the list. The host settles the
	/// list as it scrolls it, whether or not the app's thread is busy.
	///
	/// # Panics
	///
	/// When the list is rendered, panics if it is a pager and is in more than one
	/// [lane](Self::lanes) or has [sticky headers](Self::sticky_headers).
	#[must_use]
	fn paged(self) -> Self;

	/// Have the list animate its items as they come, go and move, as Android's
	/// `DefaultItemAnimator` does: an item that a [splice](crate::ListState::splice) inserts, or
	/// that a uniform list gains, fades in, one that goes fades out where it was, and the items
	/// that a splice or a [move](ListStateExt::move_item) moves slide to their places, as do the
	/// items after one whose length changes. The host runs the animations on Android's UI thread,
	/// whether or not the app's thread is busy. An item that fades out takes no touch.
	#[must_use]
	fn animated(self) -> Self;

	/// Call `listener` each time the list starts or stops scrolling, with how it then scrolls, as
	/// Android's `RecyclerView` has it: [`Dragging`](ListScrollState::Dragging) as a finger starts
	/// to drag it, [`Settling`](ListScrollState::Settling) as it goes on by itself, and
	/// [`Idle`](ListScrollState::Idle) once it stops. The host tells the app of each change after
	/// the list has made it, whether or not the app's thread was busy then.
	#[must_use]
	fn on_scroll_state(
		self, listener: impl Fn(&ListScrollState, &mut Window, &mut App) + 'static,
	) -> Self;

	/// Let the user drag the list's items to reorder them. An item that is pressed and held, or
	/// touched on its [drag handle](crate::android::DragHandleElement::drag_handle), lifts and
	/// follows the finger, the items it passes make way, and it stays where it is let go of.
	/// The host runs the drag on Android's UI thread, whether or not the app's thread is busy.
	/// When the user lets go of an item away from where it was, the list's
	/// [`ListState`](crate::ListState) [moves](ListStateExt::move_item) it there, and `listener` is
	/// called to move what the app shows in the items to match. A drag that the app changes the
	/// list's items or asks it to scroll before it hears of is undone. A
	/// [sticky header](Self::sticky_headers) is not dragged, and an item is dragged only within
	/// its section and among the [`reorderable_items`](Self::reorderable_items).
	///
	/// Accessibility services are offered "Move up" and "Move down", in the user's language, to
	/// move an item that can be dragged a place to where it could be dragged. Such a move calls
	/// `listener` as a drag does, and the list moves the item once the app has handled the call. A
	/// move that the app changes the list's items or asks it to scroll before it hears of is not
	/// made. The host offers the moves on the slot that the list shows the item in, which services
	/// focus when nothing in the item takes their focus with all its text, and on the item's root
	/// element if it is clickable or has [accessibility](crate::android::AccessibleElement)
	/// props, as services focus such a root instead. Services are offered no moves on an item
	/// whose text is all in another element that they focus.
	///
	/// # Panics
	///
	/// When the list is rendered, panics if it is a [`uniform_list`](crate::uniform_list), which
	/// has no state to move the item in.
	#[must_use]
	fn on_reorder(self, listener: impl Fn(&ReorderEvent, &mut Window, &mut App) + 'static) -> Self;

	/// Let the user [reorder](Self::on_reorder) only the items in `items`, among themselves: the
	/// others are not dragged or moved, and stay where they are, and no item is dragged or moved
	/// onto them. The default is every item.
	#[must_use]
	fn reorderable_items(self, items: Range<usize>) -> Self;
}

/// How a [list](ListElement::scroll_config) scrolls, where it differs from Android's default for a
/// `RecyclerView`, which [`ScrollConfig::default`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScrollConfig {
	pub(crate) overscroll: bool,
	pub(crate) nested_scrolling: bool,
}

impl ScrollConfig {
	/// Have the list stretch as a finger pulls it past either end, and when a fling reaches one,
	/// as Android's `EdgeEffect` does, if `overscroll`. A list that the user can pull to
	/// [refresh](ListElement::on_refresh) is pulled at its top either way. The default is true.
	#[must_use]
	pub const fn overscroll(mut self, overscroll: bool) -> Self {
		self.overscroll = overscroll;
		self
	}

	/// Have the list scroll as a nested scrolling child, as Android's `NestedScrollingChild` does,
	/// if `nested_scrolling`: a scroll container or a native view around it that is a nested
	/// scrolling parent hears of the list's scrolls and takes those that the list does not, as a
	/// collapsing app bar does. Otherwise the list keeps its scrolls, and what it does not take
	/// goes to no one. The default is true.
	#[must_use]
	pub const fn nested_scrolling(mut self, nested_scrolling: bool) -> Self {
		self.nested_scrolling = nested_scrolling;
		self
	}
}

impl Default for ScrollConfig {
	fn default() -> Self {
		Self {
			overscroll: true,
			nested_scrolling: true,
		}
	}
}

/// Where a [list](ListElement::scroll_snap) settles an item once a finger lets it go, along it and
/// past its [content padding](ListElement::content_padding_along).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollSnap {
	/// Wherever the list stops.
	#[default]
	None,
	/// With the start of an item at the start of the list.
	Start,
	/// With the center of an item at the center of the list.
	Center,
	/// With the end of an item at the end of the list.
	End,
}

impl ScrollSnap {
	pub(crate) fn wire(self) -> wire::ListSnap {
		match self {
			Self::None => wire::ListSnap::None,
			Self::Start => wire::ListSnap::Start,
			Self::Center => wire::ListSnap::Center,
			Self::End => wire::ListSnap::End,
		}
	}
}

/// What this engine adds to [`ListState`](crate::ListState): moving an item, and scrolls that the
/// host animates.
pub trait ListStateExt: Sealed {
	/// Inform the list state that the item at `from` has moved to `to`, and the items between
	/// them one place toward `from`.
	///
	/// The item keeps its views, as the items around it do, and a list that is
	/// [animated](ListElement::animated) slides them to their places. A list keeps the items in
	/// sight where they are, but the moved one. What the state says of where the list is
	/// scrolled to, and where it was asked to scroll to, moves as a splice that removes the item
	/// and then one that inserts it at `to` would move it.
	///
	/// # Panics
	///
	/// Panics if the list has no item at `from` or at `to`.
	fn move_item(&self, from: usize, to: usize);

	/// Scroll the list to `scroll_top`, as [`scroll_to`](crate::ListState::scroll_to) does, but
	/// from where it is, a frame at a time, as Android's `RecyclerView` scrolls smoothly.
	///
	/// The host starts the scroll with the next update of the screen. A list that is many screens
	/// away jumps to a few screens short of `scroll_top` first, so a long way takes no longer than
	/// a short one. [`logical_scroll_top`](crate::ListState::logical_scroll_top) says `scroll_top`
	/// at once, as it does after `scroll_to`, and then where the host says the list is as it
	/// moves, and the scroll handler is told of each place the list passes. A touch that goes
	/// down on the list stops the scroll where it is, as it stops a fling, and so do any other
	/// scroll, such as a drag or what an accessibility service scrolls, and a later scroll that
	/// the state asks for. Each splice until then moves `scroll_top` as it moves one that
	/// `scroll_to` asks for. A list that starts to show the state before the host starts the
	/// scroll, and a list while the system's settings turn animations off, goes to `scroll_top`
	/// at once.
	///
	/// A [`list_movement`](crate::android::DrivenValue::list_movement) value does not follow the
	/// scroll, as it does not follow `scroll_to`, and is left no further above the start of its
	/// range than the list is from its top: a bar that the value slides out comes back as the
	/// list nears its top.
	fn animate_scroll_to(&self, scroll_top: ListOffset);

	/// Scroll the list to its very end, as [`scroll_to_end`](crate::ListState::scroll_to_end)
	/// does, but a frame at a time, as [`animate_scroll_to`](Self::animate_scroll_to) scrolls it.
	fn animate_scroll_to_end(&self);

	/// Scroll the list until the item `ix` is fully visible, as
	/// [`scroll_to_reveal_item`](crate::ListState::scroll_to_reveal_item) does, but a frame at a
	/// time, as [`animate_scroll_to`](Self::animate_scroll_to) scrolls it.
	fn animate_scroll_to_reveal_item(&self, ix: usize);
}

/// What this engine adds to [`UniformListScrollHandle`](crate::UniformListScrollHandle): scrolls
/// that the host animates.
pub trait UniformListScrollHandleExt: Sealed {
	/// Scroll the list so that the item `ix` is visible, as
	/// [`scroll_to_item`](crate::UniformListScrollHandle::scroll_to_item) does, but from where the
	/// list is, a frame at a time, as [`ListStateExt::animate_scroll_to`] scrolls a list.
	fn animate_scroll_to_item(&self, ix: usize, strategy: ScrollStrategy);

	/// Scroll to the bottom of the list, as
	/// [`scroll_to_bottom`](crate::UniformListScrollHandle::scroll_to_bottom) does, but a frame at
	/// a time, as [`animate_scroll_to_item`](Self::animate_scroll_to_item) scrolls it.
	fn animate_scroll_to_bottom(&self);
}

/// How a list scrolls, as its [scroll state listener](ListElement::on_scroll_state) is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListScrollState {
	/// The list does not scroll.
	Idle,
	/// A finger drags the list.
	Dragging,
	/// The list scrolls by itself: on from a fling, to a [snap](ListElement::scroll_snap) or a
	/// [page](ListElement::paged), or in a scroll that the host animates.
	Settling,
}

/// What a list that the user can pull to [refresh](ListElement::on_refresh) draws to show how far
/// it is pulled and that it refreshes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RefreshIndicator {
	/// Material's loading indicator on a circle, as [`ListElement::on_refresh`] has it.
	#[default]
	Material,
	/// Nothing, for the app to draw an indicator of its own from a
	/// [refresh pull](ListElement::refresh_pull) value.
	Hidden,
}

/// What an [`on_refresh`](ListElement::on_refresh) listener is told of a pull that refreshes a
/// list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefreshEvent;

/// What an [`on_reorder`](ListElement::on_reorder) listener is told of an item that the user
/// dragged: the list's state has moved it, as [`move_item`](ListStateExt::move_item) moves an
/// item, by the time the listener is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReorderEvent {
	/// Where the item was.
	pub from: usize,
	/// Where the item is.
	pub to: usize,
}

/// How a list lays its items out, whether, where and in which colors it shows that it refreshes,
/// which items head its sections, whether it is a pager, whether it animates its items and which of
/// them the user can reorder, as its [`ListElement`] methods set it.
#[derive(Debug, Clone)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is set by a `ListElement` method of its own and sent as a wire prop that is a bool"
)]
pub(crate) struct ListLayout {
	/// The length along the list of a blank item until the list has laid out an item, if not
	/// the default.
	pub(crate) row_height_estimate: Option<Pixels>,
	pub(crate) axis: wire::Axis,
	pub(crate) lanes: u16,
	pub(crate) lane_gap: Pixels,
	pub(crate) content_padding_start: Pixels,
	pub(crate) content_padding_end: Pixels,
	pub(crate) content_padding_along_start: Pixels,
	pub(crate) content_padding_along_end: Pixels,
	pub(crate) item_gap: Pixels,
	pub(crate) scroll_config: ScrollConfig,
	pub(crate) snap: ScrollSnap,
	pub(crate) staggered: bool,
	pub(crate) refreshing: bool,
	pub(crate) refresh_offset: Pixels,
	pub(crate) refresh_color: Option<Hsla>,
	pub(crate) refresh_container_color: Option<Hsla>,
	pub(crate) refresh_label: SharedString,
	pub(crate) refresh_indicator: RefreshIndicator,
	pub(crate) refresh_pulls: Vec<Entity<DrivenValue>>,
	/// How far a pull that refreshes the list goes, if not the default.
	pub(crate) refresh_distance: Option<Pixels>,
	/// The number that the list's refresh pulls go up to, if not the default.
	pub(crate) refresh_limit: Option<f32>,
	pub(crate) refresh_settle: Option<Timing>,
	pub(crate) refresh_presses: Vec<Entity<DrivenValue>>,
	pub(crate) sticky_headers: wire::RowIndicesBuf,
	pub(crate) full_span_items: wire::RowIndicesBuf,
	pub(crate) paged: bool,
	pub(crate) animated: bool,
	/// The first item that the user can reorder and the item past the last, or none if the user
	/// can reorder every item.
	pub(crate) reorderable_items: wire::RowIndicesBuf,
}

impl ListLayout {
	/// See [`ListElement::row_height_estimate`].
	pub(crate) fn estimate(&mut self, height: Pixels) {
		assert!(
			height > Pixels::ZERO,
			"a row height estimate is more than zero"
		);
		self.row_height_estimate = Some(height);
	}

	/// See [`ListElement::lanes`].
	pub(crate) fn lanes(&mut self, lanes: u16) {
		assert!(lanes > 0, "a list has at least one lane");
		self.lanes = lanes;
	}

	/// See [`ListElement::lane_gap`].
	pub(crate) fn lane_gap(&mut self, gap: Pixels) {
		assert!(
			f32::from(gap).is_finite() && gap >= Pixels::ZERO,
			"a lane gap is finite and not negative"
		);
		self.lane_gap = gap;
	}

	/// See [`ListElement::content_padding_across`].
	pub(crate) fn content_padding_across(&mut self, start: Pixels, end: Pixels) {
		assert!(
			f32::from(start).is_finite()
				&& start >= Pixels::ZERO
				&& f32::from(end).is_finite()
				&& end >= Pixels::ZERO,
			"cross-axis content padding is finite and not negative"
		);
		self.content_padding_start = start;
		self.content_padding_end = end;
	}

	/// See [`ListElement::content_padding_along`].
	pub(crate) fn content_padding_along(&mut self, start: Pixels, end: Pixels) {
		assert!(
			f32::from(start).is_finite()
				&& start >= Pixels::ZERO
				&& f32::from(end).is_finite()
				&& end >= Pixels::ZERO,
			"main-axis content padding is finite and not negative"
		);
		self.content_padding_along_start = start;
		self.content_padding_along_end = end;
	}

	/// See [`ListElement::item_gap`].
	pub(crate) fn item_gap(&mut self, gap: Pixels) {
		assert!(
			f32::from(gap).is_finite() && gap >= Pixels::ZERO,
			"an item gap is finite and not negative"
		);
		self.item_gap = gap;
	}

	/// See [`ListElement::sticky_headers`].
	pub(crate) fn stick(&mut self, items: impl IntoIterator<Item = usize>) {
		self.sticky_headers = ascending_rows(items, "sticky headers");
	}

	/// See [`ListElement::full_span_items`].
	pub(crate) fn span(&mut self, items: impl IntoIterator<Item = usize>) {
		self.full_span_items = ascending_rows(items, "full span items");
	}

	/// See [`ListElement::refresh_distance`].
	pub(crate) fn refresh_from(&mut self, distance: Pixels) {
		assert!(
			distance > Pixels::ZERO && f32::from(distance).is_finite(),
			"a pull refreshes a list from a finite length above zero on"
		);
		self.refresh_distance = Some(distance);
	}

	/// See [`ListElement::refresh_limit`].
	pub(crate) fn limit_refresh_pull(&mut self, limit: f32) {
		assert!(
			limit >= 1. && limit.is_finite(),
			"a list's refresh pull goes up to a finite number of at least 1"
		);
		self.refresh_limit = Some(limit);
	}

	/// See [`ListElement::reorderable_items`].
	pub(crate) fn reorderable(&mut self, items: Range<usize>) {
		let mut rows = wire::RowIndicesBuf::default();
		for item in [items.start, items.end] {
			rows.push(&u32::try_from(item).expect("a list has fewer than 2^32 rows"));
		}
		self.reorderable_items = rows;
	}
}

impl Default for ListLayout {
	fn default() -> Self {
		Self {
			row_height_estimate: None,
			axis: wire::Axis::Vertical,
			lanes: 1,
			lane_gap: Pixels::ZERO,
			content_padding_start: Pixels::ZERO,
			content_padding_end: Pixels::ZERO,
			content_padding_along_start: Pixels::ZERO,
			content_padding_along_end: Pixels::ZERO,
			item_gap: Pixels::ZERO,
			scroll_config: ScrollConfig::default(),
			snap: ScrollSnap::None,
			staggered: false,
			refreshing: false,
			refresh_offset: Pixels::ZERO,
			refresh_color: None,
			refresh_container_color: None,
			refresh_label: SharedString::default(),
			refresh_indicator: RefreshIndicator::Material,
			refresh_pulls: Vec::new(),
			refresh_distance: None,
			refresh_limit: None,
			refresh_settle: None,
			refresh_presses: Vec::new(),
			sticky_headers: wire::RowIndicesBuf::default(),
			full_span_items: wire::RowIndicesBuf::default(),
			paged: false,
			animated: false,
			reorderable_items: wire::RowIndicesBuf::default(),
		}
	}
}

/// The rows of `items`, which are the `what` of a list.
///
/// # Panics
///
/// Panics if `items` are not in ascending order.
fn ascending_rows(items: impl IntoIterator<Item = usize>, what: &str) -> wire::RowIndicesBuf {
	let mut rows = wire::RowIndicesBuf::default();
	let mut last = None;
	for item in items {
		let row = u32::try_from(item).expect("a list has fewer than 2^32 rows");
		assert!(
			last < Some(row),
			"the {what} of a list are in ascending order"
		);
		rows.push(&row);
		last = Some(row);
	}
	rows
}
