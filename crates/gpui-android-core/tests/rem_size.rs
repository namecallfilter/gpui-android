//! Lengths and text sizes in rems are of the window's rem size, wherever a style gives them, and
//! follow it when the app changes it.

mod batches;

use std::time::Duration;

use batches::batches;
use gpui::android::{
	Animated, AttachmentId, Bound, CubicBezier, Drag, DrivenElement, DrivenValue, HostEvent,
	NodeId, StyledExt as _, TestApp, TextDrawing as _, Timing, TransitionElement as _,
};
use gpui::prelude::*;
use gpui::{
	AbsoluteLength, Axis, DefiniteLength, Entity, Pixels, TextStyle, Window, WindowHandle,
	WindowOptions, bounds, canvas, div, point, px, rems, size,
};

/// The size that the tests give a rem.
const REM: Pixels = px(20.);

/// Shows elements whose lengths `length` makes of a number of rems.
struct Page {
	length: fn(f32) -> AbsoluteLength,
	value: Entity<DrivenValue>,
	/// The size that the next render gives a rem, after it made its first element.
	sets: Option<Pixels>,
	renders: u32,
}

fn in_rems(number: f32) -> AbsoluteLength {
	rems(number).into()
}

fn in_pixels(number: f32) -> AbsoluteLength {
	(REM * number).into()
}

impl Render for Page {
	fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		let length = self.length;
		let definite = move |number| DefiniteLength::from(length(number));
		let styled = div()
			.id("styled")
			.w(length(2.))
			.p(length(0.25))
			.gap(length(0.5))
			.border(length(0.125))
			.rounded(length(0.5))
			.text_size(length(1.5))
			.line_height(definite(2.))
			.translate_x(definite(1.))
			.hover(move |hovered| hovered.rounded(length(1.)))
			.active(move |pressed| pressed.rounded(length(2.)))
			.transition(
				Animated::Size,
				Timing::tween(Duration::from_millis(100), CubicBezier::LINEAR),
			)
			.child("text");
		if let Some(size) = self.sets.take() {
			window.set_rem_size(size);
		}
		let bound = div()
			.bind(
				&self.value,
				Bound::width([(0., definite(1.)), (1., definite(5.))]),
			)
			.bind(
				&self.value,
				Bound::translate_x([(0., definite(0.)), (1., definite(-3.))]),
			);
		let dragged = div().drag(Drag::new(Axis::Horizontal, &self.value).travel(definite(8.)));
		let painted = canvas(
			|_, _, _| (),
			move |_, (), window, _| {
				let style = TextStyle {
					font_size: length(1.),
					..TextStyle::default()
				};
				let at = bounds(point(px(0.), px(0.)), size(px(0.), px(0.)));
				window.paint_text(at, "painted", &style);
			},
		);
		div()
			.child(styled)
			.child(bound)
			.child(dragged)
			.child(painted.size_full())
	}
}

fn open(app: &mut TestApp, length: fn(f32) -> AbsoluteLength) -> WindowHandle<Page> {
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|cx| Page {
				length,
				value: cx.new(|cx| DrivenValue::free(0., cx)),
				sets: None,
				renders: 0,
			})
		})
		.expect("the app has no window yet")
	})
}

const CANVAS: NodeId = NodeId(5);

/// What a window whose lengths `length` makes sends a host once `set` has had it, with a canvas
/// that has a size.
fn sent(
	length: fn(f32) -> AbsoluteLength, set: impl FnOnce(&mut Page, &mut Window, &mut Context<Page>),
) -> Vec<String> {
	let mut app = TestApp::new();
	let window = open(&mut app, length);
	app.update(|cx| window.update(cx, set))
		.expect("the window is open");
	app.canvas_size(CANVAS, 10., 10.);
	app.take_batches();
	// A host that attaches is sent every prop as it now is.
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	batches(&mut app).concat()
}

#[test]
fn every_length_in_rems_is_that_many_of_the_window_s_rem_size() {
	let pixels = sent(in_pixels, |_, _, _| {});
	assert_eq!(
		sent(in_rems, |_, window, _| window.set_rem_size(REM)),
		pixels
	);
	assert_eq!(
		sent(in_rems, |page, _, cx| {
			page.sets = Some(REM);
			cx.notify();
		}),
		pixels,
		"a render that sets the size after it made an element is followed by another"
	);
	assert!(
		pixels.iter().any(|op| op.contains("painted")),
		"the canvas is drawn: {pixels:#?}"
	);
	assert_ne!(sent(in_rems, |_, _, _| {}), pixels, "a rem is 16 pixels");
}

#[test]
fn a_rem_size_is_of_its_window_and_renders_it_only_when_it_changes() {
	let mut app = TestApp::new();
	let window = open(&mut app, in_rems);
	app.take_batches();
	let mut with = |size: Pixels| {
		app.update(|cx| {
			window.update(cx, |_, window, _| {
				window.set_rem_size(size);
				window.rem_size()
			})
		})
		.expect("the window is open");
		let renders = app.update(|cx| window.update(cx, |page, _, _| page.renders));
		renders.expect("the window is open")
	};
	assert_eq!(with(px(16.)), 1);
	assert_eq!(with(REM), 2);
	assert_eq!(with(REM), 2);
}

#[test]
fn what_runs_with_a_rem_size_has_it_and_the_window_keeps_its_own() {
	let mut app = TestApp::new();
	let window = open(&mut app, in_rems);
	let sizes = app.update(|cx| {
		window.update(cx, |_, window, _| {
			let (inner, outer) = window.with_rem_size(Some(px(10.)), |window| {
				let inner = window.with_rem_size(Some(px(5.)), |window| window.rem_size());
				(inner, window.rem_size())
			});
			let same = window.with_rem_size(None::<Pixels>, |window| window.rem_size());
			[inner, outer, same, window.rem_size()]
		})
	});
	assert_eq!(sizes.expect("the window is open"), [
		px(5.),
		px(10.),
		px(16.),
		px(16.)
	]);
}
