//! A list is laid out without its rows, and each row on its own.

use gpui_android_layout::{ApplyError, LayoutTree, Size};
use gpui_android_wire::{
	AlignContent, Axis, Display, FlexDirection, Length, NodeId, NodeKind, Position, Prop,
	PropChange, PropId, RevealAt,
};

use crate::support::{
	LINE, SCREEN, Write, apply, children, content_sizes, frames, no_text, set, text, try_apply,
	two_children,
};

/// A list of `count` rows that fills the screen, as the root. Nodes 1 and 2 are containers, and
/// show the rows at `first` and after it.
pub(crate) fn list(count: u32, first: u32) -> LayoutTree {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::List);
		set(writer, 0, [
			Prop::Width(Length::Fraction(1.)),
			Prop::Height(Length::Fraction(1.)),
		]);
		writer.set_root(NodeId(0));
		writer.list_splice(NodeId(0), 1, 0, 0, count);
		writer.create(NodeId(1), NodeKind::Container);
		writer.create(NodeId(2), NodeKind::Container);
		writer.list_rows(NodeId(0), first, &[NodeId(1), NodeId(2)]);
	});
	tree
}

#[test]
fn a_list_is_laid_out_without_its_rows_and_a_row_at_the_width_it_is_given() {
	let mut tree = list(100, 40);
	apply(&mut tree, |writer| {
		writer.create(NodeId(3), NodeKind::Text);
		children(writer, 1, [3]);
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 400., 800.]],
		"the list has the size its style gives it, and its rows are not laid out with it"
	);

	tree.compute_row(NodeId(1), 300., text(45.));
	assert_eq!(
		frames(&tree),
		[[0., 0., 300., 2. * LINE], [0., 0., 300., 2. * LINE]],
		"the row is as wide as it was asked to be and as tall as its text, which takes two lines"
	);

	tree.compute_row(NodeId(2), 300., no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 300., 0.]],
		"each row is laid out on its own"
	);
}

#[test]
fn a_row_is_inside_its_margins_and_takes_them_in_the_list() {
	let mut tree = list(100, 0);
	apply(&mut tree, |writer| {
		set(writer, 1, [
			Prop::Height(Length::Dp(30.)),
			Prop::MarginTop(Length::Dp(5.)),
			Prop::MarginRight(Length::Dp(20.)),
			Prop::MarginBottom(Length::Dp(7.4)),
			Prop::MarginLeft(Length::Dp(10.)),
			Prop::InsetTop(Length::Dp(3.)),
		]);
	});

	let height = tree.compute_row(NodeId(1), 300., no_text);
	assert_eq!(
		frames(&tree),
		[[10., 8., 270., 30.]],
		"the row is inside its top and left margins, and moved by its inset"
	);
	assert_eq!(
		height, 42.,
		"the row takes its height and its top and bottom margins"
	);
}

#[test]
fn a_row_of_a_horizontal_list_is_laid_out_in_the_height_it_is_given_and_takes_its_width() {
	let mut tree = list(100, 0);
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::ListAxis(Axis::Horizontal)]);
		writer.create(NodeId(3), NodeKind::Text);
		children(writer, 1, [3]);
		set(writer, 1, [
			Prop::Height(Length::Fraction(1.)),
			Prop::MarginLeft(Length::Dp(5.)),
			Prop::MarginRight(Length::Dp(7.)),
		]);
	});

	let width = tree.compute_row(NodeId(1), 120., text(4.));
	assert_eq!(
		frames(&tree),
		[[5., 0., 40., 120.], [0., 0., 40., LINE]],
		"the row is as wide as its text on one line, and its height is out of the one it is given"
	);
	assert_eq!(
		width, 52.,
		"the row takes its width and its left and right margins"
	);
}

