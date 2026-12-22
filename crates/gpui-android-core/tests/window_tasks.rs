//! What an entity or a task does with a window: a task and an entity reach the window until the app
//! removes it, a callback for the next frame runs once the host draws it, and an entity's current
//! window is the one that rendered it last.

mod batches;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use batches::batches;
use futures_channel::oneshot;
use gpui::android::{AttachmentId, HostEvent, TestApp};
use gpui::prelude::*;
use gpui::{
	AnyWindowHandle, App, AsyncWindowContext, Entity, FocusHandle, Focusable, Global, SharedString,
	Window, WindowHandle, WindowOptions, div,
};

const FRAME: Duration = Duration::from_millis(16);

/// What ran, in the order it did.
#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
	fn push(&self, what: impl Into<String>) {
		self.0.borrow_mut().push(what.into());
	}

	fn take(&self) -> Vec<String> {
		self.0.take()
	}
}

struct Volume(u32);

impl Global for Volume {}

/// Shows its count and what it holds, and logs each render.
struct Page {
	count: u32,
	inside: Option<Entity<Page>>,
	focus: FocusHandle,
	log: Log,
}

impl Page {
	fn new(log: &Log, cx: &mut Context<Self>) -> Self {
		Self {
			count: 0,
			inside: None,
			focus: cx.focus_handle(),
			log: log.clone(),
		}
	}
}

impl Render for Page {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.log.push(format!("rendered {}", self.count));
		div()
			.track_focus(&self.focus)
			.child(self.count.to_string())
			.children(self.inside.clone())
	}
}

impl Focusable for Page {
	fn focus_handle(&self, _cx: &App) -> FocusHandle {
		self.focus.clone()
	}
}

fn open_in(app: &mut TestApp, name: Option<&'static str>, log: &Log) -> WindowHandle<Page> {
	let options = WindowOptions {
		name: name.map(SharedString::from),
	};
	app.update(|cx| {
		cx.open_window(options, |_, cx| cx.new(|cx| Page::new(log, cx)))
			.expect("no window has the name yet")
	})
}

/// Opens a window with a page in it, and drops the batch and the log of its first render.
fn open(app: &mut TestApp, log: &Log) -> WindowHandle<Page> {
	let page = open_in(app, None, log);
	app.take_batches();
	log.take();
	page
}

/// Runs `f` with the page of `window` and the window.
fn with_page<R>(
	app: &mut TestApp, window: WindowHandle<Page>,
	f: impl FnOnce(&mut Page, &mut Window, &mut Context<Page>) -> R,
) -> R {
	app.update(|cx| window.update(cx, f))
		.expect("the window is open")
}

fn remove(app: &mut TestApp, window: WindowHandle<Page>) {
	with_page(app, window, |_, window, _| window.remove_window());
}

#[test]
fn a_task_of_a_window_updates_it_after_it_has_waited() {
	let mut app = TestApp::new();
	let log = Log::default();
	let window = open(&mut app, &log);
	let (sender, receiver) = oneshot::channel::<u32>();

	let task = with_page(&mut app, window, |_, window, cx| {
		cx.spawn_in(window, async move |page, cx| {
			let count = receiver.await.expect("the test sends a count");
			page.update_in(cx, |page, window, cx| {
				page.count = count;
				page.focus.focus(window, cx);
				cx.notify();
			})
			.expect("the window is open");
			cx.update(|window, cx| window.focused(cx).is_some())
				.expect("the window is open")
		})
	});
	sender.send(3).expect("the task waits");

	assert!(
		app.block_on(task),
		"the page and the task have the same window"
	);
	assert_eq!(log.take(), ["rendered 3"]);
}

#[test]
fn a_task_whose_window_the_app_removes_while_it_waits_runs_on_and_reaches_no_window() {
	let mut app = TestApp::new();
	let log = Log::default();
	let window = open(&mut app, &log);
	let page = with_page(&mut app, window, |_, _, cx| cx.entity());
	let (sender, receiver) = oneshot::channel::<()>();

	let task = with_page(&mut app, window, |_, window, cx| {
		let page = page.clone();
		window.spawn(cx, async move |cx| {
			receiver.await.expect("the test lets the task go on");
			let updated = cx.update(|_, _| ()).is_ok();
			let updated_root = cx.update_root(|_, _, _| ()).is_ok();
			let made = cx.new_window_entity(|_, _| ()).is_ok();
			let focused = cx.focus(&page).is_ok();
			let updated_page = page.update_in(cx, |_, _, _| ()).is_ok();
			let updated_weak = page.downgrade().update_in(cx, |_, _, _| ()).is_ok();
			cx.on_next_frame(|_, _| panic!("a removed window has no frames"));
			let reached = [
				updated,
				updated_root,
				made,
				focused,
				updated_page,
				updated_weak,
			];
			let count = page.update(cx, |page, _| {
				page.count += 1;
				page.count
			});
			(reached, count, cx.new(|_| 5).read_with(cx, |made, _| *made))
		})
	});
	remove(&mut app, window);
	open_in(&mut app, None, &log);
	sender.send(()).expect("the task waits");

	assert_eq!(app.block_on(task), ([false; 6], 1, 5));
}

