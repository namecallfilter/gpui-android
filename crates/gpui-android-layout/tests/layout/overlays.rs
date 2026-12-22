//! An overlay is a child of the node it is declared in that the node's layout does not hold: it is
//! laid out on its own, in the space the root is laid out in.

use gpui_android_layout::{ApplyError, Insets, LayoutTree};
use gpui_android_wire::{
	AlignContent, Display, FlexDirection, Length, NodeId, NodeKind, Prop, Sides,
};

use crate::support::{SCREEN, apply, children, content_sizes, frames, no_text, set, try_apply};

/// A root 100 pixels wide with a child 10 pixels tall and, after it, the overlay 2, which holds
/// the container 3, 40 by 20 pixels.
pub(crate) fn declared() -> LayoutTree {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Width(Length::Dp(100.))]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(10.))]);
		writer.create(NodeId(2), NodeKind::Overlay);
		writer.create(NodeId(3), NodeKind::Container);
		set(writer, 3, [
			Prop::Width(Length::Dp(40.)),
			Prop::Height(Length::Dp(20.)),
		]);
		children(writer, 2, [3]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree
}

/// The nodes that were last laid out, in the order they were.
fn laid_out(tree: &LayoutTree) -> Vec<u32> {
	tree.frames().map(|(node, _)| node.0).collect()
}

#[test]
fn an_overlay_takes_no_room_where_it_is_declared_and_is_laid_out_after_the_root_in_its_space() {
	let mut tree = declared();
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[
			[0., 0., 100., 10.],
			[0., 0., 100., 10.],
			[0., 0., 400., 800.],
			[0., 0., 40., 20.]
		],
		"the root is as tall as its other child, and the overlay is as large as the screen"
	);
	assert_eq!(laid_out(&tree), [0, 1, 2, 3]);
}

#[test]
fn an_overlay_is_as_large_as_the_space_whatever_its_props_say() {
	let mut tree = declared();
	apply(&mut tree, |writer| {
		set(writer, 2, [
			Prop::Width(Length::Dp(50.)),
			Prop::Height(Length::Dp(50.)),
		]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[2], [0., 0., 400., 800.]);
}

#[test]
fn an_overlay_is_padded_by_the_safe_area_and_avoids_the_keyboard_as_the_root_does() {
	let mut tree = declared();
	apply(&mut tree, |writer| {
		set(writer, 2, [
			Prop::SafeAreaPadding(Sides::ALL),
			Prop::AvoidKeyboard(true),
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::JustifyContent(Some(AlignContent::FlexEnd)),
		]);
	});
	tree.set_safe_area(Insets {
		top: 50.,
		right: 0.,
		bottom: 30.,
		left: 6.,
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[3],
		[6., 750., 40., 20.],
		"what is in the overlay is above the bars at its bottom and right of the cutout"
	);

	assert!(tree.set_keyboard(300.), "the overlay is padded anew");
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[3],
		[6., 480., 40., 20.],
		"and above the keyboard"
	);
}

#[test]
fn an_overlay_in_a_row_is_laid_out_with_the_root_and_deleted_with_the_row() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::List);
		writer.set_root(NodeId(0));
		writer.list_splice(NodeId(0), 1, 0, 0, 1);
		writer.create(NodeId(1), NodeKind::Container);
		writer.create(NodeId(2), NodeKind::Overlay);
		children(writer, 1, [2]);
		writer.list_rows(NodeId(0), 0, &[NodeId(1)]);
	});

	tree.compute_row(NodeId(1), 300., no_text);
	assert_eq!(
		laid_out(&tree),
		[1],
		"the row's layout does not hold the overlay"
	);
	tree.compute(SCREEN, no_text);
	assert_eq!(laid_out(&tree), [0, 2]);
	assert_eq!(frames(&tree)[1], [0., 0., 400., 800.]);

	tree.release_row(NodeId(0), NodeId(1));
	apply(&mut tree, |writer| {
		writer.delete(NodeId(1));
		writer.delete(NodeId(2));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(laid_out(&tree), [0], "the overlay is gone with the row");
}

#[test]
fn what_a_node_scrolls_leaves_out_an_overlay_declared_in_it() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::ScrollY);
		set(writer, 0, [Prop::Height(Length::Fraction(1.))]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(50.))]);
		writer.create(NodeId(2), NodeKind::Overlay);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(content_sizes(&tree), [(NodeId(0), [400., 50.])]);
}

#[test]
fn an_overlay_in_no_node_is_laid_out_after_the_root_until_it_is_deleted() {
	let mut tree = declared();
	apply(&mut tree, |writer| {
		writer.create(NodeId(4), NodeKind::Overlay);
		writer.show_overlay(NodeId(4));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(laid_out(&tree), [0, 1, 2, 3, 4]);
	assert_eq!(frames(&tree)[4], [0., 0., 400., 800.]);

	apply(&mut tree, |writer| writer.delete(NodeId(4)));
	tree.compute(SCREEN, no_text);
	assert_eq!(laid_out(&tree), [0, 1, 2, 3]);
}

#[test]
fn only_an_overlay_that_is_nowhere_is_shown_over_the_tree() {
	let refused = |node| try_apply(&mut declared(), |writer| writer.show_overlay(NodeId(node)));
	assert_eq!(
		refused(1),
		Err(ApplyError::NotAnOverlay {
			node: NodeId(1),
			kind: NodeKind::Container
		})
	);
	assert_eq!(
		refused(2),
		Err(ApplyError::ShownOverlayInUse { node: NodeId(2) })
	);
}

#[test]
fn a_node_cannot_be_put_in_an_overlay_inside_it() {
	let mut tree = declared();
	let refused = try_apply(&mut tree, |writer| {
		writer.create(NodeId(4), NodeKind::Container);
		writer.create(NodeId(5), NodeKind::Overlay);
		children(writer, 4, [5]);
		children(writer, 5, [4]);
	});
	assert_eq!(
		refused,
		Err(ApplyError::Cycle {
			parent: NodeId(5),
			child: NodeId(4)
		})
	);
}
