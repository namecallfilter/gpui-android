//! A global is one value of its type, kept by the app. Changing it tells its observers when the
//! turn's handlers have returned, and nothing else: the window is rendered again only if one of
//! them notifies.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{
	App, Entity, Global, ReadGlobal, Subscription, UpdateGlobal, Window, WindowOptions, div,
};

#[derive(Debug, Default, PartialEq)]
struct Volume(u32);

impl Global for Volume {}

#[derive(Debug, Default, PartialEq)]
struct Muted(bool);

impl Global for Muted {}

/// What the callbacks of a test saw, in the order they ran.
type Log<T> = Rc<RefCell<Vec<T>>>;

/// Logs the volume each time it changes, or `None` once it is removed.
fn observe_volume(cx: &mut App, log: &Log<Option<u32>>) -> Subscription {
	let log = Rc::clone(log);
	cx.observe_global::<Volume>(move |cx| {
		let volume = cx.try_global::<Volume>().map(|volume| volume.0);
		log.borrow_mut().push(volume);
	})
}

#[test]
fn a_global_is_read_as_it_was_last_set() {
	let mut app = TestApp::new();

	app.update(|cx| {
		cx.set_global(Volume(1));
		cx.set_global(Volume(2));

		assert_eq!(cx.global::<Volume>(), &Volume(2));
		assert_eq!(cx.try_global::<Volume>(), Some(&Volume(2)));
		assert_eq!(
			cx.try_global::<Muted>(),
			None,
			"a global of another type was never set"
		);
	});
}

#[test]
fn a_removed_global_is_returned_and_is_no_longer_assigned() {
	let mut app = TestApp::new();

	app.update(|cx| {
		cx.set_global(Volume(3));
		assert!(cx.has_global::<Volume>(), "the global was just set");

		assert_eq!(cx.remove_global::<Volume>(), Volume(3));
		assert!(
			!cx.has_global::<Volume>(),
			"the global was removed and not set again"
		);
	});
}

#[test]
fn a_default_is_assigned_only_to_a_global_that_has_no_value() {
	let mut app = TestApp::new();

	app.update(|cx| {
		assert_eq!(
			cx.default_global::<Volume>(),
			&Volume(0),
			"the global had no value, so it is given the default"
		);
		cx.set_global(Volume(5));
		assert_eq!(
			cx.default_global::<Volume>(),
			&Volume(5),
			"the global had a value, which a default must not replace"
		);
	});
}

#[test]
fn updating_a_global_gives_it_with_the_app_and_returns_what_the_callback_returns() {
	let mut app = TestApp::new();

	let (before, muted) = app.update(|cx| {
		cx.set_global(Volume(1));
		cx.set_global(Muted(true));
		cx.update_global(|volume: &mut Volume, cx| {
			let before = volume.0;
			volume.0 = 6;
			(before, cx.global::<Muted>().0)
		})
	});

	assert_eq!((before, muted), (1, true));
	assert_eq!(app.update(|cx| cx.global::<Volume>().0), 6);
}

#[test]
fn updating_a_global_with_a_default_assigns_the_default_first() {
	let mut app = TestApp::new();

	app.update(|cx| cx.update_default_global(|volume: &mut Volume, _| volume.0 += 7));
	app.update(|cx| cx.update_default_global(|volume: &mut Volume, _| volume.0 += 7));

	assert_eq!(app.update(|cx| cx.global::<Volume>().0), 14);
}

#[test]
fn a_global_is_read_set_and_updated_through_its_own_type() {
	let mut app = TestApp::new();

	app.update(|cx| {
		Volume::set_global(cx, Volume(1));
		Volume::update_global(cx, |volume, _| volume.0 += 1);

		assert_eq!(Volume::global(cx), &Volume(2));
	});
}

struct Listener {
	heard: Vec<u32>,
}