#[test]
fn a_row_of_a_pager_can_take_the_size_of_the_list_either_way_it_lays_its_rows_out() {
	let mut tree = list(100, 0);
	let page = [
		Prop::Width(Length::Fraction(1.)),
		Prop::Height(Length::Fraction(1.)),
	];
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::ListPaged(true)]);
		set(writer, 1, page);
	});
	tree.compute(SCREEN, no_text);

	tree.compute_row(NodeId(1), 400., no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 400., 800.]],
		"a page of a vertical pager takes the list's height"
	);

	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::ListAxis(Axis::Horizontal)]);
	});
	tree.compute(SCREEN, no_text);
	tree.compute_row(NodeId(1), 800., no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 400., 800.]],
		"a page of a horizontal pager takes the list's width"
	);
}

#[test]
fn a_row_that_is_not_displayed_or_that_its_margins_outweigh_takes_no_room_in_the_list() {
	let mut tree = list(100, 0);
	apply(&mut tree, |writer| {
		set(writer, 1, [
			Prop::Display(Display::None),
			Prop::MarginTop(Length::Dp(8.)),
			Prop::MarginBottom(Length::Dp(8.)),
		]);
		set(writer, 2, [
			Prop::Height(Length::Dp(4.)),
			Prop::MarginTop(Length::Dp(-8.)),
		]);
	});

	assert_eq!(
		tree.compute_row(NodeId(1), 300., no_text),
		0.,
		"a row that is not displayed takes no room, whatever its margins"
	);
	assert_eq!(
		tree.compute_row(NodeId(2), 300., no_text),
		0.,
		"a row whose margins outweigh its height takes no room"
	);
}

#[test]
fn an_absolute_node_in_a_row_is_placed_against_the_row_and_takes_no_room_in_it() {
	let mut tree = list(100, 0);
	apply(&mut tree, |writer| {
		writer.create(NodeId(3), NodeKind::Text);
		writer.create(NodeId(4), NodeKind::Container);
		set(writer, 4, [
			Prop::Position(Position::Absolute),
			Prop::InsetTop(Length::Dp(0.)),
			Prop::InsetRight(Length::Dp(0.)),
			Prop::Width(Length::Dp(20.)),
			Prop::Height(Length::Dp(50.)),
		]);
		children(writer, 1, [3, 4]);
	});

	let height = tree.compute_row(NodeId(1), 300., text(10.));
	assert_eq!(frames(&tree), [
		[0., 0., 300., LINE],
		[0., 0., 300., LINE],
		[280., 0., 20., 50.]
	]);
	assert_eq!(height, LINE, "the row is as tall as its text");
}

