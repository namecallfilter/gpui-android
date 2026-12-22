//! A border takes room in a node as its padding does, unless it is an overlay, and so does a scroll
//! bar.

use gpui_android_layout::LayoutTree;
use gpui_android_wire::{DefiniteLength, Length, NodeId, NodeKind, Overflow, Prop};

use crate::support::{SCREEN, apply, children, content_sizes, frames, no_text, set};

/// The props of a node with a border 1, 2, 3 and 4 dp wide along its top, right, bottom and left
/// edges, and padding of 10 dp inside it.
fn bordered() -> [Prop<'static>; 8] {
	[
		Prop::BorderTopWidth(1.),
		Prop::BorderRightWidth(2.),
		Prop::BorderBottomWidth(3.),
		Prop::BorderLeftWidth(4.),
		Prop::PaddingTop(DefiniteLength::Dp(10.)),
		Prop::PaddingRight(DefiniteLength::Dp(10.)),
		Prop::PaddingBottom(DefiniteLength::Dp(10.)),
		Prop::PaddingLeft(DefiniteLength::Dp(10.)),
	]
}

#[test]
fn a_border_is_inside_a_node_and_outside_its_padding() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Width(Length::Dp(100.))]);
		set(writer, 0, bordered());
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(50.))]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 200., 148.], [28., 22., 148., 100.]],
		"the child is inside the border and the padding, and the node is as tall as the child and \
		 both, in pixels of the density"
	);
}

#[test]
fn a_scroll_bar_takes_room_inside_the_border_at_the_end_of_the_axis_across_the_one_that_scrolls() {
	let children_in = |x, y| {
		let mut tree = LayoutTree::new(2.);
		apply(&mut tree, |writer| {
			writer.create(NodeId(0), NodeKind::ScrollY);
			set(writer, 0, [
				Prop::Width(Length::Dp(100.)),
				Prop::Height(Length::Dp(60.)),
				Prop::OverflowX(x),
				Prop::OverflowY(y),
				Prop::ScrollbarWidth(8.),
			]);
			set(writer, 0, bordered());
			writer.create(NodeId(1), NodeKind::Container);
			set(writer, 1, [Prop::Height(Length::Fraction(1.))]);
			children(writer, 0, [1]);
			writer.set_root(NodeId(0));
		});
		tree.compute(SCREEN, no_text);
		frames(&tree)[1]
	};
	let (hidden, scroll) = (Overflow::Hidden, Overflow::Scroll);
	assert_eq!(children_in(hidden, hidden), [28., 22., 148., 72.]);
	assert_eq!(children_in(hidden, scroll), [28., 22., 132., 72.]);
	assert_eq!(children_in(scroll, scroll), [28., 22., 132., 56.]);
}

#[test]
fn what_a_node_scrolls_ends_with_its_padding_and_its_border() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::ScrollY);
		set(writer, 0, [Prop::Height(Length::Dp(100.))]);
		set(writer, 0, bordered());
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(500.))]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1], [28., 22., 348., 1000.]);
	assert_eq!(
		content_sizes(&tree),
		[(NodeId(0), [400., 1048.])],
		"the padding and the border after the child are scrolled into view as the child is"
	);
}

/// A tree of a node 100 dp wide with a [bordered] overlay, the overlay's prop set before the
/// border's widths or after them, around a child 50 dp tall.
fn overlaid(overlay_first: bool) -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Width(Length::Dp(100.))]);
		if overlay_first {
			set(writer, 0, [Prop::BorderOverlay(true)]);
			set(writer, 0, bordered());
		} else {
			set(writer, 0, bordered());
			set(writer, 0, [Prop::BorderOverlay(true)]);
		}
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(50.))]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree
}

#[test]
fn an_overlaid_border_takes_no_room_whether_it_is_set_before_or_after_its_widths() {
	for overlay_first in [true, false] {
		let mut tree = overlaid(overlay_first);
		tree.compute(SCREEN, no_text);
		assert_eq!(
			frames(&tree),
			[[0., 0., 200., 140.], [20., 20., 160., 100.]],
			"the child is inside the padding alone, and the node is as tall as the child and the \n			 padding, with the overlay set first: {overlay_first}"
		);
	}
}

#[test]
fn a_border_that_stops_being_an_overlay_takes_the_room_of_its_widths_then() {
	let mut tree = overlaid(true);
	tree.compute(SCREEN, no_text);
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::BorderLeftWidth(8.)]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 200., 140.], [20., 20., 160., 100.]],
		"a width set while the border is an overlay takes no room"
	);

	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::BorderOverlay(false)]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 200., 148.], [36., 22., 140., 100.]],
		"the border takes the room of its widths as they are now"
	);
}

#[test]
fn what_a_node_scrolls_ends_with_its_padding_inside_an_overlaid_border() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::ScrollY);
		set(writer, 0, [
			Prop::Height(Length::Dp(100.)),
			Prop::BorderOverlay(true),
		]);
		set(writer, 0, bordered());
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(500.))]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1], [20., 20., 360., 1000.]);
	assert_eq!(content_sizes(&tree), [(NodeId(0), [400., 1040.])]);
}
