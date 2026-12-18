use gpui::android::{AccessibleElement, SafeAreaElement};
use gpui::components::{Button, ButtonSize, Theme, TypeStyleExt};
use gpui::material_symbols::SEND;
use gpui::prelude::*;
use gpui::{ReadGlobal, Window, div, px};

#[derive(Debug, Default)]
pub struct Hello {
	hellos: u32,
}

impl Render for Hello {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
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
			.bg(scheme.primary_container)
			.text_color(scheme.on_primary_container)
			.child("Hellos said")
			.child(
				div()
					.test_tag("count")
					.type_style(typography.display_large)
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
					.type_style(typography.display_small)
					.child("Hello, world!"),
			)
			.child(
				div()
					.text_color(scheme.on_surface_variant)
					.child("One screen, drawn by gpui-android and by Jetpack Compose."),
			)
			.child(count)
			.child(say_hello);
		div()
			.id("hello")
			.flex()
			.flex_col()
			.size_full()
			.overflow_y_scroll()
			.safe_area_padding()
			.bg(scheme.surface)
			.text_color(scheme.on_surface)
			.text_center()
			.type_style(typography.body_large)
			.child(content)
	}
}
