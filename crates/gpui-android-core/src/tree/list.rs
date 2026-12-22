use std::mem;
use std::ops::Range;

use gpui_android_wire::{Axis, BatchWriter, ListAlignment, NodeId, RevealAt, RowIndices, Rows};

use crate::android::NamedValues;
use crate::element::{RenderRows, RowChange, RowCount, Splice, index, row_count};
use crate::elements::{ScrollRequest, ScrollTop, Shown, Sight};
use crate::node_props::ListProps;
use crate::tree::inherited_text::InheritedText;
use crate::{
	Bounds, ElementId, ListScrollEvent, ListState, Pixels, SharedString, Size,
	UniformListScrollHandle,
};

/// Where a host has a list, as of `version`: at its start if `at_start`, and otherwise scrolled
/// until the top of the first of the rows `in_sight` is `offset` above its own, whether the end
/// of its last row is at its end, `None` while its rows fit in it, whether it follows its end,
/// and where in the window it and each of the rows `in_sight` are, `None` for a row it has yet to
/// lay out.
#[derive(Debug)]
pub(crate) struct ListScrolled {
	pub(crate) version: u32,
	pub(crate) in_sight: Range<u32>,
	pub(crate) offset: Pixels,
	pub(crate) at_start: bool,
	pub(crate) at_end: Option<bool>,
	pub(crate) following: bool,
	pub(crate) viewport: Bounds<Pixels>,
	pub(crate) row_bounds: Vec<Option<Bounds<Pixels>>>,
}

/// Owned counterpart of [`super::Around`] stored on a list for delta row rendering.
#[derive(Debug, Default)]
pub(super) struct OwnedAround {
	pub(super) event_target: Option<NodeId>,
	pub(super) pressed_with: OwnedNearest,
	pub(super) focused_with: OwnedNearest,
	pub(super) long_pressed_with: Option<SharedString>,
}

/// Owned counterpart of [`super::Nearest`].
#[derive(Debug, Default)]
pub(super) enum OwnedNearest {
	#[default]
	Nothing,
	Target {
		group: Option<SharedString>,
	},
}

/// Rendering context captured when a list is reconciled so later delta row renders inherit the
/// exact text style, event/press/focus surroundings, owner view, and element id path.
#[derive(Debug)]
pub(super) struct RowContext {
	pub(super) text: InheritedText,
	pub(super) around: OwnedAround,
	/// Node whose `views[0]` is the innermost view that rendered this list.
	pub(super) owner_node: NodeId,
	/// Element ids from `owner_node`'s view down to and including the list.
	pub(super) element_ids: Vec<ElementId>,
}

