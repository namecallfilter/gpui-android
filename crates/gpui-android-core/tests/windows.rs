//! An app has several windows open at once, each shown by a host of its own.

use std::any::TypeId;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::android::{
	AccessibleElement as _, AttachmentId, BatchSeq, ClickSource, Environment, HostEvent,
	HostRequest, KeyClaims, NodeId, TestApp,
};
use gpui::prelude::*;
use gpui::{
	AnyWindowHandle, App, Entity, EventEmitter, FocusHandle, KeyBinding, Modifiers, SharedString,
	Window, WindowHandle, WindowOptions, actions, div, px, size,
};
use gpui_android_wire::Batch;

actions!(windows, [Save, Close]);

const LEFT: AttachmentId = AttachmentId(1);
const RIGHT: AttachmentId = AttachmentId(2);
/// The host that shows the right window once its first has attached again.
const AGAIN: AttachmentId = AttachmentId(3);

/// The pane of either window: both hosts number their nodes alike.
const PANE: NodeId = NodeId(0);

/// What ran, in the order it did.
type Log = Rc<RefCell<Vec<String>>>;

/// Shows its name, `count` and the width of its window, and logs what reaches it.
struct Pane {
	name: &'static str,
	count: Entity<u32>,
	handle: FocusHandle,
	log: Log,
}

impl Pane {
	fn logs<E: ?Sized>(&self, what: &'static str) -> impl Fn(&E, &mut Window, &mut App) + 'static {
		let log = Rc::clone(&self.log);
		let name = self.name;
		move |_, window, _| {
			let active = if window.is_window_active() {
				" while active"
			} else {
				""
			};
			log.borrow_mut().push(format!("{name} {what}{active}"));
		}
	}
}

impl Render for Pane {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let width = window.viewport_size().width;
		div()
			.id("pane")
			.track_focus(&self.handle)
			.test_tag(self.name)
			.on_click(self.logs("clicked"))
			.on_action::<Save>(self.logs("saved"))
			.child(format!("{} {} {width}", self.name, self.count.read(cx)))
	}
}

/// Opens the window called `name` with a pane in it that shows `count`.
fn open(
	app: &mut TestApp, name: Option<&'static str>, pane: &'static str, count: Entity<u32>,
	log: &Log,
) -> WindowHandle<Pane> {
	app.update(|cx| open_in(cx, name, pane, count, log))
}

fn open_in(
	cx: &mut App, name: Option<&'static str>, pane: &'static str, count: Entity<u32>, log: &Log,
) -> WindowHandle<Pane> {
	let log = Rc::clone(log);
	cx.open_window(options(name), |_, cx| {
		let handle = cx.focus_handle();
		cx.new(|_| Pane {
			name: pane,
			count,
			handle,
			log,
		})
	})
	.expect("no window has that name yet")
}

/// An app with a window that has no name and one called `right`, each shown by its host. The batches
/// that build them are taken.
struct Windows {
	app: TestApp,
	left: Entity<u32>,
	right: Entity<u32>,
	log: Log,
}

impl Windows {
	fn open() -> Self {
		let mut app = TestApp::new();
		let [left, right] = app.update(|cx| [0, 0].map(|count| cx.new(|_| count)));
		let log = Log::default();
		open(&mut app, None, "left", left.clone(), &log);
		open(&mut app, Some("right"), "right", right.clone(), &log);
		app.send(attached(RIGHT, Some("right")));
		app.take_batches();
		Self {
			app,
			left,
			right,
			log,
		}
	}

	fn raise_left(&mut self) {
		self.app.update(|cx| raise(&self.left, cx));
	}

	fn raise_right(&mut self) {
		self.app.update(|cx| raise(&self.right, cx));
	}

	fn sent(&mut self) -> Vec<(AttachmentId, u32, Vec<String>)> {
		sent(&mut self.app)
	}

	/// The handles of both windows, the left one first.
	fn handles(&mut self) -> [WindowHandle<Pane>; 2] {
		let handles = self.app.update(|cx| cx.windows());
		let panes = handles
			.iter()
			.map(|handle| handle.downcast().expect("each window shows a pane"));
		let panes: Vec<_> = panes.collect();
		panes.try_into().expect("both windows are open")
	}

