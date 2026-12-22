use gpui::android::TestApp;
use gpui_android_wire::{Batch, Op, Prop, PropChange};

#[test]
fn pulling_the_inbox_down_brings_a_message() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let mut inbox = None;
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, mut props } = op else {
				continue;
			};
			if props.any(|change| change == PropChange::Set(Prop::ListRefreshable(true))) {
				inbox = Some(node);
			}
		}
	}
	let inbox = inbox.expect("the screen has a list that is pulled to refresh");

	app.refresh_list(inbox);
	let batches = app.take_batches();
	let ops: Vec<_> = batches
		.iter()
		.flat_map(|bytes| {
			Batch::parse(bytes)
				.expect("the engine writes well-formed batches")
				.ops()
		})
		.collect();
	assert!(
		ops.iter().any(|op| matches!(
			op,
			Op::ListSplice { node, start: 0, removed: 0, inserted: 1, .. } if *node == inbox
		)),
		"{ops:?}"
	);
	assert!(
		ops.contains(&Op::ListRefreshed { node: inbox }),
		"the ring pulses until the message is in: {ops:?}"
	);
}
