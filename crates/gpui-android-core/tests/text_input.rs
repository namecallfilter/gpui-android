//! A text input shows its state's text. The user's edits reach the state, the app's sets reach the
//! host, and neither erases what the other did after it last heard of the text, unless the app
//! replaces the text.

mod batches;

use std::ops::Range;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use std::{mem, thread};

use batches::batches;
use gpui::android::{
	self, AttachmentId, BatchSeq, Host, HostEvent, ImeAction, InputType, NodeId, PointerPhase,
	StyledExt, TestApp, TextInput, TextInputEvent, TextInputState, TextPaint, TextShadow,
	text_input,
};
use gpui::prelude::*;
use gpui::{
	Application, Entity, FocusHandle, FontWeight, HighlightStyle, MouseButton, SharedString,
	Subscription, Window, WindowOptions, blue, div, linear_color_stop, point, px, red, relative,
};

const INPUT: NodeId = NodeId(1);
const STATUS: NodeId = NodeId(2);
const BUTTON: NodeId = NodeId(3);

type Act = fn(&mut Chat, &mut Window, &mut Context<Chat>);

/// What the chat does with a text the user submits, once it has taken it.
#[derive(Clone, Copy)]
enum OnSubmit {
	Keep,
	Clear,
	Replace,
}

/// A text input of `state`, which `input` builds, the text that is node 2 and shows the state's
/// text, and a button that does `act`.
struct Chat {
	state: Entity<TextInputState>,
	input: fn(&Chat) -> TextInput,
	on_submit: OnSubmit,
	other: FocusHandle,
	act: Act,
	/// What the state emitted.
	heard: Vec<String>,
	_subscription: Subscription,
}

impl Render for Chat {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let text = self.state.read(cx).text().clone();
		let button = div()
			.id("button")
			.on_click(cx.listener(|chat, _, window, cx| (chat.act)(chat, window, cx)));
		div().child((self.input)(self)).child(text).child(button)
	}
}

fn input(chat: &Chat) -> TextInput {
	text_input(&chat.state)
}

fn open(app: &mut TestApp, input: fn(&Chat) -> TextInput) -> Entity<Chat> {
	app.update(|cx| {
		let state = cx.new(TextInputState::new);
		let chat = cx.new(|cx: &mut Context<Chat>| {
			let subscription = cx.subscribe(&state, |chat, state, event, cx| match event {
				TextInputEvent::Changed => chat.heard.push("changed".to_owned()),
				TextInputEvent::Submit { text } => {
					chat.heard.push(format!("submitted {text}"));
					state.update(cx, |state, cx| match chat.on_submit {
						OnSubmit::Keep => {}
						OnSubmit::Clear => state.set_text("", cx),
						OnSubmit::Replace => state.replace_text("", cx),
					});
				}
				_ => {}
			});
			Chat {
				state,
				input,
				on_submit: OnSubmit::Keep,
				other: cx.focus_handle(),
				act: |_, _, _| {},
				heard: Vec::new(),
				_subscription: subscription,
			}
		});
		let root = chat.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		chat
	})
}

fn set_text(app: &mut TestApp, chat: &Entity<Chat>, text: &'static str) {
	app.update(|cx| {
		let state = chat.read(cx).state.clone();
		state.update(cx, |state, cx| state.set_text(text, cx));
	});
}

fn replace_text(app: &mut TestApp, chat: &Entity<Chat>, text: &'static str) {
	app.update(|cx| {
		let state = chat.read(cx).state.clone();
		state.update(cx, |state, cx| state.replace_text(text, cx));
	});
}

/// Clicks the button, which does `act`.
fn act(app: &mut TestApp, chat: &Entity<Chat>, act: Act) {
	app.update(|cx| chat.update(cx, |chat, _| chat.act = act));
	app.click(BUTTON);
}

fn on_submit(app: &mut TestApp, chat: &Entity<Chat>, on_submit: OnSubmit) {
	app.update(|cx| chat.update(cx, |chat, _| chat.on_submit = on_submit));
}

fn text(app: &mut TestApp, chat: &Entity<Chat>) -> SharedString {
	app.update(|cx| chat.read(cx).state.read(cx).text().clone())
}

fn heard(app: &mut TestApp, chat: &Entity<Chat>) -> Vec<String> {
	app.update(|cx| chat.update(cx, |chat, _| mem::take(&mut chat.heard)))
}

