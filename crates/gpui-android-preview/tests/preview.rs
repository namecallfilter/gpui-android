//! What a preview draws of an app's screen, and the nodes it finds there.

use std::borrow::Cow;
use std::ops::Range;

use gpui::android::{BlendMode, Environment, SafeAreaElement, StyledExt, SvgElement, overlay};
use gpui::prelude::*;
use gpui::{
	App, AssetSource, Edges, SharedString, Window, WindowOptions, black, div, px, rgb, size, svg,
	uniform_list,
};
use gpui_android_preview::{Preview, Query};
use resvg::tiny_skia::Pixmap;
use resvg::usvg::{Options, Tree};

struct Card;

impl Render for Card {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.flex_col()
			.size_full()
			.p_2()
			.bg(rgb(0x10_2030))
			.child(
				div()
					.p_1()
					.rounded_md()
					.border_2()
					.border_color(rgb(0xff_0000))
					.bg(rgb(0xff_ffff))
					.opacity(0.5)
					.text_color(rgb(0x00_0000))
					.child("Fish & <chips>"),
			)
			.child(div().hidden().bg(rgb(0x00_ff00)).child("Not shown"))
			.child(
				div()
					.size(px(8.))
					.bg(black())
					.blend_mode(BlendMode::DestinationOut),
			)
	}
}

#[test]
fn a_screen_is_drawn_as_an_svg_that_a_renderer_reads() {
	let mut preview = Preview::new(200., 100.);
	preview
		.app()
		.update(|cx| cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Card)))
		.expect("the app has no window yet");

	let svg = preview.svg();

	assert_eq!(
		svg,
		concat!(
			r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" viewBox="0 0 200 100" font-family="sans-serif">"##,
			r##"<g transform="translate(0 0)"><rect x="0" y="0" width="200" height="100" fill="#102030ff"/>"##,
			r##"<g transform="translate(8 8)" opacity="0.5">"##,
			r##"<path d="M6 0H178A6 6 0 0 1 184 6V32A6 6 0 0 1 178 38H6A6 6 0 0 1 0 32V6A6 6 0 0 1 6 0Z" fill="#ffffffff"/>"##,
			r##"<g transform="translate(6 6)">"##,
			r##"<text y="12.944272" dominant-baseline="central" font-size="16" font-weight="400" fill="#000000ff">Fish &amp; &lt;chips&gt;</text>"##,
			"</g>",
			r##"<path d="M6 1H178A5 5 0 0 1 183 6V32A5 5 0 0 1 178 37H6A5 5 0 0 1 1 32V6A5 5 0 0 1 6 1Z" fill="none" stroke="#ff0000ff" stroke-width="2"/>"##,
			"</g></g></svg>\n",
		)
	);
	Tree::from_str(&svg, &Options::default()).expect("the preview writes a well-formed SVG");
}

#[test]
fn a_screen_is_drawn_as_a_png_of_its_size_at_each_scale() {
	let mut preview = counter();

	let png = preview.png(1.);
	let doubled = preview.png(2.);

	assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "{:?}", &png[..8]);
	let image = Pixmap::decode_png(&png).expect("the preview writes a PNG that decodes");
	assert_eq!((image.width(), image.height()), (412, 915));
	let image = Pixmap::decode_png(&doubled).expect("the preview writes a PNG that decodes");
	assert_eq!((image.width(), image.height()), (824, 1830));
}

#[test]
fn a_png_draws_the_text_that_a_tap_changes() {
	let mut preview = counter();
	let before = pixels(&preview.png(1.));

	preview
		.tap_tag("add-one")
		.expect("the button takes the tap");

	let after = pixels(&preview.png(1.));
	let white = |pixel: &[u8]| pixel.iter().all(|&channel| channel == 0xff);
	assert!(
		before.chunks(4).any(white),
		"the counter's text is white, and nothing else on its screen is"
	);
	assert_ne!(
		before, after,
		"the count and the last click are drawn again"
	);
}

