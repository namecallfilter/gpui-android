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
fn each_gesture_on_a_card_is_named_after_those_before_it() {
	let mut app = TestApp::new();
	app.update(fixture_gestures::open)
		.expect("the app has no window yet");
	let opened = app.take_batches();
	let photo = node(&opened[0], |prop| *prop == Prop::DoubleTappable(true))
		.expect("a card takes double taps");

	app.click(photo);
	assert!(shows(&mut app, "Photo opened"));
	app.double_tap(photo, 20., 30.);
	assert!(shows(&mut app, "Photo opened, Photo liked at 20 30"));
	app.long_press(photo, 20., 30.);
	assert!(shows(
		&mut app,
		"Photo opened, Photo liked at 20 30, Photo held by Touch at 20 30"
	));
}