/// A `SetText` that puts the cursor at the end of the text.
fn set(node: NodeId, base: u32, forced: bool, text: &str) -> String {
	let end =
		u32::try_from(text.encode_utf16().count()).expect("a test text is shorter than 4 GiB");
	set_selecting(node, base, forced, text, end..end)
}

/// A `SetText` that selects `selection`, in UTF-16 code units, after it sets the text.
fn set_selecting(
	node: NodeId, base: u32, forced: bool, text: &str, selection: Range<u32>,
) -> String {
	let Range { start, end } = selection;
	format!(
		"SetText {{ node: {node:?}, base: {base}, forced: {forced}, text: {text:?}, selection: \
		 TextRange {{ start: {start}, end: {end} }} }}"
	)
}

fn set_selection(app: &mut TestApp, chat: &Entity<Chat>, selection: Range<usize>) {
	app.update(|cx| {
		let state = chat.read(cx).state.clone();
		state.update(cx, |state, cx| state.set_selection(selection, cx));
	});
}

fn selection(app: &mut TestApp, chat: &Entity<Chat>) -> Range<usize> {
	app.update(|cx| chat.read(cx).state.read(cx).selection())
}

fn status(text: &str) -> String {
	let prop = if text.is_empty() {
		"Reset(Text)".to_owned()
	} else {
		format!("Set(Text({text:?}))")
	};
	format!("SetProps {{ node: {STATUS:?}, props: [{prop}] }}")
}

fn applied(seq: u32) -> HostEvent {
	HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(seq),
	}
}

#[test]
fn a_new_input_is_given_its_state_s_text_whatever_the_host_has() {
	let mut app = TestApp::new();
	open(&mut app, |chat| {
		text_input(&chat.state)
			.hint("Message")
			.multi_line()
			.input_type(InputType::Password)
			.ime_action(ImeAction::Send)
			.text_color(red())
			.letter_spacing(relative(0.25))
	});
	let sent = batches(&mut app);
	let first = &sent[0];
	assert!(
		first.contains(&format!("Create {{ node: {INPUT:?}, kind: TextInput }}")),
		"{first:?}"
	);
	let props = first
		.iter()
		.find(|op| op.starts_with(&format!("SetProps {{ node: {INPUT:?}")))
		.expect("the input has props of its own");
	for prop in [
		"Set(TextColor(Rgba(0xff0000ff)))",
		"Set(LetterSpacing(0.25))",
		"Set(Focusable(true))",
		"Set(Hint(\"Message\"))",
		"Set(MultiLine(true))",
		"Set(InputType(Password))",
		"Set(ImeAction(Send))",
	] {
		assert!(props.contains(prop), "{prop} in {props}");
	}
	for prop in ["ReadOnly", "InputDisabled"] {
		assert!(
			!props.contains(prop),
			"an input is editable and enabled unless the app says otherwise: {props}"
		);
	}
	assert!(
		first.contains(&set_selecting(INPUT, 0, true, "", 0..0)),
		"{first:?}"
	);
}

#[test]
fn an_input_s_mask_and_its_highlights_reach_the_host_in_utf_16_code_units_of_its_text() {
	let mut app = TestApp::new();
	let chat = open(&mut app, |chat| {
		text_input(&chat.state).mask("(###) ###-####")
	});
	let sent = batches(&mut app);
	assert!(
		sent[0]
			.iter()
			.any(|op| op.starts_with(&format!("SetProps {{ node: {INPUT:?}"))
				&& op.contains("Set(InputMask(\"(###) ###-####\"))")),
		"{sent:?}"
	);
	app.edit_text(INPUT, 1, "h😀llo");
	app.take_batches();

	app.update(|cx| {
		chat.update(cx, |chat, cx| {
			chat.input = |chat| {
				let bold = HighlightStyle {
					font_weight: Some(FontWeight::BOLD),
					..HighlightStyle::default()
				};
				text_input(&chat.state).highlights([(1..6, bold)])
			};
			cx.notify();
		});
	});
	// The emoji is two code units and four bytes.
	assert_eq!(batches(&mut app), [[format!(
		"SetProps {{ node: {INPUT:?}, props: [Set(TextRuns([TextRun {{ start: 1, end: 4, \
		 text_color: None, text_background: None, font_weight: Some(700.0), font_italic: None, \
		 font_family: None, underline: None, strikethrough: None, image: None, paint: None, shadows: \
		 [], font_features: None, text_size: None, baseline_shift: None, letter_spacing: None }}])), \
		 Reset(InputMask)] }}"
	)]]);
}