#[test]
fn what_a_node_in_a_row_scrolls_is_told_with_the_row() {
	let mut tree = list(100, 0);
	apply(&mut tree, |writer| {
		writer.create(NodeId(3), NodeKind::ScrollX);
		writer.create(NodeId(4), NodeKind::Container);
		set(writer, 4, [
			Prop::Width(Length::Dp(900.)),
			Prop::Height(Length::Dp(30.)),
		]);
		children(writer, 3, [4]);
		children(writer, 1, [3]);
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(content_sizes(&tree), [], "no node of the list scrolls");

	tree.compute_row(NodeId(1), 400., no_text);
	assert_eq!(content_sizes(&tree), [(NodeId(3), [900., 30.])]);
}

#[test]
#[should_panic(expected = "a host lays out on its own only a node that shows a row")]
fn a_node_that_shows_no_row_is_not_laid_out_as_one() {
	let mut tree = two_children();
	tree.compute_row(NodeId(1), 300., no_text);
}

#[test]
fn a_batch_that_would_break_a_list_is_refused() {
	let node = NodeId;
	let out_of_range = ApplyError::RowsOutOfRange { node: node(0) };
	let not_a_list = ApplyError::NotAList {
		node: node(1),
		kind: NodeKind::Container,
	};
	let cases: [(Write, ApplyError); 19] = [
		(|writer| writer.list_rows(NodeId(1), 0, &[]), not_a_list),
		(
			|writer| writer.list_splice(NodeId(1), 2, 0, 0, 1),
			not_a_list,
		),
		(
			|writer| children(writer, 0, []),
			ApplyError::NotAContainer {
				node: node(0),
				kind: NodeKind::List,
			},
		),
		(
			|writer| writer.list_splice(NodeId(0), 2, 9, 2, 0),
			out_of_range,
		),
		(
			|writer| writer.list_splice(NodeId(0), 2, u32::MAX, 2, 0),
			out_of_range,
		),
		(
			|writer| writer.list_splice(NodeId(0), 2, 0, 0, u32::MAX),
			out_of_range,
		),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::Container);
				writer.list_rows(NodeId(0), 10, &[NodeId(3)]);
			},
			out_of_range,
		),
		(
			|writer| writer.list_scroll_to(NodeId(1), 1, 0, 0.),
			not_a_list,
		),
		(
			|writer| writer.list_scroll_to_start(NodeId(1), 1),
			not_a_list,
		),
		(|writer| writer.list_scroll_by(NodeId(1), 5.), not_a_list),
		(
			|writer| writer.list_scroll_to(NodeId(0), 1, 11, 0.),
			out_of_range,
		),
		(
			|writer| writer.list_reveal(NodeId(0), 1, 11, RevealAt::End),
			out_of_range,
		),
		(|writer| writer.list_move(NodeId(0), 2, 10, 0), out_of_range),
		(|writer| writer.list_move(NodeId(1), 2, 0, 1), not_a_list),
		(
			|writer| writer.list_rows(NodeId(0), 6, &[NodeId(1)]),
			ApplyError::ChildHasParent {
				parent: node(0),
				child: node(1),
			},
		),
		(
			|writer| writer.list_rows(NodeId(0), 6, &[NodeId(0)]),
			ApplyError::Cycle {
				parent: node(0),
				child: node(0),
			},
		),
		(
			|writer| writer.list_rows(NodeId(0), 6, &[NodeId(9)]),
			ApplyError::Missing { node: node(9) },
		),
		(
			|writer| writer.delete(NodeId(1)),
			ApplyError::DeletedInUse { node: node(1) },
		),
		(
			|writer| writer.set_root(NodeId(1)),
			ApplyError::RootHasParent { node: node(1) },
		),
	];
	for (write, error) in cases {
		assert_eq!(try_apply(&mut list(10, 4), write), Err(error));
	}
}

#[test]
fn a_list_is_scrolled_to_its_start_to_any_of_its_rows_and_to_its_end_and_reveals_any_of_its_rows() {
	apply(&mut list(10, 4), |writer| {
		writer.list_scroll_to_start(NodeId(0), 1);
		writer.list_scroll_to(NodeId(0), 2, 0, 5.);
		writer.list_scroll_to(NodeId(0), 3, 9, 0.);
		writer.list_scroll_to(NodeId(0), 4, 10, 0.);
		writer.list_reveal(NodeId(0), 5, 0, RevealAt::Start);
		writer.list_reveal(NodeId(0), 6, 10, RevealAt::Center);
	});
}

#[test]
fn a_pull_is_answered_of_a_list_and_of_no_other_node() {
	apply(&mut list(10, 4), |writer| writer.list_refreshed(NodeId(0)));
	assert_eq!(
		try_apply(&mut list(10, 4), |writer| writer.list_refreshed(NodeId(1))),
		Err(ApplyError::NotAList {
			node: NodeId(1),
			kind: NodeKind::Container,
		})
	);
}

#[test]
fn a_node_whose_row_goes_is_deleted_in_the_same_batch() {
	let let_go: [(Write, u32); 4] = [
		(|writer| writer.list_splice(NodeId(0), 2, 4, 1, 0), 1),
		(|writer| writer.list_splice(NodeId(0), 2, 0, 10, 3), 1),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::Container);
				writer.list_rows(NodeId(0), 5, &[NodeId(3)]);
			},
			2,
		),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::Container);
				writer.set_root(NodeId(3));
				writer.delete(NodeId(0));
			},
			1,
		),
	];
	for (write, node) in let_go {
		assert_eq!(
			try_apply(&mut list(10, 4), write),
			Err(ApplyError::Detached { node: NodeId(node) })
		);
	}

	let mut tree = list(10, 4);
	apply(&mut tree, |writer| {
		writer.list_splice(NodeId(0), 2, 4, 1, 0);
		writer.delete(NodeId(1));
	});
	tree.compute_row(NodeId(2), 300., no_text);
}

