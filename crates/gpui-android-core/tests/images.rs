//! An image reaches the host as an image node with where its image is loaded from and how it is
//! shown, and holds what takes its place while the host loads it or once the host cannot.

mod batches;
mod support;

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::android::{
	AttachmentId, Brush, BrushDrawing, HostEvent, ImageCachePolicy, ImageDrawing, ImageElement,
	ImageLoad, ImageLoadEvent, InlineImage, StyledExt, StyledTextExt, TestApp,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, AssetSource, Bounds, Corners, DevicePixels, HighlightStyle, Image, ImageFormat,
	ImageSource, ObjectFit, PathBuilder, Pixels, RenderImage, Resource, SharedString, SharedUri,
	StyledText, Window, WindowOptions, canvas, div, green, img, point, px, size,
};
use gpui_android_wire::NodeId;
use image::{Frame, RgbaImage};

type Build = fn() -> AnyElement;

/// The ops of the batch that shows `build`'s tree.
fn shown(build: Build) -> Vec<String> {
	let mut app = TestApp::new();
	support::open(&mut app, build);
	batches::batches(&mut app).concat()
}

#[test]
fn an_image_is_an_image_node_with_its_source() {
	let ops = shown(|| img("https://example.com/cat.png").into_any_element());
	assert_eq!(ops, [
		"Create { node: NodeId(0), kind: Image }",
		"SetProps { node: NodeId(0), props: [Set(ImageSource(\"https://example.com/cat.png\"))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn an_image_is_sent_its_style_and_how_it_is_shown_where_that_is_not_the_default() {
	let ops = shown(|| {
		img("https://example.com/cat.png")
			.w(px(40.))
			.object_fit(ObjectFit::Cover)
			.grayscale(true)
			.into_any_element()
	});
	assert_eq!(
		ops[1],
		"SetProps { node: NodeId(0), props: [Set(Width(Dp(40.0))), \
		 Set(ImageSource(\"https://example.com/cat.png\")), Set(ObjectFit(Cover)), \
		 Set(Grayscale(true))] }"
	);

	let ops = shown(|| {
		img("file:///cat.png")
			.grayscale(true)
			.grayscale(false)
			.into_any_element()
	});
	assert_eq!(
		ops[1], "SetProps { node: NodeId(0), props: [Set(ImageSource(\"file:///cat.png\"))] }",
		"an image that is no longer to be in gray is in color"
	);
}

#[test]
fn each_way_to_fit_an_image_is_sent_as_itself() {
	let fits: [(Build, &str); 5] = [
		(
			|| {
				img("file:///a")
					.object_fit(ObjectFit::Fill)
					.into_any_element()
			},
			"Set(ObjectFit(Fill))",
		),
		(
			|| {
				img("file:///a")
					.object_fit(ObjectFit::Contain)
					.into_any_element()
			},
			"Set(ImageSource(\"file:///a\"))]",
		),
		(
			|| {
				img("file:///a")
					.object_fit(ObjectFit::Cover)
					.into_any_element()
			},
			"Set(ObjectFit(Cover))",
		),
		(
			|| {
				img("file:///a")
					.object_fit(ObjectFit::ScaleDown)
					.into_any_element()
			},
			"Set(ObjectFit(ScaleDown))",
		),
		(
			|| {
				img("file:///a")
					.object_fit(ObjectFit::None)
					.into_any_element()
			},
			"Set(ObjectFit(None))",
		),
	];
	for (build, sent) in fits {
		let props = &shown(build)[1];
		assert!(
			props.contains(sent),
			"{props} has {sent}: an image is contained unless it is fitted another way"
		);
	}
}

#[test]
fn an_image_is_sent_where_it_is_kept_before_where_it_is_loaded_from() {
	let policies: [(Build, &str); 4] = [
		(
			|| kept(ImageCachePolicy::MemoryAndDisk),
			"[Set(ImageSource(\"file:///a\"))]",
		),
		(
			|| kept(ImageCachePolicy::Memory),
			"[Set(ImageCachePolicy(Memory)), Set(ImageSource(\"file:///a\"))]",
		),
		(
			|| kept(ImageCachePolicy::Disk),
			"[Set(ImageCachePolicy(Disk)), Set(ImageSource(\"file:///a\"))]",
		),
		(
			|| kept(ImageCachePolicy::None),
			"[Set(ImageCachePolicy(None)), Set(ImageSource(\"file:///a\"))]",
		),
	];
	for (build, sent) in policies {
		let props = &shown(build)[1];
		assert!(props.contains(sent), "{props} has {sent}");
	}
}

fn kept(policy: ImageCachePolicy) -> AnyElement {
	img("file:///a").cache_policy(policy).into_any_element()
}

/// Shows an element the first time it is rendered, and nothing from then on.
struct ShownOnce(Option<AnyElement>);

impl Render for ShownOnce {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.0.take().unwrap_or_else(|| div().into_any_element())
	}
}

#[test]
fn images_in_memory_are_held_for_the_host_for_as_long_as_they_are_shown() {
	// The app holds images of the same bytes once, so no other test may show one of these.
	let encoded = Arc::new(Image::from_bytes(ImageFormat::Png, b"a held cat".to_vec()));
	let decoded = Arc::new(RenderImage::new(vec![Frame::new(RgbaImage::new(1, 1))]));
	let inline = Arc::new(Image::from_bytes(ImageFormat::Png, b"a held dog".to_vec()));
	let (held_encoded, held_decoded, held_inline) = (
		Arc::downgrade(&encoded),
		Arc::downgrade(&decoded),
		Arc::downgrade(&inline),
	);
	let held = || {
		[
			held_encoded.strong_count(),
			held_decoded.strong_count(),
			held_inline.strong_count(),
		]
		.map(|count| count > 0)
	};
	let dog = InlineImage::new(inline, size(px(20.), px(20.)));
	let element = div()
		.child(img(encoded))
		.child(img(decoded))
		.child(StyledText::new(":dog:").with_inline_images([(0..5, dog)]))
		.into_any_element();
	let mut app = TestApp::new();
	let view = app.update(|cx| {
		let view = cx.new(|_| ShownOnce(Some(element)));
		let root = view.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		view
	});
	let ops = batches::batches(&mut app).concat().join("\n");
	assert_eq!(ops.matches("\"gpui-image:").count(), 3, "{ops}");
	assert_eq!(held(), [true; 3]);

	app.update(|cx| view.update(cx, |_, cx| cx.notify()));
	assert_eq!(held(), [false; 3]);
}

#[test]
fn an_image_at_a_path_is_sent_it_as_a_file_uri() {
	let ops = shown(|| img(PathBuf::from("/data/my cat #1.png")).into_any_element());
	assert_eq!(
		ops[1],
		"SetProps { node: NodeId(0), props: [Set(ImageSource(\"file:///data/my%20cat%20%231.png\"))] }"
	);
}

#[test]
fn an_image_at_a_path_that_is_not_absolute_is_sent_no_source() {
	let ops = shown(|| img(Path::new("cat.png")).into_any_element());
	assert_eq!(ops, [
		"Create { node: NodeId(0), kind: Image }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn an_image_whose_source_is_given_another_way_that_the_host_loads_alike_is_sent_nothing() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		img(SharedUri::from("file:///data/cat.png")).into_any_element()
	});
	app.take_batches();

	support::show(&mut app, &screen, || {
		img(Path::new("/data/cat.png")).into_any_element()
	});
	assert_eq!(batches::batches(&mut app), Vec::<Vec<String>>::new());
}

/// The assets of an app that has an image of a cat and no other.
struct Cat;

impl AssetSource for Cat {
	fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
		Ok((path == "images/cat.png").then_some(Cow::Borrowed(b"a cat")))
	}

	fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
		Ok(vec![])
	}
}

