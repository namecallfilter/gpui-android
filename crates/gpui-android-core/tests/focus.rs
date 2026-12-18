//! Moving focus in the app focuses a handle at once and moves the host's focus with the next
//! batch. The host moving focus, or refusing it, moves it in the app, unless the app has moved it
//! since.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{AttachmentId, BatchSeq, Environment, HostEvent, NodeId, TestApp, overlay};
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, FocusHandle, Subscription, Window, WindowOptions, div};

const ROOT: NodeId = NodeId(0);
const BUTTON: NodeId = NodeId(1);
const A: NodeId = NodeId(2);
const B: NodeId = NodeId(3);
const STATUS: NodeId = NodeId(4);

type Act = fn(&mut Form, &mut Window, &mut Context<Form>);

/// A button that does `act`, and the fields `fields` builds, which track the handles.
struct Form {
	a: FocusHandle,
	b: FocusHandle,
	c: Option<FocusHandle>,
	inner: Option<Entity<Inner>>,
	fields: fn(&Form, &Window) -> Vec<AnyElement>,
	act: Act,
	renders: usize,
	/// What the focus listeners, the activation observer and `act` heard.
	heard: Vec<&'static str>,
	_subscriptions: Vec<Subscription>,
}

impl Render for Form {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		let button = div()
			.id("button")
			.on_click(cx.listener(|form, _, window, cx| (form.act)(form, window, cx)));
		div().child(button).children((self.fields)(self, window))
	}
}

struct Inner {
	renders: usize,
}

impl Render for Inner {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		div()
	}
}

/// Says "a" while `handle` is focused and "none" while it is not.
#[derive(IntoElement)]
struct Focused {
	handle: FocusHandle,
}

impl RenderOnce for Focused {
	fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
		if self.handle.is_focused(window) {
			"a"
		} else {
			"none"
		}
	}
}

fn field(id: &'static str, handle: &FocusHandle) -> AnyElement {
	div().id(id).track_focus(handle).into_any_element()
}

/// The fields that track `a` and `b`, which are nodes 2 and 3.
fn fields(form: &Form, _: &Window) -> Vec<AnyElement> {
	vec![field("a", &form.a), field("b", &form.b)]
}

/// The fields, and the text that is node 4 and says which of them has focus and whether the
/// window is active.
fn status(form: &Form, window: &Window) -> Vec<AnyElement> {
	let focused = if form.a.is_focused(window) {
		"a"
	} else if form.b.is_focused(window) {
		"b"
	} else {
		"none"
	};
	let active = if window.is_window_active() {
		"active"
	} else {
		"inactive"
	};
	let mut elements = fields(form, window);
	elements.push(format!("{focused} {active}").into_any_element());
	elements
}

fn status_text(text: &str) -> String {
	format!("SetProps {{ node: {STATUS:?}, props: [Set(Text({text:?}))] }}")
}

fn focus(node: NodeId) -> String {
	format!("Focus {{ node: {node:?} }}")
}

fn open(app: &mut TestApp, fields: fn(&Form, &Window) -> Vec<AnyElement>) -> Entity<Form> {
	app.update(|cx| {
		let mut form = None;
		cx.open_window(WindowOptions::default(), |window, cx| {
			let entity = cx.new(|cx: &mut Context<Form>| {
				let a = cx.focus_handle();
				let b = cx.focus_handle();
				let subscriptions = vec![
					cx.on_focus(&a, window, |form, _, _| form.heard.push("a focused")),
					cx.on_blur(&a, window, |form, _, _| form.heard.push("a blurred")),
					cx.on_focus(&b, window, |form, _, _| form.heard.push("b focused")),
					cx.on_blur(&b, window, |form, _, _| form.heard.push("b blurred")),
					cx.observe_window_activation(window, |form, window, _| {
						let heard = if window.is_window_active() {
							"activated"
						} else {
							"deactivated"
						};
						form.heard.push(heard);
					}),
				];
				Form {
					a,
					b,
					c: None,
					inner: None,
					fields,
					act: |_, _, _| {},
					renders: 0,
					heard: Vec::new(),
					_subscriptions: subscriptions,
				}
			});
			form = Some(entity.clone());
			entity
		})
		.expect("the app has no window yet");
		form.expect("`open_window` builds the root view")
	})
}

/// Makes `form` show the fields `fields` builds from the next render on.
fn show(app: &mut TestApp, form: &Entity<Form>, fields: fn(&Form, &Window) -> Vec<AnyElement>) {
	app.update(|cx| {
		form.update(cx, |form, cx| {
			form.fields = fields;
			cx.notify();
		});
	});
}

