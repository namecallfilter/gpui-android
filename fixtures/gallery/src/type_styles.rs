use gpui::prelude::*;
use gpui::{AnyView, App, ReadGlobal, Window, div};
use gpui_android_components::{Theme, TypeStyle, TypeStyleExt, Typography};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Type styles",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Styles).into()
}

struct Styles;

impl Render for Styles {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let typography = &Theme::global(cx).typography;
		div().children(styles(typography).map(|(name, style)| div().type_style(style).child(name)))
	}
}

fn styles(typography: &Typography) -> [(&'static str, TypeStyle); 30] {
	[
		("display_large", typography.display_large),
		("display_medium", typography.display_medium),
		("display_small", typography.display_small),
		("headline_large", typography.headline_large),
		("headline_medium", typography.headline_medium),
		("headline_small", typography.headline_small),
		("title_large", typography.title_large),
		("title_medium", typography.title_medium),
		("title_small", typography.title_small),
		("body_large", typography.body_large),
		("body_medium", typography.body_medium),
		("body_small", typography.body_small),
		("label_large", typography.label_large),
		("label_medium", typography.label_medium),
		("label_small", typography.label_small),
		(
			"display_large_emphasized",
			typography.display_large_emphasized,
		),
		(
			"display_medium_emphasized",
			typography.display_medium_emphasized,
		),
		(
			"display_small_emphasized",
			typography.display_small_emphasized,
		),
		(
			"headline_large_emphasized",
			typography.headline_large_emphasized,
		),
		(
			"headline_medium_emphasized",
			typography.headline_medium_emphasized,
		),
		(
			"headline_small_emphasized",
			typography.headline_small_emphasized,
		),
		("title_large_emphasized", typography.title_large_emphasized),
		(
			"title_medium_emphasized",
			typography.title_medium_emphasized,
		),
		("title_small_emphasized", typography.title_small_emphasized),
		("body_large_emphasized", typography.body_large_emphasized),
		("body_medium_emphasized", typography.body_medium_emphasized),
		("body_small_emphasized", typography.body_small_emphasized),
		("label_large_emphasized", typography.label_large_emphasized),
		(
			"label_medium_emphasized",
			typography.label_medium_emphasized,
		),
		("label_small_emphasized", typography.label_small_emphasized),
	]
}