#[test]
fn a_context_updates_a_global_with_itself_at_hand() {
	let mut app = TestApp::new();
	let notified = Rc::new(Cell::new(0));
	let listener = app.update(|cx| {
		cx.set_global(Volume(8));
		let listener = cx.new(|_| Listener { heard: Vec::new() });
		let notified = Rc::clone(&notified);
		cx.observe(&listener, move |_, _| notified.set(notified.get() + 1))
			.detach();
		listener
	});

	app.update(|cx| {
		listener.update(cx, |listener, cx| {
			let volume = cx.update_global(|volume: &mut Volume, cx| {
				cx.notify();
				volume.0
			});
			listener.heard.push(volume);
		});
	});

	assert_eq!(app.update(|cx| listener.read(cx).heard.clone()), [8]);
	assert_eq!(
		notified.get(),
		1,
		"the callback was given the context of the entity, whose `notify` names it"
	);
}

#[test]
#[should_panic(expected = "no state of type globals::Volume exists")]
fn reading_a_global_inside_its_own_update_panics() {
	let mut app = TestApp::new();

	app.update(|cx| {
		cx.set_global(Volume(1));
		cx.update_global(|_: &mut Volume, cx| cx.global::<Volume>().0);
	});
}

#[test]
fn a_global_that_is_being_updated_is_out_of_the_app_and_comes_back_as_its_update_left_it() {
	let mut app = TestApp::new();

	let inside = app.update(|cx| {
		cx.set_global(Volume(1));
		cx.update_global(|volume: &mut Volume, cx| {
			let inside = (
				cx.has_global::<Volume>(),
				cx.try_global::<Volume>().is_some(),
			);
			cx.set_global(Volume(9));
			volume.0 = 5;
			inside
		})
	});

	assert_eq!(inside, (false, false));
	assert_eq!(
		app.update(|cx| cx.global::<Volume>().0),
		5,
		"the value that the update was given replaces the one set meanwhile"
	);
}

#[test]
#[should_panic(expected = "no state of type globals::Volume exists")]
fn borrowing_a_global_mutably_inside_its_own_update_panics() {
	let mut app = TestApp::new();

	app.update(|cx| {
		cx.set_global(Volume(1));
		cx.update_global(|_: &mut Volume, cx| cx.global_mut::<Volume>().0 = 2);
	});
}

#[test]
#[should_panic(expected = "no global added for globals::Volume")]
fn removing_a_global_inside_its_own_update_panics() {
	let mut app = TestApp::new();

	app.update(|cx| {
		cx.set_global(Volume(1));
		cx.update_global(|_: &mut Volume, cx| cx.remove_global::<Volume>());
	});
}

#[test]
#[should_panic(expected = "no global registered of type globals::Volume")]
fn updating_a_global_inside_its_own_update_panics() {
	let mut app = TestApp::new();

	app.update(|cx| {
		cx.set_global(Volume(1));
		cx.update_global(|_: &mut Volume, cx| {
			cx.update_global(|volume: &mut Volume, _| volume.0 += 1);
		});
	});
}

#[test]
#[should_panic(expected = "no global registered of type globals::Volume")]
fn updating_a_global_that_was_never_set_panics() {
	let mut app = TestApp::new();

	app.update(|cx| cx.update_global(|volume: &mut Volume, _| volume.0 += 1));
}

#[test]
fn an_observer_of_a_global_runs_once_when_the_turn_that_changed_it_has_returned() {
	let mut app = TestApp::new();
	let log = Log::default();
	app.update(|cx| {
		cx.set_global(Volume(0));
		observe_volume(cx, &log).detach();
	});

	app.update(|cx| {
		cx.set_global(Volume(1));
		cx.global_mut::<Volume>().0 = 2;
		cx.update_global(|volume: &mut Volume, _| volume.0 = 3);
		assert_eq!(
			*log.borrow(),
			[None; 0],
			"the turn that changes the global has not returned"
		);
	});

	assert_eq!(
		*log.borrow(),
		[Some(3)],
		"the three changes of one turn are told as one"
	);
}

