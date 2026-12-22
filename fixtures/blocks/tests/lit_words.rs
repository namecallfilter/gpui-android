use gpui::android::{NodeId, Pointer, PointerAction, PointerEvent, TestApp};
use gpui::{Bounds, point, px, size};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

const WORDS: &str = "The early bird catches the worm";

/// Each text that the app gives a node, with the node.
fn texts(app: &mut TestApp) -> Vec<(NodeId, String)> {
	let mut texts = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			texts.extend(props.into_iter().filter_map(|change| match change {
				PropChange::Set(Prop::Text(text)) => Some((node, text.to_owned())),
				_ => None,
			}));
		}
	}
	texts
}

#[test]
fn the_word_under_a_moving_finger_is_lit() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let shown = texts(&mut app);
	let (words, _) = shown
		.iter()
		.find(|(_, text)| text == WORDS)
		.expect("the page has the words");
	// Each letter of the test host is 9.6 px wide.
	let line = size(px(297.6), px(26.));
	app.text_laid_out(*words, line, 1, 31, false);
	app.laid_out_in_window(*words, Bounds::new(point(px(16.), px(500.)), line));

	let touched = app.find_tag("words").expect("the words are tagged");
	let mut move_to = |action, x: f32| {
		let finger = Pointer::finger(0, point(px(16. + x), px(510.)));
		app.pointer_event(touched, PointerEvent::new(action, 0, vec![finger]));
		let captions = texts(&mut app).into_iter().map(|(_, text)| text);
		captions.collect::<Vec<_>>()
	};
	assert_eq!(move_to(PointerAction::Down, 100.), ["Touched: bird"]);
	assert_eq!(move_to(PointerAction::Move, 110.), [""; 0]);
	assert_eq!(move_to(PointerAction::Move, 150.), ["Touched: catches"]);
	assert_eq!(move_to(PointerAction::Move, 290.), ["Touched: worm"]);
	assert_eq!(move_to(PointerAction::Up, 290.), ["Touch a word"]);
}
