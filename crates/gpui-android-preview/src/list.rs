use std::ops::Range;

use gpui_android_wire::{Axis, NodeId, Op, Prop, Rows};

/// What the preview has of a list: its rows, the nodes it was given for them, and how many of
/// them it shows.
#[derive(Default)]
pub(crate) struct List {
	/// The version that the last op that gives one gave the list, or 0 if none has.
	pub(crate) version: u32,
	count: u32,
	rows: Rows,
	pub(crate) horizontal: bool,
	/// How many rows, from the first on, the last layout laid out.
	shown: u32,
	/// Whether the last layout left room in the list for rows that it has and has no node for.
	short: bool,
	/// The version that the preview last asked for rows at, and the end of those rows.
	asked: Option<(u32, u32)>,
}

impl List {
	/// Runs `op`, which is on this list.
	pub(crate) fn apply(&mut self, op: Op<'_>) {
		match op {
			Op::ListSplice {
				version,
				start,
				removed,
				inserted,
				..
			} => {
				self.version = version;
				self.count = self.count - removed + inserted;
				self.rows.splice(start, removed, inserted).for_each(drop);
			}
			Op::ListRows { start, rows, .. } => {
				for (row, index) in rows.zip(start..) {
					self.rows.remove(row);
					self.rows.set(index, row);
				}
			}
			Op::ListMove {
				version, from, to, ..
			} => {
				self.version = version;
				self.rows.move_row(from, to);
			}
			Op::ListScrollTo { version, .. }
			| Op::ListAnimateScrollTo { version, .. }
			| Op::ListScrollToStart { version, .. }
			| Op::ListPauseFollowing { version, .. }
			| Op::ListReveal { version, .. }
			| Op::ListAnimateReveal { version, .. } => self.version = version,
			_ => {}
		}
	}

	pub(crate) fn set(&mut self, prop: Prop<'_>) {
		if let Prop::ListAxis(axis) = prop {
			self.horizontal = axis == Axis::Horizontal;
		}
	}

	/// The node of each row from the first on that has one, as long as they follow each other.
	pub(crate) fn given(&self) -> impl Iterator<Item = NodeId> {
		self.rows
			.iter()
			.zip(0..)
			.take_while(|&((index, _), next)| index == next)
			.map(|((_, row), _)| row)
	}

	/// The nodes of the rows that the last layout laid out, first row first.
	pub(crate) fn shown(&self) -> impl Iterator<Item = NodeId> {
		self.given().zip(0..self.shown).map(|(row, _)| row)
	}

	/// Records that a layout laid out the first `shown` rows, and whether they `filled` the list.
	pub(crate) fn laid_out(&mut self, shown: u32, filled: bool) {
		self.shown = shown;
		self.short = !filled && shown < self.count;
	}

	/// Records that a layout did not lay the list out.
	pub(crate) fn hide(&mut self) {
		self.laid_out(0, true);
	}

	/// The rows, from the first on, that the preview asks for next if it shows too few to fill the
	/// list: twice as many as it shows, so that a list fills in a few asks however tall its rows
	/// are. `None` if it shows enough, or has asked for them at this version.
	pub(crate) fn wanted(&mut self) -> Option<Range<u32>> {
		if !self.short {
			return None;
		}
		let end = self.shown.saturating_mul(2).clamp(1, self.count);
		if self.asked == Some((self.version, end)) {
			return None;
		}
		self.asked = Some((self.version, end));
		Some(0..end)
	}
}