	/// Removes the right window.
	fn remove_right(&mut self, right: WindowHandle<Pane>) {
		self.app
			.update(|cx| right.update(cx, |_, window, _| window.remove_window()))
			.expect("the window is open");
	}

	/// Opens the right window again, with a pane called `again`.
	fn open_right_again(&mut self) -> WindowHandle<Pane> {
		let count = self.right.clone();
		open(&mut self.app, Some("right"), "again", count, &self.log)
	}

	/// Has the right window's host attach again, as `AttachAgain` tells it.
	fn attach_right_again(&mut self) {
		self.app.send(HostEvent::Detached { attachment: RIGHT });
		self.app.send(attached(AGAIN, Some("right")));
	}
}

fn raise(count: &Entity<u32>, cx: &mut App) {
	count.update(cx, |count, cx| {
		*count += 1;
		cx.notify();
	});
}

fn options(name: Option<&'static str>) -> WindowOptions {
	WindowOptions {
		name: name.map(SharedString::from),
	}
}

fn attached(attachment: AttachmentId, window: Option<&'static str>) -> HostEvent {
	HostEvent::Attached {
		attachment,
		window: window.map(SharedString::from),
		environment: Box::default(),
	}
}

fn wide(width: f32) -> Environment {
	let mut environment = Environment::default();
	environment.viewport_size = size(px(width), px(100.));
	environment
}

/// Which host each batch submitted since the last call is for, its number, and the texts it sets.
fn sent(app: &mut TestApp) -> Vec<(AttachmentId, u32, Vec<String>)> {
	let batches = app.take_batches();
	let batches = batches.iter().map(|bytes| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		let ops = batch.ops().map(|op| format!("{op:?}"));
		let texts = ops.filter_map(|op| {
			let (_, text) = op.split_once("Set(Text(\"")?;
			let (text, _) = text.split_once('"')?;
			Some(text.to_owned())
		});
		let header = batch.header();
		(header.attachment, header.seq.0, texts.collect())
	});
	batches.collect()
}

fn text(attachment: AttachmentId, seq: u32, text: &str) -> (AttachmentId, u32, Vec<String>) {
	(attachment, seq, vec![text.to_owned()])
}

/// Which host each batch submitted since the last call is for, its number, and its ops.
fn ops(app: &mut TestApp) -> Vec<(AttachmentId, u32, Vec<String>)> {
	let batches = app.take_batches();
	let batches = batches.iter().map(|bytes| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		let header = batch.header();
		let ops = batch.ops().map(|op| format!("{op:?}"));
		(header.attachment, header.seq.0, ops.collect())
	});
	batches.collect()
}

/// The batch that has the host of `attachment` drop the pane's tree and attach again.
fn attach_again(attachment: AttachmentId, seq: u32) -> (AttachmentId, u32, Vec<String>) {
	let op = format!("AttachAgain {{ node: {PANE:?} }}");
	(attachment, seq, vec![op])
}

#[test]
fn each_window_is_sent_to_the_host_that_asks_for_it() {
	let mut app = TestApp::new();
	let log = Log::default();
	let count = app.update(|cx| cx.new(|_| 0));
	open(&mut app, None, "left", count.clone(), &log);
	assert_eq!(sent(&mut app), [text(LEFT, 1, "left 0 0px")]);

	app.send(attached(RIGHT, Some("right")));
	app.environment_changed(wide(300.));
	assert_eq!(sent(&mut app), [], "the app has yet to open that window");

	open(&mut app, Some("right"), "right", count, &log);
	assert_eq!(
		sent(&mut app),
		[text(RIGHT, 1, "right 0 300px")],
		"the window opens as its host is by then, and the other host is sent nothing"
	);
}

#[test]
fn a_name_is_of_one_window() {
	let mut windows = Windows::open();
	for name in [None, Some("right")] {
		let count = windows.left.clone();
		let again = windows.app.update(|cx| {
			cx.open_window(options(name), |_, cx| {
				let handle = cx.focus_handle();
				cx.new(|_| Pane {
					name: "again",
					count,
					handle,
					log: Log::default(),
				})
			})
		});
		assert!(again.is_err(), "{name:?} is open");
	}
	assert_eq!(windows.sent(), []);
}

