use gpui::android::{SafeAreaElement, Sides, StyledExt};
use gpui::components::{IconButton, TopAppBar, TopAppBarScroll, TypeStyleExt};
use gpui::prelude::*;
use gpui::{AnyView, Entity, ScrollHandle, Window, div, material_symbols as symbols, px};

use crate::component::Component;
use crate::ui::Ui;
use crate::{Shell, demos};

pub(crate) struct Detail {
	component: Component,
	shell: Shell,
	page: ScrollHandle,
	bar: Entity<TopAppBarScroll>,
	// Lazily created on first render because some demos need &mut Window to initialize.
	demo: Option<AnyView>,
}

impl Detail {
	pub(crate) fn new(component: Component, shell: Shell, cx: &mut Context<Self>) -> Self {
		let page = ScrollHandle::new();
		Self {
			component,
			shell,
			bar: cx.new(|cx| TopAppBarScroll::exit_until_collapsed(&page, cx)),
			page,
			demo: None,
		}
	}
}

impl Render for Detail {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let component = self.component;
		let demo = self
			.demo
			.get_or_insert_with(|| demos::view(component, window, cx))
			.clone();
		let shell = self.shell.clone();
		let back = IconButton::standard("back", "Back", symbols::ARROW_BACK.svg().auto_mirrored())
			.on_click(move |_, _, cx| shell.back(cx));
		let bar = TopAppBar::medium(component.name())
			.subtitle(component.category().name())
			.navigation_icon(back)
			.action(self.shell.theme_action())
			.scroll(&self.bar);
		let summary = div()
			.flex()
			.items_center()
			.gap_x(px(16.))
			.px(px(4.))
			.child(ui.emblem(component, px(56.)))
			.child(
				div()
					.flex_1()
					.min_w_0()
					.type_style(ui.type_scale.body_large)
					.text_color(ui.scheme.on_surface_variant)
					.child(component.summary()),
			);
		div()
			.relative()
			.size_full()
			.bg(ui.scheme.surface)
			.text_color(ui.scheme.on_surface)
			.child(
				div()
					.id("page")
					.size_full()
					.overflow_y_scroll()
					.track_scroll(&self.page)
					.child(
						div()
							.pt(bar.expanded_height())
							.safe_area_padding_at(Sides::TOP),
					)
					.child(
						div()
							.flex()
							.flex_col()
							.gap_y(px(28.))
							.px(px(16.))
							.pt(px(8.))
							.pb(px(48.))
							.safe_area_padding_at(Sides::LEFT | Sides::RIGHT | Sides::BOTTOM)
							.child(summary)
							.child(demo),
					),
			)
			.child(bar)
	}
}
