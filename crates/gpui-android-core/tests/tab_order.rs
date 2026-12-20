//! `focus_next` and `focus_prev` move focus through the tab stops in the order of their indexes,
//! group by group, and the host is told what its own keys need to do the same.

mod batches;

use std::iter;

use batches::batches;
use gpui::android::{NodeId, OverlayBehavior, TestApp, overlay};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, Entity, FocusHandle, ListAlignment, ListState, Window, WindowOptions,
	div, list, px,
};

const NAMES: [&str; 5] = ["a", "b", "c", "d", "e"];
const BUTTON: NodeId = NodeId(1);

/// A button that moves focus with `go`, and the elements that `build` builds, which track the
/// handles and are the nodes from 2 on.
struct Screen {
	handles: [FocusHandle; 5],
	list: ListState,
	build: fn(&Screen) -> Vec<AnyElement>,
	go: fn(&Screen, &mut Window, &mut App),
	/// The name of the handle that had focus once `go` had moved it.
	focused: Option<&'static str>,
}

impl Render for Screen {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let go = cx.listener(|screen, _, window, cx| {
			(screen.go)(screen, window, cx);
			let focused = window.focused(cx);
			let mut named = iter::zip(NAMES, &screen.handles);
			let named = named.find(|(_, handle)| focused.as_ref() == Some(*handle));
			screen.focused = named.map(|(name, _)| name);
			cx.notify();
		});
		let button = div().id("button").on_click(go);
		div().child(button).children((self.build)(self))
	}
}

impl Screen {
	fn handle(&self, name: &str) -> FocusHandle {
		let at = NAMES.iter().position(|known| *known == name);
		self.handles[at.expect("the screen has a handle of that name")].clone()
	}

	/// An element that tracks the handle `name`, which says nothing of the tab order.
	fn tracks(&self, name: &str) -> Div {
		div().track_focus(&self.handle(name))
	}

	/// An element that tracks the handle `name`, which is a tab stop at `index`.
	fn stop(&self, name: &str, index: isize) -> Div {
		div().track_focus(&self.handle(name).tab_index(index).tab_stop(true))
	}
}

fn open(app: &mut TestApp, build: fn(&Screen) -> Vec<AnyElement>) -> Entity<Screen> {
	app.update(|cx| {
		let screen = cx.new(|cx| Screen {
			handles: NAMES.map(|_| cx.focus_handle()),
			list: ListState::new(2, ListAlignment::Top, px(100.)),
			build,
			go: |_, _, _| {},
			focused: None,
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	})
}

/// Moves focus with `go`, and returns the name of the handle that has it then.
fn after(
	app: &mut TestApp, screen: &Entity<Screen>, go: fn(&Screen, &mut Window, &mut App),
) -> Option<&'static str> {
	app.update(|cx| screen.update(cx, |screen, _| screen.go = go));
	app.click(BUTTON);
	app.update(|cx| screen.read(cx).focused)
}

fn next(app: &mut TestApp, screen: &Entity<Screen>) -> Option<&'static str> {
	after(app, screen, |_, window, cx| window.focus_next(cx))
}

fn prev(app: &mut TestApp, screen: &Entity<Screen>) -> Option<&'static str> {
	after(app, screen, |_, window, cx| window.focus_prev(cx))
}

/// Checks that from nothing focused, `focus_next` goes through `order` and back to its start, and
/// that `focus_prev` goes through it the other way.
fn assert_order(app: &mut TestApp, screen: &Entity<Screen>, order: &[&'static str]) {
	for name in order.iter().chain(order.first()) {
		assert_eq!(next(app, screen), Some(*name), "next, in {order:?}");
	}
	after(app, screen, |_, window, cx| window.blur(cx));
	for name in order.iter().rev().chain(order.last()) {
		assert_eq!(prev(app, screen), Some(*name), "prev, in {order:?}");
	}
}

#[test]
fn focus_goes_from_lower_indexes_to_higher_and_through_equal_ones_as_they_are_shown() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		vec![
			screen.stop("a", 1).into_any_element(),
			screen.stop("b", 0).into_any_element(),
			screen.stop("c", 1).into_any_element(),
			screen.stop("d", -1).into_any_element(),
			screen.stop("e", 0).into_any_element(),
		]
	});
	assert_order(&mut app, &screen, &["d", "b", "e", "a", "c"]);
}

