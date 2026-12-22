//! Observers, subscribers and deferred calls run once the turn's handlers have returned, in the
//! order the turn asked for them, and before the window is rendered.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use gpui::android::{self, AttachmentId, ClickSource, Host, HostEvent, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{
	App, Application, Entity, EventEmitter, Modifiers, Subscription, Window, WindowOptions, div,
};
use gpui_android_wire::Batch;

struct Counter {
	count: u32,
}

struct Changed(u32);

struct Reset;

impl EventEmitter<Changed> for Counter {}

impl EventEmitter<Reset> for Counter {}

/// What the callbacks of a test saw, in the order they ran.
type Log<T> = Rc<RefCell<Vec<T>>>;

fn counter(app: &mut TestApp) -> Entity<Counter> {
	app.update(|cx| cx.new(|_| Counter { count: 0 }))
}

/// Sets the count and notifies, in a turn of its own.
fn set(app: &mut TestApp, counter: &Entity<Counter>, count: u32) {
	app.update(|cx| {
		counter.update(cx, |counter, cx| {
			counter.count = count;
			cx.notify();
		});
	});
}

/// Logs the count each time `counter` notifies.
fn observe_count(cx: &mut App, counter: &Entity<Counter>, log: &Log<u32>) -> Subscription {
	let log = Rc::clone(log);
	cx.observe(counter, move |counter, cx| {
		log.borrow_mut().push(counter.read(cx).count);
	})
}

#[test]
fn an_observer_runs_once_when_the_turn_that_notified_has_returned() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let log = Log::default();
	app.update(|cx| observe_count(cx, &counter, &log).detach());

	app.update(|cx| {
		for count in [1, 2] {
			counter.update(cx, |counter, cx| {
				counter.count = count;
				cx.notify();
			});
		}
		assert_eq!(*log.borrow(), [0; 0]);
	});

	assert_eq!(*log.borrow(), [2]);
}

#[test]
fn an_observer_runs_until_its_subscription_is_dropped() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let log = Log::default();
	let subscription = app.update(|cx| observe_count(cx, &counter, &log));

	set(&mut app, &counter, 1);
	drop(subscription);
	set(&mut app, &counter, 2);

	assert_eq!(*log.borrow(), [1]);
}

#[test]
fn joined_subscriptions_end_together() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let log = Log::default();
	let joined = app.update(|cx| {
		Subscription::join(
			observe_count(cx, &counter, &log),
			observe_count(cx, &counter, &log),
		)
	});

	set(&mut app, &counter, 1);
	drop(joined);
	set(&mut app, &counter, 2);

	assert_eq!(*log.borrow(), [1, 1]);
}

#[test]
fn an_observer_can_drop_its_own_subscription_and_others_while_it_runs() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let calls = Rc::new(Cell::new(0));
	let own: Rc<RefCell<Option<Subscription>>> = Rc::default();
	let subscription = app.update(|cx| {
		let calls = Rc::clone(&calls);
		let own = Rc::clone(&own);
		cx.observe(&counter, move |counter, cx| {
			calls.set(calls.get() + 1);
			drop(cx.observe(&counter, |_, _| {}));
			own.borrow_mut().take();
		})
	});
	*own.borrow_mut() = Some(subscription);

	set(&mut app, &counter, 1);
	set(&mut app, &counter, 2);

	assert_eq!(calls.get(), 1);
}

#[test]
fn a_subscription_can_be_dropped_with_a_callback_that_owns_another() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let log = Log::default();
	let outer = app.update(|cx| {
		let inner = observe_count(cx, &counter, &log);
		cx.observe(&counter, move |_, _| {
			let _: &Subscription = &inner;
		})
	});

	drop(outer);
	set(&mut app, &counter, 1);

	assert_eq!(*log.borrow(), [0; 0]);
}

struct Mirror {
	seen: Vec<u32>,
}

#[test]
fn an_observer_made_in_a_context_updates_its_entity_and_ends_with_it() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let calls = Rc::new(Cell::new(0));
	let mirror = app.update(|cx| {
		let calls = Rc::clone(&calls);
		cx.new(|cx| {
			cx.observe(&counter, move |mirror: &mut Mirror, counter, cx| {
				calls.set(calls.get() + 1);
				mirror.seen.push(counter.read(cx).count);
			})
			.detach();
			Mirror { seen: Vec::new() }
		})
	});

	set(&mut app, &counter, 1);
	assert_eq!(app.update(|cx| mirror.read(cx).seen.clone()), [1]);

	app.update(move |_| drop(mirror));
	set(&mut app, &counter, 2);
	assert_eq!(calls.get(), 1);
	assert_eq!(
		Rc::strong_count(&calls),
		1,
		"the observer is dropped once its entity is released"
	);
}

