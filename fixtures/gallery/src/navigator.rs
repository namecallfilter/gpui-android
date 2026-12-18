use gpui::android::{TextInputState, text_input};
use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, Entity, ReadGlobal, WeakEntity, Window, div, px};
use gpui_android_components::{Button, Navigator, Theme, TypeStyleExt};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Navigator",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| {
		Navigator::new(
			1,
			|&number, cx| Screen::new(number, cx.weak_entity(), cx).into(),
			cx,
		)
	})
	.into()
}

struct Screen {
	number: u32,
	// Weak to break the ownership cycle with the navigator that holds this screen.
	navigator: WeakEntity<Navigator<u32>>,
	taps: u32,
	note: Entity<TextInputState>,
}

impl Screen {
	fn new(number: u32, navigator: WeakEntity<Navigator<u32>>, cx: &mut App) -> Entity<Self> {
		cx.new(|cx| Self {
			number,
			navigator,
			taps: 0,
			note: cx.new(TextInputState::new),
		})
	}

	fn navigate(
		&self, change: impl Fn(&mut Navigator<u32>, u32, &mut Context<Navigator<u32>>) + 'static,
	) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
		let navigator = self.navigator.clone();
		let next = self.number + 1;
		move |_, _, cx| {
			let _ = navigator.update(cx, |navigator, cx| change(navigator, next, cx));
		}
	}
}

impl Render for Screen {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let number = self.number;
		let next = number + 1;
		div()
			.size_full()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.bg(scheme.surface)
			.child(
				div()
					.type_style(theme.typography.headline_small)
					.child(format!("Screen {number}")),
			)
			.child(
				Button::filled("push", format!("Push screen {next}"))
					.on_click(self.navigate(Navigator::push)),
			)
			.child(
				Button::filled("replace", format!("Replace with screen {next}"))
					.on_click(self.navigate(Navigator::replace)),
			)
			.child(
				Button::filled("pop", format!("Pop screen {number}"))
					.on_click(self.navigate(|navigator, _, cx| navigator.pop(cx))),
			)
			.child(
				Button::filled("pop-to-root", format!("Pop to the first from {number}"))
					.on_click(self.navigate(|navigator, _, cx| navigator.pop_to_root(cx))),
			)
			.child(
				Button::outlined("tap", format!("Tap screen {number}")).on_click(cx.listener(
					|screen, _, _, cx| {
						screen.taps += 1;
						cx.notify();
					},
				)),
			)
			.child(format!("Screen {number} tapped {} times", self.taps))
			.child(
				text_input(&self.note)
					.hint(format!("Note on screen {number}"))
					.w_full()
					.p_2()
					.bg(scheme.surface_container_highest),
			)
	}
}