#[test]
fn an_element_that_is_no_tab_stop_is_passed_over_and_is_where_focus_goes_on_from() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		vec![
			screen.stop("a", 0).into_any_element(),
			screen.tracks("b").into_any_element(),
			screen.stop("c", 0).into_any_element(),
		]
	});
	assert_order(&mut app, &screen, &["a", "c"]);
	let from_b = |screen: &Screen, window: &mut Window, cx: &mut App| {
		screen.handle("b").focus(window, cx);
		window.focus_next(cx);
	};
	assert_eq!(after(&mut app, &screen, from_b), Some("c"));
	let from_b = |screen: &Screen, window: &mut Window, cx: &mut App| {
		screen.handle("b").focus(window, cx);
		window.focus_prev(cx);
	};
	assert_eq!(after(&mut app, &screen, from_b), Some("a"));
}

#[test]
fn the_stops_of_a_group_come_together_at_its_index_after_those_that_are_in_none() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		let inner = div().tab_group().tab_index(5).tab_stop(false);
		let group = div()
			.tab_group()
			.tab_index(1)
			.tab_stop(false)
			.track_focus(&screen.handle("e"))
			.child(inner.child(screen.stop("b", 3)))
			.child(screen.stop("c", 5));
		vec![
			screen.stop("a", 2).into_any_element(),
			screen.stop("d", 1).into_any_element(),
			group.into_any_element(),
		]
	});
	assert_order(&mut app, &screen, &["d", "c", "b", "a"]);
	let into_the_group = |screen: &Screen, window: &mut Window, cx: &mut App| {
		screen.handle("e").focus(window, cx);
		window.focus_next(cx);
	};
	assert_eq!(after(&mut app, &screen, into_the_group), Some("c"));
}

#[test]
fn an_element_says_its_place_where_its_handle_does_not() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		vec![
			screen.tracks("a").tab_index(3).into_any_element(),
			screen.tracks("b").tab_index(2).into_any_element(),
			screen.stop("c", 1).tab_index(4).into_any_element(),
			screen.stop("d", 0).tab_stop(false).into_any_element(),
		]
	});
	assert_order(&mut app, &screen, &["d", "c", "b", "a"]);
}

#[test]
fn what_is_hidden_is_not_in_the_order() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		vec![
			screen.stop("a", 0).into_any_element(),
			div()
				.invisible()
				.child(screen.stop("b", 0))
				.into_any_element(),
			screen.stop("c", 0).hidden().into_any_element(),
			screen.stop("d", 0).into_any_element(),
		]
	});
	assert_order(&mut app, &screen, &["a", "d"]);
}

#[test]
fn an_overlay_comes_after_what_is_beneath_it() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		let over = overlay().child(screen.stop("a", -1));
		vec![
			div().child(over).into_any_element(),
			screen.stop("b", 1).into_any_element(),
		]
	});
	assert_order(&mut app, &screen, &["b", "a"]);
}

#[test]
fn focus_stays_in_a_modal_overlay_and_what_is_above_it() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		let above = overlay().child(screen.stop("c", 0));
		let modal = overlay().modal().child(screen.stop("b", 0)).child(above);
		vec![
			screen.stop("a", 0).into_any_element(),
			modal.into_any_element(),
		]
	});
	after(&mut app, &screen, |_, window, cx| window.blur(cx));
	assert_order(&mut app, &screen, &["b", "c"]);
}

#[test]
fn an_overlay_that_traps_no_focus_leaves_what_is_beneath_it_in_the_order() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		let above = overlay().child(screen.stop("c", 0));
		let blocking = overlay()
			.behavior(OverlayBehavior::MODAL.trap_focus(false))
			.child(screen.stop("b", 0))
			.child(above);
		vec![
			screen.stop("a", 0).into_any_element(),
			blocking.into_any_element(),
		]
	});
	assert_order(&mut app, &screen, &["a", "b", "c"]);
}