#[test]
fn an_input_s_highlights_reach_the_host_with_their_paints_and_shadows() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 1, "ada grace linus");
	app.take_batches();

	app.update(|cx| {
		chat.update(cx, |chat, cx| {
			chat.input = |chat| {
				let stops = [linear_color_stop(red(), 0.), linear_color_stop(blue(), 1.)];
				let painted = |paint| HighlightStyle {
					paint: Some(paint),
					..HighlightStyle::default()
				};
				let shadowed = HighlightStyle {
					shadows: vec![TextShadow {
						color: blue(),
						offset: point(px(1.), px(2.)),
						blur_radius: px(3.),
					}],
					..painted(TextPaint::linear_gradient(90., stops))
				};
				text_input(&chat.state).highlights([
					(0..3, shadowed),
					(
						4..9,
						painted(TextPaint::radial_gradient(point(0.25, 0.75), 0.5, stops)),
					),
					(
						10..15,
						painted(TextPaint::image("https://example.com/wave.png")),
					),
				])
			};
			cx.notify();
		});
	});
	let unstyled = "text_color: None, text_background: None, font_weight: None, font_italic: None, \
	                font_family: None, underline: None, strikethrough: None, image: None";
	let stops = "stops: [ColorStop { at: 0.0, color: Rgba(0xff0000ff) }, ColorStop { at: 1.0, \
	             color: Rgba(0x0000ffff) }]";
	let font = "font_features: None, text_size: None, baseline_shift: None, letter_spacing: None";
	assert_eq!(batches(&mut app), [[format!(
		"SetProps {{ node: {INPUT:?}, props: [Set(TextRuns([TextRun {{ start: 0, end: 3, \
		 {unstyled}, paint: Some(TextPaint {{ kind: Linear, angle: 90.0, center_x: 0.0, center_y: \
		 0.0, radius: 0.0, radial_shape: Circle, radial_size: Box, repeat: false, {stops}, source: \
		 \"\" }}), shadows: [TextShadow {{ color: Rgba(0x0000ffff), offset_x: 1.0, offset_y: 2.0, \
		 blur: 3.0 }}], {font} }}, TextRun {{ start: 4, end: 9, {unstyled}, paint: \
		 Some(TextPaint {{ kind: Radial, angle: 0.0, center_x: 0.25, center_y: 0.75, radius: 0.5, \
		 radial_shape: Circle, radial_size: Box, repeat: false, {stops}, source: \"\" }}), shadows: \
		 [], {font} }}, TextRun {{ start: 10, end: 15, {unstyled}, paint: Some(TextPaint {{ kind: \
		 Image, angle: 0.0, center_x: 0.0, center_y: 0.0, radius: 0.0, radial_shape: Circle, \
		 radial_size: Box, repeat: false, stops: [], source: \"https://example.com/wave.png\" }}), \
		 shadows: [], {font} }}]))] }}"
	)]]);
}

#[test]
fn a_multi_line_input_grows_to_its_own_max_lines_and_not_to_its_text_style_s_line_clamp() {
	let mut app = TestApp::new();
	let chat = open(&mut app, |chat| {
		text_input(&chat.state)
			.multi_line()
			.max_lines(4)
			.line_clamp(2)
	});
	let sent = batches(&mut app);
	assert!(
		sent[0]
			.iter()
			.any(|op| op.starts_with(&format!("SetProps {{ node: {INPUT:?}"))
				&& op.contains("Set(LineClamp(Some(4)))")),
		"{sent:?}"
	);

	app.update(|cx| {
		chat.update(cx, |chat, cx| {
			chat.input = |chat| text_input(&chat.state).multi_line().line_clamp(2);
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[format!(
		"SetProps {{ node: {INPUT:?}, props: [Reset(LineClamp)] }}"
	)]]);
}

#[test]
fn the_user_s_edits_reach_the_state_and_the_views_that_read_it() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.take_batches();

	app.edit_text(INPUT, 1, "h");
	app.edit_text(INPUT, 2, "hi");
	assert_eq!(text(&mut app, &chat), "hi");
	assert_eq!(heard(&mut app, &chat), ["changed", "changed"]);
	assert_eq!(
		batches(&mut app),
		[[status("h")], [status("hi")]],
		"the host has the text, so it is not given it again"
	);
}

#[test]
fn a_text_the_app_sets_is_based_on_the_last_revision_it_heard_of() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	app.take_batches();

	set_text(&mut app, &chat, "hello");
	assert_eq!(text(&mut app, &chat), "hello");
	assert_eq!(batches(&mut app), [[
		set(INPUT, 2, false, "hello"),
		status("hello")
	]]);
}