#[test]
fn a_splice_moves_the_rows_after_it() {
	let mut tree = list(10, 4);
	apply(&mut tree, |writer| {
		writer.list_splice(NodeId(0), 2, 0, 0, 3);
		writer.create(NodeId(3), NodeKind::Container);
		writer.list_rows(NodeId(0), 4, &[NodeId(3)]);
	});
	for row in 1..=3 {
		tree.compute_row(NodeId(row), 300., no_text);
	}

	assert_eq!(
		try_apply(&mut tree, |writer| {
			writer.create(NodeId(4), NodeKind::Container);
			writer.list_rows(NodeId(0), 7, &[NodeId(4)]);
		}),
		Err(ApplyError::Detached { node: NodeId(1) }),
		"node 1 shows the row that is now at 7, and the list now has 13 rows"
	);
}

#[test]
fn a_move_takes_the_node_of_its_row_with_it() {
	let mut tree = list(10, 4);
	apply(&mut tree, |writer| writer.list_move(NodeId(0), 2, 4, 8));
	tree.compute_row(NodeId(1), 300., no_text);

	assert_eq!(
		try_apply(&mut tree, |writer| {
			writer.create(NodeId(3), NodeKind::Container);
			writer.list_rows(NodeId(0), 8, &[NodeId(3)]);
		}),
		Err(ApplyError::Detached { node: NodeId(1) }),
		"node 1 shows the row that moved from 4 to 8"
	);
}

#[test]
fn a_node_that_the_host_let_go_of_shows_no_row_until_it_is_given_one_again() {
	let mut tree = list(10, 4);
	tree.release_row(NodeId(0), NodeId(1));

	apply(&mut tree, |writer| {
		writer.create(NodeId(3), NodeKind::Container);
		writer.list_rows(NodeId(0), 4, &[NodeId(3)]);
	});
	apply(&mut tree, |writer| {
		writer.list_rows(NodeId(0), 9, &[NodeId(1)]);
	});
	tree.compute_row(NodeId(1), 300., no_text);

	tree.release_row(NodeId(0), NodeId(1));
	apply(&mut tree, |writer| writer.delete(NodeId(1)));
}

#[test]
#[should_panic(expected = "a host lets go of a row it was given")]
fn a_host_lets_go_of_a_row_once() {
	let mut tree = list(10, 4);
	tree.release_row(NodeId(0), NodeId(1));
	tree.release_row(NodeId(0), NodeId(1));
}

/// A sheet at the bottom of the screen that is at most 300 pixels high, with a title 40 pixels
/// high over node 2, a list of `count` rows that is as long as they are. Its first rows are the
/// nodes from 4 on, each `heights` high.
fn sheet<const N: usize>(count: u32, heights: [f32; N]) -> LayoutTree {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		for node in 0..2 {
			writer.create(NodeId(node), NodeKind::Container);
		}
		writer.create(NodeId(2), NodeKind::List);
		writer.create(NodeId(3), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::JustifyContent(Some(AlignContent::FlexEnd)),
			Prop::Width(Length::Fraction(1.)),
			Prop::Height(Length::Fraction(1.)),
		]);
		set(writer, 1, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::MaxHeight(Length::Dp(300.)),
		]);
		set(writer, 2, [Prop::ListInfersLength(true)]);
		set(writer, 3, [
			Prop::Height(Length::Dp(40.)),
			Prop::FlexShrink(0.),
		]);
		children(writer, 1, [3, 2]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
		writer.list_splice(NodeId(2), 1, 0, 0, count);
	});
	give_rows(&mut tree, 0, 4, heights);
	tree
}

