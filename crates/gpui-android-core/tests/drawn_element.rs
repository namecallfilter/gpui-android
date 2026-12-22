//! What an element that draws around its content sends the host, and when.

mod support;

use std::time::Duration;

use gpui::android::prelude::*;
use gpui::android::{Animated, BlendMode, CubicBezier, TestApp, Timing};
use gpui::prelude::*;
use gpui::{AnyElement, Bounds, Div, Hsla, Pixels, Window, blue, canvas, div, fill, px, red};
use gpui_android_wire::{Batch, Command, DisplayList, NodeId, Op, Prop, PropChange, PropId};

/// A drawing around content: the size it is for, and its commands.
type Drawing = (f32, f32, Vec<String>);

/// The drawings that the batches submitted since the last call set or reset, with their nodes.
fn drawings(app: &mut TestApp) -> Vec<(NodeId, Option<Drawing>)> {
	let mut drawings = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				match change {
					PropChange::Set(Prop::ContentDrawing(list)) => {
						drawings.push((node, list.map(drawing)));
					}
					PropChange::Reset(PropId::ContentDrawing) => drawings.push((node, None)),
					_ => {}
				}
			}
		}
	}
	drawings
}

fn drawing(list: DisplayList<'_>) -> Drawing {
	let commands = list.commands().map(|command| match command {
		Command::Quad(quad) if quad.background.0 == 0xff00_00ff => "red".to_owned(),
		Command::Quad(quad) if quad.background.0 == 0x0000_ffff => "blue".to_owned(),
		Command::Blend(mode) => format!("{mode:?}"),
		Command::Layer { .. } => "Layer".to_owned(),
		command => format!("{command:?}"),
	});
	(list.width(), list.height(), commands.collect())
}

fn sent(width: f32, height: f32, commands: &[&str]) -> Drawing {
	let commands = commands.iter().map(|&command| command.to_owned());
	(width, height, commands.collect())
}

fn paint(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
	window.paint_quad(fill(bounds, color));
}

/// An element that fills one 100 by 50, with a drawing behind it and one over it.
fn filling() -> AnyElement {
	div()
		.w(px(100.))
		.h(px(50.))
		.child(
			div()
				.size_full()
				.draw_behind(|bounds, window, _| paint(bounds, red(), window))
				.draw_over(|bounds, window, _| paint(bounds, blue(), window)),
		)
		.into_any_element()
}

#[test]
fn an_element_with_an_absolute_size_is_drawn_around_in_the_render_that_adds_it() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.w(px(40.))
			.h(px(30.))
			.draw_over(|bounds, window, _| paint(bounds, blue(), window))
			.draw_behind(|bounds, window, _| paint(bounds, red(), window))
			.into_any_element()
	});
	let shown = Some(sent(40., 30., &["red", "Content", "blue"]));
	assert_eq!(drawings(&mut app), [(NodeId(0), shown)]);

	support::show(&mut app, &screen, || {
		div().w(px(40.)).h(px(30.)).into_any_element()
	});
	assert_eq!(drawings(&mut app), [(NodeId(0), None)]);
}

#[test]
fn an_element_sized_by_layout_shows_only_its_content_until_the_host_reports_its_size() {
	let mut app = TestApp::new();
	support::open(&mut app, filling);
	let element = NodeId(1);
	assert_eq!(drawings(&mut app), [(
		element,
		Some(sent(0., 0., &["Content"]))
	)]);

	app.canvas_size(element, 100., 50.);
	let shown = Some(sent(100., 50., &["red", "Content", "blue"]));
	assert_eq!(drawings(&mut app), [(element, shown)]);

	app.canvas_size(element, 100., 50.);
	assert_eq!(drawings(&mut app), []);
}

#[test]
fn content_that_a_drawing_places_is_not_shown_before_its_size_is_known() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.draw_with_content(|content, _, window, _| content.paint(window))
			.into_any_element()
	});
	assert_eq!(drawings(&mut app), [(NodeId(0), Some(sent(0., 0., &[])))]);

	app.canvas_size(NodeId(0), 100., 50.);
	let shown = Some(sent(100., 50., &["Content"]));
	assert_eq!(drawings(&mut app), [(NodeId(0), shown)]);
}

#[test]
fn a_blend_mode_takes_content_with_the_drawings_around_it_as_one_picture() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.w(px(40.))
			.h(px(30.))
			.draw_behind(|bounds, window, _| paint(bounds, red(), window))
			.draw_with_content(|content, _, window, _| {
				content.paint(window);
				window.with_blend_mode(BlendMode::Multiply, |window| content.paint(window));
			})
			.into_any_element()
	});
	let shown = Some(sent(40., 30., &[
		"red", "Content", "Multiply", "Layer", "red", "Content", "End", "End",
	]));
	assert_eq!(drawings(&mut app), [(NodeId(0), shown)]);
}

#[test]
fn a_canvas_that_is_drawn_over_is_drawn_again_with_the_drawing_at_a_new_size() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		canvas(
			|_, _, _| (),
			|bounds, (), window, _| paint(bounds, red(), window),
		)
		.size_full()
		.draw_over(|bounds, window, _| paint(bounds, blue(), window))
		.into_any_element()
	});
	app.take_batches();

	app.canvas_size(NodeId(0), 100., 50.);
	let batches = app.take_batches();
	let [batch] = batches.as_slice() else {
		panic!("the canvas is rendered once, not {} times", batches.len());
	};
	let batch = Batch::parse(batch).expect("the engine writes well-formed batches");
	let Some(Op::SetProps { props, .. }) = batch.ops().next() else {
		panic!("the batch sets the canvas's props");
	};
	let mut lists = props.map(|change| match change {
		PropChange::Set(Prop::DisplayList(list) | Prop::ContentDrawing(Some(list))) => {
			drawing(list)
		}
		change => panic!("the canvas sets only its drawings, not {change:?}"),
	});
	assert_eq!(lists.next(), Some(sent(100., 50., &["Content", "blue"])));
	assert_eq!(lists.next(), Some(sent(100., 50., &["red"])));
	assert_eq!(lists.next(), None);
}

#[test]
fn a_transition_of_a_drawing_moves_the_one_around_an_elements_content() {
	fn moved() -> Div {
		let timing = Timing::tween(Duration::from_millis(100), CubicBezier::LINEAR);
		div().size(px(40.)).transition(Animated::Drawing, timing)
	}
	let mut app = TestApp::new();
	let moves = |app: &mut TestApp| {
		let batches = app.take_batches();
		let batch = Batch::parse(&batches[0]).expect("the engine writes well-formed batches");
		let mut ops = batch.ops().map(|op| format!("{op:?}"));
		ops.any(|op| op.contains("Transition { prop: ContentDrawing"))
	};
	support::open(&mut app, || {
		moved()
			.draw_over(|bounds, window, _| paint(bounds, blue(), window))
			.into_any_element()
	});
	assert!(moves(&mut app));

	let mut app = TestApp::new();
	support::open(&mut app, || moved().into_any_element());
	assert!(!moves(&mut app));
}