#[test]
fn the_tree_has_each_node_where_it_is_drawn() {
	let mut preview = counter();

	let tree = preview.tree().expect("the counter has a window");

	assert_eq!(
		tree.to_string(),
		concat!(
			"Container #0 (0, 0) 412x915\n",
			"  Container #1 (16, 16) 380x49 tag=\"count\"\n",
			"    Text #2 (16, 16) 380x33 \"Count: 0\"\n",
			"  Container #3 (16, 65) 380x58 tag=\"add-one\" clickable\n",
			"    Text #4 (32, 81) 348x26 \"Add one\"\n",
			"  Container #5 (16, 123) 380x66\n",
			"    Container #6 (16, 131) 380x58 tag=\"reset\" clickable\n",
			"      Text #7 (32, 147) 348x26 \"Reset\"\n",
			"  Container #8 (16, 189) 380x42\n",
			"    Text #9 (16, 205) 380x26 \"Last click: none\"\n",
		)
	);
	let add_one = tree
		.find(|node| node.test_tag.as_deref() == Some("add-one"))
		.expect("the counter shows its add-one button");
	assert!(add_one.clickable);
	assert_eq!(add_one.children[0].text.as_deref(), Some("Add one"));
}

#[test]
fn a_click_draws_the_count_it_made() {
	let mut preview = counter();
	assert_eq!(texts(&preview.svg())[0], "Count: 0");

	let app = preview.app();
	let add_one = app
		.find_tag("add-one")
		.expect("the counter shows its add-one button");
	app.click(add_one);

	assert_eq!(texts(&preview.svg())[0], "Count: 1");
}

const CAPTION: &str = "Every text on this screen is an Android view, placed by a layout that runs on the main thread.";

struct Caption;

impl Render for Caption {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().size_full().p_4().child(CAPTION)
	}
}

#[test]
fn a_text_wider_than_the_screen_is_drawn_on_several_lines() {
	let mut preview = Preview::new(200., 600.);
	preview
		.app()
		.update(|cx| cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Caption)))
		.expect("the app has no window yet");

	let svg = preview.svg();

	let lines = texts(&svg);
	assert!(lines.len() > 2, "{lines:?}");
	assert_eq!(lines.join(" "), CAPTION);
}

/// A hundred rows 10 dp tall, more than the app gives a list before it is asked, the first with a
/// menu over it.
struct Feed;

impl Render for Feed {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let rows = |rows: Range<usize>, _: &mut Window, _: &mut App| {
			let row = |row| {
				div()
					.h(px(10.))
					.child(format!("Row {row}"))
					.when(row == 0, |row| row.child(overlay().child("Menu")))
			};
			rows.map(row).collect()
		};
		uniform_list("rows", 100, rows).size_full()
	}
}

#[test]
fn a_list_shows_as_many_rows_as_fill_it() {
	let mut preview = open(200., 100., |_| Feed);

	let rows = (0..10).map(|row| format!("Row {row}"));
	let drawn: Vec<String> = rows.chain(["Menu".to_owned()]).collect();
	assert_eq!(texts(&preview.svg()), drawn, "the menu is drawn above");
	let row = preview
		.find(&Query::Text("Row 1".to_owned()))
		.expect("the list shows its second row");
	assert_eq!(row.bounds.y, 10.);
}

const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2"><rect width="2" height="2" fill="#00ff00"/></svg>"##;

struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
		Ok((path == "icon.svg").then_some(Cow::Borrowed(ICON.as_bytes())))
	}

	fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
		Ok(Vec::new())
	}
}

/// An icon of the app's in red, and a square path in blue.
struct Icon;

impl Render for Icon {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let square = svg().vector_path([0., 0., 1., 1.], "M0 0H1V1H0Z");
		div()
			.flex()
			.size_full()
			.child(
				svg()
					.path("icon.svg")
					.size(px(20.))
					.text_color(rgb(0xff_0000)),
			)
			.child(square.size(px(20.)).text_color(rgb(0x00_00ff)))
	}
}

