//! SVG icons scaled to the widths of their elements, in their colors, and icons that a touch
//! changes, a symbol of `gpui::material_symbols`, and icons in their own colors or fitted to their
//! elements another way. The icons are built into the example's library.

use std::borrow::Cow;

use gpui::android::{SafeAreaElement, SvgElement};
use gpui::material_symbols::ADD;
use gpui::prelude::*;
use gpui::{
	App, Application, AssetSource, Div, ObjectFit, Result, SharedString, Svg, Window, WindowHandle,
	WindowOptions, div, px, rgb, svg, white,
};

const HALF: &str = "icons/half.svg";

const TALL: &str = "icons/tall.svg";

const COLORS: &str = "icons/colors.svg";

const MISSING: &str = "icons/missing.svg";

const NOT_AN_SVG: &str = "icons/not-an-svg.txt";

const ICONS: [(&str, &str); 4] = [
	(HALF, include_str!("../assets/icons/half.svg")),
	(TALL, include_str!("../assets/icons/tall.svg")),
	(COLORS, include_str!("../assets/icons/colors.svg")),
	(NOT_AN_SVG, include_str!("../assets/icons/not-an-svg.txt")),
];

/// The example's icons.
#[derive(Debug)]
pub struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		let icon = ICONS.iter().find(|(icon, _)| *icon == path);
		let document = icon.map(|(_, document)| *document);
		Ok(document.map(|document| Cow::Borrowed(document.as_bytes())))
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		let icons = ICONS.iter().filter(|(icon, _)| icon.starts_with(path));
		Ok(icons.map(|(icon, _)| SharedString::from(*icon)).collect())
	}
}

#[gpui::android::main]
fn main() {
	Application::new().with_assets(Icons).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Screen {
	clicks: u32,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let click = cx.listener(|screen: &mut Self, _, _, cx| {
			screen.clicks += 1;
			cx.notify();
		});
		let even = self.clicks.is_multiple_of(2);
		let clicked = if even {
			icon(HALF).size(px(40.)).text_color(rgb(0xff_0000))
		} else {
			icon(HALF).w(px(80.)).h(px(40.)).text_color(rgb(0x00_00ff))
		};
		let (swapped, recolored) = if even {
			(HALF, rgb(0xff_0000))
		} else {
			(TALL, rgb(0x00_00ff))
		};
		div()
			.size_full()
			.safe_area_padding()
			.bg(white())
			.child(row([
				icon(HALF).size(px(40.)).text_color(rgb(0xff_0000)),
				icon(HALF).w(px(80.)).h(px(40.)).text_color(rgb(0xff_0000)),
				icon(TALL).size(px(40.)).text_color(rgb(0xff_0000)),
				icon(HALF).size(px(40.)),
				icon(MISSING).size(px(40.)).text_color(rgb(0xff_0000)),
				icon(NOT_AN_SVG).size(px(40.)).text_color(rgb(0xff_0000)),
			]))
			.child(
				div()
					.flex()
					.child(row([
						icon(swapped).size(px(40.)).text_color(rgb(0xff_0000)),
						icon(HALF).size(px(40.)).text_color(recolored),
					]))
					.child(div().p_1().child(clicked.id("click").on_click(click)))
					.child(div().p_1().child(format!("Clicked {}", self.clicks))),
			)
			.child(row([
				icon(TALL)
					.size(px(40.))
					.text_color(rgb(0xff_0000))
					.overflow_hidden(),
				ADD.svg().size(px(40.)).text_color(rgb(0xff_0000)),
			]))
			.child(row([
				icon(COLORS).size(px(40.)).preserve_colors(),
				icon(COLORS)
					.size(px(40.))
					.preserve_colors()
					.object_fit(ObjectFit::Fill),
				icon(HALF)
					.size(px(40.))
					.text_color(rgb(0xff_0000))
					.object_fit(ObjectFit::Cover),
			]))
	}
}

fn icon(path: &'static str) -> Svg {
	svg().path(path)
}

fn row<const N: usize>(icons: [Svg; N]) -> Div {
	div()
		.flex()
		.children(icons.map(|icon| div().p_1().child(icon)))
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Screen { clicks: 0 })
	})
}