/// Clicks the button, which does `act`.
fn act(app: &mut TestApp, form: &Entity<Form>, act: Act) {
	app.update(|cx| form.update(cx, |form, _| form.act = act));
	app.click(BUTTON);
}

fn focus_a(form: &mut Form, window: &mut Window, cx: &mut Context<Form>) {
	form.a.focus(window, cx);
}

fn renders(app: &mut TestApp, form: &Entity<Form>) -> usize {
	app.update(|cx| form.read(cx).renders)
}

fn heard(app: &mut TestApp, form: &Entity<Form>) -> Vec<&'static str> {
	app.update(|cx| form.update(cx, |form, _| mem::take(&mut form.heard)))
}

fn applied(seq: u32) -> HostEvent {
	HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(seq),
	}
}

#[test]
fn an_element_that_tracks_a_handle_can_take_focus() {
	let mut app = TestApp::new();
	open(&mut app, fields);
	let sent = batches(&mut app);
	for node in [A, B] {
		let focusable = format!("SetProps {{ node: {node:?}, props: [Set(Focusable(true))] }}");
		assert!(sent[0].contains(&focusable), "{sent:?}");
	}
}

#[test]
fn a_handle_the_app_focuses_is_focused_at_once_and_the_host_focuses_its_view() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	app.take_batches();

	act(&mut app, &form, |form, window, cx| {
		form.a.focus(window, cx);
		form.heard.push(if form.a.is_focused(window) {
			"a is focused"
		} else {
			"a is not focused"
		});
	});
	assert_eq!(heard(&mut app, &form), ["a is focused"]);
	assert_eq!(
		batches(&mut app),
		[[status_text("a inactive"), focus(A)]],
		"the view that asked renders again, and the host is told to focus a's view"
	);
}

#[test]
fn a_view_that_did_not_ask_about_focus_is_not_rendered_again_when_it_moves() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	app.take_batches();
	let before = renders(&mut app, &form);

	act(&mut app, &form, focus_a);
	assert_eq!(batches(&mut app), [[focus(A)]]);
	assert_eq!(renders(&mut app, &form), before);
}

#[test]
fn a_view_that_asked_about_focus_before_a_view_inside_it_rendered_is_rendered_again_when_it_moves()
{
	let mut app = TestApp::new();
	let form = open(&mut app, |form, window| {
		let mut elements = status(form, window);
		elements.extend(form.inner.clone().map(IntoElement::into_any_element));
		elements
	});
	act(&mut app, &form, |form, _, cx| {
		form.inner = Some(cx.new(|_| Inner { renders: 0 }));
		cx.notify();
	});
	app.take_batches();
	let inner = app.update(|cx| form.read(cx).inner.clone().expect("the button made it"));
	let before = app.update(|cx| inner.read(cx).renders);

	act(&mut app, &form, focus_a);
	assert_eq!(batches(&mut app), [[status_text("a inactive"), focus(A)]]);
	assert_eq!(
		app.update(|cx| inner.read(cx).renders),
		before,
		"the view inside did not ask about focus"
	);
}

#[test]
fn a_view_with_a_component_that_asked_whether_a_handle_is_focused_is_rendered_again_when_it_moves()
{
	let mut app = TestApp::new();
	let form = open(&mut app, |form, window| {
		let mut elements = fields(form, window);
		let focused = Focused {
			handle: form.a.clone(),
		};
		elements.push(focused.into_any_element());
		elements
	});
	app.take_batches();

	act(&mut app, &form, focus_a);
	assert_eq!(batches(&mut app), [[status_text("a"), focus(A)]]);
}

#[test]
fn a_view_that_asked_only_whether_the_window_is_active_is_rendered_again_when_that_changes() {
	let mut app = TestApp::new();
	open(&mut app, |form, window| {
		let mut elements = fields(form, window);
		let active = if window.is_window_active() {
			"active"
		} else {
			"inactive"
		};
		elements.push(active.into_any_element());
		elements
	});
	app.take_batches();

	app.window_active(true);
	assert_eq!(batches(&mut app), [[status_text("active")]]);
}

#[test]
fn focusing_the_handle_that_has_focus_changes_nothing() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	act(&mut app, &form, focus_a);
	app.take_batches();
	let before = renders(&mut app, &form);

	act(&mut app, &form, focus_a);
	assert!(
		batches(&mut app).is_empty(),
		"a and its view already have focus"
	);
	assert_eq!(renders(&mut app, &form), before);
}

