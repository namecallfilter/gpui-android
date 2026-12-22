//! An element that avoids the keyboard tells the host so, which pads it. A text input tells the
//! host how the keyboard helps with it and what it takes, and the app hides the keyboard.

mod batches;
mod support;

use batches::batches;
use gpui::android::{
	AutofillHint, Capitalization, InputFilter, KeyboardAvoidingElement, KeyboardOptions, NodeId,
	ReceivedContent, SelectionLayout, TestApp, TextInput, TextInputState, WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	Bounds, Entity, HighlightStyle, UnderlineStyle, Window, WindowOptions, div, point, px, size,
};
use serde_json::json;

const INPUT: NodeId = NodeId(1);

/// A text input that `input` builds, which keeps the content it is given and where its cursor was.
struct Form {
	state: Entity<TextInputState>,
	input: fn(TextInput, &mut Context<Form>) -> TextInput,
	received: Vec<ReceivedContent>,
	laid_out: Vec<SelectionLayout>,
}

impl Render for Form {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		div().child((self.input)(text_input(&self.state), cx))
	}
}

fn open(app: &mut TestApp, input: fn(TextInput, &mut Context<Form>) -> TextInput) -> Entity<Form> {
	app.update(|cx| {
		let state = cx.new(TextInputState::new);
		let form = cx.new(|_| Form {
			state,
			input,
			received: Vec::new(),
			laid_out: Vec::new(),
		});
		let root = form.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		form
	})
}

fn show(
	app: &mut TestApp, form: &Entity<Form>, input: fn(TextInput, &mut Context<Form>) -> TextInput,
) {
	app.update(|cx| {
		form.update(cx, |form, cx| {
			form.input = input;
			cx.notify();
		});
	});
}

/// The props that the last batches set or reset on the input.
fn input_props(app: &mut TestApp) -> Vec<String> {
	let prefix = format!("SetProps {{ node: {INPUT:?}, props: [");
	batches(app)
		.concat()
		.iter()
		.filter_map(|op| {
			op.strip_prefix(&prefix)?
				.strip_suffix("] }")
				.map(str::to_owned)
		})
		.collect()
}

#[test]
fn an_input_has_the_lines_of_its_highlights_but_none_that_it_inherits() {
	let mut app = TestApp::new();
	let form = open(&mut app, |input, _| input);
	app.update(|cx| {
		let state = form.read(cx).state.clone();
		state.update(cx, |state, cx| state.set_text("misspeled word", cx));
	});
	batches(&mut app);

	show(&mut app, &form, |input, _| {
		let misspelled = HighlightStyle {
			underline: Some(UnderlineStyle {
				thickness: px(2.),
				..UnderlineStyle::default()
			}),
			..HighlightStyle::default()
		};
		input.line_through().highlights([(0..9, misspelled)])
	});
	let props = input_props(&mut app).concat();
	assert!(props.contains("underline: Some("), "{props}");
	assert!(!props.contains("strikethrough: Some("), "{props}");
}

#[test]
fn an_element_that_avoids_the_keyboard_tells_the_host_so() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div().child(div().avoid_keyboard()).into_any_element()
	});
	assert!(
		batches(&mut app).concat().contains(
			&"SetProps { node: NodeId(1), props: [Set(AvoidKeyboard(true))] }".to_owned()
		),
		"the host pads the element itself"
	);

	support::show(&mut app, &screen, || div().child(div()).into_any_element());
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(AvoidKeyboard)] }"
	]);
}