#[test]
fn every_way_of_changing_a_global_tells_its_observers() {
	let mut app = TestApp::new();
	let log = Log::default();
	app.update(|cx| observe_volume(cx, &log).detach());

	app.update(|cx| cx.set_global(Volume(1)));
	app.update(|cx| cx.global_mut::<Volume>().0 = 2);
	app.update(|cx| cx.update_global(|volume: &mut Volume, _| volume.0 = 3));
	app.update(|cx| cx.default_global::<Volume>().0 = 4);
	app.update(|cx| cx.update_default_global(|volume: &mut Volume, _| volume.0 = 5));
	app.update(|cx| cx.remove_global::<Volume>());

	assert_eq!(*log.borrow(), [
		Some(1),
		Some(2),
		Some(3),
		Some(4),
		Some(5),
		None
	]);
}

#[test]
fn changing_a_global_tells_only_the_observers_of_that_global() {
	let mut app = TestApp::new();
	let log = Log::default();
	let muted = Rc::new(Cell::new(0));
	app.update(|cx| {
		observe_volume(cx, &log).detach();
		let muted = Rc::clone(&muted);
		cx.observe_global::<Muted>(move |_| muted.set(muted.get() + 1))
			.detach();
	});

	app.update(|cx| cx.set_global(Volume(1)));

	assert_eq!(*log.borrow(), [Some(1)]);
	assert_eq!(muted.get(), 0, "only `Volume` changed, not `Muted`");
}

#[test]
fn an_observer_of_a_global_is_told_only_of_changes_made_after_it_was_registered() {
	let mut app = TestApp::new();
	let log = Log::default();

	app.update(|cx| {
		cx.set_global(Volume(1));
		observe_volume(cx, &log).detach();
	});
	assert_eq!(
		*log.borrow(),
		[None; 0],
		"the global was set before the observer was registered"
	);

	app.update(|cx| cx.set_global(Volume(2)));
	assert_eq!(*log.borrow(), [Some(2)]);
}

#[test]
fn an_observer_of_a_global_runs_until_its_subscription_is_dropped() {
	let mut app = TestApp::new();
	let log = Log::default();
	let subscription = app.update(|cx| observe_volume(cx, &log));

	app.update(|cx| cx.set_global(Volume(1)));
	drop(subscription);
	app.update(|cx| cx.set_global(Volume(2)));

	assert_eq!(*log.borrow(), [Some(1)]);
}

#[test]
fn an_observer_that_changes_its_global_is_told_of_that_change_too() {
	let mut app = TestApp::new();
	let log = Log::default();
	app.update(|cx| {
		let log = Rc::clone(&log);
		cx.observe_global::<Volume>(move |cx| {
			let volume = cx.global::<Volume>().0;
			log.borrow_mut().push(volume);
			if volume < 3 {
				cx.set_global(Volume(volume + 1));
			}
		})
		.detach();
	});

	app.update(|cx| cx.set_global(Volume(1)));

	assert_eq!(*log.borrow(), [1, 2, 3]);
}

#[test]
fn a_change_of_a_global_is_told_in_the_order_the_turn_asked_for_its_effects() {
	let mut app = TestApp::new();
	let log: Log<&str> = Log::default();
	let push = |entry: &'static str| {
		let log = Rc::clone(&log);
		move || log.borrow_mut().push(entry)
	};
	let listener = app.update(|cx| {
		let changed = push("global changed");
		cx.observe_global::<Volume>(move |_| changed()).detach();
		let listener = cx.new(|_| Listener { heard: Vec::new() });
		let notified = push("notified");
		cx.observe(&listener, move |_, _| notified()).detach();
		listener
	});

	app.update(|cx| {
		let first = push("first deferred");
		cx.defer(move |_| first());
		cx.set_global(Volume(1));
		listener.update(cx, |_, cx| cx.notify());
		cx.set_global(Volume(2));
		let last = push("last deferred");
		cx.defer(move |_| last());
	});

	assert_eq!(*log.borrow(), [
		"first deferred",
		"global changed",
		"notified",
		"last deferred"
	]);
}

