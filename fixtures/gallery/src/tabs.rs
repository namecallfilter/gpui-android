use gpui::prelude::*;
use gpui::{AnyView, App, ReadGlobal, Window, div, px, svg};
use gpui_android_components::{Button, Tab, TabRow, Theme};

use crate::Section;

pub(crate) const SECTION: Section = Section { name: "Tabs", view };

const PRIMARY: [&str; 3] = ["Flights", "Trips", "Explore"];

const ICONS: [(&str, &str); 3] = [
	("New", "icons/add.svg"),
	("More", "icons/arrow_down.svg"),
	("Close", "icons/close.svg"),
];

const SECONDARY: [&str; 3] = ["Overview", "Specifications", "Reviews"];

const DISABLED: &str = "Disabled";

const LEADING: [(&str, &str); 3] = [
	("Add", "icons/add.svg"),
	("Expand", "icons/arrow_down.svg"),
	(DISABLED, "icons/close.svg"),
];

const VARIANT: [&str; 4] = ["Day", "Week", "Month", "Year"];

const SCROLLABLE_PRIMARY: [&str; 8] = [
	"Home", "Music", "Movies", "Books", "Games", "Podcasts", "News", "Sports",
];

const SCROLLABLE_SECONDARY: [&str; 8] = [
	"January", "February", "March", "April", "May", "June", "July", "August",
];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Tabs {
		selected: [0; 7],
		clicks: 0,
		clicked: None,
		year: false,
	})
	.into()
}

struct Tabs {
	selected: [usize; 7],
	clicks: u32,
	clicked: Option<&'static str>,
	year: bool,
}

fn selecting(
	row: usize, tabs: impl IntoIterator<Item = (&'static str, Tab)>, cx: &mut Context<Tabs>,
) -> Vec<Tab> {
	tabs.into_iter()
		.enumerate()
		.map(|(index, (text, tab))| {
			tab.on_click(cx.listener(move |tabs, _, _, cx| {
				tabs.selected[row] = index;
				tabs.clicks += 1;
				tabs.clicked = Some(text);
				cx.notify();
			}))
		})
		.collect()
}

impl Render for Tabs {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let variant = Theme::global(cx).colors.scheme(window).on_surface_variant;
		let text = |text: &'static str| (text, Tab::new(text, text));
		let primary = selecting(0, PRIMARY.map(text), cx);
		let with_icons =
			ICONS.map(|(text, icon)| (text, Tab::new(text, text).icon(svg().path(icon))));
		let with_icons = selecting(1, with_icons, cx);
		let secondary = selecting(2, SECONDARY.map(text), cx);
		let leading = LEADING.map(|(text, icon)| {
			let tab = Tab::leading_icon(text, text, svg().path(icon));
			(text, tab.disabled(text == DISABLED))
		});
		let leading = selecting(3, leading, cx);
		let shown = if self.year {
			VARIANT.len()
		} else {
			VARIANT.len() - 1
		};
		let in_variant = VARIANT[..shown]
			.iter()
			.map(|&text| (text, Tab::new(text, text).unselected_content_color(variant)));
		let in_variant = selecting(4, in_variant, cx);
		let scrollable_primary = selecting(5, SCROLLABLE_PRIMARY.map(text), cx);
		let scrollable_secondary = selecting(6, SCROLLABLE_SECONDARY.map(text), cx);
		let year = Button::text("year", if self.year { "Remove Year" } else { "Add Year" })
			.on_click(cx.listener(|tabs, _, _, cx| {
				tabs.year = !tabs.year;
				if !tabs.year {
					tabs.selected[4] = tabs.selected[4].min(VARIANT.len() - 2);
				}
				cx.notify();
			}));
		let line = match self.clicked {
			Some(text) => format!("Clicks: {}, the last on {text}", self.clicks),
			None => "Clicks: 0".to_owned(),
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.child(TabRow::primary("primary", self.selected[0]).tabs(primary))
			.child(TabRow::primary("with icons", self.selected[1]).tabs(with_icons))
			.child(TabRow::secondary("secondary", self.selected[2]).tabs(secondary))
			.child(TabRow::primary("leading", self.selected[3]).tabs(leading))
			.child(TabRow::secondary("in variant", self.selected[4]).tabs(in_variant))
			.child(year)
			.child(
				TabRow::primary_scrollable("scrollable primary", self.selected[5])
					.tabs(scrollable_primary),
			)
			.child(
				TabRow::secondary_scrollable("scrollable secondary", self.selected[6])
					.tabs(scrollable_secondary),
			)
			.child(line)
	}
}
