//! A node that avoids the keyboard adds how far it covers the host's view to its own bottom
//! padding, or to the safe area that it is padded by where the keyboard covers more.

use gpui_android_layout::{Insets, LayoutTree};
use gpui_android_wire::{
	DefiniteLength, Display, FlexDirection, Length, NodeId, NodeKind, Prop, PropChange, PropId,
	Sides,
};

use crate::support::{SCREEN, apply, children, frames, no_text, set};

const BARS: Insets = Insets {
	top: 0.,
	right: 0.,
	bottom: 30.,
	left: 0.,
};

/// A column as tall as the screen that avoids the keyboard, with 10 dp of padding along its
/// bottom, and a child that grows to fill it, at 2 pixels to the dp.
fn avoiding_root() -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::AvoidKeyboard(true),
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::Height(Length::Fraction(1.)),
			Prop::PaddingBottom(DefiniteLength::Dp(10.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::FlexGrow(1.)]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree
}

/// The height of the child that fills the root.
fn filled(tree: &mut LayoutTree) -> f32 {
	tree.compute(SCREEN, no_text);
	frames(tree)[1][3]
}

#[test]
fn a_node_that_avoids_the_keyboard_adds_it_to_its_bottom_padding() {
	let mut tree = avoiding_root();
	assert_eq!(filled(&mut tree), 780., "the keyboard is down");

	assert!(tree.set_keyboard(300.), "the root is padded anew");
	assert_eq!(
		filled(&mut tree),
		480.,
		"the child ends above the root's own 20 pixels and the keyboard"
	);
	assert!(
		!tree.set_keyboard(300.),
		"the same keyboard pads nothing anew"
	);

	tree.set_safe_area(BARS);
	assert_eq!(
		filled(&mut tree),
		480.,
		"a node that is not padded by the safe area is not padded by the bars"
	);
	tree.set_keyboard(10.);
	assert_eq!(
		filled(&mut tree),
		770.,
		"nor by the bars that cover more than the keyboard"
	);

	apply(&mut tree, |writer| {
		writer.set_props(NodeId(0), [PropChange::Reset(PropId::AvoidKeyboard)]);
	});
	assert_eq!(
		filled(&mut tree),
		780.,
		"a node that no longer avoids the keyboard has its own padding alone"
	);
	assert!(!tree.set_keyboard(0.), "no node avoids the keyboard");
}

#[test]
fn a_node_padded_by_the_safe_area_at_other_sides_than_its_bottom_is_padded_there_by_the_keyboard_alone()
 {
	let mut tree = avoiding_root();
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::SafeAreaPadding(
			Sides::TOP | Sides::RIGHT | Sides::LEFT,
		)]);
	});
	tree.set_safe_area(BARS);
	assert_eq!(
		filled(&mut tree),
		780.,
		"the keyboard is down, and the bars are not added at the bottom"
	);

	assert!(tree.set_keyboard(300.), "the root is padded anew");
	assert_eq!(filled(&mut tree), 480., "the keyboard is up");

	tree.set_keyboard(10.);
	assert_eq!(
		filled(&mut tree),
		770.,
		"a keyboard that the bars cover more than still pads the bottom"
	);

	tree.set_keyboard(0.);
	assert_eq!(filled(&mut tree), 780., "the keyboard is down again");
}

#[test]
fn a_node_also_padded_by_the_safe_area_is_padded_at_its_bottom_by_what_covers_more() {
	let mut tree = avoiding_root();
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::SafeAreaPadding(Sides::ALL)]);
	});
	tree.set_safe_area(BARS);
	assert_eq!(filled(&mut tree), 750., "the keyboard is down");

	tree.set_keyboard(300.);
	assert_eq!(
		filled(&mut tree),
		480.,
		"the keyboard covers the bars, which are not added to it"
	);

	tree.set_keyboard(10.);
	assert_eq!(
		filled(&mut tree),
		750.,
		"the bars cover more than the keyboard"
	);
	assert!(
		!tree.set_keyboard(20.),
		"a keyboard that the bars cover more than pads nothing anew"
	);
}