#[test]
fn a_window_is_rendered_again_only_for_what_it_shows() {
	let mut windows = Windows::open();
	windows.raise_right();
	assert_eq!(windows.sent(), [text(RIGHT, 2, "right 1 0px")]);
	windows.raise_left();
	assert_eq!(windows.sent(), [text(LEFT, 2, "left 1 0px")]);

	let both = windows.left.clone();
	open(&mut windows.app, Some("third"), "third", both, &windows.log);
	windows.app.send(attached(AttachmentId(3), Some("third")));
	windows.app.take_batches();
	windows.raise_left();
	assert_eq!(
		windows.sent(),
		[
			text(LEFT, 3, "left 2 0px"),
			text(AttachmentId(3), 2, "third 2 0px"),
		],
		"two windows show that count"
	);
}

#[test]
fn a_host_that_has_yet_to_apply_a_batch_holds_up_no_other() {
	let mut windows = Windows::open();
	windows.app.hold_acknowledgements();
	windows.raise_left();
	assert_eq!(windows.sent(), [text(LEFT, 2, "left 1 0px")]);

	windows.raise_left();
	windows.raise_right();
	assert_eq!(windows.sent(), [text(RIGHT, 2, "right 1 0px")]);

	windows.app.send(HostEvent::Applied {
		attachment: LEFT,
		seq: BatchSeq(2),
	});
	assert_eq!(windows.sent(), [text(LEFT, 3, "left 2 0px")]);
}

#[test]
fn what_a_host_tells_of_is_its_window_alone() {
	let mut windows = Windows::open();
	assert_eq!(windows.app.find_tag("right"), Some(PANE));
	windows.app.environment_changed(wide(300.));
	assert_eq!(windows.sent(), [text(RIGHT, 2, "right 0 300px")]);
	windows.app.window_active(true);
	windows.app.click(PANE);

	windows.app.use_host(LEFT);
	assert_eq!(windows.app.find_tag("left"), Some(PANE));
	windows.app.click(PANE);
	assert_eq!(windows.log.take(), [
		"right clicked while active",
		"left clicked"
	]);
}

#[test]
fn a_host_that_detaches_leaves_the_others_as_they_are() {
	let mut windows = Windows::open();
	windows.app.window_active(true);
	windows.app.use_host(LEFT);
	windows.app.window_active(true);
	windows.app.send(HostEvent::Detached { attachment: RIGHT });
	windows.app.take_batches();

	windows.raise_right();
	assert_eq!(windows.sent(), [], "no host shows that window");
	windows.raise_left();
	assert_eq!(windows.sent(), [text(LEFT, 2, "left 1 0px")]);
	windows.app.click(PANE);
	assert_eq!(windows.log.take(), ["left clicked while active"]);

	let back = AttachmentId(3);
	windows.app.send(attached(back, Some("right")));
	assert_eq!(
		windows.sent(),
		[text(back, 1, "right 1 0px")],
		"the window is as the app has it by then"
	);
	windows.app.click(PANE);
	assert_eq!(windows.log.take(), ["right clicked"]);
}

#[test]
fn a_host_that_attaches_replaces_only_the_one_that_showed_its_window() {
	let mut windows = Windows::open();
	let after = AttachmentId(3);
	windows.app.send(attached(after, Some("right")));
	windows.app.send(HostEvent::Click {
		attachment: RIGHT,
		seq: BatchSeq(1),
		node: PANE,
		source: ClickSource::Touch,
		x: 0.,
		y: 0.,
		modifiers: Modifiers::none(),
		click_count: 1,
	});
	assert_eq!(windows.log.take(), [""; 0], "its host is gone");

	windows.app.take_batches();
	windows.raise_left();
	windows.raise_right();
	assert_eq!(windows.sent(), [
		text(LEFT, 2, "left 1 0px"),
		text(after, 2, "right 1 0px"),
	]);
}

