use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, ElementId, SharedString, Svg, Window, div, px, svg};
use gpui_android_components::{Button, ExtendedFloatingActionButton, FloatingActionButton};

use crate::Section;

pub(crate) const SECTION: Section = Section { name: "FABs", view };

type Size = fn(ElementId, SharedString, Svg) -> FloatingActionButton;

const SIZES: [(&str, Size); 4] = [
	("FAB", FloatingActionButton::new),
	("Small FAB", FloatingActionButton::small),
	("Medium FAB", FloatingActionButton::medium),
	("Large FAB", FloatingActionButton::large),
];

type ExtendedSize = fn(ElementId, SharedString) -> ExtendedFloatingActionButton;

const EXTENDED_SIZES: [(&str, ExtendedSize); 4] = [
	("Extended", ExtendedFloatingActionButton::new),
	("Small extended", ExtendedFloatingActionButton::small),
	("Medium extended", ExtendedFloatingActionButton::medium),
	("Large extended", ExtendedFloatingActionButton::large),
];

const WRAPPED: &str = "Extended with a text that wraps";

const COLLAPSIBLE: &str = "Collapsible";

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Fabs {
		clicks: 0,
		clicked: None,
		collapsed: false,
	})
	.into()
}

struct Fabs {
	clicks: u32,
	clicked: Option<&'static str>,
	collapsed: bool,
}

impl Fabs {
	fn clicked(
		label: &'static str, cx: &mut Context<Self>,
	) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
		cx.listener(move |fabs, _, _, cx| {
			fabs.clicks += 1;
			fabs.clicked = Some(label);
			cx.notify();
		})
	}
}

impl Render for Fabs {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let icon = || svg().path("icons/add.svg");
		let fabs = SIZES.map(|(label, fab)| {
			fab(label.into(), label.into(), icon()).on_click(Self::clicked(label, cx))
		});
		let extended = EXTENDED_SIZES.map(|(text, fab)| {
			fab(text.into(), text.into())
				.icon(icon())
				.on_click(Self::clicked(text, cx))
		});
		let wrapped = ExtendedFloatingActionButton::new(WRAPPED, WRAPPED)
			.icon(icon())
			.on_click(Self::clicked(WRAPPED, cx));
		let collapsible = ExtendedFloatingActionButton::new(COLLAPSIBLE, COLLAPSIBLE)
			.icon(icon())
			.expanded(!self.collapsed)
			.on_click(Self::clicked(COLLAPSIBLE, cx));
		let toggle = if self.collapsed { "Expand" } else { "Collapse" };
		let toggle = Button::tonal("toggle", toggle).on_click(cx.listener(|fabs, _, _, cx| {
			fabs.collapsed = !fabs.collapsed;
			cx.notify();
		}));
		let clicked = match self.clicked {
			Some(label) => format!("Clicks: {}, the last on {label}", self.clicks),
			None => "Clicks: 0".to_owned(),
		};
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(16.))
			.child(div().flex().items_center().gap_x(px(16.)).children(fabs))
			.children(extended)
			.child(div().w(px(160.)).child(wrapped))
			.child(
				div()
					.flex()
					.items_center()
					.gap_x(px(16.))
					.child(collapsible)
					.child(toggle),
			)
			.child(clicked)
	}
}
