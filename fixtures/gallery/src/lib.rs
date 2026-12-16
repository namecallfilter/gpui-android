//! Material 3 theme and component gallery fixture.
//!
//! Switches between baseline and system color schemes, displays each component section in a
//! scrollable tab row, and updates system bar icon polarity with window appearance.

use std::borrow::Cow;

use gpui::native::{SafeAreaElement, SystemBarIcons, WindowExt};
use gpui::prelude::*;
use gpui::{
	AnyView, App, Application, AssetSource, Div, ElementId, ReadGlobal, Result, SharedString,
	Subscription, Window, WindowAppearance, WindowHandle, WindowOptions, div, px,
};
use gpui_native_components::{ColorScheme, Colors, Theme, TypeStyleExt};

#[gpui::native::main]
fn main() {
	Application::new().with_assets(Icons).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

mod badges;
mod bottom_sheets;
mod button_groups;
mod button_sizes;
mod buttons;
mod cards;
mod carousels;
mod checkboxes;
mod chips;
mod colors;
mod date_pickers;
mod dialogs;
mod dividers;
mod exposed_dropdown_menus;
mod fab_menus;
mod fabs;
mod icon_buttons;
mod linear_progress;
mod list_items;
mod loading;
mod menus;
mod morphs;
mod navigation_bars;
mod navigation_drawers;
mod navigation_rails;
mod navigator;
mod outlined_text_fields;
mod progress;
mod radio_buttons;
mod range_sliders;
mod search_bars;
mod shapes;
mod side_sheets;
mod sliders;
mod snackbars;
mod split_buttons;
mod switches;
mod tabs;
mod text_fields;
mod time_pickers;
mod toggle_buttons;
mod toolbars;
mod tooltips;
mod top_app_bars;
mod type_styles;
mod wavy_progress;

const SECTIONS: &[Section] = &[
	colors::SECTION,
	type_styles::SECTION,
	shapes::SECTION,
	morphs::SECTION,
	buttons::SECTION,
	button_groups::SECTION,
	split_buttons::SECTION,
	toggle_buttons::SECTION,
	icon_buttons::SECTION,
	button_sizes::SECTION,
	fabs::SECTION,
	progress::SECTION,
	linear_progress::SECTION,
	wavy_progress::SECTION,
	loading::SECTION,
	dividers::SECTION,
	badges::SECTION,
	list_items::SECTION,
	chips::SECTION,
	cards::SECTION,
	carousels::SECTION,
	checkboxes::SECTION,
	radio_buttons::SECTION,
	switches::SECTION,
	sliders::SECTION,
	range_sliders::SECTION,
	text_fields::SECTION,
	outlined_text_fields::SECTION,
	search_bars::SECTION,
	tabs::SECTION,
	navigation_bars::SECTION,
	navigation_rails::SECTION,
	navigation_drawers::SECTION,
	toolbars::SECTION,
	top_app_bars::SECTION,
	dialogs::SECTION,
	bottom_sheets::SECTION,
	side_sheets::SECTION,
	fab_menus::SECTION,
	menus::SECTION,
	exposed_dropdown_menus::SECTION,
	date_pickers::SECTION,
	time_pickers::SECTION,
	snackbars::SECTION,
	tooltips::SECTION,
	navigator::SECTION,
];

const ICONS: [(&str, &str); 12] = [
	("icons/add.svg", include_str!("../assets/icons/add.svg")),
	(
		"icons/arrow_down.svg",
		include_str!("../assets/icons/arrow_down.svg"),
	),
	(
		"icons/arrow_drop_down.svg",
		include_str!("../assets/icons/arrow_drop_down.svg"),
	),
	(
		"icons/arrow_left.svg",
		include_str!("../assets/icons/arrow_left.svg"),
	),
	(
		"icons/arrow_right.svg",
		include_str!("../assets/icons/arrow_right.svg"),
	),
	("icons/close.svg", include_str!("../assets/icons/close.svg")),
	(
		"icons/date_range.svg",
		include_str!("../assets/icons/date_range.svg"),
	),
	("icons/edit.svg", include_str!("../assets/icons/edit.svg")),
	("icons/menu.svg", include_str!("../assets/icons/menu.svg")),
	(
		"icons/search.svg",
		include_str!("../assets/icons/search.svg"),
	),
	(
		"icons/visibility.svg",
		include_str!("../assets/icons/visibility.svg"),
	),
	(
		"icons/visibility_off.svg",
		include_str!("../assets/icons/visibility_off.svg"),
	),
];

/// The app's assets: its icons.
#[derive(Debug)]
pub struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		let icon = ICONS.iter().find(|(icon, _)| *icon == path);
		Ok(icon.map(|(_, document)| Cow::Borrowed(document.as_bytes())))
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		let icons = ICONS.iter().filter(|(icon, _)| icon.starts_with(path));
		Ok(icons.map(|(icon, _)| SharedString::from(*icon)).collect())
	}
}

