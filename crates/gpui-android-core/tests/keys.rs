//! Keys reach the bindings and the listeners around what has focus, and the host is told which keys
//! the app could use and whether it used each.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::android::{AttachmentId, BatchSeq, HostEvent, KeyClaims, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{
	Action, ActionBuildError, AnyElement, App, Div, FocusHandle, KeyBinding, Keystroke, NoAction,
	OperatingSystem, Unbind, Window, WindowOptions, actions, div,
};
use serde::Deserialize;
use serde_json::json;

actions!(keys, [Save, Close]);

#[expect(
	clippy::unsafe_derive_deserialize,
	reason = "the unsafe method is what registers the action, and reads none of its data"
)]
#[derive(Clone, PartialEq, Deserialize, schemars::JsonSchema, Action)]
#[action(namespace = keys)]
struct GoTo {
	line: u32,
}

/// What ran, in the order it did.
type Log = Rc<RefCell<Vec<String>>>;

/// An element, with one in it that tracks `handle`.
struct Screen {
	handle: FocusHandle,
	log: Log,
	build: fn(&Screen, Div) -> AnyElement,
}

impl Render for Screen {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		(self.build)(self, div().track_focus(&self.handle))
	}
}

impl Screen {
	/// A listener that logs `name`.
	fn logs<E: ?Sized>(&self, name: &'static str) -> impl Fn(&E, &mut Window, &mut App) + 'static {
		let log = Rc::clone(&self.log);
		move |_, _, _| log.borrow_mut().push(name.to_owned())
	}

	/// A listener that logs `name` and lets an action go on.
	fn passes<E: ?Sized>(
		&self, name: &'static str,
	) -> impl Fn(&E, &mut Window, &mut App) + 'static {
		let logs = self.logs(name);
		move |event, window, cx| {
			logs(event, window, cx);
			cx.propagate();
		}
	}
}

/// Opens a window that shows what `build` builds around the element that tracks the handle, which
/// has focus, with `bindings`.
fn open(
	app: &mut TestApp, bindings: Vec<KeyBinding>, build: fn(&Screen, Div) -> AnyElement,
) -> Log {
	let log = Log::default();
	let screen_log = Rc::clone(&log);
	app.update(|cx| {
		cx.bind_keys(bindings);
		cx.open_window(WindowOptions::default(), |window, cx| {
			let handle = cx.focus_handle();
			window.focus(&handle, cx);
			cx.new(|_| Screen {
				handle,
				log: screen_log,
				build,
			})
		})
		.expect("the app has no window yet");
	});
	log
}

/// Presses the key of `keystroke`. Returns whether the app used each key that it answered for then,
/// and what ran.
fn press(app: &mut TestApp, log: &Log, keystroke: &str) -> (Vec<bool>, Vec<String>) {
	app.key_down(keystroke);
	(answers(app), log.take())
}

fn answers(app: &mut TestApp) -> Vec<bool> {
	let answers = app.take_key_answers().into_iter();
	answers.map(|(_, used)| used).collect()
}

