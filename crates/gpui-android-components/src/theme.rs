//! The theme that components take their colors, type, shapes and motion from.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use gpui::android::{SystemPalette, WindowExt};
use gpui::{App, Global, Window, WindowAppearance};

use crate::{ColorScheme, MotionScheme, Shapes, Typography};

/// The colors, type, shapes and motion that components take their style from. An app sets it with
/// [`Theme::set`] before its first window renders, and a component reads it with
/// `Theme::global(cx)` of [`gpui::ReadGlobal`], which panics if the app never set one.
#[derive(Debug, Clone)]
pub struct Theme {
	/// Where the color roles come from.
	pub colors: Colors,
	/// The type scale.
	pub typography: Typography,
	/// The shape scale.
	pub shapes: Shapes,
	/// The springs that components move by.
	pub motion: MotionScheme,
}

impl Theme {
	/// Makes `theme` the app's theme, and renders every window again, since a view that reads a
	/// global is not told when it changes.
	pub fn set(theme: Self, cx: &mut App) {
		cx.set_global(theme);
		cx.refresh_windows();
	}
}

impl Default for Theme {
	/// The system's colors, with Material's type and shape scales and the expressive motion
	/// scheme, which are the defaults of Compose's `MaterialExpressiveTheme`.
	fn default() -> Self {
		Self {
			colors: Colors::system(),
			typography: Typography::default(),
			shapes: Shapes::default(),
			motion: MotionScheme::expressive(),
		}
	}
}

impl Global for Theme {}

/// Where a theme's color roles come from: the system's palette, or the app's own schemes. A
/// window's appearance picks the light or the dark scheme, unless the app sets a
/// [mode](Colors::mode) of its own.
#[derive(Debug, Clone)]
pub struct Colors {
	of: ColorsOf,
	mode: ColorMode,
}

#[derive(Debug, Clone)]
enum ColorsOf {
	System(System),
	Custom(Schemes),
}

/// Which of a theme's light and dark schemes its colors give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorMode {
	/// The scheme of the window's appearance: the dark scheme in dark mode, and the light one
	/// otherwise.
	#[default]
	System,
	/// The light scheme, whatever the window's appearance.
	Light,
	/// The dark scheme, whatever the window's appearance.
	Dark,
}

impl Colors {
	/// The roles that Material derives from the system's palette, which follow the palette as it
	/// changes. Where the device has no palette, they are Material's baseline: the
	/// [expressive light](ColorScheme::expressive_light) scheme, which Compose's
	/// `MaterialExpressiveTheme` takes by default, and the [dark](ColorScheme::dark) scheme, since
	/// Material has no expressive dark one.
	#[must_use]
	pub fn system() -> Self {
		Self::system_with_fallback(ColorScheme::expressive_light(), ColorScheme::dark())
	}

	/// The roles that Material derives from the system's palette, as [`Colors::system`], with the
	/// app's own `light` and `dark` schemes where the device has no palette, such as Android
	/// before 12.
	#[must_use]
	pub fn system_with_fallback(light: ColorScheme, dark: ColorScheme) -> Self {
		Self {
			of: ColorsOf::System(System {
				fallback: Schemes::new(light, dark),
				map: Rc::new(|scheme| scheme),
				derived: RefCell::default(),
			}),
			mode: ColorMode::System,
		}
	}

	/// The app's own `light` and `dark` schemes, such as [`ColorScheme::light`] and
	/// [`ColorScheme::dark`] for Material's baseline, or [`ColorScheme::from_seed`] for a brand
	/// color's.
	#[must_use]
	pub fn custom(light: ColorScheme, dark: ColorScheme) -> Self {
		Self {
			of: ColorsOf::Custom(Schemes::new(light, dark)),
			mode: ColorMode::System,
		}
	}

	/// These colors in `mode`, which can keep an app light or dark whatever the window's
	/// appearance. The system's colors still follow its palette.
	#[must_use]
	pub fn mode(self, mode: ColorMode) -> Self {
		Self { mode, ..self }
	}