#[test]
fn focus_goes_to_the_last_of_the_elements_that_track_its_handle() {
	let mut app = TestApp::new();
	let form = open(&mut app, |form, _| {
		vec![field("a", &form.a), field("a again", &form.a)]
	});
	app.take_batches();

	act(&mut app, &form, focus_a);
	assert_eq!(batches(&mut app), [[focus(NodeId(3))]]);
}

#[test]
fn blurring_a_window_with_nothing_focused_renders_nothing_again() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	app.take_batches();
	let before = renders(&mut app, &form);

	act(&mut app, &form, |_, window, cx| window.blur(cx));
	assert_eq!(batches(&mut app), [[format!("Blur {{ node: {ROOT:?} }}")]]);
	assert_eq!(renders(&mut app, &form), before);
}

#[test]
fn blurring_the_window_takes_focus_from_every_view() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	act(&mut app, &form, focus_a);
	app.take_batches();

	act(&mut app, &form, |_, window, cx| window.blur(cx));
	assert_eq!(batches(&mut app), [[
		status_text("none inactive"),
		format!("Blur {{ node: {ROOT:?} }}")
	]]);
}

#[test]
fn focusing_a_handle_that_no_element_tracks_takes_focus_from_every_view() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	app.take_batches();

	act(&mut app, &form, |form, window, cx| {
		let untracked = cx.focus_handle();
		form.c = Some(untracked.clone());
		untracked.focus(window, cx);
	});
	assert_eq!(batches(&mut app), [[format!("Blur {{ node: {ROOT:?} }}")]]);
}

#[test]
fn the_host_moving_focus_moves_it_in_the_app() {
	let mut app = TestApp::new();
	open(&mut app, status);
	app.take_batches();

	app.focus_changed(Some(B));
	assert_eq!(
		batches(&mut app),
		[[status_text("b inactive")]],
		"the host is not told to focus what it focused"
	);

	app.focus_changed(Some(BUTTON));
	assert_eq!(
		batches(&mut app),
		[[status_text("none inactive")]],
		"the button's view has focus, but no handle tracks it"
	);
}

#[test]
fn a_host_that_focused_what_the_app_did_changes_nothing() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	act(&mut app, &form, focus_a);
	app.take_batches();
	let before = renders(&mut app, &form);

	app.focus_changed(Some(A));
	assert!(
		batches(&mut app).is_empty(),
		"the host has focus where the app does"
	);
	assert_eq!(renders(&mut app, &form), before);
}

#[test]
fn a_host_that_refuses_focus_has_the_app_follow_it_without_asking_again() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	act(&mut app, &form, focus_a);
	app.take_batches();

	app.focus_changed(None);
	assert_eq!(batches(&mut app), [[status_text("none inactive")]]);
}

#[test]
fn a_report_from_before_the_host_applied_a_batch_that_moves_focus_is_dropped() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	app.hold_acknowledgements();
	act(&mut app, &form, focus_a);
	app.take_batches();

	app.focus_changed(Some(B));
	app.send(applied(2));
	assert!(
		batches(&mut app).is_empty(),
		"a is focused in the app, as it is on the host once it applied batch 2"
	);

	act(&mut app, &form, |_, window, cx| window.blur(cx));
	app.take_batches();
	app.focus_changed(Some(B));
	app.send(applied(3));
	assert!(
		batches(&mut app).is_empty(),
		"nothing is focused in the app, as on the host once it applied batch 3"
	);
}

#[test]
fn a_report_from_a_host_that_is_gone_is_dropped() {
	let mut app = TestApp::new();
	open(&mut app, status);
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	app.take_batches();

	app.send(HostEvent::FocusChanged {
		attachment: AttachmentId(1),
		seq: BatchSeq(1),
		node: Some(B),
	});
	assert!(batches(&mut app).is_empty(), "the views of host 1 are gone");
}

#[test]
fn a_report_from_after_the_app_moved_focus_and_before_it_sent_the_move_is_dropped() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	app.hold_acknowledgements();
	show(&mut app, &form, status);
	act(&mut app, &form, focus_a);
	app.take_batches();

	app.focus_changed(Some(B));
	app.send(applied(2));
	assert_eq!(batches(&mut app), [[status_text("a inactive"), focus(A)]]);
}

