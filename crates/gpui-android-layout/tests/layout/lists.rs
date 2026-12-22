//! A list is laid out without its rows, and each row on its own.

use gpui_android_layout::{ApplyError, LayoutTree};
use gpui_android_wire::{Axis, Display, Length, NodeId, NodeKind, Position, Prop, RevealAt};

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