#[test]
fn an_entity_observes_and_subscribes_to_itself() {
	struct Tally {
		notified: u32,
		changes: Vec<u32>,
	}

	impl EventEmitter<Changed> for Tally {}

	let mut app = TestApp::new();
	let tally = app.update(|cx| {
		cx.new(|cx| {
			cx.observe_self(|tally: &mut Tally, _| tally.notified += 1)
				.detach();
			cx.subscribe_self(|tally: &mut Tally, changed: &Changed, _| {
				tally.changes.push(changed.0);
			})
			.detach();
			Tally {
				notified: 0,
				changes: Vec::new(),
			}
		})
	});

	app.update(|cx| {
		tally.update(cx, |_, cx| {
			cx.notify();
			cx.emit(Changed(4));
		});
	});

	let (notified, changes) = app.update(|cx| {
		let tally = tally.read(cx);
		(tally.notified, tally.changes.clone())
	});
	assert_eq!((notified, changes), (1, vec![4]));
}

#[test]
fn a_subscriber_gets_the_events_of_its_type_in_the_order_they_were_emitted() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let log: Log<String> = Log::default();
	app.update(|cx| {
		let changes = Rc::clone(&log);
		cx.subscribe(&counter, move |_, changed: &Changed, _| {
			changes.borrow_mut().push(format!("changed {}", changed.0));
		})
		.detach();
		let resets = Rc::clone(&log);
		cx.subscribe(&counter, move |_, _: &Reset, _| {
			resets.borrow_mut().push("reset".to_owned());
		})
		.detach();
	});

	app.update(|cx| {
		counter.update(cx, |_, cx| {
			cx.emit(Changed(1));
			cx.emit(Reset);
			cx.emit(Changed(2));
		});
	});

	assert_eq!(*log.borrow(), ["changed 1", "reset", "changed 2"]);
}

#[test]
fn a_subscriber_gets_only_the_events_emitted_after_it_subscribed() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let log = Log::default();

	app.update(|cx| {
		counter.update(cx, |_, cx| cx.emit(Changed(1)));
		let seen = Rc::clone(&log);
		cx.subscribe(&counter, move |_, changed: &Changed, _| {
			seen.borrow_mut().push(changed.0);
		})
		.detach();
		counter.update(cx, |_, cx| cx.emit(Changed(2)));
	});

	assert_eq!(*log.borrow(), [2]);
}

#[test]
fn a_subscriber_made_in_a_context_updates_its_entity() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let mirror = app.update(|cx| {
		cx.new(|cx| {
			cx.subscribe(&counter, |mirror: &mut Mirror, _, changed: &Changed, _| {
				mirror.seen.push(changed.0);
			})
			.detach();
			Mirror { seen: Vec::new() }
		})
	});

	app.update(|cx| counter.update(cx, |_, cx| cx.emit(Changed(3))));

	assert_eq!(app.update(|cx| mirror.read(cx).seen.clone()), [3]);
}

#[test]
fn effects_run_in_the_order_the_turn_asked_for_them() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let log: Log<&str> = Log::default();
	let push = |entry: &'static str| {
		let log = Rc::clone(&log);
		move || log.borrow_mut().push(entry)
	};
	app.update(|cx| {
		let notified = push("notified");
		cx.observe(&counter, move |_, _| notified()).detach();
		let changed = push("changed");
		cx.subscribe(&counter, move |_, _: &Changed, _| changed())
			.detach();
	});

	app.update(|cx| {
		let first = push("first deferred");
		cx.defer(move |_| first());
		counter.update(cx, |_, cx| {
			cx.notify();
			cx.emit(Changed(1));
		});
		let last = push("last deferred");
		cx.defer(move |_| last());
	});

	assert_eq!(*log.borrow(), [
		"first deferred",
		"notified",
		"changed",
		"last deferred"
	]);
}

