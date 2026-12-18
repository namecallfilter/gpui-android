use gpui::android::{NodeId, TestApp};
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
fn the_buttons_add_a_guest_and_serve_the_first() {
	// The root is node 0, "Add a guest" is nodes 1 and 2 and the list is node 3. The first guest
	// brings the nodes around "Serve", of which the button is the second.
	const ADD: NodeId = NodeId(1);
	const SERVE: NodeId = NodeId(5);

	let mut app = TestApp::new();
	app.update(fixture_queue::open)
		.expect("the app has no window yet");
	assert_eq!(texts(&mut app), ["Add a guest"]);

	app.click(ADD);
	assert_eq!(texts(&mut app), ["Serve Guest 1", "Guest 1"]);
	app.click(ADD);
	assert_eq!(texts(&mut app), ["Guest 2"]);

	app.click(SERVE);
	assert_eq!(texts(&mut app), ["Serve Guest 2", "Guest 2"]);
	app.click(SERVE);
	assert_eq!(texts(&mut app), [""; 0]);
}
