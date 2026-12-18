//! Margins, gaps, alignment, wrapping, size limits, positions and overflow lay nodes out as taffy
//! does.

use gpui_android_layout::{Constraint, LayoutTree};
use gpui_android_wire::{
	AlignContent, AlignItems, BatchWriter, DefiniteLength, Display, FlexDirection, FlexWrap,
	Length, NodeId, NodeKind, Overflow, Position, Prop,
};

use crate::support::{LINE, SCREEN, apply, children, content_sizes, frames, no_text, set, text};

/// A flex row `width` by `height` dp as the root, node 0, with `count` containers in it, nodes 1
/// and on, each `size` dp square, on a screen of `density` pixels to the dp.
fn flex_row(density: f32, width: f32, height: f32, count: u32, size: f32) -> LayoutTree {
	let mut tree = LayoutTree::new(density);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Dp(width)),
			Prop::Height(Length::Dp(height)),
		]);
		for node in 1..=count {
			writer.create(NodeId(node), NodeKind::Container);
			set(writer, node, [
				Prop::Width(Length::Dp(size)),
				Prop::Height(Length::Dp(size)),
			]);
		}
		let nodes: Vec<NodeId> = (1..=count).map(NodeId).collect();
		writer.set_children(NodeId(0), &nodes);
		writer.set_root(NodeId(0));
	});
	tree
}

/// The width of a node in a flex row 50 dp wide, with a child 80 dp wide, that does `x` with what is
/// past its left and right edges and `y` with what is past its top and bottom.
fn width_in_a_narrow_row(x: Overflow, y: Overflow) -> f32 {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Dp(50.)),
			Prop::Height(Length::Dp(50.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::OverflowX(x), Prop::OverflowY(y)]);
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [
			Prop::Width(Length::Dp(80.)),
			Prop::Height(Length::Dp(10.)),
		]);
		children(writer, 0, [1]);
		children(writer, 1, [2]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);
	frames(&tree)[1][2]
}

#[test]
fn a_flex_item_shrinks_past_what_is_in_it_only_along_an_axis_that_hides_what_overflows_it() {
	assert_eq!(
		width_in_a_narrow_row(Overflow::Visible, Overflow::Visible),
		80.
	);
	assert_eq!(width_in_a_narrow_row(Overflow::Clip, Overflow::Clip), 80.);
	assert_eq!(
		width_in_a_narrow_row(Overflow::Visible, Overflow::Hidden),
		80.
	);
	assert_eq!(
		width_in_a_narrow_row(Overflow::Hidden, Overflow::Visible),
		50.
	);
}

#[test]
fn a_row_that_wraps_puts_what_does_not_fit_on_another_line_past_the_gaps() {
	let mut tree = flex_row(2., 190., 200., 3, 60.);
	apply(&mut tree, |writer| {
		set(writer, 0, [
			Prop::FlexWrap(FlexWrap::Wrap),
			Prop::ColumnGap(DefiniteLength::Dp(10.)),
			Prop::RowGap(DefiniteLength::Dp(20.)),
			Prop::AlignContent(Some(AlignContent::FlexStart)),
		]);
		for child in 1..=3 {
			set(writer, child, [Prop::FlexShrink(0.)]);
		}
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1..],
		[[0., 0., 120., 120.], [140., 0., 120., 120.], [
			0., 160., 120., 120.
		]],
		"two squares and a gap fit a line, and the third is a gap below them, in pixels of the \
		 density"
	);

	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::FlexWrap(FlexWrap::NoWrap)]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[3],
		[280., 0., 120., 120.],
		"a row that does not wrap keeps every child on its line, past its end"
	);
}

