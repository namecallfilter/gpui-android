use gpui::android::{
	AccessibleElement, LayoutDirection, RippleElement, Role, SystemBarIcons, WindowExt,
};
use gpui::components::{
	Button, ColorScheme, Colors, ConnectedButtonGroup, DismissRequest, ListItem, ModalBottomSheet,
	SheetState, Switch, Theme, ToggleButton, TypeStyle, TypeStyleExt, Typography,
};
use gpui::prelude::*;
use gpui::{
	App, Div, Entity, Stateful, Subscription, Window, WindowAppearance, div,
	material_symbols as symbols, px,
};

use crate::palette::Seed;
use crate::ui::Ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
	Light,
	Dark,
	System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
	Dynamic,
	Seed(Seed),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextSize {
	Small,
	Default,
	Large,
	Largest,
}

impl TextSize {
	const ALL: [Self; 4] = [Self::Small, Self::Default, Self::Large, Self::Largest];

	fn scale(self) -> f32 {
		match self {
			Self::Small => 0.85,
			Self::Default => 1.,
			Self::Large => 1.15,
			Self::Largest => 1.3,
		}
	}

	fn label(self) -> &'static str {
		match self {
			Self::Small => "85%",
			Self::Default => "100%",
			Self::Large => "115%",
			Self::Largest => "130%",
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Settings {
	pub(crate) mode: Mode,
	pub(crate) source: Source,
	pub(crate) text_size: TextSize,
}

impl Default for Settings {
	fn default() -> Self {
		Self {
			mode: Mode::System,
			source: Source::Dynamic,
			text_size: TextSize::Default,
		}
	}
}

impl Settings {
	pub(crate) fn theme(self, window: &Window) -> Theme {
		let mut typography = Typography::default();
		for (_, style) in type_scale(&mut typography) {
			style.size *= self.text_size.scale();
			style.line_height *= self.text_size.scale();
		}
		Theme {
			colors: self.colors(window),
			typography,
			..Theme::default()
		}
	}

	fn colors(self, window: &Window) -> Colors {
		let (light, dark) = match self.source {
			// The system's own colors follow its palette as the wallpaper changes.
			Source::Dynamic if self.mode == Mode::System => return Colors::system(),
			Source::Dynamic => match window.system_palette() {
				Some(palette) => (
					ColorScheme::dynamic_light(palette),
					ColorScheme::dynamic_dark(palette),
				),
				None => (ColorScheme::expressive_light(), ColorScheme::dark()),
			},
			Source::Seed(seed) => (seed.light(), seed.dark()),
		};
		match self.mode {
			Mode::System => Colors::custom(light, dark),
			Mode::Light => Colors::custom(light.clone(), light),
			Mode::Dark => Colors::custom(dark.clone(), dark),
		}
	}

	fn is_dark(self, window: &Window) -> bool {
		match self.mode {
			Mode::Light => false,
			Mode::Dark => true,
			Mode::System => matches!(
				window.appearance(),
				WindowAppearance::Dark | WindowAppearance::VibrantDark
			),
		}
	}
}

pub(crate) fn type_scale(typography: &mut Typography) -> [(&'static str, &mut TypeStyle); 30] {
	let Typography {
		display_large,
		display_medium,
		display_small,
		headline_large,
		headline_medium,
		headline_small,
		title_large,
		title_medium,
		title_small,
		body_large,
		body_medium,
		body_small,
		label_large,
		label_medium,
		label_small,
		display_large_emphasized,
		display_medium_emphasized,
		display_small_emphasized,
		headline_large_emphasized,
		headline_medium_emphasized,
		headline_small_emphasized,
		title_large_emphasized,
		title_medium_emphasized,
		title_small_emphasized,
		body_large_emphasized,
		body_medium_emphasized,
		body_small_emphasized,
		label_large_emphasized,
		label_medium_emphasized,
		label_small_emphasized,
	} = typography;
	[
		("Display large", display_large),
		("Display medium", display_medium),
		("Display small", display_small),
		("Headline large", headline_large),
		("Headline medium", headline_medium),
		("Headline small", headline_small),
		("Title large", title_large),
		("Title medium", title_medium),
		("Title small", title_small),
		("Body large", body_large),
		("Body medium", body_medium),
		("Body small", body_small),
		("Label large", label_large),
		("Label medium", label_medium),
		("Label small", label_small),
		("Display large emphasized", display_large_emphasized),
		("Display medium emphasized", display_medium_emphasized),
		("Display small emphasized", display_small_emphasized),
		("Headline large emphasized", headline_large_emphasized),
		("Headline medium emphasized", headline_medium_emphasized),
		("Headline small emphasized", headline_small_emphasized),
		("Title large emphasized", title_large_emphasized),
		("Title medium emphasized", title_medium_emphasized),
		("Title small emphasized", title_small_emphasized),
		("Body large emphasized", body_large_emphasized),
		("Body medium emphasized", body_medium_emphasized),
		("Body small emphasized", body_small_emphasized),
		("Label large emphasized", label_large_emphasized),
		("Label medium emphasized", label_medium_emphasized),
		("Label small emphasized", label_small_emphasized),
	]
}

pub(crate) struct ThemeSheet {
	settings: Settings,
	open: bool,
	sheet: Entity<SheetState>,
	_appearance: Subscription,
}

impl ThemeSheet {
	pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let settings = Settings::default();
		apply(settings, window, cx);
		Self {
			settings,
			open: false,
			sheet: cx.new(|cx| SheetState::new(cx).skip_partially_expanded()),
			_appearance: cx.observe_window_appearance(window, |inspector, window, cx| {
				apply(inspector.settings, window, cx);
			}),
		}
	}

	pub(crate) fn show(&mut self, cx: &mut Context<Self>) {
		self.open = true;
		cx.notify();
	}

	fn change(
		&mut self, change: impl FnOnce(&mut Settings), window: &mut Window, cx: &mut Context<Self>,
	) {
		change(&mut self.settings);
		apply(self.settings, window, cx);
		cx.notify();
	}

	fn appearance(&self, ui: &Ui, cx: &Context<Self>) -> Div {
		let modes = [
			(Mode::Light, "Light", symbols::LIGHT_MODE),
			(Mode::Dark, "Dark", symbols::DARK_MODE),
			(Mode::System, "System", symbols::SETTINGS),
		];
		let buttons = modes.map(|(mode, label, icon)| {
			ToggleButton::tonal(label, label, self.settings.mode == mode)
				.icon(icon.svg())
				.flex_1()
				.on_change(cx.listener(move |inspector, _, window, cx| {
					inspector.change(|settings| settings.mode = mode, window, cx);
				}))
		});
		group(ui, "Appearance").child(ConnectedButtonGroup::new().buttons(buttons))
	}

	fn color(&self, ui: &Ui, window: &Window, cx: &Context<Self>) -> Div {
		let dynamic = self.settings.source == Source::Dynamic;
		let supporting = if window.system_palette().is_some() {
			"Colors from your wallpaper"
		} else {
			"No wallpaper colors here: baseline instead"
		};
		let toggle = ListItem::toggleable("dynamic", "Dynamic color", dynamic)
			.leading(ui.icon(symbols::IMAGE))
			.supporting(supporting)
			.trailing(Switch::new("dynamic switch", "Dynamic color", dynamic))
			.on_change(cx.listener(|inspector, dynamic: &bool, window, cx| {
				let source = if *dynamic {
					Source::Dynamic
				} else {
					Source::Seed(Seed::Baseline)
				};
				inspector.change(|settings| settings.source = source, window, cx);
			}));
		let dark = self.settings.is_dark(window);
		let swatches = Seed::ALL.map(|seed| {
			let scheme = if dark { seed.dark() } else { seed.light() };
			let chosen = self.settings.source == Source::Seed(seed);
			swatch(ui, seed, &scheme, chosen).on_click(cx.listener(
				move |inspector, _, window, cx| {
					inspector.change(|settings| settings.source = Source::Seed(seed), window, cx);
				},
			))
		});
		group(ui, "Color").child(toggle).child(
			div()
				.id("seeds")
				.flex()
				.gap_x(px(12.))
				.px(px(4.))
				.overflow_x_scroll()
				.children(swatches),
		)
	}

	fn text_size(&self, ui: &Ui, cx: &Context<Self>) -> Div {
		let buttons = TextSize::ALL.map(|size| {
			ToggleButton::tonal(size.label(), size.label(), self.settings.text_size == size)
				.flex_1()
				.on_change(cx.listener(move |inspector, _, window, cx| {
					inspector.change(|settings| settings.text_size = size, window, cx);
				}))
		});
		group(ui, "Text size").child(ConnectedButtonGroup::new().buttons(buttons))
	}

	fn layout(ui: &Ui, window: &Window) -> Div {
		let direction = match window.layout_direction() {
			LayoutDirection::LeftToRight => "Left to right",
			LayoutDirection::RightToLeft => "Right to left",
		};
		let items = div()
			.flex()
			.flex_col()
			.rounded(ui.shapes.large)
			.overflow_hidden()
			.child(
				ListItem::new("direction", "Layout direction")
					.leading(ui.icon(symbols::LANGUAGE))
					.supporting(format!("{direction}, from the system language"))
					.trailing(ui.caption("System")),
			)
			.child(
				ListItem::new("font-scale", "System font size")
					.leading(ui.icon(symbols::VISIBILITY))
					.supporting(format!(
						"{:.2}x, scales the text size above",
						window.font_scale()
					))
					.trailing(ui.caption("System")),
			);
		group(ui, "Layout").child(items)
	}
}

impl Render for ThemeSheet {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		if !self.open {
			return div();
		}
		let ui = Ui::of(window, cx);
		let dismiss = cx.listener(|inspector, _: &DismissRequest, _, cx| {
			inspector.open = false;
			cx.notify();
		});
		let reset =
			Button::text("reset", "Reset").on_click(cx.listener(|inspector, _, window, cx| {
				inspector.change(|settings| *settings = Settings::default(), window, cx);
			}));
		let content = div()
			.id("theme")
			.flex()
			.flex_col()
			.gap_y(px(24.))
			.min_h(px(0.))
			.px(px(24.))
			.pb(px(24.))
			.overflow_y_scroll()
			.child(
				div()
					.flex()
					.items_center()
					.justify_between()
					.child(
						div()
							.type_style(ui.type_scale.headline_small)
							.text_color(ui.scheme.on_surface)
							.child("Theme"),
					)
					.child(reset),
			)
			.child(self.appearance(&ui, cx))
			.child(self.color(&ui, window, cx))
			.child(self.text_size(&ui, cx))
			.child(Self::layout(&ui, window));
		div().child(
			ModalBottomSheet::new(&self.sheet, dismiss)
				.pane_title("Theme")
				.child(content),
		)
	}
}

fn apply(settings: Settings, window: &mut Window, cx: &mut App) {
	Theme::set(settings.theme(window), cx);
	let icons = if settings.is_dark(window) {
		SystemBarIcons::Light
	} else {
		SystemBarIcons::Dark
	};
	window.set_status_bar_icons(icons);
	window.set_navigation_bar_icons(icons);
}

fn group(ui: &Ui, title: &'static str) -> Div {
	div()
		.flex()
		.flex_col()
		.gap_y(px(12.))
		.child(ui.label(title))
}

fn swatch(ui: &Ui, seed: Seed, scheme: &ColorScheme, chosen: bool) -> Stateful<Div> {
	let circle = div()
		.relative()
		.flex()
		.flex_col()
		.size(px(56.))
		.rounded_full()
		.overflow_hidden()
		.child(div().h_1_2().bg(scheme.primary_container))
		.child(
			div()
				.flex()
				.h_1_2()
				.child(div().w_1_2().bg(scheme.secondary_container))
				.child(div().w_1_2().bg(scheme.tertiary_container)),
		)
		.when(chosen, |circle| {
			circle.child(
				div()
					.absolute()
					.inset_0()
					.flex()
					.items_center()
					.justify_center()
					.child(
						div()
							.flex()
							.items_center()
							.justify_center()
							.size(px(28.))
							.rounded_full()
							.bg(scheme.primary)
							.child(
								symbols::CHECK
									.svg()
									.size(px(18.))
									.text_color(scheme.on_primary),
							),
					),
			)
		});
	div()
		.id(seed.name())
		.test_tag(format!("seed {}", seed.name()))
		.accessibility(|accessibility| accessibility.role(Role::RadioButton).selected(chosen))
		.ripple(ui.scheme.on_surface_variant)
		.flex()
		.flex_col()
		.items_center()
		.gap_y(px(6.))
		.p(px(4.))
		.rounded(ui.shapes.large)
		.when(chosen, |swatch| {
			swatch.bg(ui.scheme.surface_container_highest)
		})
		.child(circle)
		.child(
			div()
				.type_style(ui.type_scale.label_medium)
				.text_color(ui.scheme.on_surface_variant)
				.child(seed.name()),
		)
}
