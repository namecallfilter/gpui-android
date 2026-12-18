use gpui::prelude::*;
use gpui::{AnyView, App, Div, Window, div, px};
use gpui_android_components::LoadingIndicator;

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Loading",
	view,
};

const PROGRESSES: [f32; 3] = [0., 0.5, 1.];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Loading).into()
}

struct Loading;

impl Render for Loading {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.flex_col()
			.gap(px(16.))
			.child(row(["determinate", "indeterminate"], |indicator| indicator))
			.child(row(
				["contained determinate", "contained indeterminate"],
				LoadingIndicator::contained,
			))
	}
}

fn row(ids: [&'static str; 2], kind: fn(LoadingIndicator) -> LoadingIndicator) -> Div {
	let [determinate, indeterminate] = ids;
	let determinates = PROGRESSES.iter().enumerate().map(|(index, &progress)| {
		kind(LoadingIndicator::determinate(
			(determinate, index),
			"Determinate",
			progress,
		))
	});
	div()
		.flex()
		.flex_wrap()
		.gap(px(16.))
		.children(determinates)
		.child(kind(LoadingIndicator::indeterminate(
			indeterminate,
			"Indeterminate",
		)))
}
