//! Material 3 Expressive component catalog: a filterable home screen by category, interactive
//! demos for each component, and a theme inspector for light/dark mode, dynamic or seed colors,
//! and type scale.

mod component;
mod demos;
mod detail;
mod home;
mod palette;
mod theme;
mod ui;

use gpui::components::{IconButton, Navigator};
use gpui::material_symbols::{self as symbols, MaterialSymbols};
use gpui::prelude::*;
use gpui::{
	App, Application, Entity, Result, WeakEntity, Window, WindowHandle, WindowOptions, div,
};

use crate::component::Component;
use crate::detail::Detail;
use crate::home::Home;
use crate::theme::ThemeSheet;

#[gpui::android::main]
fn main() {
	Application::new().with_assets(MaterialSymbols).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
	Home,
	Component(Component),
}

#[derive(Clone)]
struct Shell {
	navigator: WeakEntity<Navigator<Route>>,
	theme: Entity<ThemeSheet>,
}

impl Shell {
	fn open(&self, component: Component, cx: &mut App) {
		let _ = self.navigator.update(cx, |navigator, cx| {
			navigator.push(Route::Component(component), cx);
		});
	}

	fn back(&self, cx: &mut App) {
		let _ = self.navigator.update(cx, Navigator::pop);
	}

	fn theme_action(&self) -> IconButton {
		let theme = self.theme.clone();
		IconButton::standard("theme", "Theme", symbols::TUNE.svg())
			.on_click(move |_, _, cx| theme.update(cx, ThemeSheet::show))
	}
}

/// The app's window: the navigator of its screens, under the theme inspector.
pub struct Catalog {
	navigator: Entity<Navigator<Route>>,
	theme: Entity<ThemeSheet>,
}

impl Render for Catalog {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		div()
			.size_full()
			.child(self.navigator.clone())
			.child(self.theme.clone())
	}
}

/// Gives the app its theme and opens its window, on the home screen.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Catalog>> {
	cx.open_window(WindowOptions::default(), |window, cx| {
		let theme = cx.new(|cx| ThemeSheet::new(window, cx));
		let navigator = cx.new(|cx| {
			let theme = theme.clone();
			Navigator::new(
				Route::Home,
				move |route, cx| {
					let shell = Shell {
						navigator: cx.weak_entity(),
						theme: theme.clone(),
					};
					match *route {
						Route::Home => cx.new(|cx| Home::new(shell, cx)).into(),
						Route::Component(component) => {
							cx.new(|cx| Detail::new(component, shell, cx)).into()
						}
					}
				},
				cx,
			)
		});
		cx.new(|_| Catalog { navigator, theme })
	})
}

#[cfg(test)]
mod tests;
