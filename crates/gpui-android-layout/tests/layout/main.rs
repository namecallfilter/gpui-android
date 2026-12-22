//! Batches become frames, and a batch that would break the tree is refused.

mod borders;
mod flex;
mod frame_lengths;
mod grid;
mod images;
mod keyboard;
mod lists;
mod measure_cache;
mod native_views;
mod overlays;
mod safe_area;
mod shown;
mod stream_and_rounding;
mod support;
mod svgs;
mod text_inputs;
mod values;

use gpui_android_layout::{ApplyError, Constraint, Frame, LayoutTree, Size};
use gpui_android_wire::{
	DefiniteLength, Display, FlexDirection, Length, NodeId, NodeKind, Overflow, Prop, PropChange,
	PropId, RevealAt, Rgba, TextAlign, TextRun, TextRunsBuf,
};
use support::{
	DECORATION, LINE, SCREEN, Write, apply, children, content_sizes, frames, no_text, set, spring,
	text, try_apply, two_children,
};

fn frame(tree: &LayoutTree, node: u32) -> Frame {
	let found = tree.frames().find(|(id, _)| *id == NodeId(node));
	found.expect("the node exists").1
}

#[test]
fn block_children_stack_at_the_width_of_their_parent() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Width(Length::Dp(100.))]);
		writer.create(NodeId(1), NodeKind::Text);
		writer.create(NodeId(2), NodeKind::Text);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, text(15.));
	assert_eq!(
		frames(&tree),
		[[0., 0., 100., 80.], [0., 0., 100., 40.], [
			0., 40., 100., 40.
		]],
		"15 characters take two lines of a 100 pixel parent, and the parent is as tall as both \
		 texts"
	);
}

#[test]
fn text_is_measured_in_the_room_its_padding_leaves() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Width(Length::Dp(100.))]);
		writer.create(NodeId(1), NodeKind::Text);
		set(writer, 1, [Prop::PaddingLeft(DefiniteLength::Dp(50.))]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	let mut widths = Vec::new();
	tree.compute(SCREEN, |node, constraints| {
		widths.push(constraints.width);
		text(15.)(node, constraints)
	});
	assert_eq!(
		frame(&tree, 1),
		Frame {
			x: 0.,
			y: 0.,
			width: 100.,
			height: 60.
		},
		"15 characters take three lines of the 50 pixels beside the padding"
	);
	assert!(
		widths
			.iter()
			.all(|width| *width == Constraint::Exactly(50.)),
		"the text is never measured at the width of its whole box: {widths:?}"
	);

	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::Width(Length::Dp(20.))]);
	});
	widths.clear();
	tree.compute(SCREEN, |_, constraints| {
		widths.push(constraints.width);
		Size {
			width: 0.,
			height: LINE,
		}
	});
	assert!(
		widths.iter().all(|width| *width == Constraint::Exactly(0.)),
		"a box narrower than its padding leaves no room, not a negative one: {widths:?}"
	);
}

#[test]
fn a_flex_row_shares_what_its_padding_leaves_in_pixels_of_the_density() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Dp(150.)),
			Prop::Height(Length::Dp(50.)),
			Prop::PaddingLeft(DefiniteLength::Dp(10.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Width(Length::Dp(40.))]);
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [Prop::FlexGrow(1.)]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 300., 100.], [20., 0., 80., 100.], [
			100., 0., 200., 100.
		]],
		"a dp is two pixels, and the child that grows takes the rest of the row"
	);
}

#[test]
fn a_node_that_scrolls_fits_its_parent_and_its_children_keep_their_size() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::Width(Length::Fraction(1.)),
			Prop::Height(Length::Fraction(1.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [
			Prop::Height(Length::Dp(100.)),
			Prop::FlexShrink(0.),
		]);
		writer.create(NodeId(2), NodeKind::ScrollY);
		set(writer, 2, [
			Prop::FlexGrow(1.),
			Prop::OverflowY(Overflow::Hidden),
		]);
		for row in 3..6 {
			writer.create(NodeId(row), NodeKind::Container);
			set(writer, row, [Prop::Height(Length::Dp(400.))]);
		}
		children(writer, 2, [3, 4, 5]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[2..],
		[
			[0., 100., 400., 700.],
			[0., 0., 400., 400.],
			[0., 400., 400., 400.],
			[0., 800., 400., 400.]
		],
		"the node takes what the header leaves of the screen, and its rows run past its end"
	);
	assert_eq!(content_sizes(&tree), [(NodeId(2), [400., 1200.])]);
}

