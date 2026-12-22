//! An `InteractiveText` sends the host its clickable and long-pressable ranges in UTF-16, and a
//! tap or a long press on one of them runs its listener with the index of the range.
#![expect(
	clippy::single_range_in_vec_init,
	reason = "`InteractiveText::on_click` takes a list of ranges, which some tests give one"
)]

mod batches;
mod support;

use std::mem;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, HostEvent, InlineAlignment, InlineElement, InlineImage,
	InteractiveTextExt, NodeId, SelectionConfig, StyledTextExt, TestApp,
};
use gpui::prelude::*;
use gpui::{AnyElement, Entity, InteractiveText, StyledText, Window, WindowOptions, div, px, size};

/// The element around [`TEXT`], which is the root.
const CARD: NodeId = NodeId(0);
const TEXT: NodeId = NodeId(1);

/// Renders a card that holds a text, and keeps what their listeners log.
struct Paragraph {
	build: fn(&mut Context<Paragraph>) -> AnyElement,
	log: Vec<String>,
}

impl Render for Paragraph {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(cx)
	}
}

/// A card that logs its clicks, around a text whose two mentions log theirs.
fn mentions(cx: &mut Context<Paragraph>) -> AnyElement {
	let entity = cx.entity();
	let text = InteractiveText::new("text", StyledText::new("hi @ann and @bo")).on_click(
		vec![3..7, 12..15],
		move |index, _, cx| {
			entity.update(cx, |paragraph, _| {
				paragraph.log.push(format!("range {index}"));
			});
		},
	);
	div()
		.id("card")
		.on_click(cx.listener(|paragraph, _, _, _| paragraph.log.push("card".into())))
		.child(text)
		.into_any_element()
}

fn open(app: &mut TestApp, build: fn(&mut Context<Paragraph>) -> AnyElement) -> Entity<Paragraph> {
	app.update(|cx| {
		let paragraph = cx.new(|_| Paragraph {
			build,
			log: Vec::new(),
		});
		let root = paragraph.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		paragraph
	})
}

/// What the listeners logged since the last call.
fn logged(app: &mut TestApp, paragraph: &Entity<Paragraph>) -> Vec<String> {
	app.update(|cx| paragraph.update(cx, |paragraph, _| mem::take(&mut paragraph.log)))
}

#[test]
fn a_tap_on_a_range_runs_the_listener_with_its_index_and_not_those_around_the_text() {
	let mut app = TestApp::new();
	let paragraph = open(&mut app, mentions);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Clickable(true))] }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"hi @ann and @bo\")), \
		 Set(ClickableRanges([TextRange { start: 3, end: 7 }, TextRange { start: 12, end: 15 }]))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.click_text(TEXT, 1);
	assert_eq!(logged(&mut app, &paragraph), ["range 1"]);
	app.click_text(TEXT, 0);
	app.click(CARD);
	assert_eq!(logged(&mut app, &paragraph), ["range 0", "card"]);
}

/// A text whose two mentions log their taps and their long presses.
fn held_mentions(cx: &mut Context<Paragraph>) -> AnyElement {
	let (clicks, holds) = (cx.entity(), cx.entity());
	InteractiveText::new("text", StyledText::new("hi @ann and @bo"))
		.on_click(vec![3..7, 12..15], move |index, _, cx| {
			clicks.update(cx, |paragraph, _| {
				paragraph.log.push(format!("range {index}"));
			});
		})
		.on_long_press(vec![12..15, 3..7], move |index, _, cx| {
			holds.update(cx, |paragraph, _| {
				paragraph.log.push(format!("held {index}"));
			});
		})
		.into_any_element()
}

#[test]
fn a_long_press_on_a_range_runs_the_long_press_listener_with_its_index_among_its_ranges() {
	let mut app = TestApp::new();
	let paragraph = open(&mut app, held_mentions);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Text }",
		"SetProps { node: NodeId(0), props: [Set(Text(\"hi @ann and @bo\")), \
		 Set(ClickableRanges([TextRange { start: 3, end: 7 }, TextRange { start: 12, end: 15 }])), \
		 Set(LongPressRanges([TextRange { start: 12, end: 15 }, TextRange { start: 3, end: 7 }]))] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.long_press_text(NodeId(0), 1);
	app.click_text(NodeId(0), 1);
	assert_eq!(logged(&mut app, &paragraph), ["held 1", "range 1"]);
}

#[test]
fn a_text_with_elements_in_its_ranges_is_sent_them_in_utf16_and_is_the_target_of_their_taps() {
	let mut app = TestApp::new();
	let paragraph = open(&mut app, |cx| {
		let entity = cx.entity();
		let badge = InlineElement::new(div().child("new"), size(px(40.), px(20.)))
			.align(InlineAlignment::Bottom);
		InteractiveText::new("text", StyledText::new("\u{e9} :new: posts"))
			.on_click(vec![3..8, 9..14], move |index, _, cx| {
				entity.update(cx, |paragraph, _| {
					paragraph.log.push(format!("range {index}"));
				});
			})
			.with_inline_elements([(3..8, badge)])
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"\u{e9} :new: posts\")), \
		 Set(TextRuns([TextRun { start: 2, end: 7, text_color: None, text_background: None, \
		 font_weight: None, font_italic: None, font_family: None, underline: None, \
		 strikethrough: None, image: Some(InlineImage { source: \"\", width: Some(40.0), \
		 height: 20.0, font_scaled: false, background: None, overlay: false, alignment: Bottom, stack: None }), \
		 brush: None, shadows: [], font_features: None, text_size: None, baseline_shift: None, \
		 letter_spacing: None }])), \
		 Set(ClickableRanges([TextRange { start: 2, end: 7 }, TextRange { start: 8, end: 13 }]))] }",
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(Width(Dp(40.0))), Set(Height(Dp(20.0))), \
		 Set(Position(Absolute)), Set(InlineAt(Some(2)))] }",
		"Create { node: NodeId(3), kind: Container }",
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"new\"))] }",
		"SetChildren { node: NodeId(3), children: [NodeId(4)] }",
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.click_text(TEXT, 1);
	assert_eq!(logged(&mut app, &paragraph), ["range 1"]);
}