#[test]
fn an_input_tells_the_host_its_keyboard_options_filters_and_customizers() {
	let mut app = TestApp::new();
	let form = open(&mut app, |input, _| {
		input
			.keyboard_options(
				KeyboardOptions::default()
					.decimal(true)
					.capitalization(Capitalization::Words)
					.suggestions(false)
					.android_input_type_flags(0x8000)
					.android_ime_flags(0x0200_0000),
			)
			.filter(InputFilter::MaxLength(5))
			.filter(InputFilter::AllowedCharacters("0123456789".into()))
			.autofill_hints([
				AutofillHint::PostalCode,
				AutofillHint::Custom("postalAddressCountry".into()),
			])
			.customize("tint", &json!({ "color": "#ff0000" }))
	});
	let props = input_props(&mut app);
	for prop in [
		"Set(AutofillHints(\"postalCode postalAddressCountry\"))",
		"Set(KeyboardFlags(73))",
		"Set(AndroidInputTypeFlags(32768))",
		"Set(AndroidImeFlags(33554432))",
		"Set(MaxLength(Some(5)))",
		"Set(AllowedCharacters(\"0123456789\"))",
		"Set(TextInputCustomizers(\"{\\\"tint\\\":{\\\"color\\\":\\\"#ff0000\\\"}}\"))",
	] {
		assert!(
			props.iter().any(|props| props.contains(prop)),
			"{prop} is not in {props:?}"
		);
	}

	show(&mut app, &form, |input, _| input);
	assert_eq!(input_props(&mut app), [
		"Reset(AutofillHints), Reset(KeyboardFlags), Reset(AndroidInputTypeFlags), \
		 Reset(AndroidImeFlags), Reset(MaxLength), Reset(AllowedCharacters), \
		 Reset(TextInputCustomizers)"
	]);
}

#[test]
fn an_input_that_listens_for_it_is_told_where_its_cursor_and_selection_are() {
	let mut app = TestApp::new();
	let form = open(&mut app, |input, cx| {
		input.on_selection_layout(cx.listener(|form, layout: &SelectionLayout, _, _| {
			form.laid_out.push(layout.clone());
		}))
	});
	assert!(
		input_props(&mut app)
			.iter()
			.any(|props| props.contains("Set(ReportsSelectionLayout(true))")),
		"the host reports only for an input that asks for it"
	);

	let cursor = Bounds::new(point(px(48.), px(24.)), size(px(0.), px(19.)));
	let selection = [
		Bounds::new(point(px(20.), px(0.)), size(px(60.), px(19.))),
		Bounds::new(point(px(0.), px(24.)), size(px(48.), px(19.))),
	];
	app.selection_laid_out(INPUT, Some(cursor), selection);
	app.selection_laid_out(INPUT, None, []);
	let laid_out = app.update(|cx| form.read(cx).laid_out.clone());
	let [in_sight, scrolled_out] = laid_out.as_slice() else {
		panic!("the input was told twice, and not {laid_out:?}");
	};
	assert_eq!(in_sight.cursor, Some(cursor));
	assert_eq!(in_sight.selection, selection);
	assert_eq!(scrolled_out, &SelectionLayout::default());

	show(&mut app, &form, |input, _| input);
	assert_eq!(input_props(&mut app), ["Reset(ReportsSelectionLayout)"]);
}

#[test]
fn content_of_the_types_that_an_input_takes_reaches_its_listener() {
	let mut app = TestApp::new();
	let form = open(&mut app, |input, cx| {
		input.on_receive_content(
			["image/png", "image/gif"],
			cx.listener(|form, content: &ReceivedContent, _, _| {
				form.received.push(content.clone());
			}),
		)
	});
	assert!(
		input_props(&mut app)
			.iter()
			.any(|props| props.contains("Set(ReceivedContentTypes(\"image/png image/gif\"))")),
		"the host takes only these types for the app"
	);

	app.receive_content(INPUT, "content://media/1", "image/gif");
	let received = app.update(|cx| form.read(cx).received.clone());
	assert_eq!(received.len(), 1);
	assert_eq!(received[0].uri, "content://media/1");
	assert_eq!(received[0].mime_type, "image/gif");

	show(&mut app, &form, |input, _| input);
	assert_eq!(input_props(&mut app), ["Reset(ReceivedContentTypes)"]);
	app.receive_content(INPUT, "content://media/2", "image/gif");
	let received = app.update(|cx| form.read(cx).received.len());
	assert_eq!(received, 1, "an input that takes no content drops it");
}

#[test]
fn hiding_the_keyboard_tells_the_host_once_at_the_end_of_the_turn() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.id("done")
			.on_click(|_, window, _| {
				window.hide_keyboard();
				window.hide_keyboard();
			})
			.into_any_element()
	});
	app.take_batches();

	app.click(NodeId(0));
	assert_eq!(batches(&mut app), [["HideKeyboard { node: NodeId(0) }"]]);
}