/// What the tree keeps of a node that is a list.
#[derive(Debug, Default)]
pub(super) struct List {
	/// Counts the batches that spliced the list and the times it was asked to scroll. A host
	/// that tells of the list says which of them its list is as of.
	version: u32,
	/// The changes of the rows of the last batch that had any, in the order the host runs them,
	/// and the version that the list had before them. A host whose list is as of that version has
	/// yet to apply that batch, and tells of the list as it was before those changes.
	spliced: Vec<RowChange>,
	unspliced: u32,
	/// The version that the list's last ask to scroll gave it, until a host says where the list
	/// is. A host says nothing of where a list is until it has scrolled it as asked or the list is
	/// scrolled otherwise, so one whose list is as of a version before the ask says where the list
	/// was before it was asked.
	asked: Option<u32>,
	/// How many rows the list has.
	count: u32,
	/// The rows that the host wants: those it last asked for, as each splice since
	/// [left](wanted_after) them, or those it was last given [ahead](Self::give_ahead) of its
	/// asking.
	pub(super) wanted: Range<u32>,
	/// The version that the host had the list as of before the last batch, if that batch gave it
	/// rows ahead of its asking. A host that tells of the list as of that version has yet to apply
	/// the batch, and wants those rows once it does, whatever it asked for before.
	given_ahead: Option<u32>,
	/// The nodes of the rows that the host has one for, which are inside the list's node as
	/// children are inside theirs.
	pub(super) rows: Rows,
	/// Where the host last said the list is scrolled to, or was asked to scroll it to since, as
	/// each splice since [left](ScrollTop::after) it, which is where a host that attaches later
	/// is told to scroll it. `None` for a list at its start.
	scroll_top: Option<ScrollTop>,
	/// The state that the list shows, if it shows one.
	shown: Option<Shown>,
	/// The handle that the list tracks, if it is a uniform list that tracks one.
	handle: Option<UniformListScrollHandle>,
	/// What the handle asked for when the list was rendered, until the host is sent it. The list
	/// takes it from the handle then, so that another list that tracks the handle is not given
	/// rows ahead for it.
	handle_request: Option<ScrollRequest>,
	/// Whether the app handled a pull of the list to refresh it that the host has not been answered.
	pub(super) refreshed: bool,
	/// Row renderer retained from the last full render for delta row rendering.
	pub(super) render: Option<RenderRows>,
	/// Inherited context retained from the last full render for delta row rendering.
	pub(super) row_context: Option<RowContext>,
	/// Whether `wanted` (or its sticky header) has rows not yet in `rows`.
	pub(super) range_dirty: bool,
	/// Whether a released row may have cleared `focus_shown_inside` on this list.
	pub(super) focus_dirty: bool,
}

impl List {
	/// Records that the host wants the rows `wanted` of the list, which it has as of `version`.
	/// Returns whether they are other rows than it wanted.
	///
	/// Of a list that the last batch splices, a host that has yet to apply that batch wants the
	/// rows that those splices [leave](wanted_after) of the ones it asks for.
	///
	/// # Panics
	///
	/// Panics if the list has fewer rows than the host asks for, which is a bug in the host.
	pub(super) fn want(&mut self, version: u32, wanted: Range<u32>) -> bool {
		if self.given_ahead == Some(version) {
			return false;
		}
		let spliced = self.unapplied(version).iter();
		let wanted = spliced.fold(wanted, |wanted, &change| wanted_after(&wanted, change));
		assert!(
			wanted.end <= self.count,
			"the host asked for rows {wanted:?} of a list that has {} rows",
			self.count
		);
		let changed = self.wanted != wanted;
		self.wanted = wanted;
		changed
	}

	pub(super) fn wants_row(&self, headers: RowIndices<'_>, row: u32) -> bool {
		self.wanted.contains(&row) || header_before(headers, self.wanted.clone()) == Some(row)
	}

	pub(super) fn has_missing_rows(&self, headers: RowIndices<'_>) -> bool {
		let header = header_before(headers, self.wanted.clone());
		header
			.into_iter()
			.chain(self.wanted.clone())
			.any(|row| self.rows.get(row).is_none())
	}

	/// Strictly ascending indices of rows in `wanted` (and its sticky header) absent from `rows`.
	pub(super) fn missing_rows(&self, headers: RowIndices<'_>) -> Vec<u32> {
		let header = header_before(headers, self.wanted.clone());
		header
			.into_iter()
			.chain(self.wanted.clone())
			.filter(|&row| self.rows.get(row).is_none())
			.collect()
	}

	pub(super) fn refresh_context(&mut self, owner_node: NodeId, event_target: Option<NodeId>) {
		if let Some(context) = &mut self.row_context {
			context.owner_node = owner_node;
			context.around.event_target = event_target;
		}
	}

	pub(super) fn refresh_event_target(&mut self, event_target: Option<NodeId>) {
		if let Some(context) = &mut self.row_context {
			context.around.event_target = event_target;
		}
	}

