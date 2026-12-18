use fixture_tasks::{MOVED_BY, TASKS};
use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0. Before the list comes an element of three buttons with a text each.
const ADD: NodeId = NodeId(2);
const REMOVE: NodeId = NodeId(4);
const MOVE: NodeId = NodeId(6);
const LIST: NodeId = NodeId(8);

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
							PropChange::Set(
								prop @ (Prop::ListAnimated(_)
								| Prop::ListReorderable(_)
								| Prop::ListReorderableRows(_)),
							) => {
								changes.push(format!("{prop:?}"));
							}
							_ => {}
						}
					}
				}
				Op::ListSplice {
					start,
					removed,
					inserted,
					..
				} => changes.push(format!("{removed} rows out and {inserted} in at {start}")),
				Op::ListMove { from, to, .. } => changes.push(format!("row {from} moved to {to}")),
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
fn the_buttons_add_move_and_remove_the_top_task_and_each_task_keeps_its_node() {
	let mut app = TestApp::new();
	app.update(fixture_tasks::open)
		.expect("the app has no window yet");
	assert_eq!(changes(&mut app), [
		"Add".to_owned(),
		"Remove".to_owned(),
		"Move".to_owned(),
		"ListAnimated(true)".to_owned(),
		"ListReorderable(true)".to_owned(),
		format!("ListReorderableRows([0, {TASKS}])"),
		format!("0 rows out and {} in at 0", TASKS + 1),
	]);
	app.list_range(LIST, 1, 0..3);
	assert_eq!(changes(&mut app), [
		"Task 0",
		"Task 1",
		"Task 2",
		"3 rows from 0"
	]);

	// The row after the tasks stays out of the rows that the user can move.
	app.click(ADD);
	assert_eq!(changes(&mut app), [
		format!("ListReorderableRows([0, {}])", TASKS + 1),
		"0 rows out and 1 in at 0".to_owned(),
		format!("Task {TASKS}"),
		"1 rows from 0".to_owned(),
	]);

	// No text is set again: the tasks' nodes move with their rows.
	app.click(MOVE);
	assert_eq!(changes(&mut app), [format!("row 0 moved to {MOVED_BY}")]);

	app.click(REMOVE);
	assert_eq!(changes(&mut app), [
		format!("ListReorderableRows([0, {TASKS}])"),
		"1 rows out and 0 in at 0".to_owned(),
	]);
}

#[test]
fn a_dragged_task_keeps_its_node_and_the_app_moves_it_with_the_list() {
	let mut app = TestApp::new();
	app.update(fixture_tasks::open)
		.expect("the app has no window yet");
	app.list_range(LIST, 1, 0..4);
	app.take_batches();

	// No text is set again: the app's tasks move as the list's items do.
	app.reorder_list(LIST, 1, 0, 3);
	assert_eq!(changes(&mut app), ["row 0 moved to 3"]);

	app.list_range(LIST, 2, 0..5);
	assert_eq!(changes(&mut app), ["Task 4", "1 rows from 4"]);
}

#[test]
fn each_task_and_not_the_row_after_them_has_a_drag_handle() {
	let mut app = TestApp::new();
	app.update(fixture_tasks::open)
		.expect("the app has no window yet");
	app.take_batches();
	let tasks = u32::try_from(TASKS).expect("the app starts with few tasks");

	app.list_range(LIST, 1, tasks - 2..tasks + 1);

	let mut handles = 0;
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { props, .. } = op {
				handles += props
					.filter(|change| matches!(change, PropChange::Set(Prop::DragHandle(true))))
					.count();
			}
		}
	}
	assert_eq!(handles, 2);
}
