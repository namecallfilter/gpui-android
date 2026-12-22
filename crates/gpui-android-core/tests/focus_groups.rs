//! Focus that moves into, within and out of an element that others track handles in, what the
//! elements show of it, and what the app hears once nothing has focus.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{AccessibleElement, BatchSeq, HostEvent, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Entity, FocusHandle, Focusable, StyleRefinement, Subscription, Window,
	WindowOptions, div, px,
};

const GROUP: NodeId = NodeId(1);
const A: NodeId = NodeId(2);
const B: NodeId = NodeId(3);
const OUTSIDE: NodeId = NodeId(4);

/// A group that tracks a handle, with the fields that `fields` builds in it, and a field outside
/// it.
struct Form {
	group: FocusHandle,
	a: FocusHandle,
	b: FocusHandle,
	outside: FocusHandle,
	fields: fn(&Form) -> Vec<AnyElement>,
	/// Whether nothing having focus gives it back to the nearest element around that had it.
	restores: bool,
	/// What the focus listeners heard.
	heard: Vec<String>,
	_subscriptions: Vec<Subscription>,
}

impl Form {
	fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let handles = [(); 4].map(|()| cx.focus_handle());
		let [group, a, b, outside] = handles;
		let blurred = a.clone();
		let named = move |handle: &_| if blurred == *handle { "a" } else { "another" };
		let subscriptions = vec![
			cx.on_focus_in(&group, window, |form, _, _| form.hear("in")),
			cx.on_focus_out(&group, window, move |form, event, _, _| {
				form.hear(format!("out of {}", named(&event.blurred)));
			}),
			cx.on_focus(&a, window, |form, _, _| form.hear("a focused")),
			cx.on_blur(&a, window, |form, _, _| form.hear("a blurred")),
			cx.on_focus_lost(window, |form, window, cx| {
				form.hear("lost");
				if form.restores
					&& let Some(target) = window.focus_lost_restore_target(cx)
				{
					target.focus(window, cx);
				}
			}),
		];
		Self {
			group,
			a,
			b,
			outside,
			fields: |form| vec![field(&form.a), field(&form.b)],
			restores: false,
			heard: Vec::new(),
			_subscriptions: subscriptions,
		}
	}

	fn hear(&mut self, what: impl Into<String>) {
		self.heard.push(what.into());
	}
}

impl Focusable for Form {
	fn focus_handle(&self, _: &App) -> FocusHandle {
		self.group.clone()
	}
}

impl Render for Form {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		let group = div().track_focus(&self.group).children((self.fields)(self));
		div().child(group).child(field(&self.outside))
	}
}

fn field(handle: &FocusHandle) -> AnyElement {
	div().track_focus(handle).into_any_element()
}

/// Opens the form in a window that is active.
fn open(app: &mut TestApp) -> Entity<Form> {
	let form = app.update(|cx| {
		let mut form = None;
		cx.open_window(WindowOptions::default(), |window, cx| {
			let entity = cx.new(|cx| Form::new(window, cx));
			form = Some(entity.clone());
			entity
		})
		.expect("the app has no window yet");
		form.expect("`open_window` builds the root view")
	});
	app.window_active(true);
	app.take_batches();
	form
}

/// Updates the form in its window.
fn update<R>(
	app: &mut TestApp, form: &Entity<Form>,
	f: impl FnOnce(&mut Form, &mut Window, &mut Context<Form>) -> R,
) -> R {
	app.update(|cx| {
		let window = cx.windows()[0];
		window
			.update(cx, |_, window, cx| {
				form.update(cx, |form, cx| f(form, window, cx))
			})
			.expect("the form's window is open")
	})
}

/// What the listeners heard since the last call.
fn heard(app: &mut TestApp, form: &Entity<Form>) -> Vec<String> {
	app.update(|cx| form.update(cx, |form, _| mem::take(&mut form.heard)))
}

#[test]
fn a_group_hears_focus_move_into_it_and_out_of_it_and_not_within_it() {
	let mut app = TestApp::new();
	let form = open(&mut app);

	app.focus_changed(Some(A));
	assert_eq!(heard(&mut app, &form), ["in", "a focused"]);

	app.focus_changed(Some(B));
	assert_eq!(heard(&mut app, &form), ["a blurred"]);

	app.focus_changed(Some(GROUP));
	assert!(
		heard(&mut app, &form).is_empty(),
		"the group's own element is in the group"
	);

	app.focus_changed(Some(A));
	app.focus_changed(Some(OUTSIDE));
	assert_eq!(heard(&mut app, &form), [
		"a focused",
		"out of a",
		"a blurred"
	]);

	app.focus_changed(Some(B));
	app.window_active(false);
	assert_eq!(
		heard(&mut app, &form),
		["in", "out of another"],
		"an inactive window has nothing focused"
	);
}