	/// Records where the host has the list, in the state that it shows or the handle that it
	/// tracks. Returns the state that the list shows, if it shows one, and what the state's scroll
	/// handler is told.
	///
	/// Of a list that the last batch splices, a host that has yet to apply that batch is taken
	/// to be where those splices [leave](ScrollTop::after) it, with as many rows in sight, whose
	/// bounds are not known by their numbers in the state. Where
	/// a host had the list before it ran the last ask to scroll it is not recorded: the host says
	/// where the list is once it has scrolled it as asked, or once the list is scrolled otherwise.
	///
	/// # Panics
	///
	/// Panics if the list has fewer rows than the host has in sight, which is a bug in the host.
	pub(super) fn scrolled(
		&mut self, scrolled: ListScrolled,
	) -> Option<(&ListState, ListScrollEvent)> {
		let ListScrolled {
			version,
			in_sight,
			offset,
			at_start,
			at_end,
			following,
			viewport,
			row_bounds,
		} = scrolled;
		// A host has the list as of its last version or the one it had before its last batch, so a
		// version from the ask on is one from the ask up to the last.
		if let Some(ask) = self.asked
			&& version.wrapping_sub(ask) > self.version.wrapping_sub(ask)
		{
			return None;
		}
		self.asked = None;
		let first = ScrollTop {
			row: in_sight.start,
			offset,
		};
		let spliced = self.unapplied(version);
		let row_bounds = spliced.is_empty().then_some(row_bounds);
		let first = spliced
			.iter()
			.fold(first, |first, &change| first.after(change));
		assert!(
			first.row <= self.count,
			"the host has the row {} in sight of a list that has {} rows",
			first.row,
			self.count
		);
		self.scroll_top = (!at_start).then_some(first);
		if let Some(handle) = &self.handle {
			handle.scrolled(at_end);
		}
		let shown = self.shown.as_ref()?;
		let event = shown.scrolled(Sight {
			first,
			rows: in_sight.len(),
			row_bounds,
			at_start,
			at_end,
			following,
			viewport,
		})?;
		Some((shown.state(), event))
	}

	/// Moves the item `from` to `to` in the state that the list shows, as the user dragged it on a
	/// host whose list was as of `version`, unless the host has yet to be told of other changes:
	/// the list has a later version, or a change of the state's rows that it has yet to make. The
	/// host undoes the drag when it is told of them. Returns whether it moved the item.
	///
	/// # Panics
	///
	/// Panics if the list shows no state, as a list that the user can reorder does, or has no
	/// item `from` or `to`: those are bugs in the host.
	pub(super) fn reorder(&self, version: u32, from: u32, to: u32) -> bool {
		use crate::android::ListStateExt;

		let shown = self.shown.as_ref();
		let shown = shown.expect("a list that the user can reorder shows a state");
		if version != self.version || shown.has_row_changes() {
			return false;
		}
		shown.state().move_item(index(from), index(to));
		true
	}

	/// The changes of the rows that a host whose list is as of `version` has yet to run.
	fn unapplied(&self, version: u32) -> &[RowChange] {
		if version == self.unspliced {
			&self.spliced
		} else {
			&[]
		}
	}

	/// Whether the state that the list shows was spliced since the list was, has a value to move
	/// that `named`, the list's link, does not name, or follows its end where `follows_end`, as
	/// the list was rendered, says it does not, or the other way around.
	pub(super) fn has_changes(&self, named: Option<&NamedValues>, follows_end: bool) -> bool {
		let changed = |shown: &Shown| {
			let state = shown.state();
			shown.has_row_changes()
				|| state.has_unnamed_values(named)
				|| state.follows_end() != follows_end
		};
		self.shown.as_ref().is_some_and(changed)
	}

