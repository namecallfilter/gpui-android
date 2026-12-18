//! A native view node is as large as its style makes it, and is measured by the host along each
//! axis that its style and its parent leave open, with the length of the other if the layout has
//! decided it. It has no children.

use std::cell::Cell;

use gpui_android_layout::{ApplyError, Constraint, Insets, LayoutTree, Size};
use gpui_android_wire::{AlignItems, DefiniteLength, Display, Length, NodeId, NodeKind, Prop};

use crate::support::{SCREEN, apply, children, content_sizes, frames, no_text, set, try_apply};

/// Measures every native view as twice as wide as it is high, and 30 pixels high where its width
/// is not decided.
fn wide(_: NodeId, constraints: Size<Constraint>) -> Size<f32> {
	match constraints.width {
		Constraint::Exactly(width) => Size {
			width,
			height: width / 2.,
		},
		_ => Size {
			width: 60.,
			height: 30.,
		},
	}
}

/// A container laid out as `display`, with a view 100 dp wide at a ratio of 2 and one 30 by 40 dp.
fn styled(display: Display) -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Display(display)]);
		writer.create(NodeId(1), NodeKind::NativeView);
		set(writer, 1, [
			Prop::NativeViewName("player"),
			Prop::Width(Length::Dp(100.)),
			Prop::AspectRatio(Some(2.)),
		]);
		writer.create(NodeId(2), NodeKind::NativeView);
		set(writer, 2, [
			Prop::Width(Length::Dp(30.)),
			Prop::Height(Length::Dp(40.)),
		]);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree
}

#[test]
fn a_native_view_that_its_style_sizes_is_not_measured() {
	let mut tree = styled(Display::Block);
	tree.compute(SCREEN, no_text);
	assert_eq!(frames(&tree)[1..], [[0., 0., 200., 100.], [
		0., 100., 60., 80.
	]]);
}

#[test]
fn a_native_view_that_its_style_sizes_keeps_that_size_in_a_flex_row_whatever_it_measures() {
	let mut tree = styled(Display::Flex);
	// A flex row asks how small what an item shows can be, which here is more than the item.
	tree.compute(SCREEN, |_, _| Size {
		width: 1000.,
		height: 1000.,
	});
	assert_eq!(frames(&tree)[1..], [[0., 0., 200., 100.], [
		200., 0., 60., 80.
	]]);
}

#[test]
fn a_native_view_is_measured_exactly_along_the_axis_the_layout_decides() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Width(Length::Dp(400.))]);
		writer.create(NodeId(1), NodeKind::NativeView);
		set(writer, 1, [
			Prop::NativeViewName("player"),
			Prop::PaddingLeft(DefiniteLength::Dp(40.)),
		]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	let mut asked = Vec::new();
	tree.compute(SCREEN, |node, constraints| {
		asked.push(constraints.width);
		wide(node, constraints)
	});
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 400., 180.],
		"the block makes the view as wide as itself, and the view is as high as it measures at \
		 the width its padding leaves"
	);
	assert!(
		asked
			.iter()
			.all(|width| *width == Constraint::Exactly(360.)),
		"the view is measured at the width its padding leaves: {asked:?}"
	);
}

#[test]
fn a_native_view_at_the_root_is_measured_exactly_along_the_axis_its_style_decides() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::NativeView);
		// taffy decides the size of a root from its style itself only if the root is a block.
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Dp(100.)),
		]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, wide);
	assert_eq!(
		frames(&tree)[0],
		[0., 0., 200., 100.],
		"the view is as high as it measures at exactly the 200 pixels its style gives it"
	);
}

