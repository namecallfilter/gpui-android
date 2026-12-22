//! An element in the place of a part of a text reaches the host as a box of its size after the
//! text, in a node that holds both, which the host draws where the text draws an image that draws
//! nothing in the place of the part.

mod batches;
mod support;

use gpui::android::{InlineElement, InlineImage, StyledTextExt, TestApp};
use gpui::prelude::*;
use gpui::{AnyElement, StyledText, div, px, size};

/// `text` with a badge in the place of its part in brackets.
fn badged(text: &str) -> AnyElement {
	let start = text.find('[').expect("the text has a part in brackets");
	let end = text.find(']').expect("the part in brackets ends") + 1;
	let badge = InlineElement::new(div().child("new"), size(px(40.), px(20.)));
	StyledText::new(text.to_owned())
		.with_inline_elements([(start..end, badge)])
		.into_any_element()
}

#[test]
fn an_inline_element_is_a_box_of_its_size_where_the_text_draws_an_image_of_nothing() {
	let mut app = TestApp::new();
	// The emoji is four bytes and two UTF-16 code units.
	support::open(&mut app, || badged("A \u{1f600} [new] one"));
	let none = "text_color: None, text_background: None, font_weight: None, font_italic: None, \
	            font_family: None, underline: None, strikethrough: None";
	assert_eq!(batches::batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }".to_owned(),
		"Create { node: NodeId(1), kind: Text }".to_owned(),
		format!(
			"SetProps {{ node: NodeId(1), props: [Set(Text(\"A \u{1f600} [new] one\")), \
			 Set(TextRuns([TextRun {{ start: 5, end: 10, {none}, image: Some(InlineImage {{ \
			 source: \"\", width: Some(40.0), height: 20.0, font_scaled: false, background: None, \
			 overlay: false, alignment: Center, stack: None }}), brush: None, shadows: [], \
			 font_features: None, text_size: None, baseline_shift: None, letter_spacing: None }}]))] }}"
		),
		"Create { node: NodeId(2), kind: Container }".to_owned(),
		"SetProps { node: NodeId(2), props: [Set(Width(Dp(40.0))), Set(Height(Dp(20.0))), \
		 Set(Position(Absolute)), Set(InlineAt(Some(5)))] }"
			.to_owned(),
		"Create { node: NodeId(3), kind: Container }".to_owned(),
		"Create { node: NodeId(4), kind: Text }".to_owned(),
		"SetProps { node: NodeId(4), props: [Set(Text(\"new\"))] }".to_owned(),
		"SetChildren { node: NodeId(3), children: [NodeId(4)] }".to_owned(),
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }".to_owned(),
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }".to_owned(),
		"SetRoot { node: NodeId(0) }".to_owned(),
	]]);
}

#[test]
fn inline_elements_in_any_order_take_their_places_among_the_text_s_inline_images() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		let image = |source| InlineImage::new(source, size(px(40.), px(20.)));
		let element = |label| InlineElement::new(div().child(label), size(px(40.), px(20.)));
		StyledText::new(":a: [b] :c: [d]")
			.with_inline_images([
				(0..3, image("file:///a.png")),
				(8..11, image("file:///c.png")),
			])
			.with_inline_elements([(12..15, element("d")), (4..7, element("b"))])
			.into_any_element()
	});
	let ops = batches::batches(&mut app).concat();
	let runs = ops
		.iter()
		.find(|op| op.contains("TextRuns"))
		.expect("the text has runs");
	let sources: Vec<&str> = runs
		.match_indices("source: \"")
		.map(|(at, prefix)| {
			let source = &runs[at + prefix.len()..];
			&source[..source.find('"').expect("a source ends")]
		})
		.collect();
	assert_eq!(
		sources,
		["file:///a.png", "", "file:///c.png", ""],
		"{runs}"
	);
	let at: Vec<&str> = ops
		.iter()
		.filter_map(|op| op.split("Set(InlineAt(").nth(1))
		.collect();
	assert_eq!(at, ["Some(12)))] }", "Some(4)))] }"]);
}

#[test]
#[should_panic(expected = "invalid inline image 2..5")]
fn an_inline_element_over_an_inline_image_panics() {
	let image = InlineImage::new("file:///a.png", size(px(40.), px(20.)));
	let element = InlineElement::new(div().child("b"), size(px(40.), px(20.)));
	let _ = StyledText::new(":a: [b]")
		.with_inline_images([(0..3, image)])
		.with_inline_elements([(2..5, element)]);
}

#[test]
fn a_box_is_moved_to_the_new_place_of_its_part_when_the_text_before_it_changes() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || badged("A [new] one"));
	batches::batches(&mut app);
	support::show(&mut app, &screen, || badged("A longer [new] one"));
	let ops = batches::batches(&mut app).concat();
	assert!(
		ops.contains(&"SetProps { node: NodeId(2), props: [Set(InlineAt(Some(9)))] }".to_owned()),
		"{ops:#?}"
	);
}