#[test]
fn overlays_come_in_the_order_they_are_stacked_in_and_focus_stays_in_the_topmost_that_traps_it() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		let top = overlay().z_index(2).child(screen.stop("e", 0));
		let trap = overlay().modal().z_index(1).child(screen.stop("c", 0));
		let beneath = overlay().child(screen.stop("d", 0));
		vec![
			screen.stop("a", 0).into_any_element(),
			div().child(top).into_any_element(),
			div().child(trap).into_any_element(),
			div().child(beneath).into_any_element(),
		]
	});
	after(&mut app, &screen, |_, window, cx| window.blur(cx));
	assert_order(&mut app, &screen, &["c", "e"]);
}

#[test]
fn the_rows_of_a_list_come_together_where_the_list_does() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		let stops = [screen.handle("b"), screen.handle("c")];
		let rows = list(screen.list.clone(), move |row, _, _| {
			let index = if row == 0 { 7 } else { 6 };
			div()
				.track_focus(&stops[row].clone().tab_index(index).tab_stop(true))
				.into_any_element()
		});
		vec![
			screen.stop("a", 0).into_any_element(),
			rows.into_any_element(),
			screen.stop("d", 0).into_any_element(),
		]
	});
	app.list_range(NodeId(3), 1, 0..2);
	assert_order(&mut app, &screen, &["a", "c", "b", "d"]);
}

#[test]
fn with_no_tab_stop_focus_stays_where_it_is() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |screen| {
		vec![screen.tracks("a").into_any_element()]
	});
	assert_eq!(next(&mut app, &screen), None);
	after(&mut app, &screen, |screen, window, cx| {
		screen.handle("a").focus(window, cx);
	});
	assert_eq!(prev(&mut app, &screen), Some("a"));
}

#[test]
fn an_element_that_tracks_no_handle_keeps_one_of_its_own_from_render_to_render() {
	let mut app = TestApp::new();
	let screen = open(&mut app, |_| {
		vec![
			div().id("first").tab_index(0).into_any_element(),
			div().id("second").tab_index(0).into_any_element(),
			div().id("third").focusable().into_any_element(),
		]
	});
	let sent = batches(&mut app);
	for node in [2, 3, 4].map(NodeId) {
		let focusable = format!("SetProps {{ node: {node:?}, props: [Set(Focusable(true))] }}");
		assert!(sent[0].contains(&focusable), "{sent:?}");
	}
	let mut go = || {
		next(&mut app, &screen);
		batches(&mut app)
	};
	let focus = |node: u32| [[format!("Focus {{ node: {:?} }}", NodeId(node))]];
	assert_eq!(go(), focus(2));
	assert_eq!(go(), focus(3));
	assert_eq!(go(), focus(2), "the third is no tab stop");
}

#[test]
fn the_host_is_told_the_places_its_keys_are_to_follow() {
	let mut app = TestApp::new();
	open(&mut app, |screen| {
		vec![
			div().id("a").tab_index(2).into_any_element(),
			div().id("b").on_click(|_, _, _| {}).into_any_element(),
			div()
				.id("c")
				.on_click(|_, _, _| {})
				.tab_stop(false)
				.into_any_element(),
			screen
				.stop("d", -3)
				.tab_group()
				.tab_stop(false)
				.into_any_element(),
			screen.tracks("e").into_any_element(),
		]
	});
	let sent = batches(&mut app);
	let props = |node: u32, props: &str| {
		format!("SetProps {{ node: {:?}, props: [{props}] }}", NodeId(node))
	};
	for expected in [
		props(2, "Set(Focusable(true)), Set(TabIndex(2))"),
		props(3, "Set(Clickable(true))"),
		props(4, "Set(Clickable(true)), Set(TabStop(false))"),
		props(
			5,
			"Set(Focusable(true)), Set(TabIndex(-3)), Set(TabGroup(true))",
		),
		props(6, "Set(Focusable(true))"),
	] {
		assert!(sent[0].contains(&expected), "{expected} is not in {sent:?}");
	}
}