#[test]
fn the_state_has_the_selection_the_host_reports_in_bytes_of_its_text() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 1, "h😀llo");
	assert_eq!(
		selection(&mut app, &chat),
		8..8,
		"an edit tells where the cursor is"
	);

	app.select_text(INPUT, 1, 1..4);
	assert_eq!(selection(&mut app, &chat), 1..6);
	app.select_text(INPUT, 1, 2..9);
	assert_eq!(
		selection(&mut app, &chat),
		1..8,
		"a selection that ends inside a character or past the text is kept to whole characters"
	);
	app.select_text(INPUT, 2, 0..0);
	assert_eq!(
		selection(&mut app, &chat),
		1..8,
		"the state does not have the text of a later revision"
	);
	assert_eq!(
		heard(&mut app, &chat),
		["changed"],
		"a selection is not an edit"
	);
}

#[test]
fn a_selection_the_app_sets_reaches_the_host_based_on_the_last_revision_it_heard_of() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "héllo");
	app.take_batches();

	set_selection(&mut app, &chat, 1..3);
	assert_eq!(selection(&mut app, &chat), 1..3);
	assert_eq!(batches(&mut app), [[set_selecting(
		INPUT,
		2,
		false,
		"héllo",
		1..2
	)]]);

	app.update(|cx| {
		let state = chat.read(cx).state.clone();
		state.update(cx, |state, cx| {
			state.set_text("ab", cx);
			state.set_selection(1..1, cx);
		});
	});
	assert_eq!(
		batches(&mut app),
		[[set_selecting(INPUT, 2, false, "ab", 1..1), status("ab")]],
		"a selection set after a text in a turn is of that text"
	);

	app.update(|cx| {
		let state = chat.read(cx).state.clone();
		state.update(cx, |state, cx| {
			state.set_selection(0..0, cx);
			state.set_text("abc", cx);
		});
	});
	assert_eq!(selection(&mut app, &chat), 3..3);
	assert_eq!(
		batches(&mut app),
		[[set(INPUT, 2, false, "abc"), status("abc")]],
		"a text set after a selection puts the cursor at its end"
	);

	app.update(|cx| {
		let state = chat.read(cx).state.clone();
		state.update(cx, |state, cx| {
			state.set_selection(1..2, cx);
			state.set_text("abc", cx);
		});
	});
	assert_eq!(selection(&mut app, &chat), 1..2);
	assert_eq!(
		batches(&mut app),
		[[set_selecting(INPUT, 2, false, "abc", 1..2)]],
		"the text the state has leaves the selection set before it"
	);
}

#[test]
fn a_text_that_is_the_state_s_already_is_not_set_again_and_drops_no_selection_the_host_reports() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 1, "hello");
	app.take_batches();

	set_text(&mut app, &chat, "hello");
	assert_eq!(batches(&mut app), [[""; 0]; 0]);
	app.select_text(INPUT, 1, 2..2);
	assert_eq!(selection(&mut app, &chat), 2..2);

	// Replacing it gives the host the state's selection, which a text that the host changes
	// keeps.
	app.update(|cx| {
		let state = chat.read(cx).state.clone();
		state.update(cx, |state, cx| state.replace_text("hello", cx));
	});
	assert_eq!(batches(&mut app), [[set_selecting(
		INPUT,
		1,
		true,
		"hello",
		2..2
	)]]);
}

#[test]
fn an_edit_takes_the_place_of_a_selection_the_app_has_yet_to_send() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	app.hold_acknowledgements();
	app.edit_text(INPUT, 3, "hi!");
	set_selection(&mut app, &chat, 0..0);
	app.take_batches();

	app.edit_text(INPUT, 4, "hi!?");
	assert_eq!(
		selection(&mut app, &chat),
		4..4,
		"what the keyboard composes keeps the cursor where the user typed"
	);
	app.send(applied(3));
	assert_eq!(batches(&mut app), [[status("hi!?")]]);
}

