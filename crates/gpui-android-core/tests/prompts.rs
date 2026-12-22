//! A window asks the user with a dialog of the host's, or with a view of the app's own over
//! everything else in it.

mod batches;

use batches::batches;
use futures_channel::oneshot::Receiver;
use gpui::android::{
	AttachmentId, BackHandlingElement as _, HostError, HostEvent, HostRequest, NodeId, RequestId,
	TestApp,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, EventEmitter, FocusHandle, Focusable, PromptButton, PromptLevel,
	PromptResponse, SharedString, Window, WindowHandle, WindowOptions, div,
	fallback_prompt_renderer,
};
use gpui_android_layout::{LayoutTree, Size};
use gpui_android_wire::Batch;

struct Page {
	focus: FocusHandle,
	build: fn(&FocusHandle, &Window) -> AnyElement,
}

impl Render for Page {
	fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(&self.focus, window)
	}
}

/// A prompt that answers as the button in it is clicked, and that back answers with 9.
struct Ask {
	focus: FocusHandle,
	message: SharedString,
}

impl Render for Ask {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id("ask")
			.track_focus(&self.focus)
			.on_click(cx.listener(|_, _, _, cx| cx.emit(PromptResponse(1))))
			.on_back(cx.listener(|_, _, _, cx| cx.emit(PromptResponse(9))))
			.child(self.message.clone())
	}
}

impl EventEmitter<PromptResponse> for Ask {}

impl Focusable for Ask {
	fn focus_handle(&self, _cx: &App) -> FocusHandle {
		self.focus.clone()
	}
}

const PAGE: NodeId = NodeId(0);

fn page(focus: &FocusHandle, _window: &Window) -> AnyElement {
	div().track_focus(focus).into_any_element()
}

fn open(
	app: &mut TestApp, name: Option<&'static str>, build: fn(&FocusHandle, &Window) -> AnyElement,
) -> WindowHandle<Page> {
	let options = WindowOptions {
		name: name.map(SharedString::from),
	};
	let window = app.update(|cx| {
		cx.open_window(options, |window, cx| {
			cx.new(|cx| {
				let focus = cx.focus_handle();
				focus.focus(window, cx);
				Page { focus, build }
			})
		})
		.expect("no window has the name yet")
	});
	app.take_batches();
	window
}

/// Has the app show prompts with [`Ask`].
fn ask_in_window(app: &mut TestApp) {
	app.update(|cx| {
		cx.set_prompt_builder(|_, message, _, _, handle, window, cx| {
			let ask = cx.new(|cx| Ask {
				focus: cx.focus_handle(),
				message: message.to_owned().into(),
			});
			handle.with_view(ask, window, cx)
		});
	});
}

fn prompt(app: &mut TestApp, window: WindowHandle<Page>, message: &str) -> Receiver<usize> {
	prompt_with(app, window, PromptLevel::Info, message, None, &[
		"Save", "Discard", "cancel",
	])
}

fn prompt_with(
	app: &mut TestApp, window: WindowHandle<Page>, level: PromptLevel, message: &str,
	detail: Option<&str>, answers: &[&str],
) -> Receiver<usize> {
	app.update(|cx| {
		window.update(cx, |_, window, cx| {
			window.prompt(level, message, detail, answers, cx)
		})
	})
	.expect("the window is open")
}

/// Whether a prompt that the app renders is shown, and whether the page has focus.
fn state(app: &mut TestApp, window: WindowHandle<Page>) -> (bool, bool) {
	app.update(|cx| {
		window.update(cx, |page, window, _| {
			(window.has_active_prompt(), page.focus.is_focused(window))
		})
	})
	.expect("the window is open")
}

/// The number of the request that shows a dialog, which is all that the host was asked, and its
/// arguments.
fn shown(app: &mut TestApp) -> (RequestId, String) {
	let mut requests = app.take_host_requests();
	let Some(HostRequest::Call {
		request,
		name: "gpui.show_prompt",
		arguments,
	}) = requests.pop()
	else {
		panic!("the host is asked to show a prompt");
	};
	assert_eq!(requests, []);
	(request, arguments)
}

fn reply(request: RequestId, value: &str) -> HostEvent {
	HostEvent::Reply {
		request,
		value: value.to_owned(),
	}
}