#[test]
fn a_selection_action_runs_its_listener_with_the_selection_in_bytes_and_its_text() {
	let mut app = TestApp::new();
	let paragraph = open(&mut app, |cx| {
		let (looked_up, quoted) = (cx.entity(), cx.entity());
		let actions = SelectionConfig::new()
			.action("Look up", move |selected, _, cx| {
				looked_up.update(cx, |paragraph, _| {
					paragraph.log.push(format!("look up {}", selected.text));
				});
			})
			.action("Quote", move |selected, _, cx| {
				quoted.update(cx, |paragraph, _| {
					let range = &selected.range;
					paragraph
						.log
						.push(format!("quote {} at {range:?}", selected.text));
				});
			});
		// The wave is four bytes and two code units.
		StyledText::new("hi \u{1f44b} ann")
			.selection(actions)
			.into_any_element()
	});
	app.take_batches();

	app.choose_selection_action(NodeId(0), 1, 3..9);
	app.choose_selection_action(NodeId(0), 0, 0..2);
	assert_eq!(logged(&mut app, &paragraph), [
		"quote \u{1f44b} ann at 3..11",
		"look up hi"
	]);
}

#[test]
fn ranges_are_sent_in_utf16_in_the_order_they_were_given_whatever_images_the_text_has() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		// Two bytes that are one code unit, and four that are two.
		let wave = InlineImage::new("https://example.com/wave.png", size(px(20.), px(16.)));
		let styled =
			StyledText::new("\u{e9}\u{1f600}:wave: @ann").with_inline_images([(6..12, wave)]);
		InteractiveText::new("text", styled)
			.on_click(vec![13..17, 2..12, 0..6], |_, _, _| {})
			.into_any_element()
	});
	let ops = batches(&mut app).concat();
	let ranges = ops.iter().find_map(|op| {
		let (_, ranges) = op.split_once("Set(ClickableRanges(")?;
		ranges.split_once("))")
	});
	assert_eq!(
		ranges.map(|(ranges, _)| ranges),
		Some(
			"[TextRange { start: 10, end: 14 }, TextRange { start: 1, end: 9 }, \
			 TextRange { start: 0, end: 3 }]"
		)
	);
}

/// A text whose one range, all of it, logs the text.
fn naming(text: &'static str, cx: &mut Context<Paragraph>) -> AnyElement {
	let entity = cx.entity();
	InteractiveText::new("text", StyledText::new(text))
		.on_click(vec![0..text.len()], move |_, _, cx| {
			entity.update(cx, |paragraph, _| paragraph.log.push(text.into()));
		})
		.into_any_element()
}

#[test]
fn a_tap_made_before_a_batch_is_applied_runs_the_listener_of_the_text_that_was_tapped() {
	let mut app = TestApp::new();
	let paragraph = open(&mut app, |cx| naming("@ann", cx));
	app.take_batches();
	app.hold_acknowledgements();
	app.update(|cx| {
		paragraph.update(cx, |paragraph, cx| {
			paragraph.build = |cx| naming("@bo", cx);
			cx.notify();
		});
	});
	assert_eq!(
		batches(&mut app),
		[["SetProps { node: NodeId(0), props: [Set(Text(\"@bo\")), \
		  Set(ClickableRanges([TextRange { start: 0, end: 3 }]))] }"]],
		"the host has been sent the new text and still shows the old one"
	);

	app.click_text(NodeId(0), 0);
	assert_eq!(logged(&mut app, &paragraph), ["@ann"]);

	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});
	app.click_text(NodeId(0), 0);
	assert_eq!(logged(&mut app, &paragraph), ["@bo"]);
}

#[test]
fn ranges_that_a_render_drops_are_reset() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		InteractiveText::new("text", StyledText::new("@ann"))
			.on_click(vec![0..4], |_, _, _| {})
			.on_long_press(vec![0..4], |_, _, _| {})
			.into_any_element()
	});
	app.take_batches();
	support::show(&mut app, &screen, || {
		InteractiveText::new("text", StyledText::new("@ann")).into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(ClickableRanges), Reset(LongPressRanges)] }"
	]]);
}

#[test]
#[should_panic(expected = "invalid clickable range 1..2")]
fn a_range_that_ends_inside_a_character_is_refused() {
	let _ =
		InteractiveText::new("text", StyledText::new("\u{e9}")).on_click(vec![1..2], |_, _, _| {});
}

#[test]
#[should_panic(expected = "invalid long-pressable range 1..2")]
fn a_long_pressable_range_that_ends_inside_a_character_is_refused() {
	let _ = InteractiveText::new("text", StyledText::new("\u{e9}"))
		.on_long_press(vec![1..2], |_, _, _| {});
}

#[test]
#[should_panic(expected = "invalid clickable range 2..1")]
#[expect(
	clippy::reversed_empty_ranges,
	reason = "the range that the test gives is refused"
)]
fn a_range_that_starts_after_it_ends_is_refused() {
	let _ = InteractiveText::new("text", StyledText::new("abc")).on_click(vec![2..1], |_, _, _| {});
}
