use fixture_sections::{SECTIONS, header};
use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0. Before the list come a text in an element, and three buttons with a text
// each in an element.
const LIST: NodeId = NodeId(10);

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
						match change {
							PropChange::Set(Prop::Text(text)) => changes.push(text.to_owned()),
							PropChange::Set(Prop::ListStickyHeaders(headers)) => {
								changes.push(format!("{} headers", headers.iter().len()));
							}
							_ => {}
						}
					}
				}
				Op::ListRows { start, rows, .. } => {
					changes.push(format!("{} rows from {start}", rows.len()));
				}
				_ => {}
			}
		}
	}
	changes
}

#[test]
fn a_host_that_asks_for_rows_in_a_section_is_given_its_header_and_a_tap_on_it_is_told() {
	let mut app = TestApp::new();
	app.update(fixture_sections::open)
		.expect("the app has no window yet");
	assert!(
		changes(&mut app).contains(&format!("{SECTIONS} headers")),
		"the host is told which rows head the sections"
	);

	let start = u32::try_from(header(1) + 10).expect("the list is short");
	app.list_range(LIST, 1, start..start + 2);
	assert_eq!(changes(&mut app), [
		"Section 1".to_owned(),
		format!("1 rows from {}", header(1)),
		"1.10".to_owned(),
		"1.11".to_owned(),
		format!("2 rows from {start}"),
	]);

	app.click(row(0));
	assert_eq!(changes(&mut app), ["Tapped section 1"]);
}