#[test]
fn a_key_reaches_the_window_it_goes_down_in() {
	let mut windows = Windows::open();
	windows.app.update(|cx| {
		cx.bind_keys([
			KeyBinding::new("ctrl-s", Save, None),
			KeyBinding::new("ctrl-k ctrl-s", Close, None),
		]);
	});
	windows.app.key_down("ctrl-s");
	assert_eq!(windows.log.take(), ["right saved"]);

	let first = windows.app.key_down("ctrl-k");
	windows.app.use_host(LEFT);
	let second = windows.app.key_down("ctrl-s");
	assert_eq!(
		windows.log.take(),
		["left saved"],
		"the first key of a binding waits only for one in its own window"
	);
	assert_eq!(windows.app.take_key_answers()[1..], [
		(first, true),
		(second, true)
	]);
}

#[test]
fn a_key_that_goes_down_where_no_window_is_open_yet_is_given_back() {
	let mut windows = Windows::open();
	windows
		.app
		.update(|cx| cx.bind_keys([KeyBinding::new("ctrl-s", Save, None)]));
	windows
		.app
		.send(attached(AttachmentId(3), Some("not open yet")));
	let key = windows.app.key_down("ctrl-s");
	windows.app.key_up("ctrl-s");
	assert_eq!(windows.app.take_key_answers(), [(key, false)]);
	assert_eq!(windows.log.take(), [""; 0]);
}

#[test]
fn the_app_could_use_every_key_while_an_element_of_any_window_listens() {
	struct Listens(bool);

	impl Render for Listens {
		fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
			div().when(self.0, |pane| pane.on_key_down(|_, _, _| {}))
		}
	}

	let mut app = TestApp::new();
	app.send(attached(RIGHT, Some("right")));
	let listens = app.update(|cx| {
		let listens = cx.new(|_| Listens(true));
		let root = listens.clone();
		cx.open_window(options(None), |_, _| root)
			.expect("no window has that name yet");
		cx.open_window(options(Some("right")), |_, cx| cx.new(|_| Listens(false)))
			.expect("no window has that name yet");
		listens
	});
	assert_eq!(app.take_key_claims(), Some(KeyClaims::All));

	app.update(|cx| {
		listens.update(cx, |listens, cx| {
			listens.0 = false;
			cx.notify();
		});
	});
	assert_eq!(app.take_key_claims(), Some(KeyClaims::Only(Vec::new())));
}

#[test]
fn an_action_of_the_app_goes_to_the_active_window() {
	let mut windows = Windows::open();
	let mut dispatched = || {
		windows.app.update(|cx| cx.dispatch_action(&Save));
		windows.log.take()
	};
	assert_eq!(dispatched(), ["left saved"], "neither is active");

	windows.app.window_active(true);
	let mut dispatched = || {
		windows.app.update(|cx| cx.dispatch_action(&Save));
		windows.log.take()
	};
	assert_eq!(dispatched(), ["right saved while active"]);
}

#[test]
fn observers_in_a_window_are_given_that_window() {
	struct Watch;

	impl Render for Watch {
		fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
			div()
		}
	}

	let mut app = TestApp::new();
	app.environment_changed(wide(100.));
	app.send(HostEvent::Attached {
		attachment: RIGHT,
		window: Some("right".into()),
		environment: Box::new(wide(200.)),
	});
	let log = Log::default();
	let count = app.update(|cx| {
		let count = cx.new(|_| 0);
		for name in [None, Some("right")] {
			cx.open_window(options(name), |window, cx| {
				cx.new(|cx| {
					let log = Rc::clone(&log);
					cx.observe_in(&count, window, move |_, _, window, _| {
						let width = window.viewport_size().width;
						log.borrow_mut().push(format!("{name:?} {width}"));
					})
					.detach();
					Watch
				})
			})
			.expect("no window has that name yet");
		}
		count
	});
	app.update(|cx| raise(&count, cx));
	assert_eq!(log.take(), ["None 100px", "Some(\"right\") 200px"]);
}

