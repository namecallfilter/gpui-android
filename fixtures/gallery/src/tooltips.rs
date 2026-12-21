use gpui::prelude::*;
use gpui::{AnyView, App, Entity, Window, div, px, svg};
use gpui_android_components::{
	Button, IconButton, PlainTooltip, RichTooltip, TooltipBox, TooltipState,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Tooltips",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| {
		let plain = cx.new(|_| TooltipState::new(false));
		let rich = cx.new(|_| TooltipState::new(true));
		cx.observe(&plain, |_, _, cx| cx.notify()).detach();
		cx.observe(&rich, |_, _, cx| cx.notify()).detach();
		Tooltips {
			plain,
			rich,
			notes: 0,
		}
	})
	.into()
}

struct Tooltips {
	plain: Entity<TooltipState>,
	rich: Entity<TooltipState>,
	notes: u32,
}

impl Render for Tooltips {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let shown = |state: &Entity<TooltipState>| {
			if state.read(cx).is_visible() {
				"shown"
			} else {
				"hidden"
			}
		};
		let line = format!(
			"Notes: {}, the plain tooltip {}, the rich tooltip {}",
			self.notes,
			shown(&self.plain),
			shown(&self.rich),
		);
		let add = IconButton::standard("add", "Add", svg().path("icons/add.svg")).on_click(
			cx.listener(|tooltips, _, _, cx| {
				tooltips.notes += 1;
				cx.notify();
			}),
		);
		let search = IconButton::standard("search", "Search", svg().path("icons/search.svg"));
		let got_it =
			Button::text("got-it", "Got it").on_click(cx.listener(|tooltips, _, _, cx| {
				tooltips.rich.update(cx, TooltipState::dismiss);
			}));
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.child(line)
			.child(
				Button::filled("show-plain", "Show the plain tooltip").on_click(
					cx.listener(|tooltips, _, _, cx| tooltips.plain.update(cx, TooltipState::show)),
				),
			)
			.child(
				div()
					.flex()
					.gap_x(px(48.))
					.pt(px(48.))
					.child(
						TooltipBox::new(&self.plain, PlainTooltip::new().child("Add a note"))
							.child(add),
					)
					.child(
						TooltipBox::new(
							&self.rich,
							RichTooltip::new()
								.title("Search")
								.action(got_it)
								.child("Find notes by their words."),
						)
						.child(search),
					),
			)
			// Makes the page tall enough to scroll, so a scroll can start outside a tooltip.
			.child(div().h(px(1000.)))
	}
}
