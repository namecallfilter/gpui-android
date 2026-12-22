//! A mouse or a stylus that hovers over an element shows the element's hover style, runs its hover
//! listeners as the hover starts and ends, and moves with no button pressed.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{NodeId, PointerPhase, TestApp};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Entity, MouseButton, MouseMoveEvent, Window, WindowOptions, div, point, px,
	rgb,
};

/// Renders whatever `build` returns and keeps what its listeners log.
struct Screen {
	build: fn(&mut Context<Screen>) -> AnyElement,
	log: Vec<String>,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(cx)
	}
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open(app: &mut TestApp, build: fn(&mut Context<Screen>) -> AnyElement) -> Entity<Screen> {
	let screen = app.update(|cx| {
		let screen = cx.new(|_| Screen {
			build,
			log: Vec::new(),
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	});
	app.take_batches();
	screen
}

/// Makes `screen` show `build`'s tree from the next render on.
fn show(app: &mut TestApp, screen: &Entity<Screen>, build: fn(&mut Context<Screen>) -> AnyElement) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.build = build;
			cx.notify();
		});
	});
}

/// What the listeners logged since the last call.
fn logged(app: &mut TestApp, screen: &Entity<Screen>) -> Vec<String> {
	app.update(|cx| screen.update(cx, |screen, _| mem::take(&mut screen.log)))
}

/// A hover listener that logs `name` and whether the hover starts.
fn log_hover(
	name: &'static str, cx: &Context<Screen>,
) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
	cx.listener(move |screen, hovered: &bool, _, _| {
		screen.log.push(format!("{name} {hovered}"));
	})
}

#[test]
fn an_element_tells_the_host_what_it_shows_hovered_over_and_whether_to_report_the_hover() {
	fn plain(_: &mut Context<Screen>) -> AnyElement {
		div().id("card").bg(rgb(0x11_1111)).into_any_element()
	}
	fn hovered(cx: &mut Context<Screen>) -> AnyElement {
		div()
			.id("card")
			.bg(rgb(0x11_1111))
			.hover(|style| style.bg(rgb(0x22_2222)))
			.on_hover(log_hover("card", cx))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, plain);

	show(&mut app, &screen, hovered);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(Hovered([Background(Rgba(0x222222ff))])), \
		 Set(ReportsHover(true))] }",
	]]);

	show(&mut app, &screen, plain);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(Hovered), Reset(ReportsHover)] }",
	]]);
}

#[test]
fn a_cursor_is_the_elements_pointer_icon_also_from_its_hover_style() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |_| {
		div()
			.child(div().cursor_default())
			.child(div().cursor_pointer())
			.into_any_element()
	});

	show(&mut app, &screen, |_| {
		div()
			.child(div())
			.child(div().cursor_pointer().hover(Styled::cursor_grab))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(PointerIcon)] }",
		"SetProps { node: NodeId(2), props: [Set(PointerIcon(Some(Grab)))] }",
	]]);
}

#[test]
fn the_hover_listeners_of_an_element_are_told_when_the_hover_starts_and_ends() {
	fn card(cx: &mut Context<Screen>) -> AnyElement {
		div()
			.id("card")
			.on_hover(log_hover("first", cx))
			.on_hover(log_hover("second", cx))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, card);

	app.hover(NodeId(0), true);
	app.hover(NodeId(0), false);
	assert_eq!(logged(&mut app, &screen), [
		"first true",
		"second true",
		"first false",
		"second false"
	]);
}

#[test]
fn a_pointer_that_hovers_moves_with_no_button_pressed() {
	fn pad(cx: &mut Context<Screen>) -> AnyElement {
		let moved = cx.listener(|screen: &mut Screen, event: &MouseMoveEvent, _, _| {
			screen
				.log
				.push(format!("move {event:?} dragging {}", event.dragging()));
		});
		div()
			.on_mouse_down(MouseButton::Left, |_, _, _| {})
			.on_mouse_move(moved)
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, pad);

	app.pointer(Some(NodeId(0)), PointerPhase::Hover, 3.5, 4.);

	let moved = MouseMoveEvent {
		position: point(px(3.5), px(4.)),
		pressed_button: None,
		..MouseMoveEvent::default()
	};
	assert_eq!(logged(&mut app, &screen), [format!(
		"move {moved:?} dragging false"
	)]);
}
