//! Image fixture exercising Android assets, HTTP, file-path, in-memory, inline, and animated
//! images across sizing, `ObjectFit`, grayscale, clipping, loading/fallback, prefetching, and
//! parts of an image, an animated image that fills the letters of a word, an image of the app's
//! assets, and one asked for with headers and request options whose loads a listener is told of.

use std::borrow::Cow;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use gpui::android::{
	AppExt, Brush, ImageCachePolicy, ImageElement, ImageLayer, ImageLoadEvent, InlineImage,
	SafeAreaElement, StyledTextExt,
};
use gpui::prelude::*;
use gpui::{
	Anchor, App, Application, AssetSource, Bounds, DevicePixels, Div, FontWeight, HighlightStyle,
	Image, ImageFormat, Img, MouseButton, ObjectFit, RenderImage, Result, SharedString, SharedUri,
	StyledText, Window, WindowHandle, WindowOptions, blue, div, green, img, point, px, size,
	uniform_list, white,
};
use image::{Delay, Frame, Rgba, RgbaImage};

const FLAG: &str = "file:///android_asset/flag.png";

const TALL: &str = "file:///android_asset/tall.png";

const BLINK_GIF: &str = "file:///android_asset/blink.gif";

// Blinks every 500 ms like the others, in frames of 20 ms. The more frames an image shows, the sooner it stops if one of
// them is drawn with no redraw to follow.
const BLINK_WEBP: &str = "file:///android_asset/blink.webp";

const MISSING: &str = "file:///android_asset/missing.png";

// Served by the Android device test (immediately on 8317, on demand on 8318).
const SERVED: &str = "http://127.0.0.1:8317/flag.png";
const SERVED_LATE: &str = "http://127.0.0.1:8318/flag.png";

// Served on 8317 too, and asked for with headers that the device test checks.
const ASKED: &str = "http://127.0.0.1:8317/asked.png";

// Written by the device test; passed via Path::new because it has no scheme.
const SAVED: &str = "/data/data/io.github.namecallfilter.gpui.images/files/flag #1.png";

// Embedded resource paths, which the app's assets have only the first of.
const EMBEDDED: &str = "images/flag.png";
const NOTHING: &str = "images/nothing.png";

const FLAG_PNG: &[u8] = include_bytes!("../../../android/fixtures/src/images/assets/flag.png");

/// The app's assets.
#[derive(Debug)]
pub struct Assets;

impl AssetSource for Assets {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok((path == EMBEDDED).then_some(Cow::Borrowed(FLAG_PNG)))
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		Ok(EMBEDDED
			.starts_with(path)
			.then(|| SharedString::from(EMBEDDED))
			.into_iter()
			.collect())
	}
}

#[gpui::android::main]
fn main() {
	Application::new().with_assets(Assets).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Images {
	clicks: u32,
	presses: u32,
	retries: u64,
	asked: SharedString,
	flag: Arc<Image>,
	blink: Arc<RenderImage>,
}

impl Render for Images {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let click = cx.listener(|images: &mut Self, _, _, cx| {
			images.clicks += 1;
			cx.notify();
		});
		let press = cx.listener(|images: &mut Self, _, _, cx| {
			images.presses += 1;
			cx.prefetch_image(SERVED);
			cx.notify();
		});
		let clicked = || match self.clicks % 3 {
			0 => asset(FLAG),
			1 => asset(TALL),
			_ => img(NOTHING),
		};
		let pressed_twice = self.presses.is_multiple_of(2);
		let pressed = asset(FLAG)
			.size(px(40.))
			.object_fit(if pressed_twice {
				ObjectFit::Contain
			} else {
				ObjectFit::Cover
			})
			.grayscale(!pressed_twice);
		let retry = cx.listener(|images: &mut Self, _, _, cx| {
			images.retries += 1;
			cx.notify();
		});
		let ended = cx.listener(|images: &mut Self, event: &ImageLoadEvent, _, cx| {
			images.asked = match event {
				ImageLoadEvent::Loaded { size } => {
					format!("Loaded {} by {}", size.width.0, size.height.0).into()
				}
				ImageLoadEvent::Failed { .. } => "Failed".into(),
				_ => "Ended".into(),
			};
			cx.notify();
		});
		let asked = img(ASKED)
			.headers([("X-Flag", "red")])
			.request_options("fixture", &"blue")
			.retry_key(self.retries)
			.on_load(ended)
			// A failed image takes no room unless it is sized, and a tap on this one retries it.
			.w(px(40.))
			.h(px(20.));
		let rows = cx.processor(|_: &mut Self, rows: Range<usize>, _, _| {
			let row = |_| div().p_1().child(asset(FLAG));
			rows.map(row).collect::<Vec<_>>()
		});
		div()
			.size_full()
			.safe_area_padding()
			.bg(white())
			.child(row(sizes()))
			.child(row(fits_in_a_square()))
			.child(row(fits_in_other_elements()))
			.child(
				div()
					.flex()
					.child(div().p_1().child(clicked()))
					.child(
						div()
							.p_1()
							.child(clicked().size(px(40.)).id("click").on_click(click)),
					)
					.child(
						div()
							.p_1()
							.child(pressed.on_mouse_down(MouseButton::Left, press)),
					),
			)
			.child(row([
				asset(FLAG)
					.size(px(40.))
					.object_fit(ObjectFit::Cover)
					.overflow_hidden(),
				replaced(),
				img(Arc::clone(&self.flag)),
			]))
			.child(uniform_list("rows", 2, rows).h(px(64.)))
			.child(
				div()
					.id("animated")
					.h(px(64.))
					.overflow_y_scroll()
					.child(row([
						asset(BLINK_GIF),
						asset(BLINK_WEBP),
						img(Arc::clone(&self.blink)),
					]))
					.child(presses(self.presses))
					.child(div().h(px(200.))),
			)
			.child(row(parts()))
			.child(
				div()
					.flex()
					.child(div().p_1().child(img(EMBEDDED)))
					.child(div().p_1().child(asked.id("asked").on_click(retry)))
					.child(div().p_1().child(self.asked.clone())),
			)
	}
}