	/// These colors with `map` applied to the light and the dark scheme, such as to set a role of
	/// the app's own. The system's schemes go through `map` again each time its palette changes.
	#[must_use]
	pub fn map(self, map: impl Fn(ColorScheme) -> ColorScheme + 'static) -> Self {
		let of = match self.of {
			ColorsOf::System(System {
				fallback,
				map: before,
				..
			}) => ColorsOf::System(System {
				fallback,
				map: Rc::new(move |scheme| map(before(scheme))),
				derived: RefCell::default(),
			}),
			ColorsOf::Custom(Schemes { light, dark }) => ColorsOf::Custom(Schemes::new(
				map(ColorScheme::clone(&light)),
				map(ColorScheme::clone(&dark)),
			)),
		};
		Self { of, ..self }
	}

	/// Whether these colors give `window` the dark scheme: in dark mode, or in the
	/// [dark mode](ColorMode::Dark) that the app sets.
	#[must_use]
	pub fn is_dark(&self, window: &Window) -> bool {
		matches!(
			self.appearance(window),
			WindowAppearance::Dark | WindowAppearance::VibrantDark
		)
	}

	/// The scheme of `window`: the dark scheme when [`Colors::is_dark`], and the light one
	/// otherwise.
	///
	/// A read compares `window`'s palette with the one that the system's schemes were derived
	/// from, and clones an `Rc`. The schemes are derived again only when the palette has changed.
	#[must_use]
	pub fn scheme(&self, window: &Window) -> Rc<ColorScheme> {
		let appearance = self.appearance(window);
		match &self.of {
			ColorsOf::System(system) => system.schemes(window.system_palette(), appearance),
			ColorsOf::Custom(schemes) => schemes.of(appearance),
		}
	}

	fn appearance(&self, window: &Window) -> WindowAppearance {
		match self.mode {
			ColorMode::System => window.appearance(),
			ColorMode::Light => WindowAppearance::Light,
			ColorMode::Dark => WindowAppearance::Dark,
		}
	}
}

impl Default for Colors {
	/// The roles of the system's palette, as [`Colors::system`].
	fn default() -> Self {
		Self::system()
	}
}

/// A light and a dark scheme, each behind an `Rc`, so that a read hands out a pointer and not 48
/// colors.
#[derive(Debug, Clone)]
struct Schemes {
	light: Rc<ColorScheme>,
	dark: Rc<ColorScheme>,
}

impl Schemes {
	fn new(light: ColorScheme, dark: ColorScheme) -> Self {
		Self {
			light: Rc::new(light),
			dark: Rc::new(dark),
		}
	}

	fn of(&self, appearance: WindowAppearance) -> Rc<ColorScheme> {
		match appearance {
			WindowAppearance::Dark | WindowAppearance::VibrantDark => Rc::clone(&self.dark),
			WindowAppearance::Light | WindowAppearance::VibrantLight => Rc::clone(&self.light),
		}
	}
}

/// The schemes of the system's palette: those that Material derives from it, or the `fallback`
/// where there is none, each through `map`.
#[derive(Clone)]
struct System {
	fallback: Schemes,
	map: Rc<dyn Fn(ColorScheme) -> ColorScheme>,
	derived: RefCell<Option<Derived>>,
}

impl System {
	fn schemes(
		&self, palette: Option<&SystemPalette>, appearance: WindowAppearance,
	) -> Rc<ColorScheme> {
		let mut derived = self.derived.borrow_mut();
		if derived
			.as_ref()
			.is_some_and(|derived| derived.palette.as_deref() != palette)
		{
			*derived = None;
		}
		derived
			.get_or_insert_with(|| self.derive(palette))
			.schemes
			.of(appearance)
	}

	fn derive(&self, palette: Option<&SystemPalette>) -> Derived {
		let (light, dark) = match palette {
			Some(palette) => (
				ColorScheme::dynamic_light(palette),
				ColorScheme::dynamic_dark(palette),
			),
			None => (
				ColorScheme::clone(&self.fallback.light),
				ColorScheme::clone(&self.fallback.dark),
			),
		};
		Derived {
			palette: palette.map(|palette| Box::new(*palette)),
			schemes: Schemes::new((self.map)(light), (self.map)(dark)),
		}
	}
}

impl fmt::Debug for System {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("System")
			.field("fallback", &self.fallback)
			.field("derived", &self.derived)
			.finish_non_exhaustive()
	}
}

/// The schemes of the system's palette, with the palette they were derived from, which is `None`
/// for the fallback's.
#[derive(Debug, Clone)]
struct Derived {
	palette: Option<Box<SystemPalette>>,
	schemes: Schemes,
}
