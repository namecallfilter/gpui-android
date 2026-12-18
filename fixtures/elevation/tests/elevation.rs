use gpui::android::TestApp;
use gpui_android_wire::Batch;

#[test]
fn five_boxes_are_raised_and_one_rises_while_it_is_pressed() {
	let mut app = TestApp::new();
	app.update(fixture_elevation::open)
		.expect("the app has no window yet");
	let batches = app.take_batches();
	let [opened] = batches.as_slice() else {
		panic!("expected one batch");
	};
	let batch = Batch::parse(opened).expect("the engine writes well-formed batches");
	let ops: Vec<String> = batch.ops().map(|op| format!("{op:?}")).collect();
	let raised = ops
		.iter()
		.filter(|op| op.contains("Set(Elevation(8.0))"))
		.count();
	assert_eq!(
		raised, 5,
		"Raised, Corner, Covered, Bare and Moved are raised: {ops:#?}"
	);
	let pressed = ops
		.iter()
		.find(|op| op.contains("Set(Pressed([Elevation(8.0)]))"))
		.expect("Pressed rises while it is pressed");
	assert!(
		pressed.contains("Set(Elevation(2.0))"),
		"it rests 2 dp up: {pressed}"
	);
	assert!(
		pressed.contains("Transition { prop: Elevation"),
		"a transition moves it: {pressed}"
	);
}
