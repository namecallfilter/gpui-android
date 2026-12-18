//! A host shows a layout prop that it moves on its own, as a batch would set it, until a batch
//! sets the prop or resets it.

use gpui_android_layout::{ApplyError, Insets, LayoutTree, Size};
use gpui_android_wire::{
	Binding, DefiniteLength, Display, Length, MappingBuf, NodeId, NodeKind, Prop, PropChange,
	PropId, Sides, StopsBuf, ValueId, ValueSource,
};

use crate::lists::list;
use crate::overlays::declared;
use crate::support::{SCREEN, apply, children, frames, no_text, set, try_apply};
use crate::values::bound;

/// A row of the containers 1 and 2, each 10 pixels wide and 10 pixels tall.
fn row() -> LayoutTree {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Display(Display::Flex)]);
		for node in [1, 2] {
			writer.create(NodeId(node), NodeKind::Container);
			set(writer, node, [
				Prop::Width(Length::Dp(10.)),
				Prop::Height(Length::Dp(10.)),
			]);
		}
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree
}

/// The frames of the containers in the [`row`], once the tree is laid out.
fn laid_out(tree: &mut LayoutTree) -> [[f32; 4]; 2] {
	tree.compute(SCREEN, no_text);
	let frames = frames(tree);
	[frames[1], frames[2]]
}

#[test]
fn a_shown_width_is_laid_out_and_moves_the_node_after_it() {
	let mut tree = row();
	tree.show(NodeId(1), Prop::Width(Length::Dp(30.)));
	assert_eq!(laid_out(&mut tree), [[0., 0., 30., 10.], [
		30., 0., 10., 10.
	]]);
}

#[test]
fn a_batch_that_sets_another_prop_keeps_what_was_shown() {
	let mut tree = row();
	tree.show(NodeId(1), Prop::Width(Length::Dp(30.)));
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Height(Length::Dp(20.))]);
	});
	assert_eq!(laid_out(&mut tree)[0], [0., 0., 30., 20.]);
}

#[test]
fn a_batch_that_sets_or_resets_the_same_prop_replaces_what_was_shown() {
	let mut tree = row();
	tree.show(NodeId(1), Prop::Width(Length::Dp(30.)));
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Width(Length::Dp(20.))]);
	});
	assert_eq!(laid_out(&mut tree)[0], [0., 0., 20., 10.]);

	tree.show(NodeId(1), Prop::Width(Length::Dp(30.)));
	apply(&mut tree, |writer| {
		writer.set_props(NodeId(1), [PropChange::Reset(PropId::Width)]);
	});
	assert_eq!(
		laid_out(&mut tree)[0],
		[0., 0., 0., 10.],
		"an auto width leaves an empty container no room in the row"
	);
}

#[test]
fn a_shown_padding_is_the_nodes_own_and_the_safe_area_adds_to_it() {
	let mut tree = row();
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::SafeAreaPadding(Sides::ALL)]);
	});
	let bars = Insets {
		top: 50.,
		right: 0.,
		bottom: 0.,
		left: 0.,
	};
	tree.set_safe_area(bars);
	tree.show(NodeId(0), Prop::PaddingTop(DefiniteLength::Dp(5.)));
	assert_eq!(laid_out(&mut tree)[0], [0., 55., 10., 10.]);

	tree.set_safe_area(Insets { top: 100., ..bars });
	assert_eq!(laid_out(&mut tree)[0], [0., 105., 10., 10.]);
}

#[test]
fn a_shown_width_of_an_image_keeps_the_ratio_of_its_image_and_an_auto_one_its_size() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Display(Display::Flex)]);
		writer.create(NodeId(1), NodeKind::Image);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree.set_image_size(NodeId(1), Size {
		width: 40.,
		height: 20.,
	});

	tree.show(NodeId(1), Prop::Width(Length::Dp(20.)));
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1], [0., 0., 40., 20.]);

	tree.show(NodeId(1), Prop::Width(Length::Auto));
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 80., 40.],
		"the node is as large as its image again"
	);
}

#[test]
fn a_shown_padding_of_an_overlay_is_laid_out_with_it() {
	let mut tree = declared();
	tree.show(NodeId(2), Prop::PaddingTop(DefiniteLength::Dp(5.)));
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[3], [0., 5., 40., 20.]);
}

#[test]
fn a_row_is_laid_out_with_what_its_node_shows() {
	let mut tree = list(10, 0);
	tree.show(NodeId(1), Prop::Height(Length::Dp(30.)));
	assert_eq!(tree.compute_row(NodeId(1), 300., no_text), 30.);
}

#[test]
fn a_bound_width_keeps_what_is_laid_out_until_the_host_shows_the_values() {
	let mut tree = row();
	let mut stops = StopsBuf::new(0., Prop::Width(Length::Dp(0.)));
	stops.push(1., Prop::Width(Length::Dp(40.)));
	let grow = MappingBuf::Stops(stops);
	apply(&mut tree, |writer| {
		writer.create_value(ValueId(1), 0.5, ValueSource::Free);
		writer.set_props(NodeId(1), [PropChange::Bind(Binding {
			value: ValueId(1),
			mapping: grow.as_mapping(),
		})]);
	});
	assert_eq!(laid_out(&mut tree)[0], [0., 0., 10., 10.]);

	tree.show(NodeId(1), Prop::Width(Length::Dp(20.)));
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Height(Length::Dp(20.))]);
	});
	assert_eq!(laid_out(&mut tree), [[0., 0., 20., 20.], [
		20., 0., 10., 10.
	]]);
}

#[test]
fn a_shown_prop_stays_bound_to_its_value() {
	let mut tree = bound();
	tree.show(NodeId(1), Prop::Opacity(0.5));
	assert_eq!(
		try_apply(&mut tree, |writer| writer.delete_value(ValueId(1))),
		Err(ApplyError::ValueDeletedInUse { value: ValueId(1) })
	);
}

#[test]
fn a_node_that_a_batch_deleted_shows_nothing() {
	let mut tree = row();
	apply(&mut tree, |writer| {
		children(writer, 0, [2]);
		writer.delete(NodeId(1));
	});
	tree.show(NodeId(1), Prop::Width(Length::Dp(30.)));
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1], [0., 0., 10., 10.]);
}
