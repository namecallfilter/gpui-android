use gpui::android::{NodeId, PointerPhase, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn texts(app: &mut TestApp) -> Vec<String> {
	let mut texts = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { props, .. } = op else {
				continue;
			};
			for change in props {
				if let PropChange::Set(Prop::Text(text)) = change {
					texts.push(text.to_owned());
				}
			}
		}
	}
	texts
}

#[test]
fn the_screen_says_what_the_finger_did_last_and_where() {
	// The root is node 0. Five nodes come between it and the pad: the two texts above the pad, the
	// second in an element, what fills the screen down to the pad, and the element the pad is in.
	const PAD: Option<NodeId> = Some(NodeId(6));

	let mut app = TestApp::new();
	app.update(fixture_touch::open)
		.expect("the app has no window yet");
	assert_eq!(texts(&mut app), [
		"No touch yet",
		"Outside the pad",
		"Pad",
		"Still the pad"
	]);

	app.pointer(PAD, PointerPhase::Down, 20., 30.4);
	assert_eq!(texts(&mut app), ["Down at 20, 30"]);

	app.pointer(PAD, PointerPhase::Move, 21.6, 40.);
	assert_eq!(texts(&mut app), ["Move to 22, 40"]);

	app.pointer(PAD, PointerPhase::Up, 22., 41.);
	assert_eq!(texts(&mut app), ["Up at 22, 41"]);

	app.pointer(None, PointerPhase::Up, 50., 300.);
	assert_eq!(texts(&mut app), ["Up outside at 50, 300"]);

	app.pointer(PAD, PointerPhase::Cancel, 60., 70.);
	assert_eq!(texts(&mut app), ["Up outside at 60, 70"]);
}
