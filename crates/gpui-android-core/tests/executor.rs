//! The foreground executor runs its tasks on the app thread, between the turns of the app.

use std::cell::{Cell, RefCell};
use std::future::{pending, poll_fn};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Mutex, mpsc};
use std::thread::{self, ThreadId};
use std::time::Duration;

use futures_channel::oneshot;
use gpui::android::{self, Host, TestApp};
use gpui::prelude::*;
use gpui::{App, Application, Task};
use log::{LevelFilter, Log, Metadata, Record};

#[test]
fn a_spawned_future_runs_after_the_turn_that_spawned_it() {
	let mut app = TestApp::new();
	let ran = Rc::new(Cell::new(false));

	let ran_in_the_turn = app.update(|cx| {
		let ran_by_the_task = Rc::clone(&ran);
		cx.foreground_executor()
			.spawn(async move { ran_by_the_task.set(true) })
			.detach();
		ran.get()
	});

	assert!(
		!ran_in_the_turn,
		"`spawn` only queues the future, which is first polled once the turn is over"
	);
	assert!(ran.get(), "`update` runs the tasks that are ready");
}

#[test]
fn tasks_run_in_the_order_they_were_woken() {
	let mut app = TestApp::new();
	let (first_sender, first) = oneshot::channel::<()>();
	let (second_sender, second) = oneshot::channel::<()>();
	let order = Rc::new(RefCell::new(Vec::new()));

	app.update(|cx| {
		for (name, woken) in [("first", first), ("second", second)] {
			let order = Rc::clone(&order);
			cx.foreground_executor()
				.spawn(async move {
					woken.await.expect("the test wakes both tasks");
					order.borrow_mut().push(name);
				})
				.detach();
		}
	});
	second_sender.send(()).expect("the task is waiting");
	first_sender.send(()).expect("the task is waiting");
	assert_eq!(
		*order.borrow(),
		[""; 0],
		"a woken task waits for the app to run it"
	);

	app.run_until_parked();

	assert_eq!(*order.borrow(), ["second", "first"]);
}

#[test]
fn a_task_woken_by_another_thread_runs_on_the_app_thread() {
	let mut app = TestApp::new();
	let (value_sender, value) = oneshot::channel();
	let got = Rc::new(Cell::new(None));

	app.update(|cx| {
		let got = Rc::clone(&got);
		cx.foreground_executor()
			.spawn(async move {
				let value: u32 = value.await.expect("the other thread sends a value");
				got.set(Some((value, thread::current().id())));
			})
			.detach();
	});
	thread::spawn(move || value_sender.send(7).expect("the task is waiting"))
		.join()
		.expect("the other thread does not panic");
	app.run_until_parked();

	assert_eq!(got.get(), Some((7, thread::current().id())));
}

#[test]
fn a_dropped_task_is_cancelled() {
	let mut app = TestApp::new();
	let (sender, receiver) = oneshot::channel::<()>();

	let task = app.update(|cx| cx.foreground_executor().spawn(receiver));
	assert!(!sender.is_canceled(), "the task holds the receiver");
	drop(task);
	app.run_until_parked();

	assert!(
		sender.is_canceled(),
		"the future of a cancelled task is dropped, and the receiver with it"
	);
}

#[test]
fn a_detached_task_runs_to_its_end() {
	let mut app = TestApp::new();
	let (sender, receiver) = oneshot::channel::<()>();
	let finished = Rc::new(Cell::new(false));

	app.update(|cx| {
		let finished = Rc::clone(&finished);
		cx.foreground_executor()
			.spawn(async move {
				receiver.await.expect("the test sends a value");
				finished.set(true);
			})
			.detach();
	});
	sender.send(()).expect("the detached task is waiting");
	app.run_until_parked();

	assert!(finished.get());
}

#[test]
fn a_task_is_a_future_of_the_value_its_future_returns() {
	let mut app = TestApp::new();
	let sum = Rc::new(Cell::new(0));

	app.update(|cx| {
		let executor = cx.foreground_executor();
		let spawned = executor.spawn(async { 2 });
		let sum = Rc::clone(&sum);
		executor
			.spawn(async move { sum.set(Task::ready(1).await + spawned.await) })
			.detach();
	});

	assert_eq!(sum.get(), 3);
}

#[test]
fn a_task_is_run_in_a_turn_of_its_own() {
	let mut app = TestApp::new();
	let (sender, receiver) = oneshot::channel::<()>();
	let released = Rc::new(Cell::new(false));

	app.update(|cx| {
		let entity = cx.new(|_| ());
		let released = Rc::clone(&released);
		cx.observe_release(&entity, move |(), _| released.set(true))
			.detach();
		cx.foreground_executor()
			.spawn(async move {
				receiver.await.expect("the test sends a value");
				drop(entity);
			})
			.detach();
	});
	assert!(!released.get(), "the task holds the entity");
	sender.send(()).expect("the task is waiting");
	app.run_until_parked();

	assert!(
		released.get(),
		"the turn that runs a task ends as every turn does, and releases the entity the task \
		 dropped"
	);
}

/// Keeps the messages that the tests of this file log.
struct Logged(Mutex<Vec<String>>);

impl Log for Logged {
	fn enabled(&self, _metadata: &Metadata) -> bool {
		true
	}

	fn log(&self, record: &Record) {
		self.0
			.lock()
			.expect("no test panics while it holds the lock")
			.push(record.args().to_string());
	}

	fn flush(&self) {}
}

static LOGGED: Logged = Logged(Mutex::new(Vec::new()));

