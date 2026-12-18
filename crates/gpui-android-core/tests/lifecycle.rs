//! The window is started and resumed while the Activity that shows it is, as its host says, and
//! observers hear of each change.

use std::mem;

use gpui::android::{AttachmentId, ContextExt, Environment, HostEvent, TestApp, WindowExt};
use gpui::prelude::*;
use gpui::{Entity, Subscription, Window, WindowOptions, div};

/// What the window said of its Activity as an observer heard of a change.
#[derive(Debug, PartialEq, Eq)]
enum Heard {
	Started(bool),
	Resumed(bool),
}

use Heard::{Resumed, Started};

/// Keeps what the observers heard, in the order they heard it.
struct Screen {
	heard: Vec<Heard>,
	_start: Subscription,
	_resumption: Subscription,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
	}
}

fn open(app: &mut TestApp) -> Entity<Screen> {
	app.update(|cx| {
		let mut screen = None;
		cx.open_window(WindowOptions::default(), |window, cx| {
			let entity = cx.new(|cx: &mut Context<Screen>| Screen {
				heard: Vec::new(),
				_start: cx.observe_activity_start(window, |screen, window, _| {
					screen.heard.push(Started(window.is_activity_started()));
				}),
				_resumption: cx.observe_activity_resumption(window, |screen, window, _| {
					screen.heard.push(Resumed(window.is_activity_resumed()));
				}),
			});
			screen = Some(entity.clone());
			entity
		})
		.expect("the app has no window yet");
		screen.expect("`open_window` builds the root view")
	})
}

/// What the observers heard since the last call.
fn heard(app: &mut TestApp, screen: &Entity<Screen>) -> Vec<Heard> {
	app.update(|cx| screen.update(cx, |screen, _| mem::take(&mut screen.heard)))
}

#[test]
fn the_window_is_started_and_resumed_as_the_host_says_until_it_detaches() {
	let mut app = TestApp::new();
	let screen = open(&mut app);

	app.activity_started(true);
	app.activity_started(true);
	app.activity_resumed(true);
	app.activity_resumed(true);
	app.activity_resumed(false);
	app.activity_started(false);
	app.activity_started(true);
	app.activity_resumed(true);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	assert_eq!(heard(&mut app, &screen), [
		Started(true),
		Resumed(true),
		Resumed(false),
		Started(false),
		Started(true),
		Resumed(true),
		Resumed(false),
		Started(false)
	]);
}

#[test]
fn a_window_opened_after_its_activity_was_resumed_is_started_and_resumed() {
	let mut app = TestApp::new();
	app.activity_started(true);
	app.activity_resumed(true);

	let screen = open(&mut app);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	assert_eq!(heard(&mut app, &screen), [Resumed(false), Started(false)]);
}

#[test]
fn a_new_host_starts_stopped_and_a_host_that_is_gone_starts_and_resumes_nothing() {
	let mut app = TestApp::new();
	let screen = open(&mut app);
	app.activity_started(true);
	app.activity_resumed(true);

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	app.send(HostEvent::Started {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Resumed {
		attachment: AttachmentId(1),
	});
	assert_eq!(
		heard(&mut app, &screen),
		[Started(true), Resumed(true), Resumed(false), Started(false)],
		"the new host has yet to say that its Activity is started and resumed"
	);

	app.send(HostEvent::Started {
		attachment: AttachmentId(2),
	});
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	assert_eq!(heard(&mut app, &screen), [Started(true)]);
}