	/// Gives the list `id` the rows that `rows` says it has: writes the op of each splice that
	/// brings it there, and adds the nodes of the rows that go to `removed`. Then gives the host
	/// rows [ahead](Self::give_ahead) of its asking if it is to show rows it wants none of, with
	/// `in_sight` rows in sight if it wanted none before.
	pub(super) fn splice(
		&mut self, id: NodeId, rows: RowCount, in_sight: u32, removed: &mut Vec<NodeId>,
		writer: &mut BatchWriter,
	) {
		let wanted = self.wanted.len();
		let version = self.version;
		let spliced = self.make_splices(id, rows, removed, writer);
		let request = self.scroll_request();
		// A host that wanted no rows asks for those in sight and as many again past them.
		let many = match wanted {
			0 => in_sight.saturating_mul(2),
			_ => u32::try_from(wanted).expect("a list has fewer than 2^32 rows"),
		};
		let moves =
			request.is_some_and(ScrollRequest::moves) || (spliced && self.wanted.is_empty());
		let given = moves && self.give_ahead(id, request, many, writer);
		self.given_ahead = given.then_some(version);
	}

	/// Writes the op of each splice or move that brings the list `id` to the rows that `rows` says
	/// it has, and adds the nodes of the rows that go to `removed`. Returns whether there were
	/// any.
	fn make_splices(
		&mut self, id: NodeId, rows: RowCount, removed: &mut Vec<NodeId>, writer: &mut BatchWriter,
	) -> bool {
		let changes_rows = |change: &RowChange| match *change {
			RowChange::Splice(splice) => splice.removed != 0 || splice.inserted != 0,
			RowChange::Move { from, to } => from != to,
		};
		let mut changes = match rows {
			RowCount::Fixed { count, handle } => {
				let count = row_count(count);
				let asked = handle
					.as_ref()
					.and_then(|handle| handle.take_request(count));
				self.handle_request = asked.or(self.handle_request);
				self.handle = handle;
				let kept = count.min(self.count);
				let last_rows = RowChange::Splice(Splice {
					start: kept,
					removed: self.count - kept,
					inserted: count - kept,
				});
				Vec::from_iter(changes_rows(&last_rows).then_some(last_rows))
			}
			RowCount::Tracked(state) => {
				if let Some(shown) = &self.shown {
					shown.take_row_changes()
				} else {
					let all_rows = Splice {
						start: 0,
						removed: self.count,
						inserted: state.row_count(),
					};
					self.shown = Some(state.shown());
					vec![RowChange::Splice(all_rows)]
				}
			}
		};
		changes.retain(changes_rows);
		if changes.is_empty() {
			return false;
		}
		self.unspliced = self.version;
		self.version = self.version.wrapping_add(1);
		for &change in &changes {
			self.wanted = wanted_after(&self.wanted, change);
			self.scroll_top = self.scroll_top.map(|top| top.after(change));
			match change {
				RowChange::Splice(Splice {
					start,
					removed: gone,
					inserted,
				}) => {
					self.count = self.count - gone + inserted;
					removed.extend(self.rows.splice(start, gone, inserted));
					writer.list_splice(id, self.version, start, gone, inserted);
				}
				RowChange::Move { from, to } => {
					self.rows.move_row(from, to);
					writer.list_move(id, self.version, from, to);
				}
			}
		}
		self.spliced = changes;
		true
	}