fn sizes() -> [Img; 7] {
	[
		asset(FLAG),
		asset(FLAG).w(px(80.)),
		asset(FLAG).h(px(10.)),
		asset(FLAG).grayscale(true),
		asset(MISSING),
		img(SERVED),
		img(Path::new(SAVED)),
	]
}

fn fits_in_a_square() -> [Img; 4] {
	[
		asset(FLAG).size(px(40.)).object_fit(ObjectFit::Fill),
		asset(FLAG).size(px(40.)),
		asset(FLAG).size(px(40.)).object_fit(ObjectFit::Cover),
		asset(FLAG).size(px(20.)).object_fit(ObjectFit::None),
	]
}

fn fits_in_other_elements() -> [Img; 3] {
	[
		asset(FLAG).size(px(20.)).object_fit(ObjectFit::ScaleDown),
		asset(FLAG)
			.w(px(60.))
			.h(px(40.))
			.object_fit(ObjectFit::ScaleDown),
		asset(FLAG).w(px(60.)).h(px(40.)),
	]
}

/// Parts of the flag, which is red for its first 10 pixels across and blue for its other 30.
fn parts() -> [Img; 5] {
	let red_and_blue = part(5, 0, 10, 20);
	[
		asset(FLAG).source_rect(red_and_blue),
		asset(FLAG)
			.source_rect(red_and_blue)
			.size(px(40.))
			.object_fit(ObjectFit::Fill),
		asset(FLAG).source_rect(red_and_blue).size(px(20.)),
		asset(FLAG).source_rect(part(30, -10, 20, 20)),
		asset(FLAG).source_rect(part(50, 0, 10, 10)),
	]
}

fn part(x: i32, y: i32, width: i32, height: i32) -> Bounds<DevicePixels> {
	Bounds::new(
		point(DevicePixels(x), DevicePixels(y)),
		size(DevicePixels(width), DevicePixels(height)),
	)
}

fn replaced() -> Img {
	img(SERVED_LATE)
		.cache_policy(ImageCachePolicy::None)
		.with_loading(|| div().w(px(30.)).h(px(20.)).bg(blue()).into_any_element())
		.with_fallback(|| div().size(px(20.)).bg(green()).into_any_element())
}

fn blink() -> RenderImage {
	// RenderImage expects BGRA byte order despite image::Rgba's channel names.
	let frames = [[0, 0, 0xff, 0xff], [0xff, 0, 0, 0xff]].map(|color| {
		let pixels = RgbaImage::from_pixel(40, 20, Rgba(color));
		Frame::from_parts(pixels, 0, 0, Delay::from_numer_denom_ms(500, 1))
	});
	RenderImage::new(Vec::from(frames))
}

fn presses(presses: u32) -> StyledText {
	const BLINK: &str = ":blink:";
	let still = if presses.is_multiple_of(2) {
		FLAG
	} else {
		TALL
	};
	let layer = |uri: &'static str| ImageLayer::new(SharedUri::from(uri), size(px(8.), px(4.)));
	let blink = InlineImage::new(SharedUri::from(BLINK_GIF), size(px(40.), px(20.)))
		.layer(layer(BLINK_WEBP).anchor(Anchor::TopRight))
		.layer(layer(still).anchor(Anchor::BottomLeft));
	let blinking = HighlightStyle {
		font_weight: Some(FontWeight::BLACK),
		brush: Some(Brush::image(SharedUri::from(BLINK_WEBP))),
		..HighlightStyle::default()
	};
	let word = BLINK.len() + 1..BLINK.len() + 8;
	StyledText::new(format!("{BLINK} Pressed {presses}"))
		.with_highlights([(word, blinking)])
		.with_inline_images([(0..BLINK.len(), blink)])
}

fn row<const N: usize>(images: [Img; N]) -> Div {
	div()
		.flex()
		.children(images.map(|image| div().p_1().child(image)))
}

// file:///android_asset/... has no host, so GPUI requires SharedUri rather than &str.
fn asset(uri: &'static str) -> Img {
	img(SharedUri::from(uri))
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Images>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Images {
			clicks: 0,
			presses: 0,
			retries: 0,
			asked: SharedString::from("Not loaded"),
			flag: Arc::new(Image::from_bytes(
				ImageFormat::Png,
				include_bytes!("../../../android/fixtures/src/images/assets/flag.png").to_vec(),
			)),
			blink: Arc::new(blink()),
		})
	})
}
