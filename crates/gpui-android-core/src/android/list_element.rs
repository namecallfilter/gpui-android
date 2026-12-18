use gpui_android_wire as wire;

use crate::element::seal::Sealed;
use crate::{App, Pixels, Window};

/// What this engine adds to [`list`](crate::list) and [`uniform_list`](crate::uniform_list): which
/// way the list lays its items out, in how many lanes, how long a blank is that the list shows for
/// an item whose views have yet to come, whether the user can pull it to refresh it, which items
/// head its sections, whether it is a pager, whether it animates its items, and whether the user
/// can drag them to reorder it.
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
	/// lanes out only from the start.
	#[must_use]
	fn lanes(self, lanes: u16) -> Self;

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

	/// Let the user drag the list's items to reorder them. An item that is pressed and held lifts
	/// and follows the finger, the items it passes make way, and it stays where it is let go of.
	/// The host runs the drag on Android's UI thread, whether or not the app's thread is busy.
	/// When the user lets go of an item away from where it was, the list's
	/// [`ListState`](crate::ListState) [moves](ListStateExt::move_item) it there, and `listener` is
	/// called to move what the app shows in the items to match. A drag that the app changes the
	/// list's items or asks it to scroll before it hears of is undone. A
	/// [sticky header](Self::sticky_headers) is not dragged, and an item is dragged only within
	/// its section.
	///
	/// # Panics
	///
	/// When the list is rendered, panics if it is a [`uniform_list`](crate::uniform_list), which
	/// has no state to move the item in.
	#[must_use]
	fn on_reorder(self, listener: impl Fn(&ReorderEvent, &mut Window, &mut App) + 'static) -> Self;
}

/// What this engine adds to [`ListState`](crate::ListState): moving an item.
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

/// How a list lays its items out, whether it shows that it refreshes, which items head its
/// sections, whether it is a pager and whether it animates its items, as its [`ListElement`]
/// methods set it.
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
	pub(crate) staggered: bool,
	pub(crate) refreshing: bool,
	pub(crate) sticky_headers: wire::RowIndicesBuf,
	pub(crate) paged: bool,
	pub(crate) animated: bool,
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

	/// See [`ListElement::sticky_headers`].
	pub(crate) fn stick(&mut self, items: impl IntoIterator<Item = usize>) {
		let mut headers = wire::RowIndicesBuf::default();
		let mut last = None;
		for item in items {
			let row = u32::try_from(item).expect("a list has fewer than 2^32 rows");
			assert!(
				last < Some(row),
				"the sticky headers of a list are in ascending order"
			);
			headers.push(&row);
			last = Some(row);
		}
		self.sticky_headers = headers;
	}
}

impl Default for ListLayout {
	fn default() -> Self {
		Self {
			row_height_estimate: None,
			axis: wire::Axis::Vertical,
			lanes: 1,
			staggered: false,
			refreshing: false,
			sticky_headers: wire::RowIndicesBuf::default(),
			paged: false,
			animated: false,
		}
	}
}