struct Section {
	name: &'static str,
	view: fn(&mut Window, &mut App) -> AnyView,
}

fn labelled(control: impl IntoElement, label: &'static str) -> Div {
	div()
		.flex()
		.items_center()
		.gap_x(px(8.))
		.child(control)
		.child(label)
}

/// The app's one screen.
#[derive(Debug)]
pub struct Gallery {
	chosen: usize,
	shown: AnyView,
	_appearance: Subscription,
}

impl Gallery {
	// Recreate the section even when re-selecting it so device tests start from a fresh state.
	fn choose(&mut self, chosen: usize, window: &mut Window, cx: &mut Context<Self>) {
		self.chosen = chosen;
		self.shown = (SECTIONS[chosen].view)(window, cx);
		cx.notify();
	}
}

impl Render for Gallery {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let button = |id: ElementId, label: &'static str| {
			div()
				.id(id)
				.px(px(24.))
				.py(px(10.))
				.rounded_full()
				.bg(scheme.primary)
				.text_color(scheme.on_primary)
				.type_style(typography.label_large)
				.child(label)
		};
		let sets = SECTIONS.iter().enumerate().map(|(index, section)| {
			button(("set", index).into(), section.name)
				.when(index != self.chosen, |button| {
					button
						.bg(scheme.secondary_container)
						.text_color(scheme.on_secondary_container)
				})
				.on_click(cx.listener(move |gallery, _, window, cx| {
					gallery.choose(index, window, cx);
				}))
		});
		div()
			.id("gallery")
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(scheme.surface)
			.text_color(scheme.on_surface)
			.type_style(typography.body_medium)
			.child(
				div()
					.flex()
					.gap_x(px(8.))
					.child(
						button("baseline".into(), "Baseline colors").on_click(|_, _, cx| {
							let colors = Colors::custom(ColorScheme::light(), ColorScheme::dark());
							Theme::set(
								Theme {
									colors,
									..Theme::default()
								},
								cx,
							);
						}),
					)
					.child(
						button("system".into(), "System colors")
							.on_click(|_, _, cx| Theme::set(Theme::default(), cx)),
					),
			)
			.child(
				div()
					.id("sets")
					.flex()
					.flex_none()
					.gap_x(px(8.))
					.overflow_x_scroll()
					.children(sets),
			)
			.child(
				div()
					.id(("body", self.chosen))
					.flex_grow_1()
					.overflow_y_scroll()
					.child(self.shown.clone()),
			)
	}
}

/// Gives the app Material's expressive theme with the system's colors, and opens its window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Gallery>> {
	Theme::set(Theme::default(), cx);
	cx.open_window(WindowOptions::default(), |window, cx| {
		follow_appearance(window);
		cx.new(|cx| Gallery {
			chosen: 0,
			shown: (SECTIONS[0].view)(window, cx),
			_appearance: cx.observe_window_appearance(window, |_, window, _| {
				follow_appearance(window);
			}),
		})
	})
}

fn follow_appearance(window: &mut Window) {
	let icons = match window.appearance() {
		WindowAppearance::Light | WindowAppearance::VibrantLight => SystemBarIcons::Dark,
		WindowAppearance::Dark | WindowAppearance::VibrantDark => SystemBarIcons::Light,
	};
	window.set_status_bar_icons(icons);
	window.set_navigation_bar_icons(icons);
}
