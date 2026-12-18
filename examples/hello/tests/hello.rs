use gpui::android::{NodeId, Role, TestApp};
use gpui::material_symbols::MaterialSymbols;
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn props(batches: &[Vec<u8>]) -> impl Iterator<Item = (NodeId, Prop<'_>)> {
	batches.iter().flat_map(|bytes| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		batch.ops().flat_map(|op| match op {
			Op::SetProps { node, props } => props
				.filter_map(|change| match change {
					PropChange::Set(prop) => Some((node, prop)),
					PropChange::Reset(_) | PropChange::Bind(_) => None,
				})
				.collect(),
			_ => Vec::new(),
		})
	})
}

fn texts(app: &mut TestApp) -> Vec<String> {
	props(&app.take_batches())
		.filter_map(|(_, prop)| match prop {
			Prop::Text(text) => Some(text.to_owned()),
			_ => None,
		})
		.collect()
}

#[test]
fn saying_hello_counts_up() {
	let mut app = TestApp::with_assets(MaterialSymbols);
	app.update(hello::open).expect("the app has no window yet");
	let batches = app.take_batches();
	let buttons: Vec<NodeId> = props(&batches)
		.filter(|(_, prop)| *prop == Prop::AccessibilityRole(Some(Role::Button)))
		.map(|(node, _)| node)
		.collect();
	let [say_hello] = buttons[..] else {
		panic!("the screen has one button, not {buttons:?}");
	};

	app.click(say_hello);
	assert_eq!(texts(&mut app), ["1"]);
	app.click(say_hello);
	assert_eq!(texts(&mut app), ["2"]);
}