#[test]
fn an_observer_of_a_global_made_in_a_context_updates_its_entity_and_ends_with_it() {
	let mut app = TestApp::new();
	let calls = Rc::new(Cell::new(0));
	let listener = app.update(|cx| {
		let calls = Rc::clone(&calls);
		cx.new(|cx| {
			cx.observe_global::<Volume>(move |listener: &mut Listener, cx| {
				calls.set(calls.get() + 1);
				listener.heard.push(cx.global::<Volume>().0);
			})
			.detach();
			Listener { heard: Vec::new() }
		})
	});

	app.update(|cx| cx.set_global(Volume(1)));
	assert_eq!(app.update(|cx| listener.read(cx).heard.clone()), [1]);

	app.update(move |_| drop(listener));
	app.update(|cx| cx.set_global(Volume(2)));
	assert_eq!(calls.get(), 1);
	assert_eq!(
		Rc::strong_count(&calls),
		1,
		"the observer is dropped when the global next changes after its entity is released"
	);
}

#[test]
fn an_observer_made_in_a_context_is_told_only_of_changes_made_after_it_was_registered() {
	let mut app = TestApp::new();

	let listener = app.update(|cx| {
		cx.set_global(Volume(1));
		cx.new(|cx| {
			cx.observe_global::<Volume>(|listener: &mut Listener, cx| {
				listener.heard.push(cx.global::<Volume>().0);
			})
			.detach();
			Listener { heard: Vec::new() }
		})
	});
	assert_eq!(
		app.update(|cx| listener.read(cx).heard.clone()),
		[0; 0],
		"the global was set before the observer was registered"
	);

	app.update(|cx| cx.set_global(Volume(2)));
	assert_eq!(app.update(|cx| listener.read(cx).heard.clone()), [2]);
}

/// Shows the volume, which it reads from the global each time it renders, and counts its renders.
struct Meter {
	renders: Rc<Cell<u32>>,
}

impl Render for Meter {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.renders.set(self.renders.get() + 1);
		let volume = cx.try_global::<Volume>().map_or(0, |volume| volume.0);
		div().child(volume.to_string())
	}
}

fn open_meter(cx: &mut App, renders: &Rc<Cell<u32>>) -> Entity<Meter> {
	let meter = cx.new(|_| Meter {
		renders: Rc::clone(renders),
	});
	let root = meter.clone();
	cx.open_window(WindowOptions::default(), |_, _| root)
		.expect("the app has no window yet");
	meter
}

#[test]
fn changing_a_global_does_not_render_the_window() {
	let mut app = TestApp::new();
	let renders = Rc::new(Cell::new(0));
	app.update(|cx| open_meter(cx, &renders));
	app.take_batches();

	app.update(|cx| cx.set_global(Muted(true)));

	assert_eq!(renders.get(), 1, "no entity notified");
	assert_eq!(app.take_batches(), [[0_u8; 0]; 0]);
}

#[test]
fn a_view_that_read_a_global_while_rendering_is_not_rendered_again_when_it_changes() {
	let mut app = TestApp::new();
	let renders = Rc::new(Cell::new(0));
	app.update(|cx| {
		cx.set_global(Volume(1));
		open_meter(cx, &renders)
	});
	app.take_batches();

	app.update(|cx| cx.set_global(Volume(2)));

	assert_eq!(
		renders.get(),
		1,
		"reading a global records nothing, and no entity notified"
	);
	assert_eq!(app.take_batches(), [[0_u8; 0]; 0]);
}

#[test]
fn a_view_that_observes_a_global_and_notifies_is_rendered_again_when_it_changes() {
	let mut app = TestApp::new();
	let renders = Rc::new(Cell::new(0));
	app.update(|cx| {
		cx.set_global(Volume(1));
		let meter = open_meter(cx, &renders);
		meter.update(cx, |_, cx| {
			cx.observe_global::<Volume>(|_, cx| cx.notify()).detach();
		});
	});
	app.take_batches();

	app.update(|cx| cx.set_global(Volume(2)));

	assert_eq!(renders.get(), 2);
	assert_eq!(
		app.take_batches().len(),
		1,
		"the render shows the new volume, so the host is sent the changed text"
	);
}