#[test]
fn an_async_window_context_builds_and_focuses_entities_in_its_window() {
	let mut app = TestApp::new();
	let log = Log::default();
	let window = open(&mut app, &log);

	let task = with_page(&mut app, window, |_, window, cx| {
		let mut context: AsyncWindowContext = window.to_async(cx);
		let page = cx.entity();
		cx.spawn(async move |_, _| {
			let handle = context.window_handle();
			context.focus(&page).expect("the window is open");
			let made = context
				.new_window_entity(|window, _| window.window_handle())
				.expect("the window is open");
			let child = context.spawn(async move |cx| {
				let made = made.update_in(cx, |made, window, _| (*made, window.window_handle()));
				made.expect("the window is open")
			});
			let focused = context.update(|window, cx| page.read(cx).focus.is_focused(window));
			let (made_in, updated_in) = child.await;
			let same: [AnyWindowHandle; 2] = [made_in, updated_in];
			(same == [handle; 2], focused.expect("the window is open"))
		})
	});

	assert_eq!(app.block_on(task), (true, true));
}

#[test]
fn a_callback_for_the_next_frame_runs_once_before_what_is_rendered_for_it() {
	let mut app = TestApp::new();
	let log = Log::default();
	let window = open(&mut app, &log);

	with_page(&mut app, window, |_, window, cx| {
		cx.on_next_frame(window, |page, window, cx| {
			page.log.push("first frame");
			page.count += 1;
			cx.notify();
			cx.on_next_frame(window, |page, _, _| page.log.push("second frame"));
		});
	});
	assert_eq!(batches(&mut app), [["RequestDrawn { node: NodeId(0) }"]]);
	assert_eq!(log.take(), [""; 0], "the host has drawn no frame yet");

	app.frame(FRAME);
	assert_eq!(log.take(), ["first frame", "rendered 1"]);
	app.frame(FRAME * 2);
	assert_eq!(log.take(), ["second frame"]);
	app.take_batches();
	app.frame(FRAME * 3);
	assert_eq!(log.take(), [""; 0]);
	assert_eq!(
		batches(&mut app),
		Vec::<Vec<String>>::new(),
		"no frame is asked for once nothing waits for one"
	);
}

#[test]
fn a_callback_for_the_next_frame_waits_until_the_batch_it_was_scheduled_with_is_drawn() {
	let mut app = TestApp::new();
	let log = Log::default();
	let window = open(&mut app, &log);
	let schedule = |app: &mut TestApp, what: &'static str| {
		with_page(app, window, |_, window, cx| {
			cx.on_next_frame(window, move |page, _, _| page.log.push(what));
		});
	};
	let drawn = |app: &mut TestApp| {
		app.send(HostEvent::Drawn {
			attachment: AttachmentId(1),
		});
	};

	schedule(&mut app, "first");
	schedule(&mut app, "second");
	drawn(&mut app);
	assert_eq!(
		log.take(),
		["first"],
		"the host drew what it was sent before the second was scheduled"
	);
	drawn(&mut app);
	assert_eq!(log.take(), ["second"]);
}

#[test]
fn a_callback_for_the_next_frame_waits_for_a_host_and_goes_with_its_window() {
	let mut app = TestApp::new();
	let log = Log::default();
	let window = open(&mut app, &log);
	let on_next_frame = |app: &mut TestApp, what: &'static str| {
		with_page(app, window, |page, window, _| {
			let log = page.log.clone();
			window.on_next_frame(move |_, _| log.push(what));
		});
	};
	on_next_frame(&mut app, "asked of the first host");
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	on_next_frame(&mut app, "asked of no host");
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	app.use_host(AttachmentId(2));
	assert_eq!(log.take(), [""; 0]);
	app.frame(FRAME);
	assert_eq!(log.take(), ["asked of the first host", "asked of no host"]);

	with_page(&mut app, window, |_, window, _| {
		window.on_next_frame(|_, _| panic!("the window is gone"));
		window.remove_window();
	});
	app.frame(FRAME * 2);
}

#[test]
fn what_is_deferred_in_a_window_runs_when_the_update_ends_unless_the_window_is_gone() {
	let mut app = TestApp::new();
	let log = Log::default();
	let window = open(&mut app, &log);

	with_page(&mut app, window, |page, window, cx| {
		let log = page.log.clone();
		window.defer(cx, move |_, _| log.push("window"));
		cx.defer_in(window, |page, _, _| page.log.push("page"));
		page.log.push("now");
	});
	assert_eq!(log.take(), ["now", "window", "page"]);

	with_page(&mut app, window, |_, window, cx| {
		window.defer(cx, |_, _| panic!("the window is gone"));
		cx.defer_in(window, |_, _, _| panic!("the window is gone"));
		window.remove_window();
	});
}