#[test]
fn a_deferred_call_runs_when_no_entity_is_being_updated() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);

	app.update(|cx| {
		counter.update(cx, |_, cx| {
			let counter = cx.entity();
			cx.defer(move |cx| counter.update(cx, |counter, _| counter.count += 1));
		});
	});

	assert_eq!(app.update(|cx| counter.read(cx).count), 1);
}

/// Shows the count it was last told, and counts its renders.
struct Display {
	shown: u32,
	renders: Rc<Cell<u32>>,
}

impl Render for Display {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders.set(self.renders.get() + 1);
		div().child(self.shown.to_string())
	}
}

#[test]
fn what_an_observer_changes_is_in_the_render_of_the_turn_that_notified() {
	let mut app = TestApp::new();
	let counter = counter(&mut app);
	let renders = Rc::new(Cell::new(0));
	let display = app.update(|cx| {
		let display = cx.new(|cx| {
			cx.observe(&counter, |display: &mut Display, counter, cx| {
				display.shown = counter.read(cx).count;
				cx.notify();
			})
			.detach();
			Display {
				shown: 0,
				renders: Rc::clone(&renders),
			}
		});
		let root = display.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		display
	});
	assert_eq!(renders.get(), 1);

	set(&mut app, &counter, 5);

	assert_eq!(app.update(|cx| display.read(cx).shown), 5);
	assert_eq!(renders.get(), 2);
}

/// Notifies while it renders, the first few times, and counts its renders.
struct Restless {
	renders: Rc<Cell<u32>>,
}

impl Render for Restless {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.renders.set(self.renders.get() + 1);
		if self.renders.get() < 3 {
			cx.notify();
		}
		div()
	}
}

#[test]
fn a_notify_made_while_rendering_reaches_no_observer() {
	let mut app = TestApp::new();
	let renders = Rc::new(Cell::new(0));
	let observed = Rc::new(Cell::new(0));

	app.update(|cx| {
		let root = cx.new(|_| Restless {
			renders: Rc::clone(&renders),
		});
		let observed = Rc::clone(&observed);
		let other = cx.new(|_| Counter { count: 0 });
		// An observer that notifies would have each of those renders cause the next.
		cx.observe(&root, move |_, cx| {
			observed.set(observed.get() + 1);
			other.update(cx, |_, cx| cx.notify());
		})
		.detach();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
	});

	assert_eq!((renders.get(), observed.get()), (1, 0));
}

/// Defers a call each time it renders, which reports that it ran.
struct Deferring {
	ran: Sender<()>,
}

impl Render for Deferring {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ran = self.ran.clone();
		cx.defer(move |_| ran.send(()).expect("the test outlives the app"));
		div()
	}
}

fn open_deferring(cx: &mut App, ran: Sender<()>) {
	let root = cx.new(|_| Deferring { ran });
	cx.open_window(WindowOptions::default(), |_, _| root)
		.expect("the app has no window yet");
}

#[test]
fn an_effect_made_while_rendering_runs_without_another_event() {
	let mut app = TestApp::new();
	let (ran_sender, ran) = mpsc::channel();
	// An applied batch is an event, and its turn would flush the effect.
	app.hold_acknowledgements();

	app.update(|cx| open_deferring(cx, ran_sender));

	assert_eq!(ran.try_recv(), Ok(()));
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

#[test]
fn a_render_can_cause_the_next_thousands_of_times_in_one_update() {
	const RENDERS: u32 = 5_000;

	struct Chain {
		renders: u32,
	}

	impl Render for Chain {
		fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			self.renders += 1;
			if self.renders < RENDERS {
				let chain = cx.entity();
				cx.defer(move |cx| chain.update(cx, |_, cx| cx.notify()));
			}
			div().child(self.renders.to_string())
		}
	}

	let mut app = TestApp::new();

	let chain = app.update(|cx| {
		let chain = cx.new(|_| Chain { renders: 0 });
		let root = chain.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		chain
	});

	assert_eq!(app.update(|cx| chain.read(cx).renders), RENDERS);
}

#[test]
fn an_effect_made_while_rendering_runs_without_another_event_from_the_host() {
	let (batch_sender, _batches) = mpsc::channel();
	let (event_sender, queue) = android::event_queue();
	let (ran_sender, ran) = mpsc::channel();
	let app_thread = thread::spawn(move || {
		android::connect(ChannelHost(batch_sender), queue);
		Application::new().run(|cx| open_deferring(cx, ran_sender));
	});

	event_sender
		.send(HostEvent::Attached {
			attachment: AttachmentId(1),
			window: None,
			environment: Box::default(),
		})
		.expect("the app runs until the events end");

	ran.recv_timeout(Duration::from_secs(60))
		.expect("the app flushes the effects of a render in a turn of its own");
	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}

