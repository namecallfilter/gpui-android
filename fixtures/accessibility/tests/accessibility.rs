use gpui::android::{NodeId, RangeAction, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0, and the heading is node 1. Each control is in a node of its own, and its
// label follows it.
const PRIVACY: NodeId = NodeId(6);
const REMEMBER: NodeId = NodeId(8);
const VOLUME: NodeId = NodeId(18);
const TEXT_SIZE: NodeId = NodeId(21);
const IMPERIAL: NodeId = NodeId(31);
const ADVANCED: NodeId = NodeId(38);

fn changes(app: &mut TestApp) -> Vec<String> {
	let mut changes = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { props, .. } = op else {
				continue;
			};
			for change in props {
				match change {
					PropChange::Set(Prop::Text(text)) => changes.push(text.to_owned()),
					PropChange::Set(Prop::ValueRange(Some(range))) => {
						changes.push(format!("range at {}", range.value));
					}
					PropChange::Set(
						state @ (Prop::Checked(_)
						| Prop::Selected(_)
						| Prop::Expanded(_)
						| Prop::StateDescription(_)),
					) => changes.push(format!("{state:?}")),
					PropChange::Reset(id) => changes.push(format!("{id:?} reset")),
					PropChange::Set(_) | PropChange::Bind(_) => {}
				}
			}
		}
	}
	changes
}

fn open() -> TestApp {
	let mut app = TestApp::new();
	app.update(fixture_accessibility::open)
		.expect("the app has no window yet");
	app.take_batches();
	app
}

#[test]
fn a_service_sets_the_volume_and_steps_it_up_to_the_end() {
	let mut app = open();
	app.range_action(VOLUME, RangeAction::Set(72.4));
	assert_eq!(changes(&mut app), [
		"range at 72",
		"Volume: 72",
		"Status: Volume 72"
	]);

	app.range_action(VOLUME, RangeAction::Increment);
	app.range_action(VOLUME, RangeAction::Decrement);
	app.range_action(VOLUME, RangeAction::Decrement);
	assert_eq!(changes(&mut app), [
		"range at 77",
		"Volume: 77",
		"Status: Volume 77",
		"range at 72",
		"Volume: 72",
		"Status: Volume 72",
		"range at 67",
		"Volume: 67",
		"Status: Volume 67"
	]);

	app.range_action(VOLUME, RangeAction::Set(98.));
	app.range_action(VOLUME, RangeAction::Increment);
	app.range_action(VOLUME, RangeAction::Increment);
	assert_eq!(changes(&mut app), [
		"range at 98",
		"Volume: 98",
		"Status: Volume 98",
		"StateDescription(\"Full\")",
		"range at 100",
		"Volume: 100",
		"Status: Volume 100"
	]);
}

#[test]
fn a_service_steps_the_text_size_by_one_up_to_its_end() {
	let mut app = open();
	app.range_action(TEXT_SIZE, RangeAction::Set(23.));
	app.range_action(TEXT_SIZE, RangeAction::Increment);
	app.range_action(TEXT_SIZE, RangeAction::Increment);
	assert_eq!(changes(&mut app), [
		"range at 23",
		"Text size: 23",
		"Status: Text size 23",
		"range at 24",
		"Text size: 24",
		"Status: Text size 24"
	]);
}

#[test]
fn clicks_choose_the_tab_check_the_checkbox_choose_the_units_and_expand_the_section() {
	let mut app = open();
	app.click(PRIVACY);
	assert_eq!(changes(&mut app), [
		"Selected(Some(false))",
		"Selected(Some(true))",
		"Status: Tab Privacy"
	]);

	app.click(REMEMBER);
	assert_eq!(changes(&mut app), [
		"Checked(Some(True))",
		"Status: Remember me on"
	]);

	app.click(IMPERIAL);
	assert_eq!(changes(&mut app), [
		"Selected(Some(false))",
		"Selected(Some(true))",
		"Status: Units Imperial"
	]);

	app.click(ADVANCED);
	assert_eq!(changes(&mut app), [
		"Expanded(Some(true))",
		"Developer options",
		"Tip: a service steps the volume by 5",
		"Status: Advanced shown"
	]);
}

#[test]
fn a_service_dismisses_the_tip_in_the_section_which_comes_back_when_the_section_is_shown_again() {
	let mut app = open();
	app.click(ADVANCED);
	let tip = dismissable(&app.take_batches());
	app.dismiss_action(tip);
	assert_eq!(changes(&mut app), ["Status: Tip dismissed"]);

	app.click(ADVANCED);
	app.click(ADVANCED);
	assert!(
		changes(&mut app).contains(&"Tip: a service steps the volume by 5".to_owned()),
		"the tip is shown again"
	);
}

#[test]
fn a_service_archives_the_message_and_saving_is_announced() {
	let mut app = open();
	let message = app.find_tag("message").expect("the message is tagged");
	app.custom_action(message, "Archive");
	assert_eq!(changes(&mut app), ["Status: Message Archive"]);

	let save = app.find_tag("save").expect("the save button is tagged");
	app.click(save);
	let mut announced = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::Announce { text, .. } = op {
				announced.push(text.to_owned());
			}
		}
	}
	assert_eq!(announced, ["Settings saved"]);
}

fn dismissable(batches: &[Vec<u8>]) -> NodeId {
	let mut found = Vec::new();
	for bytes in batches {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { node, props } = op
				&& props
					.into_iter()
					.any(|change| change == PropChange::Set(Prop::Dismissable(true)))
			{
				found.push(node);
			}
		}
	}
	assert_eq!(found.len(), 1, "one node is dismissable: {found:?}");
	found[0]
}
