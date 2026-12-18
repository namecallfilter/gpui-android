//! A grid node places its children in the cells of a grid as taffy does.

use gpui_android_layout::LayoutTree;
use gpui_android_wire::{
	DefiniteLength, Display, GridPlacement, Length, NodeId, NodeKind, Prop, PropChange, PropId,
};

use crate::support::{SCREEN, apply, frames, no_text, set};

/// A grid 200 dp wide as the root, node 0, with three columns and rows 10 dp apart, and `count`
/// children, nodes 1 and on, each 20 dp tall, on a screen of two pixels to the dp.
fn grid(count: u32) -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Grid),
			Prop::GridColumns(Some(3)),
			Prop::Width(Length::Dp(200.)),
			Prop::ColumnGap(DefiniteLength::Dp(10.)),
			Prop::RowGap(DefiniteLength::Dp(10.)),
		]);
		for node in 1..=count {
			writer.create(NodeId(node), NodeKind::Container);
			set(writer, node, [Prop::Height(Length::Dp(20.))]);
		}
		let nodes: Vec<NodeId> = (1..=count).map(NodeId).collect();
		writer.set_children(NodeId(0), &nodes);
		writer.set_root(NodeId(0));
	});
	tree
}

#[test]
fn a_grid_shares_its_width_between_its_columns_and_fills_them_a_row_at_a_time() {
	let mut tree = grid(4);
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[
			[0., 0., 400., 100.],
			[0., 0., 120., 40.],
			[140., 0., 120., 40.],
			[280., 0., 120., 40.],
			[0., 60., 120., 40.]
		],
		"each column is a third of what the gaps leave, in pixels of the density, and the fourth \
		 child starts a row a gap below the first"
	);

	apply(&mut tree, |writer| {
		writer.set_props(NodeId(0), [PropChange::Reset(PropId::GridColumns)]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1..3],
		[[0., 0., 400., 40.], [0., 60., 400., 40.]],
		"a grid with no columns of its own puts each child in a row of one column"
	);
}

#[test]
fn a_child_placed_by_lines_and_spans_takes_the_cells_between_them() {
	let mut tree = grid(3);
	apply(&mut tree, |writer| {
		set(writer, 0, [
			Prop::GridRows(Some(2)),
			Prop::Height(Length::Dp(110.)),
		]);
		set(writer, 1, [
			Prop::GridColumnStart(GridPlacement::Line(2)),
			Prop::GridColumnEnd(GridPlacement::Line(-1)),
		]);
		set(writer, 2, [
			Prop::GridColumnStart(GridPlacement::Line(1)),
			Prop::GridRowStart(GridPlacement::Line(1)),
			Prop::GridRowEnd(GridPlacement::Span(2)),
			Prop::Height(Length::Auto),
		]);
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1..],
		[[140., 0., 260., 40.], [0., 0., 120., 220.], [
			140., 120., 120., 40.
		]],
		"the first child runs from the second column to the last line, the second fills the first \
		 column down both rows, which share the height, and the third goes to the first cell left"
	);
}