#[test]
fn an_embedded_image_is_loaded_from_the_app_s_assets_into_its_memory() {
	let mut app = TestApp::with_assets(Cat);
	support::open(&mut app, || {
		div()
			.child(img("images/cat.png"))
			.child(img("images/dog.png"))
			.into_any_element()
	});
	let ops = batches::batches(&mut app).concat().join("\n");
	let cat = Image::from_bytes(ImageFormat::Png, b"a cat".to_vec());
	let source = format!("ImageSource(\"gpui-image:encoded/{:x}\")", cat.id());
	assert!(ops.contains(&source), "{ops}");
	assert_eq!(
		ops.matches("ImageSource").count(),
		1,
		"an asset that the app does not have is nowhere: {ops}"
	);
}

/// A text whose first letter has the style `highlight`.
fn highlighted(highlight: HighlightStyle) -> AnyElement {
	div()
		.child(StyledText::new("cat").with_highlights([(0..1, highlight)]))
		.into_any_element()
}

/// A canvas of 40 by 30 that `paint` draws in.
fn painted(paint: fn(Bounds<Pixels>, &mut Window)) -> AnyElement {
	canvas(
		|_, _, _| (),
		move |bounds, (), window, _| paint(bounds, window),
	)
	.w(px(40.))
	.h(px(30.))
	.into_any_element()
}

