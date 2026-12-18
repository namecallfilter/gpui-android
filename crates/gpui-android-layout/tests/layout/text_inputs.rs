//! A text input is measured by the host, as a text is, again after its text changes, and has no
//! children.

use gpui_android_layout::{ApplyError, Insets, LayoutTree};
use gpui_android_wire::{DefiniteLength, InputType, Length, NodeId, NodeKind, Prop, TextRange};

use crate::support::{LINE, SCREEN, apply, children, frames, set, text, try_apply};

/// A container 100 pixels wide whose one child is the text input 1, with 20 pixels of padding
/// across and 24 down.
fn input() -> LayoutTree {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Width(Length::Dp(100.))]);
		writer.create(NodeId(1), NodeKind::TextInput);
		set(writer, 1, [
			Prop::PaddingTop(DefiniteLength::Dp(10.)),
			Prop::PaddingRight(DefiniteLength::Dp(12.)),
			Prop::PaddingBottom(DefiniteLength::Dp(14.)),
			Prop::PaddingLeft(DefiniteLength::Dp(8.)),
		]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree
}

#[test]
fn a_text_input_is_measured_inside_its_padding_which_the_host_is_told_of() {
	let mut tree = input();
	tree.compute(SCREEN, text(10.));
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 100., 2. * LINE + 24.],
		"10 characters take 2 lines of the 80 pixels inside the padding"
	);
	let insets: Vec<_> = tree.insets().collect();
	assert_eq!(insets, [(NodeId(1), Insets {
		top: 10.,
		right: 12.,
		bottom: 14.,
		left: 8.,
	})]);
}

#[test]
fn a_text_input_is_measured_again_once_its_text_is_set_or_edited() {
	let mut tree = input();
	tree.compute(SCREEN, text(10.));

	apply(&mut tree, |writer| {
		writer.set_text(NodeId(1), 0, false, "longer", TextRange {
			start: 6,
			end: 6,
		});
	});
	tree.compute(SCREEN, text(20.));
	assert_eq!(
		frames(&tree)[1][3],
		3. * LINE + 24.,
		"20 characters take 3 lines of 80 pixels"
	);

	tree.measure_again(NodeId(1));
	tree.compute(SCREEN, text(30.));
	assert_eq!(frames(&tree)[1][3], 4. * LINE + 24.);
}

#[test]
fn a_text_input_is_measured_again_once_its_hint_lines_or_input_type_change() {
	for prop in [
		Prop::Hint("hint"),
		Prop::MultiLine(true),
		Prop::InputType(InputType::Password),
	] {
		let mut tree = input();
		tree.compute(SCREEN, text(10.));
		apply(&mut tree, |writer| set(writer, 1, [prop]));
		tree.compute(SCREEN, text(20.));
		assert_eq!(frames(&tree)[1][3], 3. * LINE + 24., "{prop:?}");
	}
}

#[test]
fn only_a_text_input_is_given_a_text_to_edit_and_it_has_no_children() {
	let mut tree = input();
	let refused = try_apply(&mut tree, |writer| {
		writer.set_text(NodeId(0), 0, true, "", TextRange { start: 0, end: 0 });
	});
	assert_eq!(
		refused,
		Err(ApplyError::NotATextInput {
			node: NodeId(0),
			kind: NodeKind::Container,
		})
	);

	let mut tree = input();
	let refused = try_apply(&mut tree, |writer| {
		writer.create(NodeId(2), NodeKind::Container);
		children(writer, 1, [2]);
	});
	assert_eq!(
		refused,
		Err(ApplyError::NotAContainer {
			node: NodeId(1),
			kind: NodeKind::TextInput,
		})
	);
}
