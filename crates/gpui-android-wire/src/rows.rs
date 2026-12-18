use std::mem;

use crate::batch::NodeId;
use crate::records::{Records, RecordsBuf, records};

/// Rows of a list by their index, in ascending order.
pub type RowIndices<'text> = Records<'text, u32>;

/// [`RowIndices`] as an engine keeps them, which is as it sends them.
pub type RowIndicesBuf = RecordsBuf<u32>;

records!(u32);

/// The rows of a list that a host has been given a node for.
///
/// The engine and the host each keep one for every list, and a [`ListSplice`](crate::Op::ListSplice)
/// or a [`ListRows`](crate::Op::ListRows) op changes both in the same way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rows {
	/// The index of each row that has a node, and the node, in the order of the rows.
	given: Vec<(u32, NodeId)>,
}

impl Rows {
	/// The index of each row that has a node, and the node, first row first.
	pub fn iter(&self) -> impl ExactSizeIterator<Item = (u32, NodeId)> {
		self.given.iter().copied()
	}

	/// The node that shows the row at `index`, if the row has one.
	#[must_use]
	pub fn get(&self, index: u32) -> Option<NodeId> {
		let at = self.position(index).ok()?;
		Some(self.given[at].1)
	}

	/// Makes `node` the one that shows the row at `index`, and returns the node that did.
	pub fn set(&mut self, index: u32, node: NodeId) -> Option<NodeId> {
		match self.position(index) {
			Ok(at) => Some(mem::replace(&mut self.given[at].1, node)),
			Err(at) => {
				self.given.insert(at, (index, node));
				None
			}
		}
	}

	/// Leaves the row that `node` shows without a node, and returns the row's index, or `None`
	/// if `node` shows no row.
	pub fn remove(&mut self, node: NodeId) -> Option<u32> {
		let at = self.given.iter().position(|&(_, given)| given == node)?;
		Some(self.given.remove(at).0)
	}

	/// Replaces `removed` rows, from the row at `start` on, with `inserted` rows that have no
	/// node. Returns the nodes of the rows that were removed, first row first.
	///
	/// # Panics
	///
	/// Panics if `start + removed` or the index of a row after those passes `u32::MAX`. A list
	/// has at most that many rows, and the caller knows how many.
	pub fn splice(
		&mut self, start: u32, removed: u32, inserted: u32,
	) -> impl Iterator<Item = NodeId> {
		let end = start
			.checked_add(removed)
			.expect("the rows removed are rows of the list");
		let from = self.given.partition_point(|&(index, _)| index < start);
		let to = self.given.partition_point(|&(index, _)| index < end);
		for (index, _) in &mut self.given[to..] {
			let moved = (*index - removed).checked_add(inserted);
			*index = moved.expect("a list has at most `u32::MAX` rows");
		}
		self.given.drain(from..to).map(|(_, node)| node)
	}

	/// Moves the row at `from`, and its node if it has one, to `to`, and the rows between them one
	/// place toward `from`, as a [`ListMove`](crate::Op::ListMove) op does.
	pub fn move_row(&mut self, from: u32, to: u32) {
		for (index, _) in &mut self.given {
			*index = match *index {
				row if row == from => to,
				row if from < row && row <= to => row - 1,
				row if to <= row && row < from => row + 1,
				row => row,
			};
		}
		self.given.sort_unstable_by_key(|&(index, _)| index);
	}

	fn position(&self, index: u32) -> Result<usize, usize> {
		self.given.binary_search_by_key(&index, |&(row, _)| row)
	}
}
