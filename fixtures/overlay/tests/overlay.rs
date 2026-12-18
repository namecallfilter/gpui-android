use gpui::android::{NodeId, TestApp};
use gpui_android_wire::Batch;

// The root is node 0, the five lines are nodes 1 to 5, the name is node 6, and the row of buttons
// is node 7, whose buttons each have a node of their own that their label follows.
const DIALOG_BUTTON: NodeId = NodeId(8);
const MENU_BUTTON: NodeId = NodeId(18);

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

fn created_overlay(ops: &[String]) -> (NodeId, &str) {
	let node = ops
		.iter()
		.find_map(|op| {
			op.strip_prefix("Create { node: NodeId(")?
				.strip_suffix("), kind: Overlay }")?
				.parse()
				.ok()
				.map(NodeId)
		})
		.unwrap_or_else(|| panic!("no overlay is created: {ops:?}"));
	let props = ops
		.iter()
		.find(|op| op.starts_with(&format!("SetProps {{ node: {node:?},")))
		.expect("the overlay is given props");
	(node, props)
}

fn text(node: u32, text: &str) -> String {
	format!("SetProps {{ node: NodeId({node}), props: [Set(Text({text:?}))] }}")
}

#[test]
fn the_dialog_is_modal_and_closes_on_a_touch_outside_it_and_on_back() {
	let mut app = TestApp::new();
	app.update(fixture_overlay::open)
		.expect("the app has no window yet");
	app.take_batches();

	app.click(DIALOG_BUTTON);
	let opened = ops(&mut app);
	let (dialog, props) = created_overlay(&opened);
	for prop in ["Set(OverlayModal(true))", "Set(AvoidKeyboard(true))"] {
		assert!(props.contains(prop), "{prop} is not in {props}");
	}
	assert!(
		opened.contains(&format!("Focus {{ node: {dialog:?} }}")),
		"the dialog takes focus: {opened:?}"
	);

	app.click_outside(dialog);
	let closed = ops(&mut app);
	assert!(closed.contains(&text(1, "Dialog: closed")), "{closed:?}");
	assert!(
		closed.contains(&text(2, "Closed by: outside")),
		"{closed:?}"
	);
	assert!(closed.contains(&format!("Delete {{ node: {dialog:?} }}")));

	app.click(DIALOG_BUTTON);
	let (dialog, _) = created_overlay(&ops(&mut app));
	app.back(dialog, false);
	assert!(ops(&mut app).contains(&text(2, "Closed by: back")));
}

#[test]
fn the_menu_is_anchored_under_its_button() {
	let mut app = TestApp::new();
	app.update(fixture_overlay::open)
		.expect("the app has no window yet");
	app.take_batches();

	app.click(MENU_BUTTON);
	let opened = ops(&mut app);
	let (menu, props) = created_overlay(&opened);
	assert!(props.contains("Set(AnchorSide(Some(Bottom)))"), "{props}");
	assert!(
		opened.iter().any(|op| op.starts_with(&format!(
			"SetChildren {{ node: {MENU_BUTTON:?}, children: [NodeId(19), {menu:?}]"
		))),
		"the menu is declared in its button: {opened:?}"
	);
}