#[test]
fn an_embedded_image_is_loaded_for_a_brush_a_text_and_a_canvas_too() {
	const CAT: &str = "images/cat.png";
	let places: [(&str, Build); 7] = [
		("a background", || {
			div().bg(Brush::image(CAT)).into_any_element()
		}),
		("a border", || {
			div()
				.border_1()
				.border_brush(Brush::image(CAT))
				.into_any_element()
		}),
		("a text", || {
			div()
				.text_brush(Brush::image(CAT))
				.child("cat")
				.into_any_element()
		}),
		("a part of a text", || {
			highlighted(HighlightStyle {
				brush: Some(Brush::image(CAT)),
				..HighlightStyle::default()
			})
		}),
		("an image in a text", || {
			let image = InlineImage::new(CAT, size(px(20.), px(20.)));
			StyledText::new("a cat")
				.with_inline_images([(0..1, image)])
				.into_any_element()
		}),
		("a path of a canvas", || {
			painted(|bounds, window| {
				let mut path = PathBuilder::fill();
				path.add_polygon(
					&[bounds.origin, bounds.top_right(), bounds.bottom_right()],
					true,
				);
				let path = path.build().expect("a triangle's corners are finite");
				window.paint_path_brush(path, &Brush::image(CAT));
			})
		}),
		("an image of a canvas", || {
			painted(|bounds, window| {
				window.paint_image_source(bounds, Corners::default(), CAT, ObjectFit::Fill, false);
			})
		}),
	];
	let cat = Image::from_bytes(ImageFormat::Png, b"a cat".to_vec());
	let uri = format!("gpui-image:encoded/{:x}", cat.id());
	for (place, build) in places {
		let mut app = TestApp::with_assets(Cat);
		support::open(&mut app, build);
		let ops = batches::batches(&mut app).concat().join("\n");
		assert!(ops.contains(&uri), "{place}: {ops}");
	}
}

#[test]
fn a_pressed_border_shows_its_color_over_an_embedded_image() {
	let mut app = TestApp::with_assets(Cat);
	support::open(&mut app, || {
		div()
			.id("pressed")
			.border_1()
			.border_brush(Brush::image("images/cat.png"))
			.active(|style| style.border_color(green()))
			.into_any_element()
	});
	let ops = batches::batches(&mut app).concat().join("\n");
	assert!(ops.contains("Set(Pressed([BorderColor("), "{ops}");
}

#[test]
fn an_image_is_sent_its_request_before_its_source() {
	let ops = shown(|| {
		img("https://example.com/cat.png")
			.headers([("Authorization", "Bearer token")])
			.request_options("com.example.size", &[64, 48])
			.retry_key(2)
			.into_any_element()
	});
	assert_eq!(
		ops[1],
		r#"SetProps { node: NodeId(0), props: [Set(ImageRequest("{\"headers\":[[\"Authorization\",\"Bearer token\"]],\"options\":{\"com.example.size\":[64,48]},\"retry_key\":2}")), Set(ImageSource("https://example.com/cat.png"))] }"#
	);
}

/// An image of a cat that records how each load of its image ended.
struct Recorded(Rc<RefCell<Vec<ImageLoadEvent>>>);

impl Render for Recorded {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let ended = Rc::clone(&self.0);
		img("file:///cat.png").on_load(move |event, _, _| ended.borrow_mut().push(event.clone()))
	}
}

#[test]
fn an_image_s_listener_is_told_how_each_load_of_its_image_ended() {
	let ended = Rc::new(RefCell::new(Vec::new()));
	let mut app = TestApp::new();
	app.update(|cx| {
		let ended = Rc::clone(&ended);
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Recorded(ended))
		})
		.expect("the app has no window yet");
	});
	let ops = batches::batches(&mut app).concat();
	assert!(ops[1].contains("Set(ReportsImageLoad(true))"), "{ops:?}");

	let loaded = ImageLoadEvent::Loaded {
		size: size(DevicePixels(64), DevicePixels(48)),
	};
	let failed = ImageLoadEvent::Failed {
		error: "HTTP 404".into(),
	};
	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Loading);
	app.image_load_ended(NodeId(0), "file:///cat.png", loaded.clone());
	app.image_load_ended(NodeId(0), "file:///dog.png", failed.clone());
	app.image_load_ended(NodeId(0), "file:///cat.png", failed.clone());
	assert_eq!(
		*ended.borrow(),
		[loaded, failed],
		"neither a load that goes on nor one of another source has ended"
	);
}

