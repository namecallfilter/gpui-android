use gpui::android::TestApp;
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
fn the_buttons_add_one_to_the_count_and_reset_it() {
	let mut app = TestApp::new();
	app.update(fixture_counter::open)
		.expect("the app has no window yet");
	let add_one = app.find_tag("add-one").expect("a node is tagged add-one");
	let reset = app.find_tag("reset").expect("a node is tagged reset");
	assert_eq!(texts(&mut app), [
		"Count: 0",
		"Add one",
		"Reset",
		"Last click: none"
	]);

	app.click(add_one);
	app.click(add_one);
	assert_eq!(texts(&mut app), [
		"Count: 1",
		"Last click: touch",
		"Count: 2"
	]);

	app.click(reset);
	assert_eq!(texts(&mut app), ["Count: 0"]);
}
