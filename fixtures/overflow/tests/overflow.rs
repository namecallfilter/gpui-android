use gpui::android::TestApp;
use gpui_android_wire::Batch;

#[test]
fn the_parents_that_cut_their_children_off_send_their_overflow() {
	let mut app = TestApp::new();
	app.update(fixture_overflow::open)
		.expect("the app has no window yet");
	let batches = app.take_batches();
	let [opened] = batches.as_slice() else {
		panic!("expected one batch");
	};
	let batch = Batch::parse(opened).expect("the engine writes well-formed batches");
	let ops: Vec<String> = batch.ops().map(|op| format!("{op:?}")).collect();
	let count = |prop: &str| ops.iter().filter(|op| op.contains(prop)).count();
	assert_eq!(
		count("Set(OverflowX(Hidden)), Set(OverflowY(Hidden))"),
		5,
		"Up cut's, Out cut's, Both's, Clear's and Overlay's parents: {ops:#?}"
	);
	assert_eq!(
		count("Set(OverflowX(Hidden))"),
		7,
		"and Moved cut's and Across's: {ops:#?}"
	);
	assert_eq!(
		count("Set(OverflowY(Hidden))"),
		7,
		"and Down's and the element that scrolls: {ops:#?}"
	);
	assert_eq!(
		count("Set(BorderOverlay(true))"),
		1,
		"Overlay's parent's border is an overlay: {ops:#?}"
	);
}
