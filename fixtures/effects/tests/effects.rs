use gpui::android::TestApp;
use gpui_android_wire::Batch;

#[test]
fn the_boxes_send_their_gradients_shapes_blurs_and_what_the_host_registered() {
	let mut app = TestApp::new();
	app.update(fixture_effects::open)
		.expect("the app has no window yet");
	let batches = app.take_batches();
	let [opened] = batches.as_slice() else {
		panic!("expected one batch, got {}", batches.len());
	};
	let batch = Batch::parse(opened).expect("the engine writes well-formed batches");
	let ops: Vec<String> = batch.ops().map(|op| format!("{op:?}")).collect();
	let count = |prop: &str| ops.iter().filter(|op| op.contains(prop)).count();
	assert_eq!(count("Set(BackgroundBrush(Some(Linear"), 5, "{ops:#?}");
	assert_eq!(count("Set(BackgroundBrush(Some(Radial"), 1, "{ops:#?}");
	assert_eq!(count("Set(BackgroundBrush(Some(Sweep"), 1, "{ops:#?}");
	assert_eq!(count("Set(BackgroundBrush(Some(Image"), 1, "{ops:#?}");
	assert_eq!(count("Set(BorderBrush(Some(Linear"), 1, "{ops:#?}");
	assert_eq!(count("Set(BorderBrush(Some(Image"), 1, "{ops:#?}");
	assert_eq!(count("Set(ClipShape"), 3, "{ops:#?}");
	assert_eq!(count("Set(Blur(6.0))"), 3, "{ops:#?}");
	assert_eq!(count("Set(BlurTileMode(Clamp))"), 1, "{ops:#?}");
	assert_eq!(
		count(r#"Set(ViewDecorators("{\"fixture.effects.oval\":{\"inset\":30}}"))"#),
		1,
		"{ops:#?}"
	);
	assert_eq!(count(r#"\"name\":\"fixture.effects.tint\""#), 1, "{ops:#?}");
	assert_eq!(
		count(r#"\"name\":\"fixture.effects.shift\""#),
		1,
		"{ops:#?}"
	);
	assert_eq!(count(r#"name: "fixture.effects.disc""#), 1, "{ops:#?}");
}
