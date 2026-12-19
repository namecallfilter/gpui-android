use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{
	Batch, Length, NodeKind, ObjectFit, Op, PointerEvents, Prop, PropChange, SourceRect,
};

const FLAG: &str = "file:///android_asset/flag.png";

fn batch(app: &mut TestApp) -> Vec<u8> {
	let mut batches = app.take_batches();
	assert_eq!(batches.len(), 1, "expected one batch");
	batches.remove(0)
}

fn opened() -> TestApp {
	let mut app = TestApp::with_assets(fixture_images::Assets);
	app.update(fixture_images::open)
		.expect("the app has no window yet");
	app
}

/// The image nodes that `batch` creates, and the props that it sets on each.
fn images<'batch>(batch: &Batch<'batch>) -> (Vec<NodeId>, Vec<Vec<Prop<'batch>>>) {
	let mut nodes = Vec::new();
	let mut images = Vec::new();
	for op in batch.ops() {
		match op {
			Op::Create {
				node,
				kind: NodeKind::Image,
			} => nodes.push(node),
			Op::SetProps { node, props } if nodes.contains(&node) => {
				let props = props.map(|change| match change {
					PropChange::Set(prop) => prop,
					PropChange::Reset(id) => panic!("a new node has no {id:?} to reset"),
					PropChange::Bind(binding) => {
						panic!("the example binds no {:?}", binding.prop())
					}
				});
				images.push(props.collect::<Vec<_>>());
			}
			_ => {}
		}
	}
	(nodes, images)
}

#[test]
fn each_image_is_sent_where_it_is_loaded_from_and_how_it_is_shown() {
	let mut app = opened();
	let bytes = batch(&mut app);
	let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
	let (nodes, images) = images(&batch);
	assert_eq!(
		images.len(),
		30,
		"the screen has thirty images outside its list"
	);
	assert_eq!(images[0], [Prop::ImageSource(FLAG)]);
	assert_eq!(images[1], [
		Prop::Width(Length::Dp(80.)),
		Prop::ImageSource(FLAG)
	]);
	assert_eq!(images[3], [Prop::ImageSource(FLAG), Prop::Grayscale(true)]);
	assert_eq!(images[5], [Prop::ImageSource(
		"http://127.0.0.1:8317/flag.png"
	)]);
	assert_eq!(images[6], [Prop::ImageSource(
		"file:///data/data/io.github.namecallfilter.gpui.images/files/flag%20%231.png"
	)]);
	assert_eq!(images[7], [
		Prop::Width(Length::Dp(40.)),
		Prop::Height(Length::Dp(40.)),
		Prop::ImageSource(FLAG),
		Prop::ObjectFit(ObjectFit::Fill),
	]);
	assert_eq!(images[14], [Prop::ImageSource(FLAG)]);
	assert_eq!(images[15], [
		Prop::Width(Length::Dp(40.)),
		Prop::Height(Length::Dp(40.)),
		Prop::Clickable(true),
		Prop::ImageSource(FLAG),
	]);
	assert_eq!(images[16], [
		Prop::Width(Length::Dp(40.)),
		Prop::Height(Length::Dp(40.)),
		Prop::PointerEvents(PointerEvents::Edges),
		Prop::ImageSource(FLAG),
	]);
	assert_eq!(images[23], [
		Prop::ImageSource(FLAG),
		Prop::ImageSourceRect(Some(SourceRect {
			x: 5,
			y: 0,
			width: 10,
			height: 20,
		})),
	]);
	assert_eq!(images[26], [
		Prop::ImageSource(FLAG),
		Prop::ImageSourceRect(Some(SourceRect {
			x: 30,
			y: -10,
			width: 20,
			height: 20,
		})),
	]);

	let (image, square): (NodeId, NodeId) = (nodes[14], nodes[15]);
	let mut clicked = || {
		app.click(square);
		let bytes = self::batch(&mut app);
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		batch.ops().map(|op| format!("{op:?}")).collect::<Vec<_>>()
	};
	let both = |source: &str| {
		[image, square].map(|node| format!("SetProps {{ node: {node:?}, props: [{source}] }}"))
	};
	assert_eq!(
		clicked(),
		both("Set(ImageSource(\"file:///android_asset/tall.png\"))")
	);
	assert_eq!(clicked(), both("Reset(ImageSource)"));
	assert_eq!(
		clicked(),
		both("Set(ImageSource(\"file:///android_asset/flag.png\"))")
	);
}

#[test]
fn an_asset_is_shown_from_memory_and_an_image_is_sent_its_request() {
	let mut app = opened();
	let bytes = batch(&mut app);
	let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
	let (_, images) = images(&batch);
	let [Prop::ImageSource(embedded)] = images[28].as_slice() else {
		panic!("the image of the app's assets is sent only its source");
	};
	assert!(
		embedded.starts_with("gpui-image:encoded/"),
		"the image of the app's assets is loaded from its memory"
	);
	assert_eq!(images[29], [
		Prop::Width(Length::Dp(40.)),
		Prop::Height(Length::Dp(20.)),
		Prop::Clickable(true),
		Prop::ImageRequest(
			r#"{"headers":[["X-Flag","red"]],"options":{"fixture":"blue"},"retry_key":0}"#
		),
		Prop::ImageSource("http://127.0.0.1:8317/asked.png"),
		Prop::ReportsImageLoad(true),
	]);
}
