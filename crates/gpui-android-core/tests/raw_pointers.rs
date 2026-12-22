//! An element with pointer listeners tells the host whether it claims a touch that starts on it,
//! and its listeners are told every pointer that the host reports over its view.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{
	NodeId, Pointer, PointerAction, PointerClaim, PointerEvent, PointerEventElement,
	PointerOptions, TestApp,
};
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Window, WindowOptions, div, point, px};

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

/// A pointer listener that logs `name`, the action, the pointer it is of and where each pointer is.
fn log_pointers(
	name: &'static str, cx: &Context<Screen>,
) -> impl Fn(&PointerEvent, &mut Window, &mut App) + 'static {
	cx.listener(move |screen, event: &PointerEvent, _, _| {
		let at = event
			.pointers
			.iter()
			.map(|pointer| format!("{}@{}", pointer.id, f32::from(pointer.position.x)))
			.collect::<Vec<_>>()
			.join(" ");
		let pointer = event.pointer().id;
		screen
			.log
			.push(format!("{name} {:?} {pointer} [{at}]", event.action));
	})
}

#[test]
fn an_element_with_pointer_listeners_tells_the_host_when_it_claims_the_touches_on_it() {
	fn plain(_: &mut Context<Screen>) -> AnyElement {
		div().id("pad").into_any_element()
	}
	fn observes(_: &mut Context<Screen>) -> AnyElement {
		div()
			.id("pad")
			.on_pointer_event(PointerOptions::default(), |_, _, _| {})
			.into_any_element()
	}
	fn listens(claims: &[PointerClaim]) -> AnyElement {
		claims
			.iter()
			.fold(div().id("pad"), |pad, &claim| {
				pad.on_pointer_event(PointerOptions { claim }, |_, _, _| {})
			})
			.into_any_element()
	}
	fn claims_a_hold(_: &mut Context<Screen>) -> AnyElement {
		listens(&[PointerClaim::Never, PointerClaim::AfterLongPress])
	}
	fn claims(_: &mut Context<Screen>) -> AnyElement {
		listens(&[PointerClaim::AfterLongPress, PointerClaim::OnDown])
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, plain);

	show(&mut app, &screen, observes);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(RawPointer(Observe))] }"
	]]);

	show(&mut app, &screen, claims_a_hold);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(RawPointer(ClaimAfterLongPress))] }"
	]]);

	show(&mut app, &screen, claims);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(RawPointer(Claim))] }"
	]]);

	show(&mut app, &screen, plain);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(RawPointer)] }"
	]]);
}

#[test]
fn the_pointer_listeners_of_an_element_are_told_each_pointer_until_one_stops_propagation() {
	fn pad(cx: &mut Context<Screen>) -> AnyElement {
		let stop = cx.listener(|screen, event: &PointerEvent, _, cx| {
			if event.action == PointerAction::Up {
				screen.log.push("stopped".to_owned());
				cx.stop_propagation();
			}
		});
		div()
			.id("pad")
			.on_pointer_event(PointerOptions::default(), log_pointers("first", cx))
			.on_pointer_event(PointerOptions::default(), stop)
			.on_pointer_event(PointerOptions::default(), log_pointers("last", cx))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, pad);

	let first = |x| Pointer::finger(0, point(px(x), px(2.)));
	let second = Pointer::finger(1, point(px(30.), px(2.)));
	for event in [
		PointerEvent::new(PointerAction::Down, 0, vec![first(1.)]),
		PointerEvent::new(PointerAction::Down, 1, vec![first(1.), second.clone()]),
		PointerEvent::new(PointerAction::Up, 0, vec![first(5.), second]),
	] {
		app.pointer_event(NodeId(0), event);
	}
	assert_eq!(logged(&mut app, &screen), [
		"first Down 0 [0@1]",
		"last Down 0 [0@1]",
		"first Down 1 [0@1 1@30]",
		"last Down 1 [0@1 1@30]",
		"first Up 0 [0@5 1@30]",
		"stopped",
	]);
}