#[test]
fn a_node_that_scrolls_sideways_fits_its_parent_and_what_it_scrolls_is_as_tall_as_its_tallest_child()
 {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Row),
			Prop::Width(Length::Fraction(1.)),
			Prop::Height(Length::Fraction(1.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [
			Prop::Width(Length::Dp(100.)),
			Prop::FlexShrink(0.),
		]);
		writer.create(NodeId(2), NodeKind::ScrollX);
		set(writer, 2, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Row),
			Prop::FlexGrow(1.),
			Prop::OverflowX(Overflow::Hidden),
		]);
		for (chip, height) in [(3, 50.), (4, 20.), (5, 20.)] {
			writer.create(NodeId(chip), NodeKind::Container);
			set(writer, chip, [
				Prop::Width(Length::Dp(400.)),
				Prop::Height(Length::Dp(height)),
				Prop::FlexShrink(0.),
			]);
		}
		children(writer, 2, [3, 4, 5]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[2..],
		[
			[100., 0., 300., 800.],
			[0., 0., 400., 50.],
			[400., 0., 400., 20.],
			[800., 0., 400., 20.]
		],
		"the node takes what the header leaves of the screen, and its chips run past its end"
	);
	assert_eq!(content_sizes(&tree), [(NodeId(2), [1200., 50.])]);
}

#[test]
fn what_a_node_scrolls_ends_with_its_padding() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::ScrollY);
		set(writer, 0, [
			Prop::Height(Length::Dp(100.)),
			Prop::PaddingTop(DefiniteLength::Dp(10.)),
			Prop::PaddingRight(DefiniteLength::Dp(20.)),
			Prop::PaddingBottom(DefiniteLength::Dp(30.)),
			Prop::PaddingLeft(DefiniteLength::Dp(40.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(500.))]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(frame(&tree, 1), Frame {
		x: 80.,
		y: 20.,
		width: 280.,
		height: 1000.
	});
	assert_eq!(
		content_sizes(&tree),
		[(NodeId(0), [400., 1080.])],
		"the padding after the child is scrolled into view as the child is"
	);
}

#[test]
fn only_a_child_that_does_not_shrink_runs_past_the_end_of_a_flex_node_that_scrolls() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::ScrollX);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Fraction(1.)),
		]);
		for child in 1..4 {
			writer.create(NodeId(child), NodeKind::Container);
			set(writer, child, [Prop::Width(Length::Dp(300.))]);
		}
		children(writer, 0, [1, 2, 3]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		content_sizes(&tree),
		[(NodeId(0), [400., 0.])],
		"children that can shrink share the row, as they do in CSS"
	);

	apply(&mut tree, |writer| {
		for child in 1..4 {
			set(writer, child, [Prop::FlexShrink(0.)]);
		}
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(content_sizes(&tree), [(NodeId(0), [900., 0.])]);
	assert_eq!(frame(&tree, 0).width, 400.);
}

#[test]
fn a_flex_column_stacks_its_children() {
	let mut tree = two_children();
	apply(&mut tree, |writer| {
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::Width(Length::Fraction(1.)),
		]);
		set(writer, 1, [Prop::Height(Length::Dp(30.))]);
		set(writer, 2, [Prop::Height(Length::Dp(50.))]);
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(frame(&tree, 2), Frame {
		x: 0.,
		y: 30.,
		width: 400.,
		height: 50.
	});
}

#[test]
fn a_fraction_is_of_the_parent_and_for_the_root_of_the_space_available() {
	let mut tree = two_children();
	apply(&mut tree, |writer| {
		set(writer, 0, [
			Prop::Width(Length::Fraction(1.)),
			Prop::Height(Length::Fraction(1.)),
			Prop::PaddingTop(DefiniteLength::Fraction(0.25)),
		]);
		set(writer, 1, [
			Prop::Width(Length::Fraction(0.5)),
			Prop::Height(Length::Dp(10.)),
		]);
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[..2],
		[[0., 0., 400., 800.], [0., 100., 200., 10.]],
		"a padding fraction is of the parent's width on every side, as in CSS"
	);
}

#[test]
fn frames_are_whole_pixels() {
	let mut tree = LayoutTree::new(2.625);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::PaddingLeft(DefiniteLength::Dp(5.)),
			Prop::PaddingTop(DefiniteLength::Dp(5.)),
		]);
		writer.create(NodeId(1), NodeKind::Container);
		set(writer, 1, [Prop::Height(Length::Dp(5.))]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree),
		[[0., 0., 400., 26.], [13., 13., 387., 13.]],
		"5 dp is 13.125 pixels"
	);
}

