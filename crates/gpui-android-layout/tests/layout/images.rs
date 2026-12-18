//! An image node is as large as its style makes it, and where that is auto, as the image the host
//! has loaded for it.

use gpui_android_layout::{LayoutTree, Size};
use gpui_android_wire::{AlignItems, Display, Length, NodeId, NodeKind, Prop, PropChange, PropId};

use crate::support::{SCREEN, apply, children, frames, no_text, set};

/// The size of the image in these tests, in its own pixels.
const IMAGE: Size<f32> = Size {
	width: 40.,
	height: 20.,
};

/// A row whose one child is the image node 1, which has `props`, at two pixels to the dp. A row
/// leaves a child as wide as the child's style makes it.
fn image<const N: usize>(props: [Prop<'_>; N]) -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Dp(100.)),
			Prop::Height(Length::Dp(100.)),
		]);
		writer.create(NodeId(1), NodeKind::Image);
		set(writer, 1, props);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});
	tree
}

/// The width and the height of the image node once the tree is laid out.
fn size(tree: &mut LayoutTree) -> [f32; 2] {
	tree.compute(SCREEN, no_text);
	let [_, _, width, height] = frames(tree)[1];
	[width, height]
}

#[test]
fn an_image_is_as_large_as_its_style_until_the_host_has_loaded_it() {
	let mut tree = image([Prop::Width(Length::Dp(30.))]);
	assert_eq!(
		size(&mut tree),
		[60., 200.],
		"the image is not loaded, so the node is as high as the row stretches it"
	);
}

#[test]
fn an_image_with_no_size_of_its_own_gives_each_of_its_pixels_a_dp() {
	let mut tree = image([]);
	assert_eq!(size(&mut tree), [0., 200.], "nothing is loaded yet");

	assert!(
		tree.set_image_size(NodeId(1), IMAGE),
		"the node had no image, so the tree is to be laid out again"
	);
	assert_eq!(
		size(&mut tree),
		[80., 40.],
		"40 by 20 image pixels are 40 by 20 dp, at two pixels to the dp"
	);
}

#[test]
fn an_image_with_one_length_keeps_its_ratio() {
	let mut tree = image([Prop::Width(Length::Dp(10.))]);
	tree.set_image_size(NodeId(1), IMAGE);
	assert_eq!(
		size(&mut tree),
		[20., 10.],
		"the image is twice as wide as it is high"
	);

	let mut tree = image([Prop::Height(Length::Dp(40.))]);
	tree.set_image_size(NodeId(1), IMAGE);
	assert_eq!(size(&mut tree), [160., 80.]);
}

#[test]
fn an_image_with_a_width_and_a_height_has_them() {
	let mut tree = image([Prop::Width(Length::Dp(10.)), Prop::Height(Length::Dp(30.))]);
	assert!(
		!tree.set_image_size(NodeId(1), IMAGE),
		"the image gives the node no size, so the tree is not laid out again for it"
	);
	assert_eq!(size(&mut tree), [20., 60.]);
}

#[test]
fn an_image_beside_a_fraction_is_as_long_as_it_is() {
	let mut tree = image([Prop::Width(Length::Fraction(0.5))]);
	tree.set_image_size(NodeId(1), IMAGE);
	assert_eq!(
		size(&mut tree),
		[100., 40.],
		"as in GPUI, only a length in pixels gives the other axis the image's ratio"
	);
}

#[test]
fn an_image_takes_the_place_of_a_length_that_is_reset() {
	let mut tree = image([Prop::Width(Length::Dp(10.))]);
	tree.set_image_size(NodeId(1), IMAGE);
	apply(&mut tree, |writer| {
		writer.set_props(NodeId(1), [PropChange::Reset(PropId::Width)]);
	});
	assert_eq!(size(&mut tree), [80., 40.]);

	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Height(Length::Dp(5.))]);
	});
	assert_eq!(
		size(&mut tree),
		[20., 10.],
		"the width is auto and not the image's, which took its place"
	);
}

#[test]
fn an_image_node_that_is_given_a_source_has_no_image_until_the_host_has_loaded_that_one() {
	for change in [
		PropChange::Set(Prop::ImageSource("other.png")),
		PropChange::Reset(PropId::ImageSource),
	] {
		let mut tree = image([Prop::ImageSource("one.png")]);
		tree.set_image_size(NodeId(1), IMAGE);
		apply(&mut tree, |writer| writer.set_props(NodeId(1), [change]));
		assert_eq!(
			size(&mut tree),
			[0., 200.],
			"{change:?} leaves the node the size of its style"
		);
		assert!(
			tree.set_image_size(NodeId(1), IMAGE),
			"the node has no image, so one of the size it had before gives it another size"
		);
	}
}

#[test]
fn an_image_keeps_its_size_through_the_props_that_are_not_its_source() {
	let mut tree = image([]);
	tree.set_image_size(NodeId(1), IMAGE);
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Grayscale(true), Prop::Text("words")]);
	});
	assert_eq!(size(&mut tree), [80., 40.]);
}

#[test]
fn an_image_of_the_size_the_node_has_does_not_ask_for_a_layout() {
	let mut tree = image([]);
	tree.set_image_size(NodeId(1), IMAGE);
	assert!(!tree.set_image_size(NodeId(1), IMAGE));
	let larger = Size {
		width: 50.,
		height: 20.,
	};
	assert!(tree.set_image_size(NodeId(1), larger));
	assert_eq!(size(&mut tree), [100., 40.]);
}

#[test]
fn an_image_is_as_large_as_what_takes_its_place_until_the_host_has_loaded_it() {
	let mut tree = image([Prop::AlignSelf(Some(AlignItems::Start))]);
	apply(&mut tree, |writer| {
		writer.create(NodeId(2), NodeKind::Container);
		set(writer, 2, [
			Prop::Width(Length::Dp(30.)),
			Prop::Height(Length::Dp(10.)),
		]);
		children(writer, 1, [2]);
	});
	assert_eq!(size(&mut tree), [60., 20.]);

	assert!(tree.set_image_size(NodeId(1), IMAGE));
	assert_eq!(size(&mut tree), [80., 40.]);
}

#[test]
#[should_panic(expected = "a host loads an image only for an image node")]
fn only_an_image_node_is_given_the_size_of_an_image() {
	let mut tree = image([]);
	tree.set_image_size(NodeId(0), IMAGE);
}

#[test]
fn an_image_that_has_no_size_gives_its_node_none() {
	let mut tree = image([Prop::Width(Length::Dp(30.))]);
	tree.set_image_size(NodeId(1), IMAGE);
	assert_eq!(size(&mut tree), [60., 30.]);

	let no_size = Size {
		width: -1.,
		height: -1.,
	};
	assert!(
		tree.set_image_size(NodeId(1), no_size),
		"the node had the height of the image before"
	);
	assert_eq!(size(&mut tree), [60., 200.]);

	tree.set_image_size(NodeId(1), IMAGE);
	let no_height = Size {
		width: 40.,
		height: 0.,
	};
	tree.set_image_size(NodeId(1), no_height);
	assert_eq!(
		size(&mut tree),
		[60., 200.],
		"an image with no height has no size"
	);
}
