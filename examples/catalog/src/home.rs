use gpui::android::{SafeAreaElement, Sides, TextInputEvent, TextInputState};
use gpui::components::{
	Card, FilterChip, IconButton, ListItem, MaterialShape, SearchBar, TopAppBar, TopAppBarScroll,
	TypeStyleExt,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, Entity, ScrollHandle, Subscription, Window, div,
	material_symbols as symbols, px,
};

use crate::Shell;
use crate::component::{Category, Component};
use crate::ui::{Ui, emblem, filled};

pub(crate) struct Home {
	shell: Shell,
	query: Entity<TextInputState>,
	searching: bool,
	category: Option<Category>,
	page: ScrollHandle,
	bar: Entity<TopAppBarScroll>,
	_query: Subscription,
}

impl Home {
	pub(crate) fn new(shell: Shell, cx: &mut Context<Self>) -> Self {
		let query = cx.new(TextInputState::new);
		let page = ScrollHandle::new();
		Self {
			shell,
			searching: false,
			category: None,
			bar: cx.new(|cx| TopAppBarScroll::exit_until_collapsed(&page, cx)),
			page,
			_query: cx.subscribe(&query, |home, _, event, cx| match event {
				TextInputEvent::Submit { .. } => home.search(false, cx),
				TextInputEvent::Changed => cx.notify(),
				_ => {}
			}),
			query,
		}
	}

	pub(crate) fn shown(&self, cx: &App) -> Vec<Component> {
		let query = self.query.read(cx).text();
		Component::ALL
			.into_iter()
			.filter(|component| {
				self.category
					.is_none_or(|category| component.category() == category)
			})
			.filter(|component| component.matches(query))
			.collect()
	}

	fn search(&mut self, searching: bool, cx: &mut Context<Self>) {
		self.searching = searching;
		cx.notify();
	}

	fn search_bar(&self, ui: &Ui, cx: &Context<Self>) -> SearchBar {
		let query = self.query.read(cx).text();
		let results = Component::ALL
			.into_iter()
			.filter(|component| component.matches(query))
			.map(|component| {
				ListItem::new(("result", component as usize), component.name())
					.leading(ui.emblem(component, px(40.)))
					.supporting(component.category().name())
					.on_click(cx.listener(move |home, _, _, cx| {
						home.search(false, cx);
						home.shell.open(component, cx);
					}))
			});
		let clear = (!query.is_empty()).then(|| {
			let query = self.query.clone();
			IconButton::standard("clear", "Clear search", symbols::CLOSE.svg())
				.on_click(move |_, _, cx| query.update(cx, |query, cx| query.set_text("", cx)))
		});
		SearchBar::docked(
			"search",
			&self.query,
			self.searching,
			cx.listener(|home, searching: &bool, _, cx| home.search(*searching, cx)),
		)
		.w_full()
		.placeholder(format!("Search {} components", Component::ALL.len()))
		.leading_icon(ui.icon(symbols::SEARCH))
		.when_some(clear, SearchBar::trailing_icon)
		.children(results)
	}

