//! The theme that components take their colors, type, shapes and motion from.

use std::cell::RefCell;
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
/// window's appearance picks the light or the dark scheme.
#[derive(Debug, Clone)]
pub struct Colors(ColorsOf);

#[derive(Debug, Clone)]
enum ColorsOf {
	System(RefCell<SystemSchemes>),
	Custom(Schemes),
}

impl Colors {
	/// The roles that Material derives from the system's palette, which follow the palette as it
	/// changes. Where the device has no palette, they are Material's baseline: the
	/// [expressive light](ColorScheme::expressive_light) scheme, which Compose's
	/// `MaterialExpressiveTheme` takes by default, and the [dark](ColorScheme::dark) scheme, since
	/// Material has no expressive dark one.
	#[must_use]
	pub fn system() -> Self {
		Self(ColorsOf::System(RefCell::new(SystemSchemes::of(None))))
	}

	/// The app's own `light` and `dark` schemes, such as [`ColorScheme::light`] and
	/// [`ColorScheme::dark`] for Material's baseline.
	#[must_use]
	pub fn custom(light: ColorScheme, dark: ColorScheme) -> Self {
		Self(ColorsOf::Custom(Schemes::new(light, dark)))
	}

	/// The scheme of `window`'s appearance: the dark scheme in dark mode, and the light one
	/// otherwise.
	///
	/// A read compares `window`'s palette with the one that the system's schemes were derived
	/// from, and clones an `Rc`. The schemes are derived again only when the palette has changed.
	#[must_use]
	pub fn scheme(&self, window: &Window) -> Rc<ColorScheme> {
		match &self.0 {
			ColorsOf::System(system) => {
				let palette = window.system_palette();
				let mut system = system.borrow_mut();
				if system.palette.as_deref() != palette {
					*system = SystemSchemes::of(palette);
				}
				system.schemes.of(window.appearance())
			}
			ColorsOf::Custom(schemes) => schemes.of(window.appearance()),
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

/// The schemes of the system's palette, with the palette they were derived from, which is `None`
/// for the baseline's.
#[derive(Debug, Clone)]
struct SystemSchemes {
	palette: Option<Box<SystemPalette>>,
	schemes: Schemes,
}

impl SystemSchemes {
	fn of(palette: Option<&SystemPalette>) -> Self {
		let schemes = match palette {
			Some(palette) => Schemes::new(
				ColorScheme::dynamic_light(palette),
				ColorScheme::dynamic_dark(palette),
			),
			None => Schemes::new(ColorScheme::expressive_light(), ColorScheme::dark()),
		};
		Self {
			palette: palette.map(|palette| Box::new(*palette)),
			schemes,
		}
	}
}