#[test]
fn a_report_on_a_view_that_the_host_has_yet_to_change_is_of_what_the_change_has_it_show() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	app.hold_acknowledgements();
	show(&mut app, &form, |form, window| {
		let mut elements = status(form, window);
		elements[0] = field("a", &form.b);
		elements[1] = field("b", &form.a);
		elements
	});
	app.take_batches();

	app.focus_changed(Some(A));
	app.send(applied(2));
	assert_eq!(
		batches(&mut app),
		[[status_text("b inactive")]],
		"once the host applied batch 2, the view it focused shows the element that tracks b"
	);
}

#[test]
fn focus_follows_its_handle_to_the_view_of_a_new_element() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	act(&mut app, &form, focus_a);
	app.take_batches();

	show(&mut app, &form, |form, _| {
		vec![field("a moved", &form.a), field("b", &form.b)]
	});
	let batches = batches(&mut app);
	assert_eq!(batches.len(), 1);
	assert_eq!(batches[0].last(), Some(&focus(NodeId(4))));
}

#[test]
fn removing_the_focused_element_leaves_the_host_to_say_what_has_focus() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	act(&mut app, &form, focus_a);
	app.take_batches();

	show(&mut app, &form, |form, window| {
		let mut elements = status(form, window);
		elements.remove(0);
		elements
	});
	let sent = batches(&mut app);
	assert!(
		sent.iter()
			.flatten()
			.all(|op| !op.starts_with("Focus") && !op.starts_with("Blur")),
		"removing the view takes its focus on the host: {sent:?}"
	);

	app.focus_changed(None);
	assert_eq!(batches(&mut app), [[status_text("none inactive")]]);
}

#[test]
fn a_released_handle_is_not_focused() {
	let mut app = TestApp::new();
	let form = open(&mut app, |form, window| {
		let mut elements = fields(form, window);
		elements.extend(form.c.as_ref().map(|c| field("c", c)));
		elements
	});
	act(&mut app, &form, |form, window, cx| {
		let c = cx.focus_handle();
		c.focus(window, cx);
		form.c = Some(c);
		cx.notify();
	});

	act(&mut app, &form, |form, window, cx| {
		form.c = None;
		form.heard.push(if window.focused(cx).is_none() {
			"nothing is focused"
		} else {
			"a handle is focused"
		});
	});
	assert_eq!(heard(&mut app, &form), ["nothing is focused"]);
}

#[test]
fn a_handle_contains_itself_and_those_of_the_elements_inside_its_element() {
	let mut app = TestApp::new();
	let form = open(&mut app, |form, _| {
		let inner = div().id("b").track_focus(&form.b);
		let between = div().id("between").on_click(|_, _, _| {}).child(inner);
		vec![
			div()
				.id("a")
				.track_focus(&form.a)
				.child(between)
				.into_any_element(),
		]
	});

	act(&mut app, &form, |form, window, cx| {
		form.b.focus(window, cx);
		let untracked = cx.focus_handle();
		let answers = [
			untracked.contains(&untracked, window),
			form.a.contains_focused(window, cx),
			form.b.within_focused(window, cx),
			form.a.contains(&form.b, window),
			!form.b.contains(&form.a, window),
			!form.a.within_focused(window, cx),
		];
		form.heard.push(if answers.iter().all(|&answer| answer) {
			"a contains b"
		} else {
			"a does not contain b"
		});
	});
	assert_eq!(heard(&mut app, &form), ["a contains b"]);
}

#[test]
fn a_handle_contains_those_of_the_elements_in_an_overlay_declared_inside_its_element() {
	let mut app = TestApp::new();
	let form = open(&mut app, |form, _| {
		let inner = div().id("b").track_focus(&form.b);
		vec![
			div()
				.id("a")
				.track_focus(&form.a)
				.child(overlay().child(inner))
				.into_any_element(),
		]
	});

	act(&mut app, &form, |form, window, cx| {
		form.b.focus(window, cx);
		form.heard.push(
			if form.a.contains_focused(window, cx) && form.a.contains(&form.b, window) {
				"a contains b"
			} else {
				"a does not contain b"
			},
		);
	});
	assert_eq!(heard(&mut app, &form), ["a contains b"]);
}

#[test]
fn a_handle_is_rendered_while_an_element_that_the_window_shows_tracks_it() {
	let check: Act = |form, window, _| {
		form.heard.push(if form.b.is_rendered(window) {
			"b is rendered"
		} else {
			"b is not rendered"
		});
	};
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	act(&mut app, &form, check);

	show(&mut app, &form, |form, _| vec![field("a", &form.a)]);
	act(&mut app, &form, check);

	assert_eq!(heard(&mut app, &form), [
		"b is rendered",
		"b is not rendered"
	]);
}

