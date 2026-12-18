//! An SVG node is as large as its style makes it, whatever the size of its SVG, and has no
//! children.

use gpui_android_layout::{ApplyError, LayoutTree};
use gpui_android_wire::{Display, Length, NodeId, NodeKind, Prop};

use crate::support::{SCREEN, apply, children, frames, no_text, set, try_apply};

const STAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300"/>"#;

#[test]
fn an_svg_is_as_large_as_its_style_makes_it_and_has_no_children() {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [
			Prop::Display(Display::Flex),
			Prop::Width(Length::Dp(100.)),
			Prop::Height(Length::Dp(100.)),
		]);
		writer.create(NodeId(1), NodeKind::Svg);
		set(writer, 1, [
			Prop::Width(Length::Dp(30.)),
			Prop::SvgDocument(STAR),
		]);
		children(writer, 0, [1]);
		writer.set_root(NodeId(0));
	});

	tree.compute(SCREEN, no_text);
	assert_eq!(
		frames(&tree)[1],
		[0., 0., 60., 200.],
		"the node is not measured, and the row stretches it"
	);

	let refused = try_apply(&mut tree, |writer| {
		writer.create(NodeId(2), NodeKind::Container);
		children(writer, 1, [2]);
	});
	assert_eq!(
		refused,
		Err(ApplyError::NotAContainer {
			node: NodeId(1),
			kind: NodeKind::Svg
		})
	);
}