#[test]
fn a_prompt_is_a_dialog_of_the_host_s_whose_answer_is_received() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	let mut receiver = prompt(&mut app, window, "Save it?");

	let (request, arguments) = shown(&mut app);
	assert_eq!(
		arguments,
		r#"{"window":null,"warns":false,"message":"Save it?","detail":null,"answers":["Save","Discard","Cancel"],"cancel":2}"#
	);
	assert_eq!(state(&mut app, window), (false, true));
	assert_eq!(receiver.try_recv(), Ok(None), "the user has yet to answer");
	app.send(reply(request, "1"));
	assert_eq!(app.block_on(receiver), Ok(1));
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn a_dialog_is_for_its_window_and_shows_its_detail_and_its_level() {
	let mut app = TestApp::new();
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: Some("editor".into()),
		environment: Box::default(),
	});
	let window = open(&mut app, Some("editor"), page);
	for level in [PromptLevel::Warning, PromptLevel::Critical] {
		let detail = Some("It cannot be undone.");
		drop(prompt_with(
			&mut app,
			window,
			level,
			"Delete it?",
			detail,
			&[],
		));
		assert_eq!(
			shown(&mut app).1,
			r#"{"window":"editor","warns":true,"message":"Delete it?","detail":"It cannot be undone.","answers":[],"cancel":null}"#
		);
	}
}

#[test]
fn a_dialog_that_is_dismissed_or_fails_cancels_its_receiver() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	let ends: [fn(RequestId) -> HostEvent; 2] = [
		|request| reply(request, "null"),
		|request| HostEvent::RequestFailed {
			request,
			error: HostError::NotRegistered("gpui.show_prompt".to_owned()),
		},
	];
	for end in ends {
		let receiver = prompt(&mut app, window, "Save it?");
		let (request, _) = shown(&mut app);
		app.send(end(request));
		assert!(app.block_on(receiver).is_err());
	}
}

#[test]
fn a_dialog_goes_with_its_window() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	let first = prompt(&mut app, window, "First");
	let (answered, _) = shown(&mut app);
	app.send(reply(answered, "0"));
	assert_eq!(app.block_on(first), Ok(0));
	let second = prompt(&mut app, window, "Second");
	let (request, _) = shown(&mut app);

	app.update(|cx| window.update(cx, |_, window, _| window.remove_window()))
		.expect("the window is open");

	assert_eq!(app.take_host_requests(), [HostRequest::Cancel { request }]);
	assert!(app.block_on(second).is_err());
}

#[test]
fn a_task_of_a_window_prompts_until_the_app_removes_the_window() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	let mut cx = app
		.update(|cx| window.update(cx, |_, window, cx| window.to_async(cx)))
		.expect("the window is open");
	let ask =
		|cx: &mut gpui::AsyncWindowContext| cx.prompt(PromptLevel::Info, "Go?", None, &["ok"]);

	let mut asked = cx.clone();
	let answer = app.update(|app| app.spawn(async move |_| ask(&mut asked).await));
	let (request, arguments) = shown(&mut app);
	assert!(arguments.contains(r#""answers":["OK"]"#), "{arguments}");
	app.send(reply(request, "0"));
	assert_eq!(app.block_on(answer), Ok(0));

	app.update(|cx| window.update(cx, |_, window, _| window.remove_window()))
		.expect("the window is open");
	let answer = app.update(|app| app.spawn(async move |_| ask(&mut cx).await));
	assert!(app.block_on(answer).is_err());
}

#[test]
fn a_prompt_of_the_apps_own_is_over_the_window_and_has_focus_until_it_answers() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	ask_in_window(&mut app);

	let receiver = prompt(&mut app, window, "Save it?");
	assert_eq!(app.take_host_requests(), []);
	assert_eq!(state(&mut app, window), (true, false));
	let shown = batches(&mut app).concat();
	let overlay = "ShowOverlay { node: NodeId(1) }".to_owned();
	assert!(shown.contains(&overlay), "{shown:#?}");
	assert!(
		!shown.iter().any(|op| op.contains(&format!("{PAGE:?}"))),
		"the page is left as it is: {shown:#?}"
	);
	assert_eq!(
		shown.last().map(String::as_str),
		Some("Focus { node: NodeId(2) }")
	);

	app.click(NodeId(2));
	assert_eq!(app.block_on(receiver), Ok(1));
	assert_eq!(state(&mut app, window), (false, true));
	let gone = batches(&mut app).concat();
	assert!(
		gone.contains(&"Delete { node: NodeId(1) }".to_owned()),
		"{gone:#?}"
	);
	assert_eq!(
		gone.last().map(String::as_str),
		Some("Focus { node: NodeId(0) }")
	);
}

#[test]
fn a_prompt_of_the_app_s_is_shown_over_a_root_that_holds_no_children() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, |_, _| "text".into_any_element());
	ask_in_window(&mut app);
	let receiver = prompt(&mut app, window, "Save it?");
	app.back(NodeId(2), false);
	assert_eq!(app.block_on(receiver), Ok(9));
}

