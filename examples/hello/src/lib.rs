//! A gpui-native starter: a greeting in Material 3 Expressive, in the system's colors, light or
//! dark as the system is, with a button that says hello and counts how many times it has.

use gpui::components::{Button, ButtonSize, Theme, TypeStyleExt};
use gpui::material_symbols::{MaterialSymbols, SEND};
use gpui::native::{SafeAreaElement, SystemBarIcons, WindowExt};
use gpui::prelude::*;
use gpui::{
	App, Application, ReadGlobal, Result, Window, WindowAppearance, WindowHandle, WindowOptions,
	div, px,
};

#[gpui::native::main]
fn main() {
	Application::new().with_assets(MaterialSymbols).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug, Default)]
pub struct Hello {
	hellos: u32,
}

impl Render for Hello {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		// The screen draws under the system bars, so their icons must show on its surface.
		let icons = match window.appearance() {
			WindowAppearance::Light | WindowAppearance::VibrantLight => SystemBarIcons::Dark,
			WindowAppearance::Dark | WindowAppearance::VibrantDark => SystemBarIcons::Light,
		};
		window.set_status_bar_icons(icons);
		window.set_navigation_bar_icons(icons);

		let theme = Theme::global(cx);
		let colors = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let say_hello = Button::filled("say-hello", "Say hello")
			.icon(SEND.svg())
			.button_size(ButtonSize::Medium)
			.on_click(cx.listener(|hello, _, _, cx| {
				hello.hellos += 1;
				cx.notify();
			}));
		let count = div()
			.p(px(24.))
			.rounded(theme.shapes.extra_large)
			.bg(colors.primary_container)
			.text_color(colors.on_primary_container)
			.child("Hellos said")
			.child(
				div()
					.type_style(type_scale.display_large)
					.child(self.hellos.to_string()),
			);
		let content = div()
			.flex()
			.flex_col()
			.items_center()
			.gap(px(24.))
			// Centers the content while it fits on the screen, which scrolls once it does not.
			.m_auto()
			.p(px(24.))
			.child(
				div()
					.type_style(type_scale.display_small)
					.child("Hello, world!"),
			)
			.child(
				div()
					.text_color(colors.on_surface_variant)
					.child("Edit src/lib.rs to make it yours."),
			)
			.child(count)
			.child(say_hello);
		div()
			.id("screen")
			.flex()
			.flex_col()
			.size_full()
			.overflow_y_scroll()
			.safe_area_padding()
			.bg(colors.surface)
			.text_color(colors.on_surface)
			.text_center()
			.type_style(type_scale.body_large)
			.child(content)
	}
}

/// Gives the app Material's expressive theme in the system's colors, and opens its window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Hello>> {
	Theme::set(Theme::default(), cx);
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Hello::default())
	})
}