#[test]
fn a_selection_the_host_reports_before_it_has_a_text_the_app_set_is_dropped() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	app.take_batches();
	app.hold_acknowledgements();

	set_text(&mut app, &chat, "hello");
	assert_eq!(batches(&mut app), [[
		set(INPUT, 2, false, "hello"),
		status("hello")
	]]);
	app.select_text(INPUT, 2, 0..1);
	assert_eq!(
		selection(&mut app, &chat),
		5..5,
		"the selection is of the text the host had before the set"
	);
	app.send(applied(3));
	app.select_text(INPUT, 2, 0..1);
	assert_eq!(selection(&mut app, &chat), 0..1);
}

#[test]
fn clearing_the_input_after_a_submit_keeps_what_the_user_typed_meanwhile() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	on_submit(&mut app, &chat, OnSubmit::Clear);
	app.edit_text(INPUT, 2, "hi");
	app.take_batches();
	app.hold_acknowledgements();

	app.submit_text(INPUT, 2, "hi");
	assert_eq!(batches(&mut app), [[set(INPUT, 2, false, ""), status("")]]);
	app.edit_text(INPUT, 3, "hi!");
	app.send(applied(3));
	assert_eq!(
		text(&mut app, &chat),
		"hi!",
		"the host has an edit the clear was not based on, so it keeps the text"
	);
	assert_eq!(heard(&mut app, &chat), [
		"changed",
		"submitted hi",
		"changed"
	]);
	assert_eq!(batches(&mut app), [[status("hi!")]]);
}

#[test]
fn edits_made_while_a_batch_that_changes_only_the_input_s_props_is_on_its_way_reach_the_state() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.take_batches();
	app.hold_acknowledgements();

	app.update(|cx| {
		chat.update(cx, |chat, cx| {
			chat.input = |chat| text_input(&chat.state).hint("Note");
			cx.notify();
		});
	});
	app.edit_text(INPUT, 1, "H");
	app.edit_text(INPUT, 2, "Hi");
	assert_eq!(text(&mut app, &chat), "Hi");
	assert_eq!(heard(&mut app, &chat), ["changed", "changed"]);
	assert_eq!(batches(&mut app), [[format!(
		"SetProps {{ node: {INPUT:?}, props: [Set(Hint(\"Note\"))] }}"
	)]]);
	app.send(applied(2));
	assert_eq!(
		batches(&mut app),
		[[status("Hi")]],
		"the host has the text, so it is not given it again"
	);
}

#[test]
fn a_set_based_on_the_revision_before_the_user_s_first_keys_gives_way_to_them() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.take_batches();
	app.hold_acknowledgements();

	set_text(&mut app, &chat, "x");
	assert_eq!(batches(&mut app), [[
		set(INPUT, 0, false, "x"),
		status("x")
	]]);
	app.edit_text(INPUT, 1, "H");
	app.edit_text(INPUT, 2, "Hi");
	app.send(applied(2));
	assert_eq!(
		text(&mut app, &chat),
		"Hi",
		"the edits crossed a set based on neither of them, so the app keeps them"
	);
	assert_eq!(heard(&mut app, &chat), ["changed", "changed"]);
	assert_eq!(batches(&mut app), [[status("Hi")]]);
}

#[test]
fn a_submit_of_a_text_the_app_set_since_is_dropped() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	on_submit(&mut app, &chat, OnSubmit::Clear);
	app.edit_text(INPUT, 2, "hi");
	app.hold_acknowledgements();
	heard(&mut app, &chat);

	app.submit_text(INPUT, 2, "hi");
	app.submit_text(INPUT, 2, "hi");
	assert_eq!(
		heard(&mut app, &chat),
		["submitted hi"],
		"the second submit came before the host applied the clear"
	);
}

#[test]
fn a_submit_of_a_text_the_app_set_and_has_yet_to_send_is_dropped() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	app.hold_acknowledgements();
	app.edit_text(INPUT, 3, "hi!");
	heard(&mut app, &chat);

	set_text(&mut app, &chat, "x");
	app.submit_text(INPUT, 3, "hi!");
	assert!(
		heard(&mut app, &chat).is_empty(),
		"the host has yet to apply the last batch, so the set waits"
	);
}

