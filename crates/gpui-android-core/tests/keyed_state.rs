//! `Window::use_keyed_state` and `use_state` give an element a state that its view keeps: the
//! same in each render of the view that uses it, through the renders that skip the view, until a
//! render does not use it or the view is no longer shown. `Window::with_id` keeps the states used
//! inside it apart from those outside.

mod batches;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::android::{Bound, DrivenElement, DrivenValue, TestApp};
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, EntityId, WeakEntity, Window, WindowOptions, div, px, red};

/// A state that a test gives an element.
struct Made;

/// The states that elements were given, and how many were made.
#[derive(Clone, Default)]
struct Uses {
	made: Rc<Cell<usize>>,
	used: Rc<RefCell<Vec<WeakEntity<Made>>>>,
}

impl Uses {
	/// An element that uses the state with `key`.
	fn keyed(&self, key: &'static str) -> Keyed {
		Keyed {
			key,
			uses: self.clone(),
		}
	}

	/// The states used since the last call, in the order they were used.
	fn take(&self) -> Vec<WeakEntity<Made>> {
		self.used.take()
	}

	/// The ids of the states used since the last call.
	fn ids(&self) -> Vec<EntityId> {
		self.take().iter().map(|state| state.entity_id()).collect()
	}

	/// Makes a state for `use_keyed_state` or `use_state`, and counts it.
	fn make(&self) -> impl FnOnce(&mut Window, &mut Context<Made>) -> Made + use<> {
		let made = Rc::clone(&self.made);
		move |_, _| {
			made.set(made.get() + 1);
			Made
		}
	}
}

#[derive(IntoElement)]
struct Keyed {
	key: &'static str,
	uses: Uses,
}

/// A component that uses the state with the key `count` inside its own id.
#[derive(IntoElement)]
struct Counter {
	id: &'static str,
	uses: Uses,
}

impl RenderOnce for Counter {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let uses = self.uses;
		let state = window.with_id(self.id, |window| {
			window.use_keyed_state("count", cx, uses.make())
		});
		uses.used.borrow_mut().push(state.downgrade());
		div()
	}
}

impl RenderOnce for Keyed {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let state = window.use_keyed_state(self.key, cx, self.uses.make());
		self.uses.used.borrow_mut().push(state.downgrade());
		div()
	}
}

type Build = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Renders what `build` makes, and counts its renders.
struct Screen {
	build: Build,
	renders: usize,
}

impl Render for Screen {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		(self.build)(window, cx)
	}
}

fn screen(
	cx: &mut App, build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> Entity<Screen> {
	cx.new(|_| Screen {
		build: Box::new(build),
		renders: 0,
	})
}

/// Opens a window on a screen that shows what `build` makes.
fn open(
	app: &mut TestApp, build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> Entity<Screen> {
	app.update(|cx| {
		let root = screen(cx, build);
		let shown = root.clone();
		cx.open_window(WindowOptions::default(), |_, _| shown)
			.expect("the app has no window yet");
		root
	})
}

/// Has `screen` show what `build` makes from its next render on.
fn show(
	app: &mut TestApp, screen: &Entity<Screen>,
	build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.build = Box::new(build);
			cx.notify();
		});
	});
}

/// Renders the screens again in one turn.
fn notify(app: &mut TestApp, screens: &[&Entity<Screen>]) {
	app.update(|cx| {
		for screen in screens {
			screen.update(cx, |_, cx| cx.notify());
		}
	});
}

fn renders(app: &mut TestApp, screen: &Entity<Screen>) -> usize {
	app.update(|cx| screen.read(cx).renders)
}

/// A box whose opacity follows the driven value that it keeps as its state.
fn faded(window: &mut Window, cx: &mut App) -> AnyElement {
	let value = window.use_keyed_state("fade", cx, |_, cx| DrivenValue::free(0.5, cx));
	div()
		.size(px(10.))
		.bind(&value, Bound::opacity([(0., 0.), (1., 1.)]))
		.into_any_element()
}

#[test]
fn a_state_is_made_once_and_is_the_same_in_each_render_of_its_view() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let keyed = uses.clone();
	let screen = open(&mut app, move |_, _| {
		div().child(keyed.keyed("count")).into_any_element()
	});
	let first = uses.ids();
	notify(&mut app, &[&screen]);
	notify(&mut app, &[&screen]);
	assert_eq!(uses.ids(), [first.clone(), first].concat());
	assert_eq!(uses.made.get(), 1);
}