/// Gives list 2 the rows from `first` on: the nodes from `node` on, each `heights` high.
fn give_rows<const N: usize>(tree: &mut LayoutTree, first: u32, node: u32, heights: [f32; N]) {
	apply(tree, |writer| {
		let rows: Vec<NodeId> = (node..).map(NodeId).take(N).collect();
		for (row, height) in rows.iter().zip(heights) {
			writer.create(*row, NodeKind::Container);
			set(writer, row.0, [Prop::Height(Length::Dp(height))]);
		}
		writer.list_rows(NodeId(2), first, &rows);
	});
}

/// Where the sheet and its list are, from the top of the screen and of the sheet, and how high.
fn sheet_and_list(tree: &mut LayoutTree) -> [[f32; 2]; 2] {
	tree.compute(SCREEN, no_text);
	let frames = frames(tree);
	assert_eq!(frames.len(), 4, "no row is laid out for the host with it");
	[1, 2].map(|node| {
		let [_, y, width, height] = frames[node];
		assert_close(width, 400.);
		[y, height]
	})
}

fn assert_close(length: f32, expected: f32) {
	assert!((length - expected).abs() < 0.01, "{length} != {expected}");
}

#[test]
fn a_list_that_infers_its_length_is_as_long_as_its_rows_until_it_has_no_room() {
	let mut tree = sheet(2, [50., 70.]);
	assert_eq!(sheet_and_list(&mut tree), [[640., 160.], [40., 120.]]);

	apply(&mut tree, |writer| {
		writer.list_splice(NodeId(2), 2, 2, 0, 1);
	});
	give_rows(&mut tree, 2, 6, [30.]);
	assert_eq!(
		sheet_and_list(&mut tree),
		[[610., 190.], [40., 150.]],
		"it grows with a row"
	);

	apply(&mut tree, |writer| {
		set(writer, 5, [Prop::Height(Length::Dp(200.))]);
	});
	assert_eq!(
		sheet_and_list(&mut tree),
		[[500., 300.], [40., 260.]],
		"the rows are 280 pixels long, and the sheet has room for 260"
	);

	apply(&mut tree, |writer| {
		writer.list_splice(NodeId(2), 3, 1, 1, 0);
		writer.delete(NodeId(5));
	});
	assert_eq!(
		sheet_and_list(&mut tree),
		[[680., 120.], [40., 80.]],
		"it shrinks without a row"
	);

	apply(&mut tree, |writer| {
		writer.set_props(NodeId(2), [PropChange::Reset(PropId::ListInfersLength)]);
	});
	assert_eq!(sheet_and_list(&mut tree), [[760., 40.], [40., 0.]]);
}

#[test]
fn a_list_that_infers_its_length_takes_a_row_with_no_node_to_be_as_long_as_the_others() {
	let mut tree = sheet(4, [30., 50.]);
	assert_eq!(sheet_and_list(&mut tree), [[600., 200.], [40., 160.]]);

	give_rows(&mut tree, 2, 6, [10., 10.]);
	assert_eq!(sheet_and_list(&mut tree), [[660., 140.], [40., 100.]]);

	apply(&mut tree, |writer| {
		writer.list_splice(NodeId(2), 2, 0, 4, 5);
		for node in 4..8 {
			writer.delete(NodeId(node));
		}
	});
	assert_eq!(
		sheet_and_list(&mut tree),
		[[520., 280.], [40., 240.]],
		"none of its five rows has a node, and each is estimated to be 48 pixels high"
	);

	apply(&mut tree, |writer| {
		writer.list_splice(NodeId(2), 3, 0, 5, 0);
	});
	assert_eq!(sheet_and_list(&mut tree), [[760., 40.], [40., 0.]]);
}

#[test]
fn a_list_that_infers_its_length_leaves_room_for_the_rows_after_ones_that_have_no_height() {
	let mut tree = sheet(1000, [0.; 20]);
	assert_eq!(sheet_and_list(&mut tree)[1], [40., 260.]);

	apply(&mut tree, |writer| {
		writer.list_splice(NodeId(2), 2, 20, 980, 0);
	});
	assert_eq!(sheet_and_list(&mut tree)[1], [40., 0.]);
}

