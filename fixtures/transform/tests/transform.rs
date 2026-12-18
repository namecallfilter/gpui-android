use gpui::android::TestApp;
use gpui_android_wire::Batch;

#[test]
fn the_boxes_are_drawn_moved_turned_and_grown() {
	let mut app = TestApp::new();
	app.update(fixture_transform::open)
		.expect("the app has no window yet");
	let mut shown = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		shown.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	for transform in [
		"Set(TranslateX(Fraction(1.0)))",
		"Set(Rotation(45.0))",
		"Set(ScaleX(1.5)), Set(ScaleY(1.5))",
		"Set(TranslateY(Dp(20.0)))",
	] {
		assert!(
			shown.iter().any(|op| op.contains(transform)),
			"a box is drawn with {transform}: {shown:#?}"
		);
	}
}
