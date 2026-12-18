use gpui::android::TestApp;
use gpui_android_wire::{Batch, NodeKind, Op, Prop, PropChange};

#[test]
fn each_icon_with_a_color_and_an_asset_is_sent_its_document() {
	let mut app = TestApp::with_assets(fixture_icons::Icons);
	app.update(fixture_icons::open)
		.expect("the app has no window yet");

	let batches = app.take_batches();
	let [bytes] = batches.as_slice() else {
		panic!("expected one batch, got {}", batches.len());
	};
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let mut icons = Vec::new();
	for op in batch.ops() {
		match op {
			Op::Create {
				node,
				kind: NodeKind::Svg,
			} => icons.push((node, None)),
			Op::SetProps { node, props } => {
				let Some((_, document)) = icons.iter_mut().find(|(icon, _)| *icon == node) else {
					continue;
				};
				for change in props {
					if let PropChange::Set(Prop::SvgDocument(sent)) = change {
						*document = Some(sent);
					}
				}
			}
			_ => {}
		}
	}
	let documents: Vec<Option<&str>> = icons.into_iter().map(|(_, document)| document).collect();

	let half = include_str!("../assets/icons/half.svg");
	let tall = include_str!("../assets/icons/tall.svg");
	let not_an_svg = include_str!("../assets/icons/not-an-svg.txt");
	// Google's `add_24px.svg`.
	let add = r#"<svg xmlns="http://www.w3.org/2000/svg" height="24" viewBox="0 -960 960 960" width="24"><path d="M440-440H200v-80h240v-240h80v240h240v80H520v240h-80v-240Z"/></svg>"#;
	assert_eq!(documents, [
		Some(half),
		Some(half),
		Some(tall),
		None,
		None,
		Some(not_an_svg),
		Some(half),
		Some(half),
		Some(half),
		Some(tall),
		Some(add)
	]);
}