#[test]
fn a_string_is_a_uri_if_it_starts_with_a_scheme() {
	let uri = |uri: &'static str| ImageSource::Resource(Resource::Uri(SharedUri::from(uri)));
	let embedded = |path: &'static str| ImageSource::Resource(Resource::Embedded(path.into()));
	let cases = [
		(
			"https://example.com/cat.png",
			uri("https://example.com/cat.png"),
		),
		("/data/cat.png", embedded("/data/cat.png")),
		("cat.png", embedded("cat.png")),
		("images/cat.png", embedded("images/cat.png")),
		("images/cat:1.png", embedded("images/cat:1.png")),
		(
			"file:///android_asset/cat.png",
			uri("file:///android_asset/cat.png"),
		),
	];
	for (string, source) in cases {
		assert_eq!(ImageSource::from(string), source);
		assert_eq!(ImageSource::from(string.to_owned()), source);
		assert_eq!(ImageSource::from(SharedString::from(string)), source);
	}
}

#[test]
fn a_shared_uri_is_a_uri_whatever_it_holds() {
	let ops = shown(|| img(SharedUri::from("file:///android_asset/cat.png")).into_any_element());
	assert_eq!(
		ops[1],
		"SetProps { node: NodeId(0), props: [Set(ImageSource(\"file:///android_asset/cat.png\"))] }"
	);
}

#[test]
fn a_path_is_a_path_however_it_is_given() {
	let path = ImageSource::Resource(Resource::Path(Arc::from(Path::new("cat.png"))));
	assert_eq!(ImageSource::from(Path::new("cat.png")), path);
	assert_eq!(ImageSource::from(PathBuf::from("cat.png")), path);
	assert_eq!(
		ImageSource::from(Arc::<Path>::from(Path::new("cat.png"))),
		path
	);
}

#[test]
fn an_image_that_shows_a_part_of_its_image_is_sent_the_part_after_its_source() {
	let ops = shown(|| {
		img("https://example.com/sprites.png")
			.source_rect(Bounds::new(
				point(DevicePixels(-4), DevicePixels(16)),
				size(DevicePixels(32), DevicePixels(8)),
			))
			.into_any_element()
	});
	assert_eq!(
		ops[1],
		"SetProps { node: NodeId(0), props: [Set(ImageSource(\"https://example.com/sprites.png\")), \
		 Set(ImageSourceRect(Some(SourceRect { x: -4, y: 16, width: 32, height: 8 })))] }"
	);
}

#[test]
fn an_image_that_shows_all_of_its_image_again_resets_its_part() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		img("https://example.com/sprites.png")
			.source_rect(Bounds::new(
				point(DevicePixels(0), DevicePixels(0)),
				size(DevicePixels(16), DevicePixels(16)),
			))
			.into_any_element()
	});
	app.take_batches();

	support::show(&mut app, &screen, || {
		img("https://example.com/sprites.png").into_any_element()
	});
	assert_eq!(batches::batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(ImageSourceRect)] }"
	]]);
}

#[test]
fn an_image_that_is_shown_another_way_keeps_its_node() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		img("https://example.com/cat.png")
			.object_fit(ObjectFit::Cover)
			.grayscale(true)
			.into_any_element()
	});
	app.take_batches();

	support::show(&mut app, &screen, || {
		img("https://example.com/dog.png").into_any_element()
	});
	assert_eq!(batches::batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(ImageSource(\"https://example.com/dog.png\")), \
		 Reset(ObjectFit), Reset(Grayscale)] }"
	]]);

	support::show(&mut app, &screen, || {
		img("images/dog.png").into_any_element()
	});
	assert_eq!(
		batches::batches(&mut app),
		[["SetProps { node: NodeId(0), props: [Reset(ImageSource)] }"]],
		"an embedded image has no source"
	);
}

/// An image of a cat with a text in its place while it loads and another if it cannot be.
fn replaced(uri: &'static str) -> AnyElement {
	img(uri)
		.with_loading(|| "loading".into_any_element())
		.with_fallback(|| "no cat".into_any_element())
		.into_any_element()
}