#[test]
fn a_view_that_asks_whether_a_prompt_is_active_is_rendered_as_one_comes_and_goes() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, |_, window| {
		let asks = if window.has_active_prompt() {
			"asking"
		} else {
			"idle"
		};
		asks.into_any_element()
	});
	ask_in_window(&mut app);
	let _answer = prompt(&mut app, window, "Save it?");
	let says = |app: &mut TestApp, text| {
		let ops = batches(app).concat();
		assert!(
			(ops.iter()).any(|op| op.contains(&format!("{PAGE:?}")) && op.contains(text)),
			"{ops:#?}"
		);
	};
	says(&mut app, "asking");
	app.click(NodeId(2));
	says(&mut app, "idle");
}

#[test]
fn a_prompt_that_says_nothing_of_its_size_is_as_large_as_the_window() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	ask_in_window(&mut app);
	let _answer = prompt(&mut app, window, "Save it?");
	attach_again(&mut app);

	let mut tree = LayoutTree::new(1.);
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		tree.apply(&batch)
			.expect("the engine sends a well-formed tree");
	}
	let screen = Size {
		width: Some(400.),
		height: Some(800.),
	};
	tree.compute(screen, |_, _| Size {
		width: 50.,
		height: 20.,
	});
	let (_, prompt) = (tree.frames())
		.find(|&(node, _)| node == NodeId(2))
		.expect("the prompt is laid out");
	assert_eq!([prompt.width, prompt.height], [400., 800.]);
}

/// Has another host show the app in place of the one that does.
fn attach_again(app: &mut TestApp) {
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.take_batches();
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	app.use_host(AttachmentId(2));
}

#[test]
fn a_host_that_attaches_is_given_the_prompt_that_is_shown() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	ask_in_window(&mut app);
	let receiver = prompt(&mut app, window, "Save it?");
	attach_again(&mut app);

	let shown = batches(&mut app).concat();
	let roots = shown
		.iter()
		.filter(|op| op.starts_with("SetRoot") || op.starts_with("ShowOverlay"));
	assert_eq!(Vec::from_iter(roots), [
		"SetRoot { node: NodeId(0) }",
		"ShowOverlay { node: NodeId(1) }"
	]);
	app.click(NodeId(2));
	assert_eq!(app.block_on(receiver), Ok(1));
}

#[test]
fn a_prompt_replaces_the_one_that_the_app_shows() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	ask_in_window(&mut app);
	let first = prompt(&mut app, window, "First");
	let second = prompt(&mut app, window, "Second");
	assert!(app.block_on(first).is_err());
	let shown = batches(&mut app).concat();
	let questions = shown.iter().filter(|op| op.contains("\"Second\""));
	assert_eq!(questions.count(), 1, "{shown:#?}");

	app.update(App::reset_prompt_builder);
	drop(prompt(&mut app, window, "Third"));
	self::shown(&mut app);
	assert_eq!(state(&mut app, window), (true, false));
	drop(second);
}

#[test]
fn gpui_s_own_prompt_answers_with_its_buttons_and_with_back() {
	let mut app = TestApp::new();
	let window = open(&mut app, None, page);
	app.update(|cx| cx.set_prompt_builder(fallback_prompt_renderer));

	let receiver = prompt(&mut app, window, "Save it?");
	let shown = batches(&mut app).concat();
	let label = node_of(&shown, &["\"Discard\""]);
	app.click(node_of(&shown, &["SetChildren", &format!("[{label:?}]")]));
	assert_eq!(app.block_on(receiver), Ok(1));

	let receiver = prompt(&mut app, window, "Save it?");
	let shown = batches(&mut app).concat();
	app.back(node_of(&shown, &["BackHandler(Some"]), false);
	assert_eq!(app.block_on(receiver), Ok(2));
}

/// The node of the first of `ops` that has all of `parts`.
fn node_of(ops: &[String], parts: &[&str]) -> NodeId {
	let op = ops
		.iter()
		.find(|op| parts.iter().all(|part| op.contains(part)));
	let op = op.unwrap_or_else(|| panic!("no op has {parts:?}: {ops:#?}"));
	let id = op.split(['(', ')']).nth(1).expect("an op names a node");
	NodeId(id.parse().expect("an id is a number"))
}

#[test]
fn a_button_is_made_of_its_label() {
	assert_eq!(PromptButton::from("OK"), PromptButton::ok("OK"));
	assert_eq!(PromptButton::from("CANCEL"), PromptButton::cancel("Cancel"));
	assert_eq!(PromptButton::from("Save"), PromptButton::new("Save"));
	assert!(PromptButton::cancel("No").is_cancel());
	assert_eq!(PromptButton::ok("Yes").label(), "Yes");
}
