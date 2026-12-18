use gpui::android::{Accessibility, AccessibleElement};
use gpui::components::Theme;
use gpui::prelude::*;
use gpui::{App, Div, FontWeight, Pixels, ReadGlobal, Window, div};

pub fn avatar(initials: String, tone: usize, size: Pixels, window: &Window, cx: &App) -> Div {
	let scheme = Theme::global(cx).colors.scheme(window);
	let (container, on) = match tone % 3 {
		0 => (scheme.primary_container, scheme.on_primary_container),
		1 => (scheme.secondary_container, scheme.on_secondary_container),
		_ => (scheme.tertiary_container, scheme.on_tertiary_container),
	};
	div()
		.accessibility(Accessibility::hidden)
		.flex()
		.flex_none()
		.items_center()
		.justify_center()
		.size(size)
		.rounded_full()
		.bg(container)
		.text_color(on)
		.text_size(size * 0.4)
		.font_weight(FontWeight::MEDIUM)
		.child(initials)
}