#[test]
fn a_list_that_infers_its_length_takes_a_row_yet_to_be_measured_to_be_as_long_as_the_others() {
	const VIEW: NodeId = NodeId(6);
	let mut tree = sheet(4, [30., 50.]);
	apply(&mut tree, |writer| {
		writer.create(VIEW, NodeKind::NativeView);
		writer.list_rows(NodeId(2), 2, &[VIEW]);
	});
	let length = |tree: &mut LayoutTree, height: f32| {
		tree.compute(SCREEN, |_, _| Size {
			width: height,
			height,
		});
		frames(tree)[2][3]
	};
	assert_eq!(length(&mut tree, f32::NAN), 30. + 50. + 40. + 40.);

	tree.measure_again(VIEW);
	assert_eq!(length(&mut tree, 10.), 30. + 50. + 10. + 30.);

	// Its style says how long the view is, so the host is not asked again.
	tree.measure_again(VIEW);
	assert_eq!(length(&mut tree, f32::NAN), 160.);
	apply(&mut tree, |writer| {
		set(writer, VIEW.0, [
			Prop::Width(Length::Dp(100.)),
			Prop::Height(Length::Dp(10.)),
		]);
	});
	tree.measure_again(VIEW);
	assert_eq!(length(&mut tree, f32::NAN), 120.);
}

#[test]
fn a_list_that_infers_its_length_leaves_room_for_its_gaps_and_its_padding() {
	let mut tree = sheet(2, [50., 50.]);
	apply(&mut tree, |writer| {
		set(writer, 2, [
			Prop::ListItemGap(5.),
			Prop::ListContentPaddingAlongStart(8.),
			Prop::ListContentPaddingAlongEnd(2.),
			Prop::ListContentPaddingStart(100.),
			Prop::ListContentPaddingEnd(100.),
		]);
		set(writer, 4, [
			Prop::Height(Length::Auto),
			Prop::AspectRatio(Some(4.)),
		]);
	});

	assert_eq!(
		sheet_and_list(&mut tree)[1],
		[40., 8. + 50. + 5. + 50. + 2.],
		"the row that is a quarter as high as it is wide has 200 pixels across the list"
	);
}

#[test]
fn a_hidden_list_that_infers_its_length_is_as_long_as_its_rows_once_it_is_shown() {
	let mut tree = sheet(2, [50., 50.]);
	assert_eq!(sheet_and_list(&mut tree)[1], [40., 100.]);

	let display = |tree: &mut LayoutTree, display| {
		apply(tree, |writer| set(writer, 1, [Prop::Display(display)]));
		tree.compute(SCREEN, no_text);
		frames(tree)[2]
	};
	assert_eq!(display(&mut tree, Display::None), [0., 0., 0., 0.]);
	apply(&mut tree, |writer| {
		set(writer, 4, [Prop::Height(Length::Dp(90.))]);
	});
	assert_eq!(display(&mut tree, Display::Flex), [0., 40., 400., 140.]);
}

#[test]
fn a_list_in_a_row_infers_its_length_as_the_row_is_laid_out() {
	let mut tree = list(2, 0);
	apply(&mut tree, |writer| {
		writer.create(NodeId(3), NodeKind::List);
		set(writer, 1, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Fraction(1.)),
		]);
		set(writer, 3, [
			Prop::ListInfersLength(true),
			Prop::ListAxis(Axis::Horizontal),
			Prop::Height(Length::Dp(60.)),
		]);
		children(writer, 1, [3]);
		writer.list_splice(NodeId(3), 1, 0, 0, 3);
		writer.create(NodeId(4), NodeKind::Container);
		set(writer, 4, [
			Prop::Height(Length::Fraction(1.)),
			Prop::AspectRatio(Some(0.5)),
		]);
		writer.list_rows(NodeId(3), 1, &[NodeId(4)]);
	});

	assert_close(tree.compute_row(NodeId(1), 300., no_text), 60.);
	assert_eq!(
		frames(&tree),
		[[0., 0., 300., 60.], [0., 0., 90., 60.]],
		"each of its three rows is 30 pixels wide, half as wide as it is high"
	);
}
