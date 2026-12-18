//! A theme's colors are derived from the system's palette and follow it and the window's
//! appearance, and an app's own schemes win over them.

use std::array;
use std::rc::Rc;

use gpui::android::{Environment, SystemPalette, TestApp, TonalPalette};
use gpui::prelude::*;
use gpui::{Entity, ReadGlobal, Window, WindowAppearance, WindowOptions, div, px, size};
use gpui_android_components::{ColorScheme, Colors, Theme};

struct Surface {
	scheme: Option<Rc<ColorScheme>>,
}

impl Render for Surface {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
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
			let entity = cx.new(|_| Surface { scheme: None });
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
	Environment {
		appearance,
		system_palette: palette.map(|palette| Box::new(*palette)),
		..Environment::default()
	}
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
	app.environment_changed(Environment {
		viewport_size: size(px(400.), px(800.)),
		..environment(WindowAppearance::Light, Some(&palette))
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
