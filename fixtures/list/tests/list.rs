use fixture_list::{FEW, MANY, MIDDLE};
use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0. Before the list come a text in an element, and three buttons with a text
// each in an element.
const RESIZE: NodeId = NodeId(4);
const TO_MIDDLE: NodeId = NodeId(6);
const TO_TOP: NodeId = NodeId(8);
const LIST: NodeId = NodeId(10);

// Each row is a container node plus its text node.
fn row(nth: u32) -> NodeId {
	NodeId(LIST.0 + 1 + 2 * nth)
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
				Op::ListSplice {
					start,
					removed,
					inserted,
					..
				} => changes.push(format!("{removed} rows out and {inserted} in at {start}")),
				Op::ListRows { start, rows, .. } => {
					changes.push(format!("{} rows from {start}", rows.len()));
				}
				Op::ListReveal { row, at, .. } => {
					changes.push(format!("row {row} revealed at {at:?}"));
				}
				Op::ListAnimateReveal { row, at, .. } => {
					changes.push(format!("row {row} glided to at {at:?}"));
				}
				_ => {}
			}
		}
	}
	changes
}

#[test]
fn the_list_gives_the_host_the_rows_it_asks_for_and_says_which_was_clicked() {
	let mut app = TestApp::new();
	app.update(fixture_list::open)
		.expect("the app has no window yet");
	assert_eq!(changes(&mut app), [
		"No row clicked yet".to_owned(),
		format!("Show {FEW} rows"),
		"Middle".to_owned(),
		"Top".to_owned(),
		format!("0 rows out and {MANY} in at 0"),
	]);

	app.list_range(LIST, 1, 40..42);
	assert_eq!(changes(&mut app), ["Row 40", "Row 41", "2 rows from 40"]);

	app.click(row(1));
	assert_eq!(changes(&mut app), ["Clicked row 41"]);
}

#[test]
fn the_button_leaves_the_list_a_few_rows_and_gives_it_back_the_rest() {
	let mut app = TestApp::new();
	app.update(fixture_list::open)
		.expect("the app has no window yet");
	app.list_range(LIST, 1, 0..8);
	app.take_batches();

	app.click(RESIZE);
	assert_eq!(changes(&mut app), [
		format!("Show {MANY} rows"),
		format!("{} rows out and 0 in at {FEW}", MANY - FEW),
	]);

	app.click(RESIZE);
	let given = (FEW..2 * FEW).map(|row| format!("Row {row}"));
	let mut grown = vec![
		format!("Show {FEW} rows"),
		format!("0 rows out and {} in at {FEW}", MANY - FEW),
	];
	grown.extend(given);
	grown.push(format!("{FEW} rows from {FEW}"));
	assert_eq!(
		changes(&mut app),
		grown,
		"the list is given as many of its new rows as the host wanted rows"
	);
}

#[test]
fn the_second_button_brings_the_middle_row_or_the_last_of_a_short_list_to_the_middle() {
	let mut app = TestApp::new();
	app.update(fixture_list::open)
		.expect("the app has no window yet");
	app.take_batches();

	app.click(TO_MIDDLE);
	assert_eq!(changes(&mut app), [format!(
		"row {MIDDLE} revealed at Center"
	)]);

	app.click(RESIZE);
	app.take_batches();
	app.click(TO_MIDDLE);
	assert_eq!(changes(&mut app), [format!("row {FEW} revealed at Center")]);
}

#[test]
fn the_third_button_glides_the_list_to_its_first_row() {
	let mut app = TestApp::new();
	app.update(fixture_list::open)
		.expect("the app has no window yet");
	app.list_range(LIST, 1, 4_000..4_012);
	app.take_batches();

	app.click(TO_TOP);
	assert_eq!(changes(&mut app), ["row 0 glided to at Start"]);
}