#[test]
fn a_render_that_changes_what_another_window_shows_is_followed_by_that_of_the_other() {
	/// Puts the square of `of` in `square`.
	struct Squares {
		of: Entity<u32>,
		square: Entity<u32>,
	}

	impl Render for Squares {
		fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			let of = *self.of.read(cx);
			self.square.update(cx, |square, cx| {
				*square = of * of;
				cx.notify();
			});
			div()
		}
	}

	let mut windows = Windows::open();
	let square = windows.left.clone();
	let of = windows.app.update(|cx| {
		let of = cx.new(|_| 2);
		let root = cx.new(|_| Squares {
			of: of.clone(),
			square,
		});
		cx.open_window(options(Some("squares")), |_, _| root)
			.expect("no window has that name yet");
		of
	});
	windows.app.send(attached(AttachmentId(3), Some("squares")));
	assert_eq!(
		sent(&mut windows.app).pop(),
		Some(text(LEFT, 2, "left 4 0px"))
	);

	windows.app.update(|cx| raise(&of, cx));
	assert_eq!(
		windows.sent(),
		[text(LEFT, 3, "left 9 0px")],
		"the render of the squares itself changes nothing that its host shows"
	);
}

#[test]
fn the_system_bars_are_hidden_while_a_window_on_screen_is_fullscreen() {
	struct Toggles;

	impl Render for Toggles {
		fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
			div()
				.id("toggles")
				.on_click(|_, window, _| window.toggle_fullscreen())
		}
	}

	fn toggle(app: &mut TestApp, host: AttachmentId) -> Option<bool> {
		app.use_host(host);
		app.click(PANE);
		told(app)
	}

	fn send(app: &mut TestApp, event: HostEvent) -> Option<bool> {
		app.send(event);
		told(app)
	}

	fn told(app: &mut TestApp) -> Option<bool> {
		match app.take_host_requests().as_slice() {
			[] => None,
			[
				HostRequest::Call {
					name: "gpui.set_fullscreen",
					arguments,
					..
				},
			] => Some(arguments == r#"{"fullscreen":true}"#),
			requests => panic!("expected at most one answer, got {requests:?}"),
		}
	}

	let mut app = TestApp::new();
	app.send(attached(RIGHT, Some("right")));
	app.update(|cx| {
		for name in [None, Some("right")] {
			cx.open_window(options(name), |_, cx| cx.new(|_| Toggles))
				.expect("no window has that name yet");
		}
	});
	for attachment in [LEFT, RIGHT] {
		assert_eq!(send(&mut app, HostEvent::Started { attachment }), None);
		assert_eq!(send(&mut app, HostEvent::Resumed { attachment }), None);
	}
	assert_eq!(toggle(&mut app, LEFT), Some(true));
	assert_eq!(toggle(&mut app, RIGHT), None, "the bars are hidden already");
	assert_eq!(
		toggle(&mut app, LEFT),
		None,
		"the other window is fullscreen"
	);

	for hosts in [[LEFT, RIGHT], [RIGHT, LEFT]] {
		for event in [
			|attachment| HostEvent::Paused { attachment },
			|attachment| HostEvent::Stopped { attachment },
			|attachment| HostEvent::Started { attachment },
			|attachment| HostEvent::Resumed { attachment },
		] {
			for host in hosts {
				let told = send(&mut app, event(host));
				assert_eq!(told, None, "the Activity goes and comes back as it was");
			}
		}
	}

	let detached = HostEvent::Detached { attachment: RIGHT };
	assert_eq!(
		send(&mut app, detached),
		Some(false),
		"the window that stays is not fullscreen"
	);
	assert_eq!(toggle(&mut app, LEFT), Some(true));
	assert_eq!(toggle(&mut app, LEFT), Some(false));

	let again = AttachmentId(3);
	assert_eq!(send(&mut app, attached(again, Some("right"))), None);
	let started = HostEvent::Started { attachment: again };
	assert_eq!(
		send(&mut app, started),
		Some(true),
		"the window is still fullscreen"
	);
}