#[test]
fn a_native_view_shows_its_view_inside_its_padding_and_its_border() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::NativeView);
		set(writer, 1, [
			Prop::NativeViewName("player"),
			Prop::PaddingTop(DefiniteLength::Dp(4.)),
			Prop::PaddingLeft(DefiniteLength::Fraction(0.1)),
			Prop::BorderTopWidth(3.),
			Prop::BorderLeftWidth(1.),
			Prop::BorderBottomWidth(2.),
		]);
		writer.create(NodeId(2), NodeKind::NativeView);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, wide);

	let insets: Vec<_> = tree.insets().collect();
	assert_eq!(insets, [
		(NodeId(1), Insets {
			top: 14.,
			right: 0.,
			bottom: 4.,
			left: 42.,
		}),
		(NodeId(2), Insets::default()),
	]);
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 400., 197.],
		"the view is measured in the 358 pixels that the padding and the border leave"
	);
}

#[test]
fn a_native_view_that_nothing_sizes_is_as_large_as_it_measures() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::AlignItems(Some(AlignItems::Start)),
		]);
		writer.create(NodeId(1), NodeKind::NativeView);
		set(writer, 1, [Prop::NativeViewName("label")]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	let mut asked = Vec::new();
	tree.compute(SCREEN, |node, constraints| {
		asked.push(constraints);
		wide(node, constraints)
	});
	assert_eq!(frames(&tree)[1], [0., 0., 60., 30.]);
	assert!(
		asked.contains(&Size {
			width: Constraint::MaxContent,
			height: Constraint::AtMost(800.)
		}),
		"the view is asked how wide it is, in the height of the screen: {asked:?}"
	);
}

#[test]
fn a_flex_row_does_not_shrink_a_native_view_below_what_it_measures() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Dp(400.)),
		]);
		writer.create(NodeId(1), NodeKind::NativeView);
		writer.create(NodeId(2), NodeKind::NativeView);
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	// Each view is 300 pixels wide in the room for it, or as wide as the room is if it is narrower.
	tree.compute(SCREEN, |_, constraints| Size {
		width: match constraints.width {
			Constraint::Exactly(width) => width,
			Constraint::AtMost(room) => room.min(300.),
			Constraint::MinContent | Constraint::MaxContent => 300.,
		},
		height: 30.,
	});
	assert_eq!(frames(&tree)[1..], [[0., 0., 300., 30.], [
		300., 0., 300., 30.
	]]);
}

#[test]
fn a_native_view_is_measured_again_when_what_it_shows_changes() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::AlignItems(Some(AlignItems::Start)),
		]);
		writer.create(NodeId(1), NodeKind::NativeView);
		set(writer, 1, [Prop::NativeViewName("label")]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	let measured = Cell::new(30.);
	let measure = |_: NodeId, _: Size<Constraint>| Size {
		width: 60.,
		height: measured.get(),
	};
	tree.compute(SCREEN, measure);

	measured.set(50.);
	tree.compute(SCREEN, measure);
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 60., 30.],
		"the view is not measured again until the host says it changed"
	);

	tree.measure_again(NodeId(1));
	tree.measure_again(NodeId(9));
	tree.compute(SCREEN, measure);
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 60., 50.],
		"a node that is gone has nothing to measure again"
	);

	measured.set(70.);
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::NativeViewName("other")]);
	});
	tree.compute(SCREEN, measure);
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 60., 70.],
		"a view that another factory makes is measured again"
	);
}

#[test]
fn a_native_view_has_no_children() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::NativeView);
		writer.set_root(NodeId(0));
	});
	let refused = try_apply(&mut tree, |writer| {
		writer.create(NodeId(1), NodeKind::Container);
		children(writer, 0, [1]);
	});
	assert_eq!(
		refused,
		Err(ApplyError::NotAContainer {
			node: NodeId(0),
			kind: NodeKind::NativeView
		})
	);
}

#[test]
fn a_native_view_does_not_scroll() {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::NativeView);
		writer.set_root(NodeId(0));
	});
	tree.compute(SCREEN, wide);
	assert_eq!(
		content_sizes(&tree),
		[],
		"a native view has nothing to scroll"
	);

	let refused = try_apply(&mut tree, |writer| writer.scroll_to(NodeId(0), 0., 10.));
	assert_eq!(
		refused,
		Err(ApplyError::NotAScroll {
			node: NodeId(0),
			kind: NodeKind::NativeView
		})
	);
}