#[test]
fn the_window_s_focus_listeners_hear_what_a_view_s_do_until_their_subscription_is_dropped() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	let subscriptions = update(&mut app, &form, |form, window, cx| {
		let group = form.group.clone();
		let [on_in, on_out] = [(); 2].map(|()| cx.weak_entity());
		let moved_in = window.on_focus_in(&group, cx, move |_, cx| {
			_ = on_in.update(cx, |form, _| form.hear("window in"));
		});
		let a = form.a.clone();
		let moved_out = window.on_focus_out(&group, cx, move |event, _, cx| {
			assert_eq!(event.blurred, a);
			_ = on_out.update(cx, |form, _| form.hear("window out"));
		});
		[moved_in, moved_out]
	});

	app.focus_changed(Some(A));
	app.focus_changed(Some(OUTSIDE));
	assert_eq!(heard(&mut app, &form), [
		"in",
		"a focused",
		"window in",
		"out of a",
		"a blurred",
		"window out"
	]);

	drop(subscriptions);
	app.focus_changed(Some(B));
	assert_eq!(heard(&mut app, &form), ["in"]);
}

#[test]
fn focus_on_an_element_of_the_same_turn_is_heard_once_the_element_is_rendered() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	update(&mut app, &form, |form, _, cx| {
		form.fields = |_| Vec::new();
		cx.notify();
	});

	update(&mut app, &form, |form, window, cx| {
		form.fields = |form| vec![field(&form.a)];
		form.a.focus(window, cx);
		cx.notify();
	});
	assert_eq!(heard(&mut app, &form), ["in", "a focused"]);
}

#[test]
fn focus_lost_with_its_element_can_go_to_the_nearest_element_around_it_that_is_left() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	app.focus_changed(Some(A));
	heard(&mut app, &form);
	app.take_batches();

	update(&mut app, &form, |form, _, cx| {
		form.restores = true;
		form.fields = |form| vec![field(&form.b)];
		cx.notify();
	});
	assert_eq!(heard(&mut app, &form), [
		"lost",
		"out of a",
		"a blurred",
		"in"
	]);
	assert_eq!(
		batches(&mut app).last().map(Vec::as_slice),
		Some([format!("Focus {{ node: {GROUP:?} }}")].as_slice())
	);
	let target = update(&mut app, &form, |_, window, cx| {
		window.focus_lost_restore_target(cx)
	});
	assert_eq!(target, None, "no focus-lost listener is running");
}

#[test]
fn focus_that_moves_to_what_tracks_no_handle_is_not_lost() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	update(&mut app, &form, |form, _, cx| {
		form.restores = true;
		form.fields = |form| {
			let button = div().id("button").test_tag("button").on_click(|_, _, _| {});
			vec![field(&form.a), button.into_any_element()]
		};
		cx.notify();
	});
	app.focus_changed(Some(A));
	heard(&mut app, &form);
	app.take_batches();

	let button = app.find_tag("button").expect("the button is tagged");
	app.focus_changed(Some(button));
	assert_eq!(heard(&mut app, &form), ["out of a", "a blurred"]);
	assert!(batches(&mut app).is_empty(), "the button keeps focus");

	app.focus_changed(Some(A));
	heard(&mut app, &form);
	app.send(HostEvent::FocusChanged {
		attachment: app.host().expect("the app has a host"),
		seq: BatchSeq(2),
		node: None,
		elsewhere: true,
	});
	assert_eq!(heard(&mut app, &form), ["out of a", "a blurred"]);
	assert!(
		batches(&mut app).is_empty(),
		"the view beside the app's keeps focus"
	);
}

#[test]
fn focus_that_the_host_does_not_give_an_element_is_not_lost_again() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	update(&mut app, &form, |form, _, _| form.restores = true);
	app.focus_changed(Some(A));
	heard(&mut app, &form);

	app.focus_changed(None);
	assert_eq!(heard(&mut app, &form), [
		"lost",
		"out of a",
		"a blurred",
		"in"
	]);
	app.take_batches();
	app.focus_changed(None);
	assert_eq!(heard(&mut app, &form), ["out of another"]);
	assert!(batches(&mut app).is_empty(), "it is not asked for again");

	app.focus_changed(Some(A));
	update(&mut app, &form, |form, _, cx| {
		form.fields = |_| Vec::new();
		cx.notify();
	});
	heard(&mut app, &form);
	app.take_batches();
	app.focus_changed(None);
	assert_eq!(
		heard(&mut app, &form),
		["out of another"],
		"the element that had focus on the host is gone"
	);
	assert!(batches(&mut app).is_empty(), "it is not asked for again");
}

