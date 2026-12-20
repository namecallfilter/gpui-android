use gpui::android::TestApp;
use gpui_android_wire::{Batch, NodeKind, Op, Prop, PropChange, SvgPath};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sent<'a> {
	Document(&'a str),
	Path(SvgPath<'a>),
}

#[test]
fn each_icon_with_a_color_or_colors_of_its_own_and_an_asset_is_sent_its_document_or_vector_path() {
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
				let Some((_, sent)) = icons.iter_mut().find(|(icon, _)| *icon == node) else {
					continue;
				};
				for change in props {
					match change {
						PropChange::Set(Prop::SvgDocument(document)) => {
							*sent = Some(Sent::Document(document));
						}
						PropChange::Set(Prop::SvgPath(Some(path))) => {
							*sent = Some(Sent::Path(path));
						}
						_ => {}
					}
				}
			}
			_ => {}
		}
	}
	let sent: Vec<Option<Sent<'_>>> = icons.into_iter().map(|(_, sent)| sent).collect();

	let half = Sent::Document(include_str!("../assets/icons/half.svg"));
	let tall = Sent::Document(include_str!("../assets/icons/tall.svg"));
	let colors = Sent::Document(include_str!("../assets/icons/colors.svg"));
	let not_an_svg = Sent::Document(include_str!("../assets/icons/not-an-svg.txt"));
	let add = Sent::Path(SvgPath {
		min_x: 0.,
		min_y: -960.,
		width: 960.,
		height: 960.,
		data: "M440-440H200v-80h240v-240h80v240h240v80H520v240h-80v-240Z",
	});
	assert_eq!(sent, [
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
		Some(add),
		Some(colors),
		Some(colors),
		Some(half)
	]);
}