#[test]
fn a_state_survives_the_renders_of_its_parent_view_with_and_without_its_own() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let keyed = uses.clone();
	let child = app.update(|cx| screen(cx, move |_, _| keyed.keyed("count").into_any_element()));
	let shown = child.clone();
	let parent = open(&mut app, move |_, _| {
		div().id("panel").child(shown.clone()).into_any_element()
	});
	let [state] = &uses.take()[..] else {
		panic!("the child uses one state");
	};
	let id = state.entity_id();

	notify(&mut app, &[&parent]);
	assert_eq!(
		renders(&mut app, &child),
		1,
		"the parent's render skips the child"
	);
	assert!(
		state.upgrade().is_some(),
		"the state survives a render that skips its view"
	);

	// Rendered on its own, the child is placed in none of the parent's elements.
	notify(&mut app, &[&child]);
	notify(&mut app, &[&parent, &child]);
	assert_eq!(uses.ids(), [id, id]);
	assert_eq!(uses.made.get(), 1);
}

#[test]
fn a_state_survives_a_change_of_the_text_style_that_its_view_inherits() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let keyed = uses.clone();
	let child = app.update(|cx| screen(cx, move |_, _| keyed.keyed("count").into_any_element()));
	let shown = child.clone();
	let parent = open(&mut app, move |_, _| {
		div().child(shown.clone()).into_any_element()
	});
	let first = uses.ids();

	let shown = child.clone();
	show(&mut app, &parent, move |_, _| {
		div()
			.text_color(red())
			.child(shown.clone())
			.into_any_element()
	});
	assert_eq!(
		renders(&mut app, &child),
		2,
		"the child is rendered with the text style it now inherits"
	);
	assert_eq!(uses.ids(), first);
	assert_eq!(uses.made.get(), 1);
}

#[test]
fn one_key_of_two_types_is_two_states() {
	struct Other;

	let mut app = TestApp::new();
	let uses = Uses::default();
	let keyed = uses.clone();
	let others = Rc::new(RefCell::new(Vec::new()));
	let other_ids = Rc::clone(&others);
	let screen = open(&mut app, move |window, cx| {
		let other = window.use_keyed_state("count", cx, |_, _| Other);
		other_ids.borrow_mut().push(other.entity_id());
		div().child(keyed.keyed("count")).into_any_element()
	});
	let first = uses.ids();
	notify(&mut app, &[&screen]);
	assert_eq!(uses.ids(), first);
	assert_eq!(uses.made.get(), 1);
	let others = others.take();
	assert_eq!(others[0], others[1]);
}

#[test]
fn two_keys_under_one_parent_are_two_states() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let keyed = uses.clone();
	let screen = open(&mut app, move |_, _| {
		div()
			.child(keyed.keyed("first"))
			.child(keyed.keyed("second"))
			.into_any_element()
	});
	let first = uses.ids();
	assert_ne!(first[0], first[1]);
	notify(&mut app, &[&screen]);
	assert_eq!(uses.ids(), first);
}

#[test]
fn one_key_under_two_parents_is_two_states() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let keyed = uses.clone();
	let screen = open(&mut app, move |_, _| {
		div()
			.child(div().id("left").child(keyed.keyed("count")))
			.child(div().id("right").child(keyed.keyed("count")))
			.into_any_element()
	});
	let first = uses.ids();
	assert_ne!(first[0], first[1]);
	notify(&mut app, &[&screen]);
	assert_eq!(uses.ids(), first);
}

#[test]
fn use_state_keys_a_state_by_where_it_is_called() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let rendered = uses.clone();
	let screen = open(&mut app, move |window, cx| {
		for _ in 0..2 {
			let first = window.use_state(cx, rendered.make());
			let second = window.use_state(cx, rendered.make());
			rendered
				.used
				.borrow_mut()
				.extend([first.downgrade(), second.downgrade()]);
		}
		div().into_any_element()
	});
	let [first, second, first_again, second_again] = uses.ids()[..] else {
		panic!("the screen uses four states");
	};
	assert_ne!(first, second);
	assert_eq!((first_again, second_again), (first, second));
	notify(&mut app, &[&screen]);
	assert_eq!(uses.ids(), [first, second, first, second]);
}

#[test]
fn one_key_inside_two_ids_is_two_states_and_inside_one_id_one() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let rendered = uses.clone();
	let screen = open(&mut app, move |window, cx| {
		for id in ["left", "right", "left"] {
			let state = window.with_id(id, |window| {
				window.use_keyed_state("count", cx, rendered.make())
			});
			rendered.used.borrow_mut().push(state.downgrade());
		}
		div().into_any_element()
	});
	let [left, right, left_again] = uses.ids()[..] else {
		panic!("the screen uses three states");
	};
	assert_ne!(left, right);
	assert_eq!(left_again, left);
	notify(&mut app, &[&screen]);
	assert_eq!(uses.ids(), [left, right, left]);
	assert_eq!(uses.made.get(), 2);
}

