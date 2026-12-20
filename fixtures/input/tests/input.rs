use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0 and what scrolls above the buttons is node 1, with the lines of text in it as
// nodes 2 to 9, the last two in a row that is node 7, the box that outlines the message as node 10
// and the inputs after it, the notes and the date in a row that is node 13. Each button follows,
// with its label after it.
const MESSAGE: NodeId = NodeId(11);
const PASSWORD: NodeId = NodeId(12);
const NOTES: NodeId = NodeId(14);
const DATE: NodeId = NodeId(15);
const INSERT_SMILEY: NodeId = NodeId(18);
const HIDE_KEYBOARD: NodeId = NodeId(20);
const START_OVER: NodeId = NodeId(22);

fn changes(app: &mut TestApp) -> (Vec<String>, Vec<(NodeId, String, bool)>) {
	let mut texts = Vec::new();
	let mut given = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			match op {
				Op::SetProps { props, .. } => {
					for change in props {
						if let PropChange::Set(Prop::Text(text)) = change {
							texts.push(text.to_owned());
						}
					}
				}
				Op::SetText {
					node, forced, text, ..
				} => given.push((node, text.to_owned(), forced)),
				_ => {}
			}
		}
	}
	(texts, given)
}

#[test]
fn the_screen_says_what_is_typed_and_sending_or_clearing_empties_an_input() {
	let mut app = TestApp::new();
	app.update(fixture_input::open)
		.expect("the app has no window yet");
	let (texts, given) = changes(&mut app);
	assert_eq!(texts[..7], [
		"Message: ",
		"Sent: ",
		"Password: 0 characters",
		"Notes: 0 lines",
		"Received: ",
		"Message edits: 0",
		"Date: 01012000"
	]);
	assert_eq!(given, [
		(MESSAGE, String::new(), true),
		(PASSWORD, String::new(), true),
		(NOTES, String::new(), true),
		(DATE, "01012000".to_owned(), true)
	]);

	app.edit_text(MESSAGE, 1, "hi");
	app.edit_text(PASSWORD, 1, "secret");
	app.edit_text(NOTES, 1, "a\nb");
	assert_eq!(changes(&mut app).0, [
		"Message: hi",
		"Message edits: 1",
		"Password: 6 characters",
		"Notes: 2 lines"
	]);

	app.submit_text(MESSAGE, 1, "hi");
	assert_eq!(
		changes(&mut app),
		(vec!["Message: ".to_owned(), "Sent: hi".to_owned()], vec![(
			MESSAGE,
			String::new(),
			false
		)])
	);

	app.edit_text(NOTES, 2, "a\nbc");
	app.click(START_OVER);
	assert_eq!(
		changes(&mut app),
		(
			vec![
				"Sent: ".to_owned(),
				"Password: 0 characters".to_owned(),
				"Notes: 0 lines".to_owned(),
				"Message edits: 0".to_owned()
			],
			vec![
				(MESSAGE, String::new(), true),
				(PASSWORD, String::new(), true),
				(NOTES, String::new(), true),
				(DATE, "01012000".to_owned(), true)
			]
		)
	);
}

#[test]
fn inserting_puts_a_smiley_in_the_place_of_the_selection_and_the_cursor_after_it() {
	let mut app = TestApp::new();
	app.update(fixture_input::open)
		.expect("the app has no window yet");
	app.edit_text(MESSAGE, 1, "hello");
	app.select_text(MESSAGE, 1, 1..3);
	changes(&mut app);

	app.click(INSERT_SMILEY);
	assert_eq!(
		changes(&mut app),
		(vec!["Message: h:)lo".to_owned()], vec![(
			MESSAGE,
			"h:)lo".to_owned(),
			false
		)])
	);
	app.click(INSERT_SMILEY);
	assert_eq!(
		changes(&mut app).1,
		[(MESSAGE, "h:):)lo".to_owned(), false)],
		"the cursor is after the smiley the app put in"
	);
}

#[test]
fn an_image_given_the_message_is_listed_and_the_button_hides_the_keyboard() {
	let mut app = TestApp::new();
	app.update(fixture_input::open)
		.expect("the app has no window yet");
	changes(&mut app);

	app.receive_content(MESSAGE, "content://fixture/1.png", "image/png");
	app.receive_content(MESSAGE, "content://fixture/2.gif", "image/gif");
	assert_eq!(changes(&mut app).0, [
		"Received: image/png",
		"Received: image/png, image/gif"
	]);

	app.click(HIDE_KEYBOARD);
	let hides = app
		.take_batches()
		.iter()
		.flat_map(|bytes| {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			batch.ops().collect::<Vec<_>>()
		})
		.filter(|op| matches!(op, Op::HideKeyboard { .. }))
		.count();
	assert_eq!(hides, 1);
}

fn props(app: &mut TestApp, node: NodeId) -> Vec<String> {
	let mut set = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { node: of, props } = op
				&& of == node
			{
				set.extend(props.map(|change| format!("{change:?}")));
			}
		}
	}
	set
}

#[test]
fn a_mention_in_the_message_is_bold_and_the_date_is_formatted_to_its_mask() {
	let mut app = TestApp::new();
	app.update(fixture_input::open)
		.expect("the app has no window yet");
	let date = props(&mut app, DATE);
	assert!(
		date.contains(&"Set(InputMask(\"##/##/####\"))".to_owned()),
		"{date:?}"
	);

	app.edit_text(MESSAGE, 1, "hi @ada");
	let message = props(&mut app, MESSAGE);
	assert!(
		message.len() == 1
			&& message[0]
				.starts_with("Set(TextRuns([TextRun { start: 3, end: 7, text_color: Some(")
			&& message[0].contains("font_weight: Some(700.0)"),
		"{message:?}"
	);
}
