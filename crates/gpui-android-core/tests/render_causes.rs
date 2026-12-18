//! Each render of the window records the views it rendered and why: what notified the entities
//! that a view's last render read or updated, a focus change that it asked about, or a change in
//! what it inherits.

use std::any::type_name;
use std::panic::Location;
use std::sync::Mutex;
use std::time::Duration;

use gpui::android::{AppExt, Notification, NotifySource, RenderCause, TestApp, ViewRender};
use gpui::prelude::*;
use gpui::{
	App, Entity, EntityId, EventEmitter, Global, Subscription, UpdateGlobal, Window, WindowOptions,
	div, rgb,
};

/// A view that shows some text.
struct Leaf;

impl Render for Leaf {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().child("leaf")
	}
}

/// A view that shows a leaf in its text color.
struct Parent {
	leaf: Entity<Leaf>,
	color: u32,
}

impl Render for Parent {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().text_color(rgb(self.color)).child(self.leaf.clone())
	}
}

fn open_parent(app: &mut TestApp) -> (Entity<Parent>, Entity<Leaf>) {
	app.update(|cx| {
		let leaf = cx.new(|_| Leaf);
		let parent = cx.new(|_| Parent {
			leaf: leaf.clone(),
			color: 0x00_0000,
		});
		let root = parent.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(parent, leaf)
	})
}

fn last_renders(app: &mut TestApp) -> Vec<ViewRender> {
	app.update(|cx| cx.last_renders().to_vec())
}

fn render<V: 'static>(view: &Entity<V>, cause: RenderCause) -> ViewRender {
	ViewRender {
		view: view.entity_id(),
		view_type: type_name::<V>(),
		cause,
	}
}

fn notified(entity: EntityId, source: NotifySource) -> RenderCause {
	RenderCause::Notified(vec![Notification { entity, source }])
}

/// Where `notify` was called on `view`, the one view that `renders` has, for itself alone.
fn called_at<V: 'static>(renders: &[ViewRender], view: &Entity<V>) -> &'static Location<'static> {
	let [
		ViewRender {
			cause: RenderCause::Notified(notifications),
			..
		},
	] = renders
	else {
		panic!("only one view was notified, and the window rendered {renders:?}");
	};
	let [
		Notification {
			entity,
			source: NotifySource::Called { location },
		},
	] = notifications.as_slice()
	else {
		panic!("`notify` was called on the view, and the render has {notifications:?}");
	};
	assert_eq!(*entity, view.entity_id());
	location
}

#[test]
fn the_first_render_mounts_each_view_from_the_outside_in() {
	let mut app = TestApp::new();
	let (parent, leaf) = open_parent(&mut app);

	assert_eq!(last_renders(&mut app), [
		render(&parent, RenderCause::Mounted),
		render(&leaf, RenderCause::Mounted),
	]);
}

#[test]
fn a_notify_names_where_it_was_called_and_renders_only_its_view() {
	let mut app = TestApp::new();
	let (_parent, leaf) = open_parent(&mut app);

	let location = app.update(|cx| {
		leaf.update(cx, |_, cx| {
			let location = Location::caller();
			cx.notify();
			location
		})
	});

	let renders = last_renders(&mut app);
	let called = called_at(&renders, &leaf);
	assert_eq!(called.file(), location.file());
	assert_eq!(
		called.line(),
		location.line() + 1,
		"`notify` is called on the line after the test takes its location"
	);
	assert_eq!(
		renders[0].to_string(),
		format!(
			"{} (entity {}) rendered: entity {} notified at {called}",
			type_name::<Leaf>(),
			leaf.entity_id(),
			leaf.entity_id(),
		)
	);
}

#[test]
fn of_two_notifies_in_a_turn_the_first_names_where_it_was_called() {
	let mut app = TestApp::new();
	let (_parent, leaf) = open_parent(&mut app);

	let location = app.update(|cx| {
		leaf.update(cx, |_, cx| {
			let location = Location::caller();
			cx.notify();
			cx.notify();
			location
		})
	});

	let called = called_at(&last_renders(&mut app), &leaf);
	assert_eq!(called.line(), location.line() + 1);
}

#[test]
fn writing_an_entity_names_the_line_that_wrote_it() {
	let mut app = TestApp::new();
	let (_parent, leaf) = open_parent(&mut app);

	let location = app.update(|cx| {
		let location = Location::caller();
		leaf.write(cx, Leaf);
		location
	});

	let called = called_at(&last_renders(&mut app), &leaf);
	assert_eq!(called.file(), location.file());
	assert_eq!(called.line(), location.line() + 1);
}

#[test]
fn a_view_whose_parent_changes_what_it_inherits_is_rendered_for_that() {
	let mut app = TestApp::new();
	let (parent, leaf) = open_parent(&mut app);

	app.update(|cx| {
		parent.update(cx, |parent, cx| {
			parent.color = 0xff_ffff;
			cx.notify();
		});
	});

	let renders = last_renders(&mut app);
	assert_eq!(renders.len(), 2, "{renders:?}");
	assert!(
		matches!(renders[0].cause, RenderCause::Notified(_)),
		"{renders:?}"
	);
	assert_eq!(renders[1], render(&leaf, RenderCause::Inherited));
}

#[test]
fn a_refresh_renders_every_view_for_it() {
	let mut app = TestApp::new();
	let (parent, leaf) = open_parent(&mut app);

	app.update(App::refresh_windows);

	assert_eq!(last_renders(&mut app), [
		render(&parent, notified(parent.entity_id(), NotifySource::Refresh)),
		render(&leaf, notified(leaf.entity_id(), NotifySource::Refresh)),
	]);
}

