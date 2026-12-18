use std::time::Duration;

use gpui::android::{NodeId, TestApp};
use gpui_android_wire::Batch;

// The root is node 0 and the row node 1, with the spinner and its label. The line that counts
// renders follows, and then the "Fade", "Block", "Stop" and "Spin" buttons, each with its label.
const SPINNER: NodeId = NodeId(2);
const FADE: NodeId = NodeId(5);
const STOP: NodeId = NodeId(9);

const START: Duration = Duration::from_secs(100);

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

fn open() -> TestApp {
	let mut app = TestApp::new();
	app.update(fixture_animation::open)
		.expect("the app has no window yet");
	app.take_batches();
	app
}

#[test]
fn the_spinner_turns_with_the_frames_that_the_host_draws() {
	let mut app = open();
	app.frame(START);
	ops(&mut app);

	app.frame(START + Duration::from_millis(500));
	let turned = format!("SetProps {{ node: {SPINNER:?}, props: [Set(Rotation(90.0))] }}");
	let ops = ops(&mut app);
	assert!(
		ops.contains(&turned),
		"a quarter of the way round: {ops:#?}"
	);
}

#[test]
fn once_the_spinner_stops_and_the_box_has_faded_in_the_host_is_asked_for_no_frame() {
	let mut app = open();
	app.click(STOP);
	app.click(FADE);
	app.frame(START);
	ops(&mut app);

	app.frame(START + Duration::from_secs(2));
	let ended = ops(&mut app);
	assert!(
		ended.iter().all(|op| !op.starts_with("RequestFrame")),
		"{ended:#?}"
	);
	app.frame(START + Duration::from_secs(3));
	assert_eq!(ops(&mut app), Vec::<String>::new());
}