#[test]
fn a_window_that_is_blurred_hears_that_nothing_has_focus_though_it_is_not_active() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	app.focus_changed(Some(A));
	app.window_active(false);
	heard(&mut app, &form);

	update(&mut app, &form, |_, window, cx| window.blur(cx));
	assert_eq!(heard(&mut app, &form), ["lost"]);
}

#[test]
fn a_window_whose_focus_is_disabled_blurs_and_lets_the_app_focus_nothing() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	app.focus_changed(Some(A));
	app.take_batches();

	update(&mut app, &form, |form, window, cx| {
		window.disable_focus(cx);
		form.b.focus(window, cx);
		window.focus_next(cx);
		assert_eq!(window.focused(cx), None);
	});
	assert_eq!(batches(&mut app), [["Blur { node: NodeId(0) }"]]);
}

#[test]
fn a_view_that_has_a_handle_is_focused_through_it() {
	let mut app = TestApp::new();
	let form = open(&mut app);

	update(&mut app, &form, |form, window, cx| {
		cx.focus_self(window);
		assert!(
			!form.group.is_focused(window),
			"the view is focused once the code that updates it has returned"
		);
	});
	update(&mut app, &form, |form, window, _| {
		assert!(form.group.is_focused(window));
	});

	update(&mut app, &form, |_, window, cx| window.blur(cx));
	app.update(|cx| {
		let window = cx.windows()[0];
		window
			.update(cx, |_, window, cx| {
				cx.new(|cx| {
					cx.focus_view(&form, window);
				});
				assert!(form.read(cx).group.is_focused(window));
			})
			.expect("the form's window is open");
	});
}

fn wide(style: StyleRefinement) -> StyleRefinement {
	style.w(px(2.))
}

fn tall(style: StyleRefinement) -> StyleRefinement {
	style.w(px(1.)).h(px(1.))
}

fn styled(handle: &FocusHandle) -> AnyElement {
	div()
		.track_focus(handle)
		.focus(wide)
		.in_focus(tall)
		.into_any_element()
}

fn sizes(node: NodeId, width: &str, height: &str) -> String {
	format!("SetProps {{ node: {node:?}, props: [{width}, {height}] }}")
}

const WIDE: &str = "Set(Width(Dp(2.0)))";
const NARROW: &str = "Set(Width(Dp(1.0)))";
const TALL: &str = "Set(Height(Dp(1.0)))";

#[test]
fn an_element_has_its_focus_styles_while_it_or_one_around_it_has_focus_with_no_listener() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	update(&mut app, &form, |form, _, cx| {
		form.fields = |form| vec![styled(&form.a), styled(&form.b)];
		cx.notify();
	});
	app.take_batches();

	app.focus_changed(Some(GROUP));
	assert_eq!(
		batches(&mut app),
		[[sizes(A, NARROW, TALL), sizes(B, NARROW, TALL)]],
		"both are in the group"
	);

	app.focus_changed(Some(A));
	assert_eq!(
		batches(&mut app),
		[[
			format!("SetProps {{ node: {A:?}, props: [{WIDE}] }}"),
			sizes(B, "Reset(Width)", "Reset(Height)"),
		]],
		"the style of focus itself refines that of being in focus, and B is beside A"
	);

	app.focus_changed(Some(OUTSIDE));
	assert_eq!(batches(&mut app), [[sizes(
		A,
		"Reset(Width)",
		"Reset(Height)"
	)]]);
}

#[test]
fn an_element_that_appears_inside_a_focused_one_has_its_in_focus_style_at_once() {
	let mut app = TestApp::new();
	let form = open(&mut app);
	app.focus_changed(Some(GROUP));
	app.take_batches();

	update(&mut app, &form, |form, _, cx| {
		form.fields = |form| {
			let around = div().child(styled(&form.b));
			vec![field(&form.a), around.into_any_element()]
		};
		cx.notify();
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter()
			.any(|op| op.contains("Width(Dp(1.0))") && op.contains("Height(Dp(1.0))")),
		"{ops:?}"
	);
}

#[test]
fn an_element_that_can_be_focused_and_tracks_no_handle_has_its_focus_style() {
	struct Page;

	impl Render for Page {
		fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
			div().child(div().id("field").focusable().focus(wide))
		}
	}

	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Page))
			.expect("the app has no window yet");
	});
	app.take_batches();

	app.focus_changed(Some(NodeId(1)));
	assert_eq!(batches(&mut app), [[format!(
		"SetProps {{ node: NodeId(1), props: [{WIDE}] }}"
	)]]);
}
