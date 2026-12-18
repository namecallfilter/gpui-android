use gpui::android::TestApp;
use gpui_android_wire::Batch;

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

#[test]
fn the_page_the_list_and_the_notes_move_the_values_of_the_header_the_bars_and_the_footer() {
	let mut app = TestApp::new();
	app.update(fixture_bars::open)
		.expect("the app has no window yet");
	let shown = ops(&mut app);
	for op in [
		"CreateValue { value: ValueId(0), number: 0.0, source: ScrollOffset { axis: Vertical } }",
		"CreateValue { value: ValueId(1), number: 0.0, source: ScrollMovement { axis: Vertical, \
		 min: 0.0, max: 40.0 } }",
		"CreateValue { value: ValueId(2), number: 0.0, source: ScrollMovement { axis: Vertical, \
		 min: 0.0, max: 40.0 } }",
		"CreateValue { value: ValueId(3), number: 0.0, source: ScrollOffset { axis: Vertical } }",
		"ObserveValue { value: ValueId(0), observed: true }",
		"ObserveValue { value: ValueId(2), observed: true }",
	] {
		assert!(shown.iter().any(|shown| shown == op), "{op} in {shown:#?}");
	}
	let linked = |values: &str| {
		shown
			.iter()
			.filter(|op| op.contains(&format!("Set(ScrollValues([{values}]))")))
			.count()
	};
	assert_eq!(
		linked("ValueId(0), ValueId(1)"),
		1,
		"the page moves two values"
	);
	assert_eq!(linked("ValueId(2)"), 1, "the list moves one");
	assert_eq!(linked("ValueId(3)"), 1, "and so do the notes");
}