#[test]
fn window_observers_of_a_global_and_of_a_release_are_given_the_window_while_it_is_open() {
	let mut app = TestApp::new();
	let log = Log::default();
	let window = open(&mut app, &log);
	let page = with_page(&mut app, window, |_, _, cx| cx.entity());
	let release = |app: &mut TestApp| {
		let page = &page;
		let released = with_page(app, window, |_, window, cx| {
			let released = cx.new(|cx: &mut Context<u32>| {
				cx.on_release_in(window, |count, window, cx| {
					assert_eq!(*count, 7);
					let focused = window.focused(cx).is_some();
					cx.global_mut::<Releases>().0.push(("released", focused));
				})
				.detach();
				7
			});
			cx.observe_release_in(&released, window, |page, count, window, cx| {
				page.count += *count;
				let focused = page.focus.is_focused(window);
				cx.global_mut::<Releases>().0.push(("observed", focused));
			})
			.detach();
			released
		});
		(released, page.clone())
	};
	app.update(|cx| {
		cx.set_global(Volume(0));
		cx.set_global(Releases::default());
	});
	with_page(&mut app, window, |page, window, cx| {
		page.focus.focus(window, cx);
		cx.observe_global_in::<Volume>(window, |page, window, cx| {
			let focused = page.focus.is_focused(window);
			page.log
				.push(format!("volume {} {focused}", cx.global::<Volume>().0));
		})
		.detach();
	});

	app.update(|cx| cx.global_mut::<Volume>().0 = 3);
	assert_eq!(log.take(), ["volume 3 true"]);
	drop(release(&mut app).0);
	app.update(|_| {});
	let releases = |app: &mut TestApp| app.update(|cx| cx.global_mut::<Releases>().0.split_off(0));
	assert_eq!(releases(&mut app), [("released", true), ("observed", true)]);
	assert_eq!(app.update(|cx| page.read(cx).count), 7);

	let (outlives, _) = release(&mut app);
	remove(&mut app, window);
	app.update(|cx| cx.global_mut::<Volume>().0 = 4);
	drop(outlives);
	app.update(|_| {});
	assert_eq!(log.take(), [""; 0]);
	assert_eq!(releases(&mut app), []);
}

/// Which release listeners ran, and whether something in the window they were given had focus.
#[derive(Default)]
struct Releases(Vec<(&'static str, bool)>);

impl Global for Releases {}

#[test]
fn the_current_window_of_an_entity_is_the_one_that_rendered_it_last() {
	let mut app = TestApp::new();
	let log = Log::default();
	let left = open(&mut app, &log);
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: Some("right".into()),
		environment: Box::default(),
	});
	let right = open_in(&mut app, Some("right"), &log);
	let inside = with_page(&mut app, left, |_, _, cx| cx.new(|cx| Page::new(&log, cx)));
	let nowhere = app.update(|cx| cx.new(|_| ()));
	let window_of = |app: &mut TestApp| {
		let inside = inside.downgrade();
		app.update(|cx| inside.update_in(cx, |_, window, _| window.window_handle()))
			.ok()
	};
	let put_in = |app: &mut TestApp, window, shown: bool| {
		let inside = inside.clone();
		with_page(app, window, |page, _, cx| {
			page.inside = shown.then_some(inside);
			cx.notify();
		});
	};

	assert_eq!(
		window_of(&mut app),
		Some(left.into()),
		"it was created with the window"
	);
	assert!(
		app.update(|cx| nowhere.downgrade().update_in(cx, |(), _, _| ()))
			.is_err(),
		"it was created with no window and was never rendered"
	);
	put_in(&mut app, right, true);
	assert_eq!(window_of(&mut app), Some(right.into()));
	put_in(&mut app, right, false);
	assert_eq!(
		window_of(&mut app),
		Some(right.into()),
		"no window has rendered it since"
	);
	put_in(&mut app, right, true);
	put_in(&mut app, left, true);
	assert_eq!(window_of(&mut app), Some(left.into()));
	remove(&mut app, left);
	assert_eq!(
		window_of(&mut app),
		Some(right.into()),
		"the other window still shows it"
	);
	remove(&mut app, right);
	assert_eq!(window_of(&mut app), None);
}

#[test]
fn a_view_made_before_its_window_is_of_it_before_a_host_shows_it() {
	let mut app = TestApp::new();
	let log = Log::default();
	let page = app.update(|cx| {
		let page = cx.new(|cx| Page::new(&log, cx));
		let shown = page.clone();
		let options = WindowOptions {
			name: Some("later".into()),
		};
		cx.open_window(options, |_, _| shown)
			.expect("no window has the name yet");
		page
	});

	let updated = app.update(|cx| page.downgrade().update_in(cx, |page, _, _| page.count));
	assert_eq!(updated.ok(), Some(0));
	assert_eq!(log.take(), [""; 0], "nothing shows the window yet");
}
