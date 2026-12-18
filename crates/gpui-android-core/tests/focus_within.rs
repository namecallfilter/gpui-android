//! An element is told when the host's input focus moves into it or out of it, whichever element
//! inside it has focus, whether or not that element tracks a handle.

use std::mem;

use gpui::android::{
	AccessibleElement, AttachmentId, Environment, FocusWithinElement, HostEvent, NodeId, TestApp,
	overlay,
};
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Window, WindowOptions, div};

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

/// Opens a window that shows `build`'s tree.
fn open(app: &mut TestApp, build: fn(&mut Context<Screen>) -> AnyElement) -> Entity<Screen> {
	app.update(|cx| {
		let screen = cx.new(|_| Screen {
			build,
			log: Vec::new(),
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	})
}

/// Makes `screen` show `build`'s tree from the next render on.
fn show(app: &mut TestApp, screen: &Entity<Screen>, build: fn(&mut Context<Screen>) -> AnyElement) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.build = build;
			cx.notify();
		});
	});
	app.run_until_parked();
}

/// Has the host report input focus on the view of the element tagged `tag`, or on none, and
/// returns what the listeners logged then.
fn focus(app: &mut TestApp, screen: &Entity<Screen>, tag: Option<&str>) -> Vec<String> {
	let node: Option<NodeId> = tag.map(|tag| app.find_tag(tag).expect("the element is shown"));
	app.focus_changed(node);
	logged(app, screen)
}

/// What the listeners logged since this was last asked.
fn logged(app: &mut TestApp, screen: &Entity<Screen>) -> Vec<String> {
	app.update(|cx| screen.update(cx, |screen, _| mem::take(&mut screen.log)))
}

/// A focus-within listener that logs `name` and whether focus is inside.
fn log_focus(
	name: &'static str, cx: &Context<Screen>,
) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
	cx.listener(move |screen, within: &bool, _, _| {
		screen.log.push(format!("{name} {within}"));
	})
}

/// A button that tracks no focus handle, as Android focuses a click target.
fn button(tag: &'static str) -> impl IntoElement {
	div().id(tag).test_tag(tag).on_click(|_, _, _| {})
}

#[test]
fn an_element_is_told_when_focus_enters_it_and_leaves_it_and_not_as_focus_moves_inside_it() {
	fn screen(cx: &mut Context<Screen>) -> AnyElement {
		div()
			.child(
				div()
					.on_focus_within(log_focus("card", cx))
					.child(button("a"))
					.child(button("b")),
			)
			.child(button("outside"))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, screen);

	assert_eq!(focus(&mut app, &screen, Some("a")), ["card true"]);
	assert_eq!(focus(&mut app, &screen, Some("b")), Vec::<String>::new());
	assert_eq!(focus(&mut app, &screen, Some("outside")), ["card false"]);
	assert_eq!(focus(&mut app, &screen, None), Vec::<String>::new());
	assert_eq!(focus(&mut app, &screen, Some("b")), ["card true"]);
	assert_eq!(focus(&mut app, &screen, None), ["card false"]);
}

#[test]
fn the_elements_that_focus_left_are_told_before_those_it_entered_from_the_innermost_out_and_in() {
	fn screen(cx: &mut Context<Screen>) -> AnyElement {
		let side = |outer, inner, tag| {
			div().on_focus_within(log_focus(outer, cx)).child(
				div()
					.on_focus_within(log_focus(inner, cx))
					.child(button(tag)),
			)
		};
		div()
			.child(side("left", "left inner", "a"))
			.child(side("right", "right inner", "b"))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, screen);

	assert_eq!(focus(&mut app, &screen, Some("a")), [
		"left true",
		"left inner true"
	]);
	assert_eq!(focus(&mut app, &screen, Some("b")), [
		"left inner false",
		"left false",
		"right true",
		"right inner true",
	]);
}

#[test]
fn an_element_is_told_focus_left_it_when_the_element_that_had_focus_in_it_is_gone() {
	fn with_button(cx: &mut Context<Screen>) -> AnyElement {
		div()
			.test_tag("card")
			.on_focus_within(log_focus("card", cx))
			.child(button("a"))
			.into_any_element()
	}
	fn without_button(cx: &mut Context<Screen>) -> AnyElement {
		div()
			.test_tag("card")
			.on_focus_within(log_focus("card", cx))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, with_button);
	assert_eq!(focus(&mut app, &screen, Some("a")), ["card true"]);

	show(&mut app, &screen, without_button);
	assert_eq!(focus(&mut app, &screen, None), ["card false"]);
}

#[test]
fn an_element_in_an_overlay_is_inside_the_element_that_the_overlay_is_in() {
	fn screen(cx: &mut Context<Screen>) -> AnyElement {
		div()
			.child(
				div()
					.on_focus_within(log_focus("anchor", cx))
					.child(overlay().child(button("in overlay"))),
			)
			.child(button("outside"))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, screen);

	assert_eq!(focus(&mut app, &screen, Some("in overlay")), [
		"anchor true"
	]);
	assert_eq!(focus(&mut app, &screen, Some("outside")), ["anchor false"]);
}

#[test]
fn an_element_is_told_focus_left_it_when_the_host_that_had_focus_detaches() {
	fn screen(cx: &mut Context<Screen>) -> AnyElement {
		div()
			.on_focus_within(log_focus("card", cx))
			.child(button("a"))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, screen);
	assert_eq!(focus(&mut app, &screen, Some("a")), ["card true"]);

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	assert_eq!(logged(&mut app, &screen), ["card false"]);

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	assert_eq!(focus(&mut app, &screen, None), Vec::<String>::new());
	assert_eq!(focus(&mut app, &screen, Some("a")), ["card true"]);
}