#[test]
fn content_alignment_shares_the_room_along_and_across_the_lines() {
	let mut tree = flex_row(1., 400., 100., 2, 20.);
	apply(&mut tree, |writer| {
		set(writer, 0, [
			Prop::JustifyContent(Some(AlignContent::SpaceBetween)),
			Prop::AlignItems(Some(AlignItems::Center)),
		]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1..], [[0., 40., 20., 20.], [
		380., 40., 20., 20.
	]]);

	apply(&mut tree, |writer| {
		set(writer, 0, [
			Prop::Width(Length::Dp(30.)),
			Prop::FlexWrap(FlexWrap::Wrap),
			Prop::AlignContent(Some(AlignContent::SpaceAround)),
			Prop::AlignItems(Some(AlignItems::FlexStart)),
			Prop::JustifyContent(Some(AlignContent::FlexEnd)),
		]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1..],
		[[10., 15., 20., 20.], [10., 65., 20., 20.]],
		"each child has a line of its own at the end of the row, and the lines share the 60 dp \
		 left around them"
	);

	for (align, tops) in [
		(AlignContent::Center, [30., 50.]),
		(AlignContent::Stretch, [0., 50.]),
		(AlignContent::SpaceEvenly, [20., 60.]),
	] {
		apply(&mut tree, |writer| {
			set(writer, 0, [Prop::AlignContent(Some(align))]);
		});
		tree.compute(SCREEN, no_text);
		let frames = frames(&tree);
		assert_eq!(
			[frames[1][1], frames[2][1]],
			tops,
			"{align:?} puts the lines where CSS does"
		);
	}
}

#[test]
fn a_row_and_its_lines_that_go_the_other_way_start_at_the_other_end_of_their_axes() {
	let mut tree = flex_row(1., 400., 100., 2, 20.);
	apply(&mut tree, |writer| {
		set(writer, 0, [
			Prop::FlexDirection(FlexDirection::RowReverse),
			Prop::FlexWrap(FlexWrap::WrapReverse),
		]);
	});
	let first = |tree: &mut LayoutTree| {
		tree.compute(SCREEN, no_text);
		let frame = frames(tree)[1];
		[frame[0], frame[1]]
	};
	assert_eq!(
		first(&mut tree),
		[380., 80.],
		"the first child is at the right, where the reversed row starts, and at the bottom, where \
		 the reversed lines start"
	);

	for (justify, x) in [
		(AlignContent::Start, 20.),
		(AlignContent::End, 380.),
		(AlignContent::FlexStart, 380.),
		(AlignContent::FlexEnd, 20.),
	] {
		apply(&mut tree, |writer| {
			set(writer, 0, [Prop::JustifyContent(Some(justify))]);
		});
		assert_eq!(
			first(&mut tree)[0],
			x,
			"{justify:?} puts the first child there"
		);
	}
	for (align, y) in [
		(AlignItems::Start, 0.),
		(AlignItems::End, 80.),
		(AlignItems::FlexStart, 80.),
		(AlignItems::FlexEnd, 0.),
	] {
		apply(&mut tree, |writer| {
			set(writer, 0, [Prop::AlignItems(Some(align))]);
		});
		assert_eq!(
			first(&mut tree)[1],
			y,
			"{align:?} puts the first child there"
		);
	}
}

#[test]
fn baseline_alignment_lines_up_the_bottoms_of_nodes_with_no_text_and_stretch_fills_the_line() {
	let mut tree = flex_row(1., 400., 100., 2, 20.);
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::AlignItems(Some(AlignItems::Baseline))]);
		set(writer, 2, [Prop::Height(Length::Dp(40.))]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1..], [[0., 20., 20., 20.], [
		20., 0., 20., 40.
	]]);

	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::AlignItems(Some(AlignItems::Stretch))]);
		set(writer, 1, [Prop::Height(Length::Auto)]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1], [0., 0., 20., 100.]);
}

#[test]
fn a_child_aligns_itself_across_the_line_over_what_its_parent_says() {
	let mut tree = flex_row(1., 400., 100., 2, 20.);
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::AlignItems(Some(AlignItems::Center))]);
		set(writer, 2, [Prop::AlignSelf(Some(AlignItems::End))]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1..], [[0., 40., 20., 20.], [
		20., 80., 20., 20.
	]]);

	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::AlignItems(None)]);
		set(writer, 1, [Prop::Height(Length::Auto)]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 20., 100.],
		"with no alignment a child with no height of its own is as tall as the row"
	);
}