#[test]
fn release_callbacks_run_with_the_entity_when_its_last_handle_is_dropped() {
	let mut app = TestApp::new();
	let log: Log<String> = Log::default();
	let push = |entry: &'static str| {
		let log = Rc::clone(&log);
		move |count: u32| log.borrow_mut().push(format!("{entry} at {count}"))
	};
	let counter = app.update(|cx| {
		let on_release = push("released");
		cx.new(|cx| {
			cx.on_release(move |counter: &mut Counter, _| on_release(counter.count))
				.detach();
			Counter { count: 0 }
		})
	});
	let mirror = app.update(|cx| {
		let observed = push("observed");
		cx.observe_release(&counter, move |counter, _| observed(counter.count))
			.detach();
		let cancelled = push("cancelled");
		drop(cx.observe_release(&counter, move |counter, _| cancelled(counter.count)));
		cx.new(|cx| {
			cx.observe_release(&counter, |mirror: &mut Mirror, counter, _| {
				mirror.seen.push(counter.count);
			})
			.detach();
			Mirror { seen: Vec::new() }
		})
	});

	set(&mut app, &counter, 7);
	assert_eq!(*log.borrow(), [""; 0]);
	app.update(move |_| drop(counter));

	assert_eq!(*log.borrow(), ["released at 7", "observed at 7"]);
	assert_eq!(app.update(|cx| mirror.read(cx).seen.clone()), [7]);
}

/// Counts for as long as it is not stopped, one deferred call after another, and stops when it
/// is clicked.
struct Feed {
	fed: u64,
	stopped: bool,
}

impl Render for Feed {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let state = if self.stopped { "stopped" } else { "feeding" };
		div()
			.id("stop")
			.on_click(cx.listener(|feed, _, _, cx| {
				feed.stopped = true;
				cx.notify();
			}))
			.child(format!("{state} {}", self.fed))
	}
}

fn feed(feed_entity: Entity<Feed>, cx: &mut App) {
	let stopped = feed_entity.update(cx, |feed, cx| {
		feed.fed += 1;
		cx.notify();
		feed.stopped
	});
	if !stopped {
		cx.defer(move |cx| feed(feed_entity, cx));
	}
}

#[test]
fn effects_that_cause_effects_without_end_leave_room_for_the_hosts_events() {
	const ATTACHMENT: AttachmentId = AttachmentId(1);
	const ROOT: NodeId = NodeId(0);

	let (batch_sender, batches) = mpsc::channel();
	let (event_sender, queue) = android::event_queue();
	let app_thread = thread::spawn(move || {
		android::connect(ChannelHost(batch_sender), queue);
		Application::new().run(|cx| {
			let root = cx.new(|_| Feed {
				fed: 0,
				stopped: false,
			});
			let fed = root.clone();
			cx.open_window(WindowOptions::default(), |_, _| root)
				.expect("the app has no window yet");
			feed(fed, cx);
		});
	});
	let send = |event| {
		event_sender
			.send(event)
			.expect("the app runs until the events end");
	};
	// The sequence number of the next batch, and whether it shows the feed stopped.
	let next_batch = || {
		let bytes = batches
			.recv_timeout(Duration::from_secs(60))
			.expect("the app renders between the turns that flush the feed's effects");
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		let stopped = batch.ops().any(|op| format!("{op:?}").contains("stopped"));
		(batch.header().seq, stopped)
	};

	send(HostEvent::Attached {
		attachment: ATTACHMENT,
		window: None,
		environment: Box::default(),
	});
	let (seq, _) = next_batch();
	send(HostEvent::Applied {
		attachment: ATTACHMENT,
		seq,
	});
	send(HostEvent::Click {
		attachment: ATTACHMENT,
		seq,
		node: ROOT,
		source: ClickSource::Touch,
		x: 0.,
		y: 0.,
		modifiers: Modifiers::none(),
		click_count: 1,
	});
	loop {
		let (seq, stopped) = next_batch();
		if stopped {
			break;
		}
		send(HostEvent::Applied {
			attachment: ATTACHMENT,
			seq,
		});
	}

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}