#[test]
fn a_tree_with_no_bound_takes_the_size_of_its_content() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Text);
		writer.set_root(NodeId(0));
	});

	let mut asked = Vec::new();
	let unbounded = Size {
		width: None,
		height: None,
	};
	tree.compute(unbounded, |node, constraints| {
		asked.push((node, constraints));
		text(7.)(node, constraints)
	});
	assert_eq!(frames(&tree), [[0., 0., 70., 20.]]);
	assert!(
		asked.contains(&(NodeId(0), Size {
			width: Constraint::MaxContent,
			height: Constraint::MaxContent
		})),
		"the text was asked for its natural size: {asked:?}"
	);
}

#[test]
fn text_is_measured_again_only_when_what_it_measures_changed() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Text);
		set(writer, 1, [Prop::Text("hello")]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	let mut measured = 0;
	let mut count = |tree: &mut LayoutTree, characters| {
		measured = 0;
		tree.compute(SCREEN, |node, constraints| {
			measured += 1;
			text(characters)(node, constraints)
		});
		measured
	};
	assert!(count(&mut tree, 5.) > 0, "new text is measured");

	assert_eq!(count(&mut tree, 5.), 0, "nothing changed");

	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::Background(Rgba(0xff00_00ff))]);
		set(writer, 1, [
			Prop::Ripple(Some(Rgba(0x0000_0080))),
			Prop::TextColor(Rgba(0xff00_00ff)),
			Prop::TextAlign(TextAlign::Center),
			Prop::Underline(Some(DECORATION)),
			Prop::Strikethrough(Some(DECORATION)),
			Prop::TextBackground(Rgba(0xff00_00ff)),
			Prop::BorderColor(Rgba(0xff00_00ff)),
			Prop::Hidden(true),
		]);
	});
	assert_eq!(
		count(&mut tree, 5.),
		0,
		"how text is drawn does not change its size"
	);

	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Text("hello, world")]);
	});
	assert!(count(&mut tree, 12.) > 0, "other text has another size");
	assert_eq!(frame(&tree, 1).height, LINE);

	let mut runs = TextRunsBuf::default();
	runs.push(&TextRun {
		font_weight: Some(700.),
		..TextRun::new(0, 5)
	});
	let sized_by = [
		Prop::TextRuns(runs.as_runs()),
		Prop::TextSize(32.),
		Prop::FontWeight(700.),
		Prop::FontItalic(true),
		Prop::FontFamily("monospace"),
		Prop::LineHeight(2.),
		Prop::LetterSpacing(0.1),
		Prop::TextWrap(false),
		Prop::TextEllipsis(true),
		Prop::LineClamp(Some(2)),
	];
	for prop in sized_by {
		apply(&mut tree, |writer| set(writer, 1, [prop]));
		assert!(
			count(&mut tree, 12.) > 0,
			"text has another size once {prop:?} is set"
		);
	}
}