#[test]
fn a_flex_basis_is_the_length_a_child_grows_from() {
	let mut tree = flex_row(1., 400., 100., 2, 20.);
	apply(&mut tree, |writer| {
		for child in [1, 2] {
			set(writer, child, [
				Prop::FlexGrow(1.),
				Prop::Width(Length::Auto),
			]);
		}
		set(writer, 1, [Prop::FlexBasis(Length::Dp(100.))]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1..], [[0., 0., 250., 20.], [
		250., 0., 150., 20.
	]]);
}

#[test]
fn margins_push_a_node_from_its_siblings_and_auto_ones_take_the_room_its_text_leaves() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::Width(Length::Dp(400.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [
			Prop::Height(Length::Dp(10.)),
			Prop::MarginTop(Length::Dp(5.)),
			Prop::MarginBottom(Length::Dp(15.)),
			Prop::MarginLeft(Length::Fraction(0.25)),
		]);
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [
			Prop::Display(Display::Flex),
			Prop::Height(Length::Dp(100.)),
		]);
		writer.create(NodeId(3), NodeKind::Text);
		set(writer, 3, [
			Prop::MarginTop(Length::Auto),
			Prop::MarginRight(Length::Auto),
			Prop::MarginLeft(Length::Auto),
		]);
		children(writer, 2, [3]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, text(10.));
	assert_eq!(
		frames(&tree),
		[
			[0., 0., 400., 130.],
			[100., 5., 300., 10.],
			[0., 30., 400., 100.],
			[150., 80., 100., LINE]
		],
		"a fraction of a margin is of the parent's width, and the text is in the middle of its row \
		 and at its bottom"
	);
}

#[test]
fn a_text_is_measured_in_its_largest_size_and_kept_to_its_smallest() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Text);
		set(writer, 1, [Prop::MaxWidth(Length::Dp(100.))]);
		writer.create(NodeId(2), NodeKind::Text);
		set(writer, 2, [
			Prop::MinWidth(Length::Dp(300.)),
			Prop::MinHeight(Length::Dp(50.)),
		]);
		writer.create(NodeId(3), NodeKind::Container);
		set(writer, 3, [Prop::Display(Display::Flex)]);
		children(writer, 3, [2]);
		children(writer, 0, [1, 3]);
		writer.set_root(NodeId(0));
	});

	let mut widths = Vec::new();
	tree.compute(SCREEN, |node, constraints| {
		if node == NodeId(1) {
			widths.push(constraints.width);
		}
		text(15.)(node, constraints)
	});
	assert_eq!(
		frames(&tree)[1..],
		[[0., 0., 100., 2. * LINE], [0., 0., 300., 50.], [
			0.,
			2. * LINE,
			400.,
			50.
		]],
		"the first text breaks at its largest width, and the second is as large as its smallest \
		 size, which is more than it measures"
	);
	assert!(
		widths.contains(&Constraint::Exactly(100.)),
		"the text is measured in its largest width: {widths:?}"
	);

	apply(&mut tree, |writer| {
		set(writer, 2, [Prop::MaxHeight(Length::Dp(10.))]);
	});
	tree.compute(SCREEN, text(15.));
	assert_eq!(
		frames(&tree)[2],
		[0., 0., 300., 50.],
		"a smallest size wins over a largest one, as in CSS"
	);

	apply(&mut tree, |writer| {
		set(writer, 2, [Prop::MinHeight(Length::Auto)]);
	});
	tree.compute(SCREEN, text(15.));
	assert_eq!(frames(&tree)[2], [0., 0., 300., 10.]);
}

#[test]
fn an_aspect_ratio_gives_an_auto_axis_its_length() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [
			Prop::Width(Length::Dp(100.)),
			Prop::AspectRatio(Some(2.)),
		]);
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [
			Prop::Height(Length::Dp(30.)),
			Prop::Width(Length::Auto),
			Prop::AspectRatio(Some(0.5)),
		]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1..], [[0., 0., 100., 50.], [
		0., 50., 15., 30.
	]]);
}