/// An entity that notifies and emits events.
struct Counter;

struct Counted;

impl EventEmitter<Counted> for Counter {}

#[derive(Default)]
struct Volume;

impl Global for Volume {}

/// A view that notifies itself when the counter notifies or emits, or the volume changes, and
/// reads neither in its render.
struct Watcher {
	_subscriptions: [Subscription; 3],
}

impl Render for Watcher {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
	}
}

fn open_watcher(app: &mut TestApp) -> (Entity<Watcher>, Entity<Counter>) {
	app.update(|cx| {
		cx.set_global(Volume);
		let counter = cx.new(|_| Counter);
		let watcher = cx.new(|cx: &mut Context<Watcher>| Watcher {
			_subscriptions: [
				cx.observe(&counter, |_, _, cx| cx.notify()),
				cx.subscribe(&counter, |_, _, _: &Counted, cx| cx.notify()),
				cx.observe_global::<Volume>(|_, cx| cx.notify()),
			],
		});
		let root = watcher.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(watcher, counter)
	})
}

/// What notified the watcher, as the one view the last render rendered.
fn watcher_notified_by(app: &mut TestApp, watcher: &Entity<Watcher>) -> NotifySource {
	let renders = last_renders(app);
	let [render] = renders.as_slice() else {
		panic!("only the watcher was notified, and the window rendered {renders:?}");
	};
	let RenderCause::Notified(notifications) = &render.cause else {
		panic!(
			"the watcher notified itself, and was rendered for {:?}",
			render.cause
		);
	};
	let [notification] = notifications.as_slice() else {
		panic!("only the watcher was notified, and the render has {notifications:?}");
	};
	assert_eq!(notification.entity, watcher.entity_id());
	notification.source
}

#[test]
fn a_notify_from_an_observer_names_the_entity_it_observes() {
	let mut app = TestApp::new();
	let (watcher, counter) = open_watcher(&mut app);

	app.update(|cx| counter.update(cx, |_, cx| cx.notify()));

	let source = watcher_notified_by(&mut app, &watcher);
	assert!(
		matches!(source, NotifySource::Observer { entity, .. } if entity == counter.entity_id()),
		"{source:?}"
	);
}

#[test]
fn a_notify_from_a_subscriber_names_the_entity_that_emitted() {
	let mut app = TestApp::new();
	let (watcher, counter) = open_watcher(&mut app);

	app.update(|cx| counter.update(cx, |_, cx| cx.emit(Counted)));

	let source = watcher_notified_by(&mut app, &watcher);
	assert!(
		matches!(source, NotifySource::Subscriber { entity, .. } if entity == counter.entity_id()),
		"{source:?}"
	);
}

#[test]
fn a_notify_from_a_global_observer_names_the_global() {
	let mut app = TestApp::new();
	let (watcher, _counter) = open_watcher(&mut app);

	app.update(|cx| Volume::update_global(cx, |_, _| {}));

	let source = watcher_notified_by(&mut app, &watcher);
	assert!(
		matches!(source, NotifySource::GlobalObserver { global, .. } if global == type_name::<Volume>()),
		"{source:?}"
	);
}

/// A view that asks whether the window is active, and for each frame.
struct Asking;

impl Render for Asking {
	fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		window.request_animation_frame();
		div().when(window.is_window_active(), |div| div.child("active"))
	}
}

fn open_asking(app: &mut TestApp) -> Entity<Asking> {
	app.update(|cx| {
		let asking = cx.new(|_| Asking);
		let root = asking.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		asking
	})
}

#[test]
fn a_view_that_asked_about_focus_is_rendered_when_the_window_is_activated() {
	let mut app = TestApp::new();
	let asking = open_asking(&mut app);

	app.window_active(true);

	assert_eq!(last_renders(&mut app), [render(
		&asking,
		RenderCause::FocusChanged
	)]);
}

#[test]
fn a_view_that_asked_for_a_frame_is_rendered_for_it() {
	let mut app = TestApp::new();
	let asking = open_asking(&mut app);

	app.frame(Duration::from_secs(1));

	assert_eq!(last_renders(&mut app), [render(
		&asking,
		notified(asking.entity_id(), NotifySource::AnimationFrame)
	)]);
}

/// The lines logged with the target `gpui::render`.
static RENDER_LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct RenderLogger;

impl log::Log for RenderLogger {
	fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
		metadata.target() == "gpui::render"
	}

	fn log(&self, record: &log::Record<'_>) {
		if self.enabled(record.metadata()) {
			let mut lines = RENDER_LOG
				.lock()
				.expect("no test panics while it holds the log");
			lines.push(record.args().to_string());
		}
	}

	fn flush(&self) {}
}

#[test]
fn an_app_that_logs_renders_logs_each_view_as_it_is_rendered() {
	log::set_logger(&RenderLogger).expect("only this test sets a logger");
	log::set_max_level(log::LevelFilter::Info);
	let mut app = TestApp::new();
	app.update(|cx| cx.log_renders(true));
	let (parent, leaf) = open_parent(&mut app);

	let lines = RENDER_LOG
		.lock()
		.expect("the logger panics nowhere")
		.clone();
	assert_eq!(lines, [
		render(&parent, RenderCause::Mounted).to_string(),
		render(&leaf, RenderCause::Mounted).to_string(),
	]);
}