	fn chips(&self, cx: &Context<Self>) -> impl IntoElement {
		let chip = |id: usize, label: &'static str, category: Option<Category>| {
			let selected = self.category == category;
			FilterChip::new(("category", id), label, selected)
				.flex_none()
				.when(selected, |chip| chip.leading_icon(symbols::CHECK.svg()))
				.on_click(cx.listener(move |home, _, _, cx| {
					home.category = if home.category == category {
						None
					} else {
						category
					};
					cx.notify();
				}))
		};
		let categories = Category::ALL
			.into_iter()
			.enumerate()
			.map(|(index, category)| chip(index + 1, category.name(), Some(category)));
		div()
			.id("categories")
			.flex()
			.gap_x(px(8.))
			.overflow_x_scroll()
			.child(chip(0, "All", None))
			.children(categories)
	}

	fn section(&self, ui: &Ui, category: Category, components: &[Component]) -> Div {
		let accent = ui.accent(category);
		let header = div()
			.flex()
			.items_center()
			.gap_x(px(12.))
			.px(px(4.))
			.child(emblem(
				MaterialShape::Circle,
				category.icon(),
				accent.container,
				accent.on_container,
				px(36.),
			))
			.child(
				div()
					.flex_1()
					.type_style(ui.type_scale.title_large_emphasized)
					.text_color(ui.scheme.on_surface)
					.child(category.name()),
			)
			.child(
				div()
					.type_style(ui.type_scale.label_large)
					.text_color(ui.scheme.on_surface_variant)
					.child(components.len().to_string()),
			);
		let rows = components.chunks(2).map(|pair| {
			div()
				.flex()
				.gap_x(px(12.))
				.children(pair.iter().map(|&component| self.card(ui, component)))
				.when(pair.len() == 1, |row| row.child(div().flex_1()))
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(12.))
			.child(header)
			.children(rows)
	}

	fn card(&self, ui: &Ui, component: Component) -> AnyElement {
		let accent = ui.accent(component.category());
		let shell = self.shell.clone();
		Card::filled(("component", component as usize))
			.flex_1()
			.min_w_0()
			.on_click(move |_, _, cx| shell.open(component, cx))
			.child(
				div().w_full().p(px(8.)).child(
					div()
						.flex()
						.items_center()
						.justify_center()
						.h(px(112.))
						.rounded(ui.shapes.medium)
						.bg(accent.container)
						.child(ui.emblem(component, px(76.))),
				),
			)
			.child(
				div()
					.flex()
					.flex_col()
					.gap_y(px(4.))
					.px(px(16.))
					.pt(px(4.))
					.pb(px(16.))
					.child(
						div()
							.type_style(ui.type_scale.title_medium_emphasized)
							.text_color(ui.scheme.on_surface)
							.child(component.name()),
					)
					.child(
						div()
							.line_clamp(2)
							.type_style(ui.type_scale.body_small)
							.text_color(ui.scheme.on_surface_variant)
							.child(component.summary()),
					),
			)
			.into_any_element()
	}

	fn hero(ui: &Ui) -> Div {
		let shape = |shape, color, size: f32| filled(shape, color).size(px(size)).flex_none();
		div()
			.relative()
			.flex()
			.items_center()
			.overflow_hidden()
			.h(px(184.))
			.rounded(ui.shapes.extra_large_increased)
			.bg(ui.scheme.primary_container)
			.child(div().absolute().top(px(-28.)).right(px(-36.)).child(shape(
				MaterialShape::Cookie9Sided,
				ui.scheme.primary,
				148.,
			)))
			.child(
				div()
					.absolute()
					.bottom(px(-30.))
					.right(px(84.))
					.child(shape(MaterialShape::Flower, ui.scheme.tertiary, 96.)),
			)
			.child(div().absolute().top(px(20.)).right(px(120.)).child(shape(
				MaterialShape::SoftBurst,
				ui.scheme.secondary,
				40.,
			)))
			.child(
				div()
					.flex()
					.flex_col()
					.gap_y(px(8.))
					.w(px(196.))
					.pl(px(24.))
					.text_color(ui.scheme.on_primary_container)
					.child(
						div()
							.type_style(ui.type_scale.headline_medium_emphasized)
							.child("Material 3 Expressive"),
					)
					.child(
						div()
							.type_style(ui.type_scale.body_medium)
							.child("Every component, live. Tap the tune icon to retheme."),
					),
			)
	}

	fn empty(ui: &Ui) -> Div {
		div()
			.flex()
			.flex_col()
			.items_center()
			.gap_y(px(16.))
			.py(px(48.))
			.child(emblem(
				MaterialShape::Ghostish,
				symbols::SEARCH,
				ui.scheme.surface_container_highest,
				ui.scheme.on_surface_variant,
				px(96.),
			))
			.child(
				div()
					.type_style(ui.type_scale.title_medium)
					.text_color(ui.scheme.on_surface)
					.child("No components match"),
			)
			.child(ui.caption("Try another word, or another category."))
	}
}

impl Render for Home {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let bar = TopAppBar::large("Material 3")
			.subtitle("Component catalog")
			.action(self.shell.theme_action())
			.scroll(&self.bar);
		let shown = self.shown(cx);
		let filtered = self.category.is_some() || !self.query.read(cx).text().is_empty();
		let sections: Vec<Div> = Category::ALL
			.into_iter()
			.filter_map(|category| {
				let components: Vec<Component> = shown
					.iter()
					.copied()
					.filter(|component| component.category() == category)
					.collect();
				(!components.is_empty()).then(|| self.section(&ui, category, &components))
			})
			.collect();
		let empty = sections.is_empty().then(|| Self::empty(&ui));
		let content = div()
			.flex()
			.flex_col()
			.gap_y(px(24.))
			.px(px(16.))
			.pt(px(8.))
			.pb(px(32.))
			.safe_area_padding_at(Sides::LEFT | Sides::RIGHT | Sides::BOTTOM)
			.child(self.search_bar(&ui, cx))
			.child(self.chips(cx))
			.when(!filtered, |content| content.child(Self::hero(&ui)))
			.children(sections)
			.children(empty);
		div()
			.relative()
			.size_full()
			.bg(ui.scheme.surface)
			.text_color(ui.scheme.on_surface)
			.child(
				div()
					.id("home")
					.size_full()
					.overflow_y_scroll()
					.track_scroll(&self.page)
					.child(
						div()
							.pt(bar.expanded_height())
							.safe_area_padding_at(Sides::TOP),
					)
					.child(content),
			)
			.child(bar)
	}
}