#[test]
fn an_image_holds_what_takes_its_place_until_it_is_loaded() {
	let mut app = TestApp::new();
	support::open(&mut app, || replaced("file:///cat.png"));
	assert_eq!(
		batches::batches(&mut app),
		[[
			"Create { node: NodeId(0), kind: Image }",
			"SetProps { node: NodeId(0), props: [Set(ImageSource(\"file:///cat.png\")), \
			 Set(ReportsImageLoad(true))] }",
			"SetRoot { node: NodeId(0) }",
		]],
		"nothing takes the place of an image that may be loaded in no time"
	);

	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Loading);
	assert_eq!(batches::batches(&mut app), [[
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"loading\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]]);

	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Loading);
	assert_eq!(batches::batches(&mut app), Vec::<Vec<String>>::new());

	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Failed);
	assert_eq!(batches::batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"no cat\"))] }"
	]]);

	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Loaded);
	assert_eq!(batches::batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
	]]);
}

#[test]
fn a_view_is_not_rendered_again_for_an_image_that_nothing_took_the_place_of() {
	struct Counted(Rc<Cell<u32>>);

	impl Render for Counted {
		fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
			self.0.set(self.0.get() + 1);
			replaced("file:///cat.png")
		}
	}

	let renders = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	app.update(|cx| {
		let renders = Rc::clone(&renders);
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Counted(renders))
		})
		.expect("the app has no window yet");
	});

	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Loaded);
	assert_eq!(renders.get(), 1);
	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Failed);
	assert_eq!(renders.get(), 2);
}

#[test]
fn an_image_that_is_given_another_source_loses_what_took_its_place() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || replaced("file:///cat.png"));
	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Failed);
	app.take_batches();

	support::show(&mut app, &screen, || replaced("file:///dog.png"));
	assert_eq!(batches::batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(ImageSource(\"file:///dog.png\"))] }",
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
	]]);

	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Failed);
	assert_eq!(
		batches::batches(&mut app),
		Vec::<Vec<String>>::new(),
		"a report of the source that the image had is dropped"
	);
}

#[test]
fn an_image_that_the_host_is_given_nowhere_to_load_from_shows_its_fallback_at_once() {
	let ops = shown(|| replaced("images/cat.png"));
	assert!(
		ops.contains(&"SetProps { node: NodeId(1), props: [Set(Text(\"no cat\"))] }".to_owned()),
		"{ops:?}"
	);
}

#[test]
fn a_host_that_attaches_later_is_given_what_takes_the_place_of_an_image() {
	let mut app = TestApp::new();
	support::open(&mut app, || replaced("file:///cat.png"));
	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Failed);
	app.take_batches();

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(batches::batches(&mut app).concat()[..5], [
		"Create { node: NodeId(0), kind: Image }",
		"SetProps { node: NodeId(0), props: [Set(ImageSource(\"file:///cat.png\")), \
			 Set(ReportsImageLoad(true))] }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"no cat\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]);

	app.image_load(NodeId(0), "file:///cat.png", ImageLoad::Loaded);
	assert_eq!(batches::batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
	]]);
}

#[test]
fn images_with_ids_keep_their_nodes_when_they_change_places() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.child(img("file:///cat.png").id("cat").grayscale(true))
			.child(img("file:///dog.png").id("dog"))
			.into_any_element()
	});
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.child(img("file:///dog.png").id("dog"))
			.child(img("file:///cat.png").id("cat").grayscale(true))
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [NodeId(2), NodeId(1)] }"
	]]);
}

#[test]
fn an_image_with_an_id_is_clicked() {
	let clicks = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	app.update(|cx| {
		let clicks = Rc::clone(&clicks);
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Clicked(clicks))
		})
		.expect("the app has no window yet");
	});
	let ops = batches::batches(&mut app).concat();
	assert_eq!(
		ops[1],
		"SetProps { node: NodeId(0), props: [Set(Clickable(true)), Set(ImageSource(\"file:///cat.png\"))] }"
	);

	app.click(NodeId(0));
	assert_eq!(clicks.get(), 1);
}

/// An image that counts the clicks on it.
struct Clicked(Rc<Cell<u32>>);

impl Render for Clicked {
	fn render(&mut self, _window: &mut gpui::Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let clicks = Rc::clone(&self.0);
		img("file:///cat.png")
			.id("cat")
			.on_click(move |_, _, _| clicks.set(clicks.get() + 1))
	}
}
