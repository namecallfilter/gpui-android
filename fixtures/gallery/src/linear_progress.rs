use gpui::prelude::*;
use gpui::{AnyView, App, Window, div, px};
use gpui_android_components::LinearProgressIndicator;

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Linear progress",
	view,
};

const PROGRESSES: [f32; 5] = [0., 0.25, 0.5, 0.75, 1.];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| LinearProgress).into()
}

struct LinearProgress;

impl Render for LinearProgress {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		let indicators = PROGRESSES.iter().enumerate().map(|(index, &progress)| {
			LinearProgressIndicator::determinate(("determinate", index), "Determinate", progress)
		});
		div()
			.flex()
			.flex_col()
			.gap(px(16.))
			.children(indicators)
			.child(LinearProgressIndicator::indeterminate(
				"indeterminate",
				"Indeterminate",
			))
	}
}
