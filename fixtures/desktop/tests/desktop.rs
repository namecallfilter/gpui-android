use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn changes(app: &mut TestApp) -> (Vec<(NodeId, String)>, Vec<NodeId>) {
	let mut texts = Vec::new();
	let mut focused = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			match op {
				Op::SetProps { node, props } => {
					for change in props {
						if let PropChange::Set(Prop::Text(text)) = change {
							texts.push((node, text.to_owned()));
						}
					}
				}
				Op::Focus { node } => focused.push(node),
				_ => {}
			}
		}
	}
	(texts, focused)
}

#[test]
fn the_buttons_move_focus_through_the_stops() {
	let mut app = TestApp::new();
	app.update(fixture_desktop::open)
		.expect("the app has no window yet");
	let (mut texts, _) = changes(&mut app);
	let label = |texts: &[(NodeId, String)], label: &str| {
		let found = texts.iter().find(|(_, text)| text == label);
		found.expect("the screen shows the label").0
	};
	// The list of files comes right after the last of the fields.
	let files = NodeId(label(&texts, "Subject").0 + 1);
	app.list_range(files, 1, 0..2);
	texts.extend(changes(&mut app).0);
	// A label is the only child of its item, so it is the node after it.
	let item = |name: &str| NodeId(label(&texts, name).0 - 1);
	let order = [
		"To", "Subject", "File 1", "File 2", "Draft 1", "Draft 3", "Draft 4", "Draft 5", "Send",
		"Discard", "To",
	];
	for label in order {
		app.click(item("Next stop"));
		assert_eq!(changes(&mut app).1, [item(label)], "next, to {label}");
	}
	for label in ["Discard", "Send", "Draft 5"] {
		app.click(item("Previous stop"));
		assert_eq!(changes(&mut app).1, [item(label)], "previous, to {label}");
	}
}

#[test]
fn the_shortcuts_act_on_the_mail_and_on_the_draft_that_has_focus() {
	let mut app = TestApp::new();
	app.update(fixture_desktop::open)
		.expect("the app has no window yet");
	let (texts, _) = changes(&mut app);
	let next_stop = texts.iter().find(|(_, text)| text == "Next stop");
	let next_stop = NodeId(next_stop.expect("the screen shows the button").0.0 - 1);
	let mut press = |keystrokes: &[&str]| {
		for keystroke in keystrokes {
			app.key_down(keystroke);
		}
		let (texts, _) = changes(&mut app);
		texts.into_iter().map(|(_, text)| text).collect::<Vec<_>>()
	};
	assert_eq!(press(&["ctrl-enter"]), ["Sent"]);
	assert_eq!(press(&["ctrl-k", "ctrl-d"]), ["Discarded"]);
	assert!(press(&["x"]).is_empty(), "no draft has focus");
	// The host has asked for no row of the list, so the first draft comes after the two fields.
	for _ in 0..3 {
		app.click(next_stop);
	}
	app.key_down("x");
	assert_eq!(changes(&mut app).0[0].1, "Archived Draft 1");
}
