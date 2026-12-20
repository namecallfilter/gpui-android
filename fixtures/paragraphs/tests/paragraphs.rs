use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn node(bytes: &[u8], matches: impl Fn(&Prop<'_>) -> bool) -> Option<NodeId> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	batch.ops().find_map(|op| match op {
		Op::SetProps { node, mut props } => props
			.any(|change| matches!(change, PropChange::Set(prop) if matches(&prop)))
			.then_some(node),
		_ => None,
	})
}

fn shows(app: &mut TestApp, text: &str) -> bool {
	app.take_batches()
		.iter()
		.any(|bytes| node(bytes, |prop| *prop == Prop::Text(text)).is_some())
}

#[test]
fn each_part_clicked_is_named_after_those_before_it() {
	let mut app = TestApp::new();
	app.update(fixture_paragraphs::open)
		.expect("the app has no window yet");
	let opened = app.take_batches();
	let text =
		|text| node(&opened[0], |prop| *prop == Prop::Text(text)).expect("the page shows it");
	let mention = text("@ann wrote this");
	let terms = text("Read the terms\nof service that apply here");

	app.click_text(mention, 0);
	assert!(shows(&mut app, "Mention"));
	app.click_text(terms, 0);
	assert!(shows(&mut app, "Mention, Terms"));
}

#[test]
fn a_long_press_on_the_mention_is_named_and_a_tap_on_the_posts_after_the_badge_is_too() {
	let mut app = TestApp::new();
	app.update(fixture_paragraphs::open)
		.expect("the app has no window yet");
	let opened = app.take_batches();
	let shared = node(&opened[0], |prop| {
		*prop == Prop::Text("@bo shared :new: posts")
	})
	.expect("the page shows it");

	app.long_press_text(shared, 0);
	assert!(shows(&mut app, "Bo held"));
	app.click_text(shared, 2);
	assert!(shows(&mut app, "Bo held, Posts"));
}

#[test]
fn the_selection_action_of_the_quote_names_what_it_was_chosen_for() {
	let mut app = TestApp::new();
	app.update(fixture_paragraphs::open)
		.expect("the app has no window yet");
	let opened = app.take_batches();
	let quote = node(&opened[0], |prop| *prop == Prop::SelectionActions("Shout"))
		.expect("the quote has the action");

	app.choose_selection_action(quote, 0, 12..19);
	assert!(shows(&mut app, "TO COPY"));
}

fn parent(bytes: &[u8], child: NodeId) -> Option<NodeId> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	batch.ops().find_map(|op| match op {
		Op::SetChildren { node, mut children } => children.any(|id| id == child).then_some(node),
		_ => None,
	})
}

#[test]
fn a_button_in_a_paragraph_is_clicked_as_one_outside_it_is() {
	let mut app = TestApp::new();
	app.update(fixture_paragraphs::open)
		.expect("the app has no window yet");
	let opened = app.take_batches();
	let label = node(&opened[0], |prop| *prop == Prop::Text("Like")).expect("the page shows it");
	app.click(parent(&opened[0], label).expect("the label is in the button"));
	assert!(shows(&mut app, "Liked"));
}