#[test]
fn a_key_outside_an_id_is_another_state_than_inside_it() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let rendered = uses.clone();
	open(&mut app, move |window, cx| {
		let before = window.use_keyed_state("count", cx, rendered.make());
		let inside = window.with_id("panel", |window| {
			window.use_keyed_state("count", cx, rendered.make())
		});
		let after = window.use_keyed_state("count", cx, rendered.make());
		rendered.used.borrow_mut().extend([
			before.downgrade(),
			inside.downgrade(),
			after.downgrade(),
		]);
		div().into_any_element()
	});
	let [before, inside, after] = uses.ids()[..] else {
		panic!("the screen uses three states");
	};
	assert_ne!(inside, before);
	assert_eq!(after, before);
}

#[test]
fn two_components_under_one_parent_keep_one_key_apart_inside_their_own_ids() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let counters = uses.clone();
	let screen = open(&mut app, move |_, _| {
		div()
			.id("panel")
			.child(Counter {
				id: "first",
				uses: counters.clone(),
			})
			.child(Counter {
				id: "second",
				uses: counters.clone(),
			})
			.into_any_element()
	});
	let first = uses.ids();
	assert_ne!(first[0], first[1]);
	notify(&mut app, &[&screen]);
	assert_eq!(uses.ids(), first);
}

#[test]
fn use_state_inside_two_ids_is_two_states() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let rendered = uses.clone();
	open(&mut app, move |window, cx| {
		for id in ["left", "right"] {
			let state = window.with_id(id, |window| window.use_state(cx, rendered.make()));
			rendered.used.borrow_mut().push(state.downgrade());
		}
		div().into_any_element()
	});
	let [left, right] = uses.ids()[..] else {
		panic!("the screen uses two states");
	};
	assert_ne!(left, right);
}

#[test]
fn a_state_that_notifies_renders_the_view_that_made_it_again() {
	let mut app = TestApp::new();
	let uses = Uses::default();
	let keyed = uses.clone();
	let child = app.update(|cx| screen(cx, move |_, _| keyed.keyed("count").into_any_element()));
	let shown = child.clone();
	let parent = open(&mut app, move |_, _| {
		div().child(shown.clone()).into_any_element()
	});
	let [state] = &uses.take()[..] else {
		panic!("the child uses one state");
	};
	let state = state.upgrade().expect("the child keeps its state");

	app.update(|cx| state.update(cx, |_, cx| cx.notify()));
	assert_eq!(renders(&mut app, &child), 2);
	assert_eq!(renders(&mut app, &parent), 1);
}

#[test]
fn a_state_is_dropped_once_a_render_does_not_use_it_and_its_driven_value_is_deleted() {
	let mut app = TestApp::new();
	let screen = open(&mut app, faded);
	assert!(
		batches::batches(&mut app)
			.concat()
			.iter()
			.any(|op| op.starts_with("CreateValue { value: ValueId(0)")),
		"the state's value is on the host"
	);

	show(&mut app, &screen, |_, _| div().into_any_element());
	assert!(
		batches::batches(&mut app)
			.concat()
			.contains(&"DeleteValue { value: ValueId(0) }".to_owned()),
		"the state's value is deleted"
	);
}

#[test]
fn a_state_is_dropped_once_its_view_is_no_longer_shown() {
	let mut app = TestApp::new();
	let child = app.update(|cx| screen(cx, faded));
	let parent = open(&mut app, move |_, _| {
		div().child(child.clone()).into_any_element()
	});
	app.take_batches();

	show(&mut app, &parent, |_, _| div().into_any_element());
	assert!(
		batches::batches(&mut app)
			.concat()
			.contains(&"DeleteValue { value: ValueId(0) }".to_owned()),
		"the state of a view that is still alive is deleted with its node"
	);
}

#[test]
fn a_driven_value_kept_as_a_state_is_observed_by_its_view() {
	let mut app = TestApp::new();
	open(&mut app, faded);
	assert!(
		batches::batches(&mut app)
			.concat()
			.contains(&"ObserveValue { value: ValueId(0), observed: true }".to_owned()),
		"the view observes its state, so the host reports each frame of the value"
	);
}
