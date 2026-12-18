use fixture_scroll::{CHIPS, ROWS};
use gpui::android::{NodeId, PointerPhase, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0. Before the chips come two texts, each in an element, a row of three
// buttons with a text each and what keeps them apart, and a row of two such buttons.
const TO_THE_END: NodeId = NodeId(6);
const TO_THE_TOP: NodeId = NodeId(9);
const PAST_THE_END: NodeId = NodeId(12);
const GLIDE: NodeId = NodeId(18);
const CHIP_LIST: u32 = 20;

fn chip(chip: u32) -> NodeId {
	NodeId(CHIP_LIST + 2 * chip - 1)
}

fn rows() -> NodeId {
	let chips = u32::try_from(CHIPS).expect("the example has a handful of chips");
	NodeId(CHIP_LIST + 2 * chips + 1)
}

fn row(row: u32) -> NodeId {
	NodeId(rows().0 + 2 * row - 1)
}

fn changes(app: &mut TestApp) -> Vec<String> {
	let mut changes = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			match op {
				Op::SetProps { props, .. } => {
					for change in props {
						if let PropChange::Set(Prop::Text(text)) = change {
							changes.push(text.to_owned());
						}
					}
				}
				Op::ScrollTo { node, x, y } => changes.push(format!("{node:?} to {x}, {y}")),
				Op::AnimateScrollTo { node, x, y, .. } => {
					changes.push(format!("{node:?} glides to {x}, {y}"));
				}
				_ => {}
			}
		}
	}
	changes
}

#[test]
fn the_screen_says_how_far_the_rows_are_scrolled_and_its_buttons_scroll_them() {
	let mut app = TestApp::new();
	app.update(fixture_scroll::open)
		.expect("the app has no window yet");
	let shown = changes(&mut app);
	assert_eq!(shown[..7], [
		"Scrolled 0",
		"No touch yet",
		"To the end",
		"To the top",
		"Past the end",
		"Resize the rows",
		"Glide to the ends"
	]);
	assert_eq!(shown[7 + CHIPS + ROWS..], ["Inner row", "Light the chips"]);

	app.scroll(rows(), 0., 99.6);
	assert_eq!(changes(&mut app), ["Scrolled 100"]);

	app.click(TO_THE_END);
	assert_eq!(changes(&mut app), [format!("{:?} to 0, inf", rows())]);

	app.click(TO_THE_TOP);
	assert_eq!(changes(&mut app), [
		"Scrolled 0".to_owned(),
		format!("{:?} to 0, 0", rows())
	]);

	app.click(PAST_THE_END);
	assert_eq!(changes(&mut app), [
		"Scrolled 1000000".to_owned(),
		format!("{:?} to 0, 1000000", rows())
	]);
	app.scroll(rows(), 0., 400.);
	assert_eq!(changes(&mut app), ["Scrolled 400"]);

	app.click(GLIDE);
	assert_eq!(changes(&mut app), [
		format!("NodeId({CHIP_LIST}) glides to inf, 0"),
		format!("{:?} glides to 0, inf", rows())
	]);
}

#[test]
fn the_screen_says_which_row_or_chip_the_finger_went_down_on_and_that_it_lifted_outside_the_rows() {
	let mut app = TestApp::new();
	app.update(fixture_scroll::open)
		.expect("the app has no window yet");
	app.take_batches();

	app.pointer(Some(row(3)), PointerPhase::Down, 20., 300.);
	assert_eq!(changes(&mut app), ["Down on row 3"]);

	app.pointer(None, PointerPhase::Cancel, 20., 280.);
	assert_eq!(changes(&mut app), ["Up outside the rows"]);

	app.pointer(Some(chip(2)), PointerPhase::Down, 150., 200.);
	assert_eq!(changes(&mut app), ["Down on chip 2"]);
}