#[test]
fn a_task_detached_to_log_its_error_logs_it_with_the_place_that_detached_it() {
	log::set_logger(&LOGGED).expect("no other test of this file sets a logger");
	log::set_max_level(LevelFilter::Error);
	let mut app = TestApp::new();

	app.update(|cx| {
		let executor = cx.foreground_executor();
		let error = || anyhow::anyhow!("no leaves").context("out of tea");
		let failing: Task<anyhow::Result<()>> = executor.spawn(async move { Err(error()) });
		failing.detach_and_log_err(cx);
		let failing: Task<anyhow::Result<()>> = executor.spawn(async move { Err(error()) });
		failing.detach_and_log_err_with_backtrace(cx);
	});

	let logged = LOGGED
		.0
		.lock()
		.expect("no test panics while it holds the lock");
	let ours: Vec<&String> = logged
		.iter()
		.filter(|message| message.starts_with(file!()))
		.collect();
	let [plain, with_backtrace] = ours[..] else {
		panic!("each task's error is logged once with this file: {logged:?}");
	};
	assert!(plain.ends_with(": out of tea: no leaves"), "{plain}");
	assert!(with_backtrace.contains("Caused by:"), "{with_backtrace}");
}

/// The host of an app that opens no window, and so renders nothing.
struct NoWindow;

impl Host for NoWindow {
	fn submit(&mut self, _batch: Vec<u8>) {
		unreachable!("an app with no window has nothing to show its host");
	}
}

/// Waits for `value`, and tells `waiting` each time the task is left to wait for it.
async fn receive<T>(mut value: oneshot::Receiver<T>, waiting: mpsc::Sender<()>) -> T {
	poll_fn(|cx| {
		let poll = Pin::new(&mut value).poll(cx);
		if poll.is_pending() {
			waiting.send(()).expect("the test outlives the app");
		}
		poll
	})
	.await
	.expect("the test sends a value")
}

#[test]
fn a_task_woken_by_another_thread_runs_without_an_event_from_the_host() {
	let (event_sender, queue) = android::event_queue();
	let (waiting_sender, waiting) = mpsc::channel();
	let (value_sender, value) = oneshot::channel();
	let (got_sender, got) = mpsc::channel();
	let app_thread = thread::spawn(move || {
		android::connect(NoWindow, queue);
		Application::new().run(|cx| {
			cx.foreground_executor()
				.spawn(async move {
					let value: u32 = receive(value, waiting_sender).await;
					got_sender.send(value).expect("the test outlives the app");
				})
				.detach();
		});
	});

	waiting
		.recv_timeout(Duration::from_secs(60))
		.expect("the app runs the task it spawned when it launched");
	value_sender.send(7).expect("the task is waiting");

	assert_eq!(got.recv_timeout(Duration::from_secs(60)), Ok(7));
	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}

#[test]
fn a_task_woken_after_its_app_is_gone_is_not_run_or_dropped() {
	let (event_sender, queue) = android::event_queue();
	let (waiting_sender, waiting) = mpsc::channel();
	let (value_sender, value) = oneshot::channel::<()>();
	let app_thread = thread::spawn(move || {
		android::connect(NoWindow, queue);
		Application::new().run(|cx| {
			cx.foreground_executor()
				.spawn(async move {
					receive(value, waiting_sender).await;
					unreachable!("the app thread is gone, and no other thread runs its tasks");
				})
				.detach();
		});
	});
	waiting
		.recv_timeout(Duration::from_secs(60))
		.expect("the app runs the task it spawned when it launched");
	drop(event_sender);
	app_thread.join().expect("the app does not panic");

	// The wake is made on this thread. A future spawned on the app thread can be dropped only
	// there, so the receiver in it is still alive.
	value_sender
		.send(())
		.expect("the task's future is kept, with the receiver in it");
}

#[test]
fn a_task_still_queued_when_the_app_ends_is_dropped_on_the_app_thread() {
	struct ReportsDrop(mpsc::Sender<ThreadId>);

	impl Drop for ReportsDrop {
		fn drop(&mut self) {
			self.0
				.send(thread::current().id())
				.expect("the test outlives the app");
		}
	}

	let (event_sender, queue) = android::event_queue();
	let (dropped_sender, dropped) = mpsc::channel();
	// The app finds that the host is gone before it finds the task it spawned when it launched.
	drop(event_sender);
	let app_thread = thread::spawn(move || {
		android::connect(NoWindow, queue);
		let reports_drop = ReportsDrop(dropped_sender);
		Application::new().run(|cx| {
			cx.foreground_executor()
				.spawn(async move {
					pending::<()>().await;
					drop(reports_drop);
				})
				.detach();
		});
	});
	let app_thread_id = app_thread.thread().id();
	app_thread.join().expect("the app does not panic");

	assert_eq!(dropped.try_recv(), Ok(app_thread_id));
}

#[test]
fn effects_that_cause_effects_without_end_leave_room_for_tasks() {
	fn feed(stopped: Rc<Cell<bool>>, cx: &mut App) {
		if !stopped.get() {
			cx.defer(move |cx| feed(stopped, cx));
		}
	}

	let (event_sender, queue) = android::event_queue();
	let (ran_sender, ran) = mpsc::channel();
	let app_thread = thread::spawn(move || {
		android::connect(NoWindow, queue);
		Application::new().run(|cx| {
			let stopped = Rc::new(Cell::new(false));
			let stopped_by_the_task = Rc::clone(&stopped);
			cx.foreground_executor()
				.spawn(async move {
					stopped_by_the_task.set(true);
					ran_sender.send(()).expect("the test outlives the app");
				})
				.detach();
			feed(stopped, cx);
		});
	});

	ran.recv_timeout(Duration::from_secs(60))
		.expect("the app runs the task between the turns that flush the effects");
	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}