#[test]
fn an_svg_draws_the_document_of_an_asset_or_its_path() {
	let mut preview = Preview::with_assets(40., 20., Icons);
	preview
		.app()
		.update(|cx| cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Icon)))
		.expect("the app has no window yet");

	let image = Pixmap::decode_png(&preview.png(1.)).expect("the preview writes a PNG");

	let color = |x, y| {
		let pixel = image.pixel(x, y).expect("the pixel is in the image");
		(pixel.red(), pixel.green(), pixel.blue())
	};
	assert_eq!(color(10, 10), (0xff, 0, 0));
	assert_eq!(color(30, 10), (0, 0, 0xff));
}

/// The Ahem font, every glyph of which is a square as large as its size.
static AHEM: &[u8] = include_bytes!("../../../android/fixtures/src/fonts/assets/fonts/Ahem.ttf");

struct Letter;

impl Render for Letter {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.size_full()
			.bg(rgb(0xff_ffff))
			.text_color(rgb(0x00_0000))
			.text_size(px(20.))
			.font_family("Ahem")
			.child("O")
	}
}

#[test]
fn a_png_draws_a_text_in_the_font_of_its_family_once_that_is_added() {
	let mut preview = open(40., 40., |_| Letter);
	let black = |preview: &mut Preview| {
		let pixels = pixels(&preview.png(1.));
		pixels
			.chunks(4)
			.filter(|pixel| pixel[..3] == [0; 3])
			.count()
	};

	let in_roboto = black(&mut preview);
	preview.add_font(AHEM.to_vec());
	let in_ahem = black(&mut preview);

	assert!(in_roboto < 200, "{in_roboto}");
	assert!(in_ahem >= 360, "the square of the O is black: {in_ahem}");
}

/// A text in a node padded by the safe area.
struct Padded;

impl Render for Padded {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id("padded")
			.size_full()
			.safe_area_padding()
			.child("Inside")
	}
}

#[test]
fn a_screen_is_as_large_and_padded_as_its_environment_says() {
	let mut preview = open(200., 100., |_| Padded);

	preview.set_environment({
		let mut environment = Environment::default();
		environment.viewport_size = size(px(300.), px(50.));
		environment.safe_area = Edges {
			top: px(24.),
			..Edges::default()
		};
		environment
	});

	let tree = preview.tree().expect("the app has a window");
	assert_eq!((tree.bounds.width, tree.bounds.height), (300., 50.));
	let text = preview
		.find(&Query::Text("Inside".to_owned()))
		.expect("the screen shows the text");
	assert_eq!(text.bounds.y, 24.);
}

/// Opens a window of the view that `view` makes, on a screen `width` dp wide and `height` dp tall.
fn open<V: Render>(width: f32, height: f32, view: impl FnOnce(&mut Context<V>) -> V) -> Preview {
	let mut preview = Preview::new(width, height);
	preview
		.app()
		.update(|cx| cx.open_window(WindowOptions::default(), |_, cx| cx.new(view)))
		.expect("the app has no window yet");
	preview
}

fn counter() -> Preview {
	let mut preview = Preview::new(412., 915.);
	preview
		.app()
		.update(counter::open)
		.expect("the app has no window yet");
	preview
}

/// The pixels of `png`, four bytes each.
fn pixels(png: &[u8]) -> Vec<u8> {
	let image = Pixmap::decode_png(png).expect("the preview writes a PNG that decodes");
	image.take()
}

fn texts(svg: &str) -> Vec<&str> {
	let ends = svg.match_indices("</text>").map(|(end, _)| end);
	let text = |end| {
		let (_, text) = svg[..end]
			.rsplit_once('>')
			.expect("a text element has a start tag");
		text
	};
	ends.map(text).collect()
}