#[test]
fn a_reset_prop_is_back_at_its_default() {
	let mut tree = two_children();
	apply(&mut tree, |writer| {
		set(writer, 1, [
			Prop::Width(Length::Dp(50.)),
			Prop::Height(Length::Dp(10.)),
		]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frame(&tree, 1).width, 50.);

	apply(&mut tree, |writer| {
		writer.set_props(NodeId(1), [PropChange::Reset(PropId::Width)]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		frame(&tree, 1),
		Frame {
			x: 0.,
			y: 0.,
			width: 400.,
			height: 10.
		},
		"an automatic width fills the parent, and the height was not reset"
	);
}

#[test]
fn a_node_that_is_not_displayed_takes_no_space() {
	let mut tree = two_children();
	apply(&mut tree, |writer| {
		set(writer, 1, [
			Prop::Height(Length::Dp(30.)),
			Prop::Display(Display::None),
		]);
		set(writer, 2, [Prop::Height(Length::Dp(50.))]);
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1..], [[0., 0., 0., 0.], [0., 0., 400., 50.]]);
}

#[test]
fn children_are_laid_out_in_the_order_last_given() {
	let mut tree = two_children();
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Height(Length::Dp(30.))]);
		set(writer, 2, [Prop::Height(Length::Dp(50.))]);
		children(writer, 0, [2, 1]);
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(frame(&tree, 1).y, 50.);
	assert_eq!(frame(&tree, 2).y, 0.);
}

#[test]
fn a_removed_subtree_and_a_replaced_root_are_deleted_top_down() {
	let mut tree = two_children();
	apply(&mut tree, |writer| {
		writer.create(NodeId(3), NodeKind::Text);
		children(writer, 1, [3]);
	});

	apply(&mut tree, |writer| {
		children(writer, 0, [2]);
		writer.delete(NodeId(1));
		writer.delete(NodeId(3));
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree).len(), 2, "nodes 0 and 2 are left");

	apply(&mut tree, |writer| {
		writer.create(NodeId(1), NodeKind::Text);
		writer.set_root(NodeId(1));
		writer.delete(NodeId(0));
		writer.delete(NodeId(2));
	});
	tree.compute(SCREEN, text(4.));
	assert_eq!(
		tree.frames().collect::<Vec<_>>(),
		[(NodeId(1), Frame {
			x: 0.,
			y: 0.,
			width: 400.,
			height: LINE
		})],
		"the freed id was used again, and the new root is the tree"
	);
}

#[test]
fn an_empty_tree_has_no_frames() {
	let mut tree = LayoutTree::new(1.);
	tree.compute(SCREEN, no_text);
	assert_eq!(tree.frames().count(), 0);
}

#[test]
fn a_batch_that_would_break_the_tree_is_refused() {
	let node = NodeId;
	let cases: [(Write, ApplyError); 13] = [
		(
			|writer| writer.create(NodeId(1), NodeKind::Text),
			ApplyError::Exists { node: node(1) },
		),
		(
			|writer| writer.create(NodeId(4), NodeKind::Text),
			ApplyError::SparseId { node: node(4) },
		),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::Text);
				children(writer, 3, []);
			},
			ApplyError::NotAContainer {
				node: node(3),
				kind: NodeKind::Text,
			},
		),
		(
			|writer| writer.scroll_to(NodeId(1), 0., 10.),
			ApplyError::NotAScroll {
				node: node(1),
				kind: NodeKind::Container,
			},
		),
		(
			|writer| writer.animate_scroll_to(NodeId(1), 0., 10., spring()),
			ApplyError::NotAScroll {
				node: node(1),
				kind: NodeKind::Container,
			},
		),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::ScrollY);
				children(writer, 0, [1, 2, 3]);
				writer.scroll_to_node(NodeId(3), NodeId(2), RevealAt::Nearest, RevealAt::Nearest);
			},
			ApplyError::NotInScroll {
				node: node(3),
				target: node(2),
			},
		),
		(
			|writer| children(writer, 1, [2]),
			ApplyError::ChildHasParent {
				parent: node(1),
				child: node(2),
			},
		),
		(
			|writer| children(writer, 0, [1, 1]),
			ApplyError::ChildHasParent {
				parent: node(0),
				child: node(1),
			},
		),
		(|writer| children(writer, 1, [0]), ApplyError::Cycle {
			parent: node(1),
			child: node(0),
		}),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::Container);
				writer.create(NodeId(4), NodeKind::Container);
				writer.create(NodeId(5), NodeKind::Container);
				children(writer, 3, [4]);
				children(writer, 4, [5]);
				children(writer, 5, [3]);
			},
			ApplyError::Cycle {
				parent: node(5),
				child: node(3),
			},
		),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::Container);
				children(writer, 3, [0]);
			},
			ApplyError::ChildIsRoot {
				parent: node(3),
				child: node(0),
			},
		),
		(
			|writer| writer.set_root(NodeId(1)),
			ApplyError::RootHasParent { node: node(1) },
		),
		(
			|writer| writer.delete(NodeId(1)),
			ApplyError::DeletedInUse { node: node(1) },
		),
	];
	for (write, error) in cases {
		assert_eq!(try_apply(&mut two_children(), write), Err(error));
	}
}