	/// Makes `rows` rows where the host lays the list `id` out next the ones that it wants, and
	/// writes the op that tells it so, unless it wants those already: where `request` asks the
	/// list to scroll to, or where the list is taken to be if it is not asked. Returns whether
	/// that changed the rows it wants.
	///
	/// Those are the rows at the end of the list if it follows its end, or if it is at its start
	/// and aligned to its bottom, and otherwise the rows from the first in sight on, and at the end
	/// if they would pass it. Of a row that the list is asked to reveal and that the host does not
	/// want, they are those that reach as far before it as the host will put it from the start of
	/// the list. The host has yet to lay the
	/// list out there, so how many it shows is a guess. A host that shows others asks for them as
	/// it would have without these.
	fn give_ahead(
		&mut self, id: NodeId, request: Option<ScrollRequest>, rows: u32, writer: &mut BatchWriter,
	) -> bool {
		let state = self.shown.as_ref().map(Shown::state);
		let following = state.is_some_and(ListState::is_following_tail);
		let from_end =
			following || state.is_some_and(|state| state.alignment() == ListAlignment::Bottom);
		let start = || if from_end { self.count } else { 0 };
		let first = match request {
			Some(ScrollRequest::Start) => start(),
			Some(ScrollRequest::To { top, .. }) => top.row,
			Some(ScrollRequest::Reveal { row, .. }) if self.wanted.contains(&row) => return false,
			Some(ScrollRequest::Reveal { row, at, .. }) => {
				let before_end = (row + 1).saturating_sub(rows);
				match at {
					RevealAt::Start => row,
					RevealAt::Center => row.saturating_sub(rows / 2),
					RevealAt::Nearest if row < self.wanted.start => row,
					RevealAt::End | RevealAt::Nearest => before_end,
				}
			}
			None if following => self.count,
			Some(ScrollRequest::Hold) | None => self.scroll_top.map_or_else(start, |top| top.row),
		};
		let first = first.min(self.count.saturating_sub(rows));
		let ahead = first..first.saturating_add(rows).min(self.count);
		if ahead.is_empty() || ahead == self.wanted {
			return false;
		}
		writer.list_wanted(id, ahead.start, ahead.end);
		self.wanted = ahead;
		true
	}

	/// Where the list was asked to scroll to and the host has not been sent: by the state that
	/// it shows or the handle that it tracks.
	fn scroll_request(&self) -> Option<ScrollRequest> {
		let shown = self.shown.as_ref().and_then(Shown::scroll_request);
		let handle = || self.handle.as_ref()?.request(self.count);
		shown.or(self.handle_request).or_else(handle)
	}

	/// Whether the list was asked to scroll to somewhere, or by a distance, that the host has not
	/// been sent.
	pub(super) fn has_scroll_request(&self) -> bool {
		let scrolls_by = self.shown.as_ref().is_some_and(Shown::has_scroll_distance);
		scrolls_by || self.scroll_request().is_some()
	}

	/// Writes the op that scrolls the list `id` to where it was asked to scroll to, if it was, and
	/// then the one that scrolls it by the distance that it was asked to scroll from there.
	pub(super) fn take_scroll_request(&mut self, id: NodeId, writer: &mut BatchWriter) {
		let shown = self.shown.as_ref().and_then(Shown::take_scroll_request);
		let handle = || self.handle.as_ref()?.take_request(self.count);
		let request = shown.or_else(|| self.handle_request.take()).or_else(handle);
		match request {
			Some(ScrollRequest::Start) => {
				self.scroll_top = None;
				self.ask_to_scroll(id, writer);
			}
			Some(ScrollRequest::To {
				top,
				animated: false,
			}) => {
				self.scroll_top = Some(top);
				self.ask_to_scroll(id, writer);
			}
			Some(ScrollRequest::To {
				top,
				animated: true,
			}) => {
				self.scroll_top = Some(top);
				let version = self.ask();
				writer.list_animate_scroll_to(id, version, top.row, top.offset.into());
			}
			Some(ScrollRequest::Reveal { row, at, animated }) => {
				let version = self.ask();
				if animated {
					writer.list_animate_reveal(id, version, row, at);
				} else {
					writer.list_reveal(id, version, row, at);
				}
			}
			Some(ScrollRequest::Hold) => {
				let version = self.ask();
				writer.list_pause_following(id, version);
			}
			None => {}
		}
		let distance = self.shown.as_ref().and_then(Shown::take_scroll_distance);
		if let Some((distance, top)) = distance {
			self.scroll_top = top;
			writer.list_scroll_by(id, distance.into());
		}
	}

	fn ask_to_scroll(&mut self, id: NodeId, writer: &mut BatchWriter) {
		let version = self.ask();
		match self.scroll_top {
			Some(top) => writer.list_scroll_to(id, version, top.row, top.offset.into()),
			None => writer.list_scroll_to_start(id, version),
		}
	}