#[test]
fn an_edit_after_a_set_the_app_has_yet_to_send_takes_its_place() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	app.hold_acknowledgements();
	app.edit_text(INPUT, 3, "hi!");
	set_text(&mut app, &chat, "x");
	heard(&mut app, &chat);
	app.take_batches();

	app.edit_text(INPUT, 4, "hi!!");
	app.submit_text(INPUT, 4, "hi!!");
	assert_eq!(heard(&mut app, &chat), ["changed", "submitted hi!!"]);
	app.send(applied(3));
	assert_eq!(
		batches(&mut app),
		[[status("hi!!")]],
		"the host has the user's text, which it would keep over the set"
	);
}

#[test]
fn a_submit_of_the_text_the_app_set_is_heard() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	set_text(&mut app, &chat, "hello");
	heard(&mut app, &chat);

	app.submit_text(INPUT, 2, "hello");
	assert_eq!(heard(&mut app, &chat), ["submitted hello"]);
}

#[test]
fn a_replaced_text_erases_what_the_user_typed_before_the_host_had_it() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	on_submit(&mut app, &chat, OnSubmit::Replace);
	app.edit_text(INPUT, 2, "hi");
	app.take_batches();
	app.hold_acknowledgements();

	app.submit_text(INPUT, 2, "hi");
	assert_eq!(batches(&mut app), [[set(INPUT, 2, true, ""), status("")]]);
	app.edit_text(INPUT, 3, "hi!");
	assert_eq!(text(&mut app, &chat), "");
	app.send(applied(3));
	app.edit_text(INPUT, 3, "!");
	assert_eq!(
		text(&mut app, &chat),
		"!",
		"the host counts from the replace's base again"
	);
	app.send(applied(4));
	app.take_batches();

	set_text(&mut app, &chat, "x");
	assert_eq!(
		batches(&mut app),
		[[set(INPUT, 3, false, "x"), status("x")]],
		"a set after the host has the replace keeps what the user types meanwhile"
	);
}

#[test]
fn an_edit_after_a_replace_the_host_has_yet_to_be_sent_is_dropped() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	app.hold_acknowledgements();
	set_text(&mut app, &chat, "x");
	app.take_batches();

	replace_text(&mut app, &chat, "y");
	assert!(
		batches(&mut app).is_empty(),
		"the host has yet to apply the last batch"
	);
	app.edit_text(INPUT, 3, "hi!");
	assert_eq!(text(&mut app, &chat), "y");
	app.send(applied(3));
	assert_eq!(batches(&mut app), [[set(INPUT, 2, true, "y"), status("y")]]);
}

#[test]
fn a_render_for_another_reason_leaves_the_host_s_text_alone() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 1, "h");
	app.take_batches();

	app.update(|cx| {
		chat.update(cx, |chat, cx| {
			chat.input = |chat| text_input(&chat.state).hint("Message");
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[format!(
		"SetProps {{ node: {INPUT:?}, props: [Set(Hint(\"Message\"))] }}"
	)]]);
}

#[test]
fn an_input_given_another_state_has_its_text_whatever_the_user_typed() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	app.take_batches();

	app.update(|cx| {
		let state = cx.new(TextInputState::new);
		state.update(cx, |state, cx| state.set_text("other", cx));
		chat.update(cx, |chat, cx| {
			chat.state = state;
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		set_selecting(INPUT, 0, true, "other", 5..5),
		status("other")
	]]);
}

#[test]
fn an_input_tracks_its_state_s_focus_handle_unless_given_another() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.take_batches();

	act(&mut app, &chat, |chat, window, cx| {
		let state = chat.state.read(cx).focus_handle().clone();
		state.focus(window, cx);
	});
	assert_eq!(batches(&mut app), [[format!(
		"Focus {{ node: {INPUT:?} }}"
	)]]);

	app.update(|cx| {
		chat.update(cx, |chat, cx| {
			chat.input = |chat| text_input(&chat.state).track_focus(&chat.other);
			cx.notify();
		});
	});
	app.take_batches();
	act(&mut app, &chat, |chat, window, cx| {
		chat.other.focus(window, cx);
	});
	assert_eq!(batches(&mut app), [[format!(
		"Focus {{ node: {INPUT:?} }}"
	)]]);
}