#[test]
fn an_absolute_node_takes_no_room_and_is_placed_against_its_parent() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::PaddingTop(DefiniteLength::Dp(100.))]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [
			Prop::Display(Display::Flex),
			Prop::Height(Length::Dp(200.)),
			Prop::PaddingLeft(DefiniteLength::Dp(10.)),
		]);
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [
			Prop::Width(Length::Dp(50.)),
			Prop::Height(Length::Dp(50.)),
		]);
		writer.create(NodeId(3), NodeKind::Container);
		set(writer, 3, [
			Prop::Position(Position::Absolute),
			Prop::Width(Length::Dp(30.)),
			Prop::Height(Length::Dp(30.)),
			Prop::InsetRight(Length::Dp(0.)),
			Prop::InsetBottom(Length::Dp(0.)),
		]);
		writer.create(NodeId(4), NodeKind::Container);
		set(writer, 4, [
			Prop::Position(Position::Absolute),
			Prop::InsetLeft(Length::Dp(5.)),
			Prop::InsetRight(Length::Fraction(0.5)),
			Prop::InsetTop(Length::Dp(5.)),
			Prop::Height(Length::Dp(10.)),
		]);
		writer.create(NodeId(5), NodeKind::Container);
		set(writer, 5, [
			Prop::Width(Length::Dp(50.)),
			Prop::Height(Length::Dp(50.)),
			Prop::InsetLeft(Length::Dp(7.)),
			Prop::InsetTop(Length::Dp(-3.)),
		]);
		writer.create(NodeId(6), NodeKind::Container);
		set(writer, 6, [
			Prop::Width(Length::Dp(50.)),
			Prop::Height(Length::Dp(50.)),
		]);
		children(writer, 1, [2, 3, 4, 5, 6]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[2..],
		[
			[10., 0., 50., 50.],
			[370., 170., 30., 30.],
			[5., 5., 195., 10.],
			[67., -3., 50., 50.],
			[110., 0., 50., 50.]
		],
		"the absolute nodes are at their insets from the edges of the parent's padding box, which \
		 is not the root's, and the node with insets that is not absolute is moved by them without \
		 moving the node after it"
	);
}

#[test]
fn an_absolute_node_in_a_node_that_scrolls_is_placed_against_it_and_scrolls_with_the_rest() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::ScrollY);
		set(writer, 0, [Prop::Height(Length::Dp(100.))]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(500.))]);
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [
			Prop::Position(Position::Absolute),
			Prop::InsetBottom(Length::Dp(0.)),
			Prop::Width(Length::Dp(10.)),
			Prop::Height(Length::Dp(10.)),
		]);
		writer.create(NodeId(3), NodeKind::Container);
		set(writer, 3, [
			Prop::Position(Position::Absolute),
			Prop::InsetTop(Length::Dp(600.)),
			Prop::Width(Length::Dp(10.)),
			Prop::Height(Length::Dp(10.)),
		]);
		children(writer, 0, [1, 2, 3]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[2..],
		[[0., 90., 10., 10.], [0., 600., 10., 10.]],
		"the first is at the bottom of what is in sight before a scroll"
	);
	assert_eq!(
		content_sizes(&tree),
		[(NodeId(0), [400., 610.])],
		"the node scrolls as far as the absolute node that is furthest down"
	);
}

/// Creates `node`, an absolute node 24 dp wide and as tall as its parent.
fn absolute(writer: &mut BatchWriter, node: u32) {
	writer.create(NodeId(node), NodeKind::Container);
	set(writer, node, [
		Prop::Position(Position::Absolute),
		Prop::Width(Length::Dp(24.)),
		Prop::Height(Length::Fraction(1.)),
	]);
}

