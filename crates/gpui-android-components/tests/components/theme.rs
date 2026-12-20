//! A theme's colors are derived from the system's palette and follow it and the window's
//! appearance, and an app's own schemes, mode and changes win over them.

use std::array;
use std::rc::Rc;

use gpui::android::{Environment, SystemPalette, TestApp, TonalPalette};
use gpui::prelude::*;
use gpui::{Entity, ReadGlobal, Window, WindowAppearance, WindowOptions, div, px, rgb, size};
use gpui_android_components::{ColorMode, ColorScheme, Colors, Theme};

struct Surface {
	scheme: Option<Rc<ColorScheme>>,
	dark: bool,
}

impl Render for Surface {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let colors = &Theme::global(cx).colors;
		let scheme = colors.scheme(window);
		self.dark = colors.is_dark(window);
		let surface = div().bg(scheme.surface);
		self.scheme = Some(scheme);
		surface
	}
}

fn open(app: &mut TestApp, theme: Theme) -> Entity<Surface> {
	app.update(|cx| {
		Theme::set(theme, cx);
		let mut surface = None;
		cx.open_window(WindowOptions::default(), |_, cx| {
			let entity = cx.new(|_| Surface {
				scheme: None,
				dark: false,
			});
			surface = Some(entity.clone());
			entity
		})
		.expect("the app has no window yet");
		surface.expect("`open_window` builds the root view")
	})
}

fn shown(app: &mut TestApp, surface: &Entity<Surface>) -> Rc<ColorScheme> {
	app.update(|cx| {
		let scheme = surface.read(cx).scheme.as_ref();
		Rc::clone(scheme.expect("the window has rendered its view"))
	})
}

fn environment(appearance: WindowAppearance, palette: Option<&SystemPalette>) -> Environment {
	let mut environment = Environment::default();
	environment.appearance = appearance;
	environment.system_palette = palette.map(|palette| Box::new(*palette));
	environment
}

fn palette(rgb: u32) -> SystemPalette {
	let tonal = |offset: u32| TonalPalette {
		shades: array::from_fn(|shade| {
			let shade = u32::try_from(shade).expect("a palette has 13 shades");
			gpui::rgb(rgb + offset + shade)
		}),
	};
	SystemPalette {
		accent1: tonal(0),
		accent2: tonal(0x20),
		accent3: tonal(0x40),
		neutral1: tonal(0x60),
		neutral2: tonal(0x80),
		error: None,
	}
}

