//! A node padded by the safe area adds how far the system bars and the display cutout cover the
//! host's view to its own padding.

use gpui_android_layout::{Insets, LayoutTree};
use gpui_android_wire::{
	DefiniteLength, Length, NodeId, NodeKind, Prop, PropChange, PropId, Sides,
};

use crate::support::{SCREEN, apply, children, frames, no_text, set};

const BARS: Insets = Insets {
	top: 50.,
	right: 0.,
	bottom: 30.,
	left: 6.,
};

/// A root padded by the safe area, with 10 dp of padding along its top, and a child 10 dp tall,
/// at 2 pixels to the dp.
fn padded_root() -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::SafeAreaPadding(Sides::ALL),
			Prop::PaddingTop(DefiniteLength::Dp(10.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(10.))]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree
}

#[test]
fn a_node_padded_by_the_safe_area_adds_it_to_its_own_padding() {
	let mut tree = padded_root();
	assert!(!tree.set_keyboard(300.), "no node avoids the keyboard");
	assert!(tree.set_safe_area(BARS), "the root is padded anew");

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 400., 120.], [6., 70., 394., 20.]],
		"the child is below the bars and its parent's own 20 pixels, and right of the cutout, and \
		 the root is as tall as both paddings and the child, whatever the keyboard covers"
	);
}

#[test]
fn a_node_padded_by_the_safe_area_at_some_sides_adds_it_at_those_alone() {
	let mut tree = padded_root();
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::SafeAreaPadding(
			Sides::RIGHT | Sides::BOTTOM | Sides::LEFT,
		)]);
	});
	tree.set_safe_area(BARS);

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 400., 70.], [6., 20., 394., 20.]],
		"the child is below its parent's own 20 pixels alone, and right of the cutout, and the \
		 root reaches 30 pixels below it"
	);
	assert!(
		!tree.set_safe_area(Insets { top: 100., ..BARS }),
		"a safe area that moves at no side the root is padded at pads nothing anew"
	);
}

#[test]
fn a_new_safe_area_pads_the_node_again_and_its_own_padding_stays_its_own() {
	let mut tree = padded_root();
	tree.set_safe_area(BARS);
	tree.compute(SCREEN, no_text);

	assert!(
		!tree.set_safe_area(BARS),
		"the same safe area pads nothing anew"
	);
	assert!(tree.set_safe_area(Insets { top: 100., ..BARS }));
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1], [6., 120., 394., 20.]);

	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::PaddingTop(DefiniteLength::Dp(5.))]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1],
		[6., 110., 394., 20.],
		"the node's own padding changed, and the safe area is still added to it"
	);

	apply(&mut tree, |writer| {
		writer.set_props(NodeId(0), [PropChange::Reset(PropId::SafeAreaPadding)]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1],
		[0., 10., 400., 20.],
		"a node no longer padded by the safe area has its own padding alone"
	);
	assert!(
		!tree.set_safe_area(BARS),
		"no node is padded by the safe area"
	);
}

#[test]
fn an_edge_padded_by_a_fraction_is_padded_by_the_safe_area_alone_where_that_covers_it() {
	let mut tree = padded_root();
	apply(&mut tree, |writer| {
		set(writer, 0, [
			Prop::PaddingTop(DefiniteLength::Fraction(0.25)),
			Prop::PaddingLeft(DefiniteLength::Fraction(0.25)),
		]);
	});
	tree.set_safe_area(Insets { left: 0., ..BARS });

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1],
		[100., 50., 300., 20.],
		"the top is padded by the bars, and the left, which nothing covers, by a quarter of the \
		 width"
	);
}
