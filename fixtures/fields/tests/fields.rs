use gpui::android::{InputType, NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange, PropId, Rgba};

// The root is node 0 and the three lines of text are nodes 1 to 3. The two elements that the input
// is in follow, then the input, the other input, the row of buttons and each button, whose label
// follows it.
const CODE: NodeId = NodeId(6);
const KIND: NodeId = NodeId(9);
const READ_ONLY: NodeId = NodeId(11);
const DISABLED: NodeId = NodeId(13);
const COLORS: NodeId = NodeId(15);
const MARK: NodeId = NodeId(17);
const START_OVER: NodeId = NodeId(21);

fn changes(app: &mut TestApp) -> (Vec<String>, Vec<String>) {
	let mut input = Vec::new();
	let mut texts = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				let id = match change {
					PropChange::Set(Prop::Text(text)) => {
						texts.push(text.to_owned());
						continue;
					}
					PropChange::Set(prop) => prop.id(),
					PropChange::Reset(id) => id,
					PropChange::Bind(binding) => binding.prop(),
				};
				let set_by_buttons = matches!(
					id,
					PropId::InputType
						| PropId::ReadOnly
						| PropId::InputDisabled
						| PropId::CursorColor
						| PropId::SelectionColor
						| PropId::HintColor
				);
				if node == CODE && set_by_buttons {
					input.push(format!("{change:?}"));
				}
			}
		}
	}
	(input, texts)
}

fn set(prop: Prop<'_>) -> String {
	format!("{:?}", PropChange::Set(prop))
}

fn reset(id: PropId) -> String {
	format!("{:?}", PropChange::Reset(id))
}

#[test]
fn the_buttons_change_what_the_input_takes_and_its_colors() {
	let mut app = TestApp::new();
	app.update(fixture_fields::open)
		.expect("the app has no window yet");
	let (input, texts) = changes(&mut app);
	assert_eq!(input, [
		set(Prop::CursorColor(Some(Rgba(
			fixture_fields::CURSOR << 8 | 0xff
		)))),
		set(Prop::SelectionColor(Some(Rgba(fixture_fields::SELECTION)))),
		set(Prop::HintColor(Some(Rgba(
			fixture_fields::HINT << 8 | 0xff
		)))),
	]);
	assert!(
		texts.contains(&"Kind: Text, Editable, Enabled, Colored".to_owned()),
		"{texts:?}"
	);

	for kind in [
		InputType::Password,
		InputType::Email,
		InputType::Number,
		InputType::Phone,
		InputType::Uri,
	] {
		app.click(KIND);
		let (input, texts) = changes(&mut app);
		assert_eq!(input, [set(Prop::InputType(kind))]);
		assert_eq!(texts, [format!(
			"Kind: {kind:?}, Editable, Enabled, Colored"
		)]);
	}
	app.click(KIND);
	assert_eq!(changes(&mut app).0, [reset(PropId::InputType)]);

	app.click(MARK);
	let (input, texts) = changes(&mut app);
	assert_eq!(
		input,
		[set(Prop::SelectionColor(Some(Rgba(fixture_fields::MARK))))],
		"marking changes the selection color alone"
	);
	assert_eq!(texts, ["Kind: Text, Editable, Enabled, Colored, marked"]);

	app.click(READ_ONLY);
	assert_eq!(
		changes(&mut app).0,
		[set(Prop::ReadOnly(true))],
		"an input that is read only is not disabled"
	);
	app.click(DISABLED);
	app.click(COLORS);
	let (input, texts) = changes(&mut app);
	assert_eq!(input, [
		set(Prop::InputDisabled(true)),
		reset(PropId::CursorColor),
		reset(PropId::SelectionColor),
		reset(PropId::HintColor),
	]);
	assert_eq!(
		texts.last().map(String::as_str),
		Some("Kind: Text, Read only, Disabled, Uncolored")
	);

	app.click(START_OVER);
	assert_eq!(changes(&mut app).0, [
		set(Prop::CursorColor(Some(Rgba(
			fixture_fields::CURSOR << 8 | 0xff
		)))),
		set(Prop::SelectionColor(Some(Rgba(fixture_fields::SELECTION)))),
		reset(PropId::ReadOnly),
		reset(PropId::InputDisabled),
		set(Prop::HintColor(Some(Rgba(
			fixture_fields::HINT << 8 | 0xff
		)))),
	]);
}
