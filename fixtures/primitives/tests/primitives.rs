use gpui::ClipboardItem;
use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0 and the line node 1, and each button is a node with its label after it.
const LINE: NodeId = NodeId(1);
const COPY: NodeId = NodeId(2);
const PASTE: NodeId = NodeId(4);

fn paste(app: &mut TestApp) -> Option<String> {
	app.take_batches();
	app.click(PASTE);
	let mut text = None;
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { node: LINE, props } = op {
				for change in props {
					if let PropChange::Set(Prop::Text(set)) = change {
						text = Some(set.to_owned());
					}
				}
			}
		}
	}
	text
}

#[test]
fn the_line_shows_what_is_pasted_and_the_metadata_of_what_the_app_copied() {
	let mut app = TestApp::new();
	app.update(fixture_primitives::open)
		.expect("the app has no window yet");
	assert_eq!(paste(&mut app).as_deref(), Some("Pasted: no text"));

	app.click(COPY);
	assert_eq!(
		paste(&mut app).as_deref(),
		Some("Pasted: Grüße 👋, with metadata")
	);

	app.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("plain".to_owned())));
	assert_eq!(paste(&mut app).as_deref(), Some("Pasted: plain"));
}
