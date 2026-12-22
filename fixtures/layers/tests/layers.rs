//! What the example sends for its layers.

use gpui::android::TestApp;
use gpui_android_wire::Batch;

#[test]
fn only_the_elements_that_ask_for_it_are_layers_blend_or_are_filtered_masked_or_drawn_around() {
	let mut app = TestApp::new();
	app.update(fixture_layers::open)
		.expect("the app has no window yet");
	let batches = app.take_batches();
	let [opened] = batches.as_slice() else {
		panic!("expected one batch, got {}", batches.len());
	};
	let batch = Batch::parse(opened).expect("the engine writes well-formed batches");
	let ops: Vec<String> = batch.ops().map(|op| format!("{op:?}")).collect();
	let count = |prop: &str| ops.iter().filter(|op| op.contains(prop)).count();
	assert_eq!(count("Set(Layer(true))"), 5, "{ops:#?}");
	assert_eq!(count("Set(BlendMode(DestinationOut))"), 3, "{ops:#?}");
	assert_eq!(count("Set(BlendMode(DestinationIn))"), 1, "{ops:#?}");
	assert_eq!(count("Set(ColorMatrix("), 1, "{ops:#?}");
	assert_eq!(count("Set(MaskBrush("), 3, "{ops:#?}");
	assert_eq!(count("Set(ContentDrawing("), 4, "{ops:#?}");
}