#[test]
fn a_new_host_is_given_the_text_and_the_selection_and_has_the_input_focused() {
	let mut app = TestApp::new();
	let chat = open(&mut app, input);
	app.edit_text(INPUT, 2, "hi");
	app.select_text(INPUT, 2, 0..1);
	app.focus_changed(Some(INPUT));
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	let sent = batches(&mut app);
	let [snapshot] = sent.as_slice() else {
		panic!("expected one batch, got {sent:?}");
	};
	assert!(
		snapshot.contains(&set_selecting(INPUT, 2, true, "hi", 0..1)),
		"{snapshot:?}"
	);
	assert_eq!(
		snapshot.last(),
		Some(&format!("Focus {{ node: {INPUT:?} }}"))
	);

	app.edit_text(INPUT, 3, "hi!");
	assert_eq!(text(&mut app, &chat), "hi!");
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// Two text inputs, nodes 2 and 3, and a pad that is node 1. Each edit the app hears of is logged
/// with the input's text. A mouse down on the pad waits at the gate, so the test decides what is
/// on the app's queue when the app comes back to it.
struct GatedInputs {
	log: Sender<String>,
	gate: Receiver<()>,
	inputs: [Entity<TextInputState>; 2],
	_subscriptions: Vec<Subscription>,
}

impl Render for GatedInputs {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let pad = div().on_mouse_down(
			MouseButton::Left,
			cx.listener(|inputs, _, _, _| {
				inputs
					.log
					.send("down".to_owned())
					.expect("the test outlives the app");
				inputs.gate.recv().expect("the test opens the gate");
			}),
		);
		let [first, second] = &self.inputs;
		div()
			.child(pad)
			.child(text_input(first))
			.child(text_input(second))
	}
}

#[test]
fn an_app_that_is_behind_is_told_of_the_last_of_the_edits_of_an_input_that_it_missed() {
	const ATTACHMENT: AttachmentId = AttachmentId(1);
	const WAIT: Duration = Duration::from_secs(60);

	let (batch_sender, batches) = mpsc::channel();
	let (log_sender, log) = mpsc::channel();
	let (gate_sender, gate) = mpsc::channel();
	let (event_sender, queue) = android::event_queue();
	let app_thread = thread::spawn(move || {
		android::connect(ChannelHost(batch_sender), queue);
		Application::new().run(|cx| {
			cx.open_window(WindowOptions::default(), |_, cx| {
				cx.new(|cx: &mut Context<GatedInputs>| {
					let inputs = [cx.new(TextInputState::new), cx.new(TextInputState::new)];
					let subscriptions =
						["first", "second"]
							.iter()
							.zip(&inputs)
							.map(|(name, input)| {
								cx.subscribe(
									input,
									move |inputs: &mut GatedInputs,
									      input,
									      _: &TextInputEvent,
									      cx| {
										let text = input.read(cx).text();
										inputs
											.log
											.send(format!("{name} {text}"))
											.expect("the test outlives the app");
									},
								)
							});
					GatedInputs {
						log: log_sender,
						gate,
						_subscriptions: subscriptions.collect(),
						inputs,
					}
				})
			})
			.expect("the app has no window yet");
		});
	});
	let send = |event| {
		event_sender
			.send(event)
			.expect("the app runs until the events end");
	};
	let edit = |node, revision, text: &str| {
		send(HostEvent::TextChanged {
			attachment: ATTACHMENT,
			seq: BatchSeq(1),
			node: NodeId(node),
			revision,
			text: text.to_owned(),
			selection: 0..0,
		});
	};
	let logged = || log.recv_timeout(WAIT).expect("the app handles every event");

	send(HostEvent::Attached {
		attachment: ATTACHMENT,
		window: None,
		environment: Box::default(),
	});
	batches
		.recv_timeout(WAIT)
		.expect("the app shows its window to the host");
	send(HostEvent::Applied {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
	});

	send(HostEvent::Pointer {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
		node: Some(NodeId(1)),
		phase: PointerPhase::Down,
		x: 0.,
		y: 0.,
	});
	assert_eq!(logged(), "down");
	edit(2, 1, "a");
	edit(2, 2, "ab");
	edit(3, 1, "x");
	edit(2, 3, "abc");
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "first ab");
	assert_eq!(
		logged(),
		"second x",
		"an edit of one input does not stand for an edit of another"
	);
	assert_eq!(logged(), "first abc");

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}