fn ran(names: &[&str]) -> Vec<String> {
	names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_bound_key_runs_the_nearest_listener_of_its_action() {
	let mut app = TestApp::new();
	let bindings = vec![
		KeyBinding::new("ctrl-s", Save, None),
		KeyBinding::new("ctrl-w", Close, None),
	];
	let log = open(&mut app, bindings, |screen, focused| {
		let focused = focused.on_action::<Save>(screen.logs("inner save"));
		div()
			.on_action::<Save>(screen.logs("outer save"))
			.on_action::<Close>(screen.logs("outer close"))
			.child(focused)
			.into_any_element()
	});
	assert_eq!(
		press(&mut app, &log, "ctrl-s"),
		(vec![true], ran(&["inner save"]))
	);
	assert_eq!(
		press(&mut app, &log, "ctrl-w"),
		(vec![true], ran(&["outer close"]))
	);
	assert_eq!(press(&mut app, &log, "s"), (vec![false], ran(&[])));
}

#[test]
fn an_action_goes_in_through_those_that_capture_it_then_out_and_then_to_the_app() {
	let mut app = TestApp::new();
	let bindings = vec![KeyBinding::new("ctrl-s", Save, None)];
	let log = open(&mut app, bindings, |screen, focused| {
		let focused = focused
			.capture_action::<Save>(screen.logs("inner capture"))
			.on_action::<Save>(screen.passes("inner"));
		div()
			.capture_action::<Save>(screen.logs("outer capture"))
			.on_boxed_action(&Save, screen.passes("outer"))
			.on_key_down(screen.logs("key"))
			.child(focused)
			.into_any_element()
	});
	for name in ["first", "last"] {
		let app_log = Rc::clone(&log);
		app.update(|cx| {
			cx.on_action(move |_: &Save, cx| {
				app_log.borrow_mut().push(name.to_owned());
				cx.propagate();
			});
		});
	}
	let all = [
		"outer capture",
		"inner capture",
		"inner",
		"outer",
		"last",
		"first",
		"key",
	];
	assert_eq!(press(&mut app, &log, "ctrl-s"), (vec![false], ran(&all)));
}

#[test]
fn the_binding_of_the_innermost_context_goes_first_and_then_the_one_added_last() {
	let mut app = TestApp::new();
	let bindings = vec![
		KeyBinding::new("a", GoTo { line: 1 }, Some("Editor && mode == insert")),
		KeyBinding::new("a", GoTo { line: 2 }, Some("Screen")),
		KeyBinding::new("b", GoTo { line: 3 }, Some("Screen > Editor")),
		KeyBinding::new("b", GoTo { line: 4 }, Some("Editor")),
		KeyBinding::new("c", GoTo { line: 5 }, Some("mode == normal")),
		KeyBinding::new("d", GoTo { line: 6 }, None),
		KeyBinding::new("d", NoAction, Some("Editor")),
	];
	let log = open(&mut app, bindings, |screen, focused| {
		let log = Rc::clone(&screen.log);
		div()
			.key_context("Screen")
			.on_action(move |go: &GoTo, _, _| log.borrow_mut().push(go.line.to_string()))
			.child(focused.key_context("Editor mode=insert"))
			.into_any_element()
	});
	assert_eq!(press(&mut app, &log, "a"), (vec![true], ran(&["1"])));
	assert_eq!(press(&mut app, &log, "b"), (vec![true], ran(&["4"])));
	assert_eq!(press(&mut app, &log, "c"), (vec![false], ran(&[])));
	assert_eq!(press(&mut app, &log, "d"), (vec![false], ran(&[])));
}

#[test]
fn an_unbind_takes_only_the_action_it_names_from_its_keys() {
	let mut app = TestApp::new();
	let bindings = vec![
		KeyBinding::new("a", GoTo { line: 1 }, None),
		KeyBinding::new("a", Save, None),
		KeyBinding::new("b", Save, None),
		KeyBinding::new("a", Unbind("keys::Save".into()), None),
	];
	let log = open(&mut app, bindings, |screen, focused| {
		focused
			.on_action::<GoTo>(screen.logs("go"))
			.on_action::<Save>(screen.logs("save"))
			.into_any_element()
	});
	assert_eq!(press(&mut app, &log, "a"), (vec![true], ran(&["go"])));
	assert_eq!(press(&mut app, &log, "b"), (vec![true], ran(&["save"])));
}

#[test]
fn the_secondary_modifier_is_the_one_of_the_operating_system() {
	let save = |os| Keystroke::parse_with_os("secondary-shift-s", os).expect("it is a key");
	let on_android = save(OperatingSystem::Android);
	assert_eq!(on_android.unparse(OperatingSystem::Android), "ctrl-shift-s");
	assert_eq!(
		on_android.display(OperatingSystem::Android).to_string(),
		"ctrl-shift-S"
	);
	let on_mac = save(OperatingSystem::Mac);
	assert_eq!(on_mac.unparse(OperatingSystem::Mac), "cmd-shift-s");
	assert_eq!(on_mac.display(OperatingSystem::Mac).to_string(), "⌘⇧S");
	assert!(Keystroke::parse("secondary-s").is_err());

	TestApp::new().update(|cx| {
		let load =
			|keystrokes: &str| KeyBinding::load(keystrokes, Box::new(Save), None, false, None, cx);
		let chord = load("secondary-k s").expect("the keys parse");
		let keystrokes = chord.keystrokes().iter();
		assert_eq!(
			keystrokes
				.map(|key| key.unparse(cx.platform_info().os))
				.collect::<Vec<_>>(),
			["ctrl-k", "s"]
		);
		assert!(load("secondary-a-b").is_err());
	});
}

fn chord(app: &mut TestApp) -> Log {
	let bindings = vec![
		KeyBinding::new("ctrl-k ctrl-s", Save, None),
		KeyBinding::new("x", Close, None),
	];
	open(app, bindings, |screen, focused| {
		focused
			.on_action::<Save>(screen.logs("save"))
			.on_action::<Close>(screen.logs("close"))
			.into_any_element()
	})
}

#[test]
fn the_first_key_of_a_binding_waits_for_the_rest_of_it() {
	let mut app = TestApp::new();
	let log = chord(&mut app);
	assert_eq!(press(&mut app, &log, "ctrl-k"), (vec![], ran(&[])));
	assert_eq!(
		press(&mut app, &log, "ctrl-s"),
		(vec![true, true], ran(&["save"]))
	);
	assert_eq!(press(&mut app, &log, "ctrl-s"), (vec![false], ran(&[])));
}

#[test]
fn a_key_that_is_not_the_next_of_the_binding_ends_the_wait() {
	let mut app = TestApp::new();
	let log = chord(&mut app);
	press(&mut app, &log, "ctrl-k");
	assert_eq!(
		press(&mut app, &log, "x"),
		(vec![false, true], ran(&["close"]))
	);
}

#[test]
fn a_key_that_no_other_follows_waits_for_a_second() {
	let mut app = TestApp::new();
	let log = chord(&mut app);
	press(&mut app, &log, "ctrl-k");
	let timer = app.update(|cx| cx.background_executor().timer(Duration::from_millis(1_200)));
	app.block_on(timer);
	assert_eq!(answers(&mut app), [false]);
	assert_eq!(press(&mut app, &log, "ctrl-s"), (vec![false], ran(&[])));
}

#[test]
fn a_key_goes_in_through_those_that_capture_it_and_out_until_one_stops_it() {
	let mut app = TestApp::new();
	let log = open(&mut app, vec![], |screen, focused| {
		let stops = screen.logs("inner");
		let focused = focused
			.capture_key_down(screen.logs("inner capture"))
			.on_key_down(move |event, window, cx| {
				stops(event, window, cx);
				if event.keystroke.key == "a" {
					cx.stop_propagation();
				}
			})
			.capture_key_up(screen.logs("up capture"));
		div()
			.capture_key_down(screen.logs("outer capture"))
			.on_key_down(screen.logs("outer"))
			.on_key_up(screen.logs("up"))
			.child(focused)
			.into_any_element()
	});
	let stopped = ["outer capture", "inner capture", "inner"];
	assert_eq!(press(&mut app, &log, "a"), (vec![true], ran(&stopped)));
	let all = ["outer capture", "inner capture", "inner", "outer"];
	assert_eq!(press(&mut app, &log, "b"), (vec![false], ran(&all)));
	app.key_up("b");
	assert_eq!(log.take(), ["up capture", "up"]);
	assert!(
		answers(&mut app).is_empty(),
		"a key that comes up needs no answer"
	);
}

#[test]
fn a_key_reaches_what_the_host_has_focused_or_else_only_the_outermost_element() {
	let mut app = TestApp::new();
	let log = open(&mut app, vec![], |screen, focused| {
		let button = div().id("button").on_click(|_, _, _| {});
		div()
			.on_key_down(screen.logs("root"))
			.child(focused.on_key_down(screen.logs("tracks")))
			.child(button.on_key_down(screen.logs("button")))
			.into_any_element()
	});
	assert_eq!(press(&mut app, &log, "a").1, ["tracks", "root"]);
	let focus = |app: &mut TestApp, node| {
		app.send(HostEvent::FocusChanged {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
			node,
			elsewhere: false,
		});
		press(app, &log, "a").1
	};
	assert_eq!(focus(&mut app, Some(NodeId(2))), ["button", "root"]);
	assert_eq!(focus(&mut app, None), ["root"]);
}

#[test]
fn the_host_is_told_which_keys_the_app_could_use() {
	let mut app = TestApp::new();
	app.update(|cx| cx.bind_keys([KeyBinding::new("ctrl-k ctrl-s", Save, Some("Editor"))]));
	assert_eq!(
		app.take_key_claims(),
		None,
		"there is no window to use a key in"
	);

	let log = open(&mut app, vec![], |screen, focused| {
		let listens = screen.log.borrow().is_empty();
		focused
			.when(!listens, |focused| focused.on_key_up(|_, _, _| {}))
			.into_any_element()
	});
	let keys = |names: &[&'static str]| {
		let parsed = names.iter().map(|name| Keystroke::parse(name));
		KeyClaims::Only(
			parsed
				.collect::<Result<_, _>>()
				.expect("the names are keys"),
		)
	};
	let claims = app.take_key_claims().expect("the app has its window");
	assert_eq!(claims, keys(&["ctrl-k", "ctrl-s"]));
	let claims_key =
		|name: &'static str| claims.claim(&Keystroke::parse(name).expect("the name is a key"));
	assert!(claims_key("ctrl-s"));
	assert!(!claims_key("s"));

	app.update(|cx| cx.bind_keys([KeyBinding::new("f1", Close, None)]));
	assert_eq!(
		app.take_key_claims(),
		Some(keys(&["ctrl-k", "ctrl-s", "f1"]))
	);
	app.update(App::refresh_windows);
	assert_eq!(app.take_key_claims(), None, "nothing changed");

	log.borrow_mut().push("listen".to_owned());
	app.update(App::refresh_windows);
	assert_eq!(app.take_key_claims(), Some(KeyClaims::All));
	log.take();
	app.update(|cx| {
		cx.clear_key_bindings();
		cx.refresh_windows();
	});
	assert_eq!(app.take_key_claims(), Some(keys(&[])));
}

#[test]
fn the_app_dispatches_an_action_itself() {
	let mut app = TestApp::new();
	let saved = Log::default();
	let global = Rc::clone(&saved);
	app.update(|cx| {
		cx.on_action(move |_: &Save, _| global.borrow_mut().push("app".to_owned()));
		cx.dispatch_action(&Save);
	});
	assert_eq!(
		saved.take(),
		["app"],
		"with no window, only the app listens"
	);

	let log = open(&mut app, vec![], |screen, focused| {
		let button = div().id("button");
		let button = button.on_click(|_, window, cx| window.dispatch_action(Box::new(Save), cx));
		div()
			.child(focused.on_action::<Save>(screen.logs("element")))
			.child(button)
			.into_any_element()
	});
	app.click(NodeId(2));
	assert_eq!(log.take(), ["element"]);
	app.update(|cx| cx.dispatch_action(&Save));
	assert_eq!(log.take(), ["element"]);
	assert_eq!(saved.take(), [] as [&str; 0], "the element took it");
}

#[test]
fn an_action_is_built_from_its_name_and_its_data() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let save = cx
			.build_action("keys::Save", None)
			.expect("it is registered");
		assert!(save.partial_eq(&Save));
		let go = cx.build_action("keys::GoTo", Some(json!({ "line": 7 })));
		assert!(
			go.expect("the data is a line")
				.partial_eq(&GoTo { line: 7 })
		);
		let unknown = cx.build_action("keys::Open", None);
		assert!(
			matches!(unknown, Err(ActionBuildError::NotFound { name }) if &*name == "keys::Open")
		);
		let no_line = cx.build_action("keys::GoTo", None);
		assert!(matches!(no_line, Err(ActionBuildError::BuildError { .. })));
	});
}