#[test]
fn a_handle_updates_the_view_that_its_window_shows() {
	let mut windows = Windows::open();
	let [left, right] = windows.handles();
	let shown = windows.app.update(|cx| {
		right.update(cx, |pane, window, cx| {
			raise(&pane.count, cx);
			(pane.name, window.viewport_size().width)
		})
	});
	assert_eq!(shown.ok(), Some(("right", px(0.))));
	assert_eq!(windows.sent(), [text(RIGHT, 2, "right 1 0px")]);

	let left = AnyWindowHandle::from(left);
	let root = windows
		.app
		.update(|cx| left.update(cx, |root, _, _| root.entity_type()));
	assert_eq!(root.ok(), Some(TypeId::of::<Pane>()));
	assert_eq!(left.downcast::<u32>(), None);
	let inside = windows
		.app
		.update(|cx| left.update(cx, |_, _, cx| left.update(cx, |_, _, _| ()).is_err()));
	assert_eq!(
		inside.ok(),
		Some(true),
		"a window cannot be updated from inside its own update"
	);
}

#[test]
fn the_active_window_is_the_one_whose_android_window_has_input_focus() {
	let mut windows = Windows::open();
	let [left, right] = windows.handles().map(AnyWindowHandle::from);
	let active = |app: &mut TestApp| app.update(|cx| cx.active_window());
	assert_eq!(active(&mut windows.app), Some(left), "none has focus");

	windows.app.use_host(RIGHT);
	windows.app.window_active(true);
	assert_eq!(active(&mut windows.app), Some(right));
	let inside = windows
		.app
		.update(|cx| left.update(cx, |_, _, cx| cx.active_window()));
	assert_eq!(
		inside.ok(),
		Some(Some(right)),
		"another window can be updated meanwhile"
	);
	let inside = windows
		.app
		.update(|cx| right.update(cx, |_, _, cx| cx.active_window()));
	assert_eq!(
		inside.ok(),
		Some(Some(right)),
		"so can the active window itself"
	);
}

#[test]
fn a_removed_window_leaves_its_host_empty_until_the_app_opens_one_of_that_name() {
	let mut windows = Windows::open();
	let [left, right] = windows.handles();
	let pane = windows.app.update(|cx| {
		right.update(cx, |_, window, cx| {
			window.remove_window();
			cx.weak_entity()
		})
	});
	let pane = pane.expect("the window is open");
	assert!(pane.upgrade().is_none(), "the app dropped its root view");
	assert_eq!(windows.app.update(|cx| cx.windows()), [left.into()]);
	assert_eq!(ops(&mut windows.app), [attach_again(RIGHT, 2)]);

	windows.raise_right();
	windows.attach_right_again();
	assert_eq!(windows.sent(), [], "the window is closed");
	let again = windows.open_right_again();
	assert_eq!(
		windows.sent(),
		[text(AGAIN, 1, "again 1 0px")],
		"the host that attached again is sent the window from nothing"
	);

	let reaches = |app: &mut TestApp, handle: WindowHandle<Pane>| {
		app.update(|cx| handle.update(cx, |_, _, _| ())).is_ok()
	};
	assert!(
		!reaches(&mut windows.app, right),
		"the old handle reaches neither the removed window nor the one in its place"
	);
	assert!(reaches(&mut windows.app, again));
}

#[test]
fn a_host_told_to_attach_again_is_sent_nothing_more() {
	let mut windows = Windows::open();
	let [_, right] = windows.handles();
	windows.remove_right(right);
	assert_eq!(ops(&mut windows.app), [attach_again(RIGHT, 2)]);

	windows.open_right_again();
	assert_eq!(
		windows.sent(),
		[],
		"the window opened in place of the removed one waits for the host to attach again"
	);
	windows.attach_right_again();
	assert_eq!(windows.sent(), [text(AGAIN, 1, "again 0 0px")]);
}

#[test]
fn a_window_removed_again_before_its_host_dropped_the_tree_still_has_it_dropped() {
	let mut windows = Windows::open();
	let [_, right] = windows.handles();
	windows.app.hold_acknowledgements();
	windows.raise_right();
	assert_eq!(windows.sent(), [text(RIGHT, 2, "right 1 0px")]);

	windows.remove_right(right);
	let again = windows.open_right_again();
	windows.remove_right(again);
	windows.app.send(HostEvent::Applied {
		attachment: RIGHT,
		seq: BatchSeq(2),
	});
	assert_eq!(ops(&mut windows.app), [attach_again(RIGHT, 3)]);
}