#[test]
fn the_window_is_active_while_the_host_says_its_window_has_focus() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	app.take_batches();

	app.window_active(true);
	assert_eq!(heard(&mut app, &form), ["activated"]);
	assert_eq!(batches(&mut app), [[status_text("none active")]]);

	app.window_active(false);
	assert_eq!(heard(&mut app, &form), ["deactivated"]);
	assert_eq!(batches(&mut app), [[status_text("none inactive")]]);

	app.window_active(true);
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	assert_eq!(
		heard(&mut app, &form),
		["activated", "deactivated"],
		"a new host has yet to say that its window has focus"
	);

	app.window_active(true);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(2),
	});
	assert_eq!(
		heard(&mut app, &form),
		["activated", "deactivated"],
		"a host that is gone has no window"
	);
}

#[test]
fn a_window_opened_after_its_host_s_window_gained_focus_is_active() {
	let mut app = TestApp::new();
	app.window_active(true);

	let form = open(&mut app, fields);
	act(&mut app, &form, |form, window, _| {
		form.heard.push(if window.is_window_active() {
			"active"
		} else {
			"inactive"
		});
	});
	assert_eq!(heard(&mut app, &form), ["active"]);
}

#[test]
fn focus_that_a_focus_listener_moves_is_heard_before_the_turn_ends() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	app.window_active(true);
	heard(&mut app, &form);
	// With no acknowledgement to start another turn, the listener's move is heard only if the turn
	// that made it goes on to dispatch it.
	app.hold_acknowledgements();

	act(&mut app, &form, |form, window, cx| {
		cx.on_focus(&form.a, window, |form, window, cx| form.b.focus(window, cx))
			.detach();
		form.a.focus(window, cx);
	});
	assert_eq!(heard(&mut app, &form), [
		"a focused",
		"a blurred",
		"b focused"
	]);
}

#[test]
fn focus_listeners_hear_of_focus_in_an_active_window() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	act(&mut app, &form, focus_a);
	assert!(
		heard(&mut app, &form).is_empty(),
		"an inactive window has nothing focused"
	);

	app.window_active(true);
	assert_eq!(heard(&mut app, &form), ["activated", "a focused"]);

	app.focus_changed(Some(B));
	assert_eq!(heard(&mut app, &form), ["a blurred", "b focused"]);

	app.window_active(false);
	assert_eq!(heard(&mut app, &form), ["deactivated", "b blurred"]);
}

#[test]
fn a_new_host_is_told_to_focus_what_has_focus_and_nothing_else() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	act(&mut app, &form, |form, window, cx| {
		form.b.focus(window, cx);
		window.blur(cx);
		form.a.focus(window, cx);
	});
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	let sent = batches(&mut app);
	let [snapshot] = sent.as_slice() else {
		panic!("expected one batch, got {sent:?}");
	};
	let commands: Vec<&String> = snapshot
		.iter()
		.filter(|op| op.starts_with("Focus") || op.starts_with("Blur"))
		.collect();
	assert_eq!(commands, [&focus(A)]);
	assert_eq!(snapshot.last(), Some(&focus(A)));
}

#[test]
fn a_new_host_is_not_told_to_focus_anything_when_nothing_has_focus() {
	let mut app = TestApp::new();
	let form = open(&mut app, fields);
	act(&mut app, &form, focus_a);
	act(&mut app, &form, |_, window, cx| window.blur(cx));
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	let sent = batches(&mut app);
	assert!(
		sent.iter()
			.flatten()
			.all(|op| !op.starts_with("Focus") && !op.starts_with("Blur")),
		"{sent:?}"
	);
}

#[test]
fn a_new_host_has_nothing_focused_when_no_element_tracks_the_focused_handle() {
	let mut app = TestApp::new();
	let form = open(&mut app, status);
	act(&mut app, &form, focus_a);
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	show(&mut app, &form, |form, window| {
		let mut elements = status(form, window);
		elements.remove(0);
		elements
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	app.window_active(true);
	let sent = batches(&mut app);
	assert!(
		sent.iter()
			.flatten()
			.all(|op| !op.starts_with("Focus") && !op.starts_with("Blur")),
		"{sent:?}"
	);
	let [.., last] = sent.as_slice() else {
		panic!("expected batches, got none");
	};
	assert!(
		matches!(last.as_slice(), [op] if op.ends_with("Set(Text(\"none active\"))] }")),
		"{sent:?}"
	);
	assert_eq!(heard(&mut app, &form), ["activated"]);
}