#[test]
fn a_batch_that_names_a_node_that_does_not_exist_is_refused() {
	let writes: [Write; 10] = [
		|writer| writer.set_root(NodeId(3)),
		|writer| writer.focus(NodeId(3)),
		|writer| writer.blur(NodeId(3)),
		|writer| writer.finish_activity(NodeId(3)),
		|writer| writer.attach_again(NodeId(3)),
		|writer| writer.request_frame(NodeId(3)),
		|writer| writer.request_drawn(NodeId(3)),
		|writer| writer.set_system_bar_icons(NodeId(3), None, None),
		|writer| writer.set_props(NodeId(3), [PropChange::Reset(PropId::Width)]),
		|writer| children(writer, 0, [1, 3]),
	];
	for write in writes {
		assert_eq!(
			try_apply(&mut two_children(), write),
			Err(ApplyError::Missing { node: NodeId(3) })
		);
	}
}

#[test]
fn a_node_left_outside_the_tree_is_refused_at_the_end_of_the_batch() {
	let detached: [(Write, u32); 4] = [
		(|writer| writer.create(NodeId(3), NodeKind::Text), 3),
		(|writer| children(writer, 0, [1]), 2),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::Text);
				writer.set_root(NodeId(3));
			},
			0,
		),
		(
			|writer| {
				writer.create(NodeId(3), NodeKind::Text);
				children(writer, 1, [3]);
				children(writer, 0, [2]);
				writer.delete(NodeId(1));
			},
			3,
		),
	];
	for (write, node) in detached {
		assert_eq!(
			try_apply(&mut two_children(), write),
			Err(ApplyError::Detached { node: NodeId(node) })
		);
	}

	let mut tree = two_children();
	apply(&mut tree, |writer| {
		children(writer, 0, []);
		children(writer, 0, [2, 1]);
	});
	tree.compute(SCREEN, no_text);
	assert_eq!(
		tree.frames().count(),
		3,
		"a node may be out of the tree in the middle of a batch"
	);
}

#[test]
fn a_tree_cannot_be_deleted_from_under_its_root() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Text);
		writer.set_root(NodeId(0));
	});
	assert_eq!(
		try_apply(&mut tree, |writer| writer.delete(NodeId(0))),
		Err(ApplyError::DeletedInUse { node: NodeId(0) })
	);
}

#[test]
fn a_batch_leaves_no_node_laid_out() {
	let mut tree = two_children();
	tree.compute(SCREEN, no_text);
	apply(&mut tree, |writer| {
		children(writer, 0, [1]);
		writer.delete(NodeId(2));
	});

	assert_eq!(frames(&tree), [[0.; 4]; 0]);
	assert_eq!(content_sizes(&tree), []);
}
