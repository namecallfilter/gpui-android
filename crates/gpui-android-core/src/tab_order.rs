// The order of the tab stops, and how the next one and the one before are found, are adapted from
// gpui 0.3.0, `src/tab_stop.rs`. The order is built for this engine.

use crate::{FocusHandle, WeakFocusHandle};

/// What an element or the handle it tracks says of its place in the tab order.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct TabPlace {
	index: Option<i32>,
	/// Whether it is a tab stop. A host's keys also move focus to an element that does not say.
	pub(crate) stop: Option<bool>,
	/// Whether the elements in it come together, at its place.
	pub(crate) group: bool,
}

/// The elements that tracked a focus handle when the window was last rendered, in the order that
/// [`Window::focus_next`](crate::Window::focus_next) moves focus in.
#[derive(Debug, Default)]
pub(crate) struct TabOrder(Vec<TabNode>);

#[derive(Debug)]
pub(crate) struct TabNode {
	pub(crate) path: TabPath,
	pub(crate) handle: WeakFocusHandle,
	pub(crate) is_stop: bool,
}

/// Where an element comes in the tab order.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TabPath {
	/// Where the overlay it is in is stacked, if it is in one.
	pub(crate) overlay: Option<Stacking>,
	/// The place of each group and list it is in, from the outermost in, and then its own.
	pub(crate) steps: Vec<TabStep>,
}

/// Where an overlay is stacked among the window's overlays: above those with a lower z-index, and
/// of those with the same, above those mounted before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Stacking {
	pub(crate) z_index: i32,
	/// Where the overlay comes in the order the window's overlays were mounted in.
	pub(crate) order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TabStep {
	pub(crate) index: i32,
	pub(crate) among_equals: AmongEquals,
}

/// Where what has an index comes among what has the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum AmongEquals {
	/// An element or a list, in the order that they are painted: after this many elements.
	Painted(usize),
	/// What is in a group, which as in GPUI comes after what is in none.
	Group,
}

impl TabPlace {
	pub(crate) fn index(self) -> i32 {
		self.index.unwrap_or(0)
	}

	/// Sets the index to `index`, or to the nearest one that the wire can carry.
	pub(crate) fn set_index(&mut self, index: isize) {
		let nearest = if index < 0 { i32::MIN } else { i32::MAX };
		self.index = Some(i32::try_from(index).unwrap_or(nearest));
	}

	/// This place, with what `other` says of each thing that this one does not.
	pub(crate) fn or(self, other: Self) -> Self {
		Self {
			index: self.index.or(other.index),
			stop: self.stop.or(other.stop),
			group: self.group || other.group,
		}
	}
}

impl TabOrder {
	/// The order of `nodes`, which are in the order that they are painted.
	pub(crate) fn new(mut nodes: Vec<TabNode>) -> Self {
		nodes.sort_by(|a, b| a.path.cmp(&b.path));
		Self(nodes)
	}

	/// The tab stop after `focused`, or after the last one the first. It is the first if nothing
	/// in the order is focused.
	pub(crate) fn next(&self, focused: Option<&WeakFocusHandle>) -> Option<FocusHandle> {
		let after = self.position(focused).map_or(0, |at| at + 1);
		let (before, after) = self.0.split_at(after);
		after.iter().chain(before).find_map(TabNode::stop)
	}

	/// The tab stop before `focused`, or before the first one the last. It is the last if nothing
	/// in the order is focused.
	pub(crate) fn prev(&self, focused: Option<&WeakFocusHandle>) -> Option<FocusHandle> {
		let (before, after) = self.0.split_at(self.position(focused).unwrap_or(0));
		after.iter().chain(before).rev().find_map(TabNode::stop)
	}

	fn position(&self, handle: Option<&WeakFocusHandle>) -> Option<usize> {
		self.0.iter().rposition(|node| Some(&node.handle) == handle)
	}
}

impl TabNode {
	/// The node's handle, if it is a tab stop and the app has yet to drop it.
	fn stop(&self) -> Option<FocusHandle> {
		self.is_stop.then(|| self.handle.upgrade())?
	}
}