#[test]
fn a_node_that_lets_go_of_its_only_child_an_absolute_one_is_laid_out_without_it() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		for node in 0..3 {
			writer.create(NodeId(node), NodeKind::Container);
		}
		set(writer, 1, [Prop::Height(Length::Dp(8.))]);
		set(writer, 2, [Prop::Height(Length::Dp(8.))]);
		absolute(writer, 3);
		children(writer, 1, [3]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);

	apply(&mut tree, |writer| {
		children(writer, 1, []);
		writer.delete(NodeId(3));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 400., 16.], [0., 0., 400., 8.], [0., 8., 400., 8.]],
		"the node keeps its place before its sibling"
	);

	apply(&mut tree, |writer| {
		absolute(writer, 3);
		children(writer, 1, [3]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[3],
		[0., 0., 24., 8.],
		"a node made again under the id is laid out in the node"
	);
}

#[test]
fn a_root_and_an_overlay_can_let_go_of_an_absolute_child() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Overlay);
		absolute(writer, 2);
		absolute(writer, 3);
		children(writer, 1, [3]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);

	apply(&mut tree, |writer| {
		children(writer, 0, [1]);
		children(writer, 1, []);
		writer.delete(NodeId(2));
		writer.delete(NodeId(3));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree), [[0., 0., 400., 0.], [0., 0., 400., 800.]]);
}

#[test]
fn a_node_that_is_not_displayed_can_let_go_of_an_absolute_child() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Container);
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [Prop::Height(Length::Dp(8.))]);
		absolute(writer, 3);
		children(writer, 1, [2, 3]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);

	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Display(Display::None)]);
		children(writer, 1, [2]);
		writer.delete(NodeId(3));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree), [[0., 0., 400., 0.], [0.; 4], [0.; 4]]);
}

#[test]
fn a_node_inside_one_that_is_not_displayed_can_let_go_of_an_absolute_child() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		for node in 0..4 {
			writer.create(NodeId(node), NodeKind::Container);
		}
		set(writer, 3, [Prop::Height(Length::Dp(8.))]);
		absolute(writer, 4);
		children(writer, 2, [3, 4]);
		children(writer, 1, [2]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);

	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Display(Display::None)]);
		children(writer, 2, [3]);
		writer.delete(NodeId(4));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree), [
		[0., 0., 400., 0.],
		[0.; 4],
		[0.; 4],
		[0.; 4]
	]);
}

#[test]
fn an_absolute_node_inside_one_that_is_not_displayed_can_let_go_of_an_absolute_child() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(8.))]);
		absolute(writer, 2);
		absolute(writer, 3);
		children(writer, 2, [3]);
		children(writer, 1, [2]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);

	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Display(Display::None)]);
		children(writer, 2, []);
		writer.delete(NodeId(3));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree), [[0., 0., 400., 0.], [0.; 4], [0.; 4]]);
}

#[test]
fn a_node_and_its_absolute_child_can_change_places() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(8.))]);
		absolute(writer, 2);
		children(writer, 1, [2]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);

	apply(&mut tree, |writer| {
		children(writer, 1, []);
		children(writer, 0, [2]);
		children(writer, 2, [1]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 400., 0.], [0., 0., 24., 8.], [0., 0., 24., 0.]],
		"the absolute node takes no room in the root, and the node in it is as wide as it"
	);
}

#[test]
fn an_absolute_node_moved_to_an_earlier_sibling_is_rounded_where_it_is() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::MarginTop(Length::Dp(0.25))]);
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [Prop::MarginTop(Length::Dp(0.5))]);
		writer.create(NodeId(3), NodeKind::Container);
		set(writer, 3, [
			Prop::Position(Position::Absolute),
			Prop::Height(Length::Dp(1.5)),
		]);
		children(writer, 2, [3]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, no_text);

	apply(&mut tree, |writer| {
		children(writer, 2, []);
		children(writer, 1, [3]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[3][3],
		2.,
		"the node spans 0.25 to 1.75 pixels down the screen, which round to 0 and 2"
	);
}