	fn ask(&mut self) -> u32 {
		self.version = self.version.wrapping_add(1);
		self.asked = Some(self.version);
		self.version
	}

	/// Writes the ops that give a host which has none of the list its rows, under the list's new
	/// id, scroll it to where the last host had it, or to its end if it follows that, and have it
	/// want the rows that the last host wanted and their section's `header`. Returns the nodes of
	/// those rows, which the caller gives the new host under new ids. The nodes of the other rows
	/// go.
	pub(super) fn snapshot(
		&mut self, id: NodeId, header: Option<u32>, writer: &mut BatchWriter,
	) -> Rows {
		self.given_ahead = None;
		if self.count > 0 || self.version != 0 {
			writer.list_splice(id, self.version, 0, 0, self.count);
		}
		if !self.wanted.is_empty() {
			writer.list_wanted(id, self.wanted.start, self.wanted.end);
		}
		let shown = self.shown.as_ref();
		if shown.is_some_and(|shown| shown.state().is_following_tail()) {
			self.scroll_top = Some(ScrollTop {
				row: self.count,
				offset: Pixels::ZERO,
			});
		}
		if self.scroll_top.is_some() {
			self.ask_to_scroll(id, writer);
		}
		let mut wanted = Rows::default();
		for (row, node) in mem::take(&mut self.rows).iter() {
			if self.wanted.contains(&row) || header == Some(row) {
				wanted.set(row, node);
			}
		}
		wanted
	}
}

/// How many rows a list with `props` has in sight before any row is laid out if it fills a
/// `window` that big: in each of its lanes, as many rows of the length it estimates as fill the
/// window along it. A pager has one, as each of its rows fills it.
pub(super) fn rows_in_sight(window: Size<Pixels>, props: ListProps) -> u32 {
	if props.paged {
		return 1;
	}
	let length = match props.axis {
		Axis::Horizontal => window.width,
		Axis::Vertical => window.height,
	};
	#[expect(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "a cast saturates, and a window holds far fewer rows than `u32::MAX`"
	)]
	let lines = (f32::from(length) / props.row_height_estimate).ceil() as u32;
	lines.saturating_mul(u32::from(props.lanes))
}

/// The header of the section that the first of the rows `wanted` is in, if it comes before them:
/// the last of `headers` up to that row. A host that wants those rows wants it too, to keep it at
/// the start of the list while they are in sight.
///
/// `ListView.wants` in the Android host makes the same of the rows it wants.
pub(super) fn header_before(headers: RowIndices<'_>, wanted: Range<u32>) -> Option<u32> {
	if wanted.is_empty() {
		return None;
	}
	let header = headers
		.iter()
		.take_while(|&header| header <= wanted.start)
		.last();
	header.filter(|&header| header < wanted.start)
}

/// The rows that a host which wanted the rows `wanted` wants once it has run `change`. Of a
/// splice, those are the rows that come before it and, if the splice starts among them or right
/// after them, as many of the rows it inserts as there were wanted rows. A list that shows the
/// rows around a splice then has the nodes of the new ones in the batch that splices it, and shows
/// no blank for them. A move leaves the same rows wanted by number, and a row that it brings among
/// them gets its node in the batch that moves it.
///
/// `ListView.splice` and `ListView.move` in the Android host make the same of the rows it wants.
fn wanted_after(wanted: &Range<u32>, change: RowChange) -> Range<u32> {
	let RowChange::Splice(Splice {
		start, inserted, ..
	}) = change
	else {
		return wanted.clone();
	};
	let new = if (wanted.start..=wanted.end).contains(&start) {
		inserted.min(wanted.end - wanted.start)
	} else {
		0
	};
	let end = wanted.end.min(start) + new;
	wanted.start.min(end)..end
}
