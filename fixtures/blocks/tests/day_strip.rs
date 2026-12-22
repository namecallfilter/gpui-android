use gpui::android::TestApp;
use gpui_android_wire::{Batch, NodeId, Op, RevealAt};

/// Each node that the app scrolls to, with where along the strip it goes.
fn scrolled_to(app: &mut TestApp) -> Vec<(NodeId, RevealAt)> {
	let mut nodes = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::ScrollToNode { target, x, .. } = op {
				nodes.push((target, x));
			}
		}
	}
	nodes
}

#[test]
fn the_strip_scrolls_to_the_day_that_is_tapped_and_back_to_today() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let today = app.find_tag("day-14").expect("each day is tagged");
	let later = app.find_tag("day-20").expect("each day is tagged");
	assert_eq!(scrolled_to(&mut app), []);

	app.click(later);
	assert_eq!(scrolled_to(&mut app), [(later, RevealAt::Nearest)]);
	app.click(app.find_tag("today").expect("the button is tagged"));
	assert_eq!(scrolled_to(&mut app), [(today, RevealAt::Start)]);
}
