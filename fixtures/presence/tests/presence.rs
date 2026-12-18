use gpui::android::{NodeId, TestApp};
use gpui_android_wire::Batch;

// The root is node 0, the gray box node 1 and the row of cards in it node 2, with the first card,
// its label, the box of its stripe and the stripe, and its badge, an overlay that holds a box and
// its label. Two lines follow, and then the "Add", "Add and block", "Note" and "Undo" buttons, each
// with its label.
const FIRST_CARD: NodeId = NodeId(3);
const FIRST_BADGE: NodeId = NodeId(7);
const ADD: NodeId = NodeId(12);
const NOTE: NodeId = NodeId(16);

const AWAY: &str = "[Background(Rgba(0xc03030ff)), Opacity(0.0), TranslateY(Fraction(0.6))]";

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

fn open(app: &mut TestApp) -> Vec<String> {
	app.update(fixture_presence::open)
		.expect("the app has no window yet");
	ops(app)
}

#[test]
fn only_a_card_that_a_render_adds_enters() {
	let mut app = TestApp::new();
	let shown = open(&mut app);
	assert!(
		shown.iter().all(|op| !op.starts_with("Enter")),
		"the first card is there from the first render: {shown:#?}"
	);

	app.click(ADD);
	let added = ops(&mut app);
	let entrance = format!("Enter {{ node: NodeId(20), from: {AWAY} }}");
	assert!(
		added.contains(&entrance),
		"the added card enters: {added:#?}"
	);
	assert_eq!(
		added.iter().filter(|op| op.starts_with("Enter")).count(),
		2,
		"only the added card and the box of its stripe enter: {added:#?}"
	);
}

#[test]
fn a_card_that_a_full_row_drops_is_deleted_with_its_badge_once_the_host_has_its_exit() {
	let mut app = TestApp::new();
	let shown = open(&mut app);
	let exit = format!("Set(Exit({AWAY}))");
	assert!(
		shown.iter().any(
			|op| op.starts_with(&format!("SetProps {{ node: {FIRST_CARD:?}")) && op.contains(&exit)
		),
		"the first card tells the host where its exit goes: {shown:#?}"
	);

	for _ in 0..4 {
		app.click(ADD);
	}
	ops(&mut app);
	app.click(ADD);
	let dropped = ops(&mut app);
	for deleted in [FIRST_CARD, FIRST_BADGE] {
		assert!(
			dropped.contains(&format!("Delete {{ node: {deleted:?} }}")),
			"{deleted:?} goes in the batch that drops the first card: {dropped:#?}"
		);
	}
}

#[test]
fn the_note_tells_the_host_where_its_exit_goes() {
	let mut app = TestApp::new();
	open(&mut app);
	app.click(NOTE);
	let noted = ops(&mut app);
	assert!(
		noted
			.iter()
			.any(|op| op.contains("Set(Exit([Opacity(0.0)]))")),
		"{noted:#?}"
	);
}
