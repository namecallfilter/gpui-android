use gpui::prelude::*;
use gpui::{AnyView, App, Div, ReadGlobal, Rgba, Window, div, px};
use gpui_android_components::{ColorScheme, Theme};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Colors",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Swatches).into()
}

struct Swatches;

impl Render for Swatches {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		div().children(roles(&scheme).map(|(name, color)| swatch(name, color)))
	}
}

fn swatch(name: &'static str, color: Rgba) -> Div {
	div()
		.flex()
		.items_center()
		.gap_x(px(8.))
		.pt(px(8.))
		.child(div().flex_none().size(px(24.)).bg(color))
		.child(name)
}

fn roles(scheme: &ColorScheme) -> [(&'static str, Rgba); 48] {
	[
		("primary", scheme.primary),
		("on_primary", scheme.on_primary),
		("primary_container", scheme.primary_container),
		("on_primary_container", scheme.on_primary_container),
		("inverse_primary", scheme.inverse_primary),
		("secondary", scheme.secondary),
		("on_secondary", scheme.on_secondary),
		("secondary_container", scheme.secondary_container),
		("on_secondary_container", scheme.on_secondary_container),
		("tertiary", scheme.tertiary),
		("on_tertiary", scheme.on_tertiary),
		("tertiary_container", scheme.tertiary_container),
		("on_tertiary_container", scheme.on_tertiary_container),
		("background", scheme.background),
		("on_background", scheme.on_background),
		("surface", scheme.surface),
		("on_surface", scheme.on_surface),
		("surface_variant", scheme.surface_variant),
		("on_surface_variant", scheme.on_surface_variant),
		("surface_tint", scheme.surface_tint),
		("inverse_surface", scheme.inverse_surface),
		("inverse_on_surface", scheme.inverse_on_surface),
		("error", scheme.error),
		("on_error", scheme.on_error),
		("error_container", scheme.error_container),
		("on_error_container", scheme.on_error_container),
		("outline", scheme.outline),
		("outline_variant", scheme.outline_variant),
		("scrim", scheme.scrim),
		("surface_bright", scheme.surface_bright),
		("surface_container", scheme.surface_container),
		("surface_container_high", scheme.surface_container_high),
		(
			"surface_container_highest",
			scheme.surface_container_highest,
		),
		("surface_container_low", scheme.surface_container_low),
		("surface_container_lowest", scheme.surface_container_lowest),
		("surface_dim", scheme.surface_dim),
		("primary_fixed", scheme.primary_fixed),
		("primary_fixed_dim", scheme.primary_fixed_dim),
		("on_primary_fixed", scheme.on_primary_fixed),
		("on_primary_fixed_variant", scheme.on_primary_fixed_variant),
		("secondary_fixed", scheme.secondary_fixed),
		("secondary_fixed_dim", scheme.secondary_fixed_dim),
		("on_secondary_fixed", scheme.on_secondary_fixed),
		(
			"on_secondary_fixed_variant",
			scheme.on_secondary_fixed_variant,
		),
		("tertiary_fixed", scheme.tertiary_fixed),
		("tertiary_fixed_dim", scheme.tertiary_fixed_dim),
		("on_tertiary_fixed", scheme.on_tertiary_fixed),
		(
			"on_tertiary_fixed_variant",
			scheme.on_tertiary_fixed_variant,
		),
	]
}