#[test]
fn what_a_host_tells_of_a_window_that_the_app_removed_reaches_no_window() {
	let mut windows = Windows::open();
	let [_, right] = windows.handles();
	windows.app.hold_acknowledgements();
	windows.raise_right();
	assert_eq!(windows.sent(), [text(RIGHT, 2, "right 1 0px")]);

	windows.remove_right(right);
	windows.app.click(PANE);
	windows.app.frame(Duration::ZERO);
	windows.open_right_again();
	windows.app.click(PANE);
	windows.app.send(HostEvent::Applied {
		attachment: RIGHT,
		seq: BatchSeq(2),
	});
	assert_eq!(ops(&mut windows.app), [attach_again(RIGHT, 3)]);
	windows.app.click(PANE);
	assert_eq!(*windows.log.borrow(), [""; 0]);

	windows.attach_right_again();
	windows.app.send(HostEvent::Applied {
		attachment: AGAIN,
		seq: BatchSeq(1),
	});
	windows.app.click(PANE);
	assert_eq!(*windows.log.borrow(), ["again clicked"]);
}

#[test]
fn the_keys_of_a_removed_window_are_answered() {
	let mut windows = Windows::open();
	let [_, right] = windows.handles();
	windows.app.update(|cx| {
		cx.bind_keys([KeyBinding::new("ctrl-k ctrl-s", Close, None)]);
	});
	let waiting = windows.app.key_down("ctrl-k");
	windows.remove_right(right);
	let after = windows.app.key_down("ctrl-s");
	assert_eq!(windows.app.take_key_answers(), [
		(waiting, true),
		(after, false)
	]);
}

#[test]
fn an_action_dispatched_in_a_window_that_the_app_then_removes_reaches_no_window() {
	let mut windows = Windows::open();
	let [_, right] = windows.handles();
	let app_log = Rc::clone(&windows.log);
	windows.app.update(|cx| {
		cx.on_action(move |_: &Save, _| app_log.borrow_mut().push("app saved".to_owned()));
	});
	let dispatch_and_remove = |cx: &mut App, handle: WindowHandle<Pane>| {
		handle
			.update(cx, |_, window, cx| {
				window.dispatch_action(Box::new(Save), cx);
				window.remove_window();
			})
			.expect("the window is open");
	};
	windows.app.update(|cx| dispatch_and_remove(cx, right));
	let again = windows.open_right_again();
	let (count, log) = (windows.right.clone(), Rc::clone(&windows.log));
	windows.app.update(|cx| {
		dispatch_and_remove(cx, again);
		open_in(cx, Some("right"), "third", count, &log);
	});
	assert_eq!(windows.log.take(), [""; 0]);
}

/// Emits a `()` when told to.
struct Pinger;

impl EventEmitter<()> for Pinger {}

#[test]
fn what_listens_to_an_entity_in_a_window_that_the_app_removed_is_called_no_more() {
	let mut windows = Windows::open();
	let [_, right] = windows.handles();
	let pinger = windows.app.update(|cx| cx.new(|_| Pinger));
	let listener = windows.app.update(|cx| cx.new(|_| ()));
	let (left, log) = (windows.left.clone(), Rc::clone(&windows.log));
	let registered = windows.app.update(|cx| {
		right.update(cx, |_, window, cx| {
			listener.update(cx, |(), cx| {
				let observed = Rc::clone(&log);
				cx.observe_in(&left, window, move |(), _, _, _| {
					observed.borrow_mut().push("observed".to_owned());
				})
				.detach();
				cx.subscribe_in(&pinger, window, move |(), _, (), _, _| {
					log.borrow_mut().push("pinged".to_owned());
				})
				.detach();
			});
		})
	});
	registered.expect("the window is open");
	let ping = |app: &mut TestApp| app.update(|cx| pinger.update(cx, |_, cx| cx.emit(())));
	windows.raise_left();
	ping(&mut windows.app);
	assert_eq!(windows.log.take(), ["observed", "pinged"]);

	windows.remove_right(right);
	windows.open_right_again();
	windows.raise_left();
	ping(&mut windows.app);
	assert_eq!(windows.log.take(), [""; 0]);
}
