use gpui::prelude::*;
use gpui::{AnyView, App, Window, div, px};
use gpui_android_components::CircularProgressIndicator;

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Circular progress",
	view,
};

const PROGRESSES: [f32; 5] = [0., 0.25, 0.5, 0.75, 1.];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Progress).into()
}

struct Progress;

impl Render for Progress {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		let indicators = PROGRESSES.iter().enumerate().map(|(index, &progress)| {
			CircularProgressIndicator::determinate(("determinate", index), "Determinate", progress)
		});
		div()
			.flex()
			.flex_wrap()
			.gap(px(16.))
			.children(indicators)
			.child(CircularProgressIndicator::indeterminate(
				"indeterminate",
				"Indeterminate",
			))
	}
}