#[test]
fn the_roles_are_derived_from_the_system_palette_and_follow_it() {
	let mut app = TestApp::new();
	let surface = open(&mut app, Theme::default());
	let (first, second) = (palette(0x3b_6ea0), palette(0x8c_4a60));
	assert_ne!(
		ColorScheme::dynamic_light(&first),
		ColorScheme::dynamic_light(&second),
		"the palettes have roles of their own"
	);

	app.environment_changed(environment(WindowAppearance::Light, Some(&first)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_light(&first)
	);

	app.environment_changed(environment(WindowAppearance::Light, Some(&second)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_light(&second),
		"a new palette gives new roles"
	);
}

#[test]
fn dark_mode_gives_the_dark_scheme_of_the_same_palette_and_light_mode_the_light_one() {
	let mut app = TestApp::new();
	let surface = open(&mut app, Theme::default());
	let palette = palette(0x3b_6ea0);

	app.environment_changed(environment(WindowAppearance::Light, Some(&palette)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_light(&palette)
	);
	app.environment_changed(environment(WindowAppearance::Dark, Some(&palette)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_dark(&palette)
	);
	app.environment_changed(environment(WindowAppearance::Light, Some(&palette)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_light(&palette)
	);
}

#[test]
fn the_schemes_of_a_palette_are_derived_once_and_shared_by_every_read() {
	let mut app = TestApp::new();
	let surface = open(&mut app, Theme::default());
	let palette = palette(0x3b_6ea0);

	app.environment_changed(environment(WindowAppearance::Light, Some(&palette)));
	let light = shown(&mut app, &surface);
	app.environment_changed({
		let mut environment = environment(WindowAppearance::Light, Some(&palette));
		environment.viewport_size = size(px(400.), px(800.));
		environment
	});
	assert!(
		Rc::ptr_eq(&light, &shown(&mut app, &surface)),
		"a render with the same palette reads the same scheme"
	);

	app.environment_changed(environment(WindowAppearance::Dark, Some(&palette)));
	app.environment_changed(environment(WindowAppearance::Light, Some(&palette)));
	assert!(
		Rc::ptr_eq(&light, &shown(&mut app, &surface)),
		"the light scheme is kept while the window is dark"
	);
}

#[test]
fn without_a_system_palette_the_roles_are_material_s_expressive_baseline() {
	let mut app = TestApp::new();
	let surface = open(&mut app, Theme::default());
	assert_eq!(*shown(&mut app, &surface), ColorScheme::expressive_light());

	app.environment_changed(environment(WindowAppearance::Dark, None));
	assert_eq!(*shown(&mut app, &surface), ColorScheme::dark());

	app.environment_changed(environment(
		WindowAppearance::Dark,
		Some(&palette(0x3b_6ea0)),
	));
	app.environment_changed(environment(WindowAppearance::Dark, None));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dark(),
		"a palette that goes away gives the baseline back"
	);
}

#[test]
fn an_app_s_own_schemes_win_over_the_system_palette_once_it_sets_them() {
	let mut app = TestApp::new();
	let surface = open(&mut app, Theme::default());
	let palette = palette(0x3b_6ea0);
	app.environment_changed(environment(WindowAppearance::Light, Some(&palette)));

	app.update(|cx| {
		Theme::set(
			Theme {
				colors: Colors::custom(ColorScheme::light(), ColorScheme::dark()),
				..Theme::default()
			},
			cx,
		);
	});
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::light(),
		"setting the theme renders the window again"
	);

	app.environment_changed(environment(WindowAppearance::Dark, Some(&palette)));
	assert_eq!(*shown(&mut app, &surface), ColorScheme::dark());
}

fn colors(colors: Colors) -> Theme {
	Theme {
		colors,
		..Theme::default()
	}
}

fn dark(app: &mut TestApp, surface: &Entity<Surface>) -> bool {
	app.update(|cx| surface.read(cx).dark)
}

#[test]
fn a_mode_keeps_the_system_s_colors_dark_or_light_and_following_its_palette() {
	let mut app = TestApp::new();
	let surface = open(&mut app, colors(Colors::system().mode(ColorMode::Dark)));
	let (first, second) = (palette(0x3b_6ea0), palette(0x8c_4a60));

	app.environment_changed(environment(WindowAppearance::Light, Some(&first)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_dark(&first)
	);
	assert!(
		dark(&mut app, &surface),
		"the app is dark in a light window"
	);

	app.environment_changed(environment(WindowAppearance::Light, Some(&second)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_dark(&second),
		"a new palette still reaches the app"
	);

	app.update(|cx| Theme::set(colors(Colors::system().mode(ColorMode::Light)), cx));
	app.environment_changed(environment(WindowAppearance::Dark, Some(&second)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_light(&second)
	);
	assert!(
		!dark(&mut app, &surface),
		"the app is light in a dark window"
	);
}

#[test]
fn an_app_s_fallback_stands_in_for_a_missing_system_palette() {
	let mut app = TestApp::new();
	let (light, dark) = (
		ColorScheme::from_seed(rgb(0x00_6a6a), WindowAppearance::Light),
		ColorScheme::from_seed(rgb(0x00_6a6a), WindowAppearance::Dark),
	);
	let surface = open(
		&mut app,
		colors(Colors::system_with_fallback(light.clone(), dark.clone())),
	);
	assert_eq!(*shown(&mut app, &surface), light);

	app.environment_changed(environment(WindowAppearance::Dark, None));
	assert_eq!(*shown(&mut app, &surface), dark);

	let palette = palette(0x3b_6ea0);
	app.environment_changed(environment(WindowAppearance::Dark, Some(&palette)));
	assert_eq!(
		*shown(&mut app, &surface),
		ColorScheme::dynamic_dark(&palette),
		"the system's palette wins where there is one"
	);
}

#[test]
fn a_map_changes_the_system_s_schemes_each_time_its_palette_does() {
	let mut app = TestApp::new();
	let black = |scheme| ColorScheme {
		surface: rgb(0x00_0000),
		..scheme
	};
	let surface = open(&mut app, colors(Colors::system().map(black)));
	let (first, second) = (palette(0x3b_6ea0), palette(0x8c_4a60));
	assert_eq!(
		*shown(&mut app, &surface),
		black(ColorScheme::expressive_light())
	);

	app.environment_changed(environment(WindowAppearance::Dark, Some(&first)));
	assert_eq!(
		*shown(&mut app, &surface),
		black(ColorScheme::dynamic_dark(&first))
	);

	app.environment_changed(environment(WindowAppearance::Dark, Some(&second)));
	assert_eq!(
		*shown(&mut app, &surface),
		black(ColorScheme::dynamic_dark(&second))
	);
}

#[test]
fn maps_apply_in_turn_to_an_app_s_own_schemes() {
	let mut app = TestApp::new();
	let custom = Colors::custom(ColorScheme::light(), ColorScheme::dark())
		.map(|scheme| ColorScheme {
			primary: rgb(0x11_2233),
			..scheme
		})
		.map(|scheme| ColorScheme {
			on_primary: scheme.primary,
			..scheme
		});
	let surface = open(&mut app, colors(custom));

	let shown = shown(&mut app, &surface);
	assert_eq!([shown.primary, shown.on_primary, shown.surface], [
		rgb(0x11_2233),
		rgb(0x11_2233),
		ColorScheme::light().surface
	]);
}
