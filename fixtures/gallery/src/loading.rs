use std::time::Duration;

use gpui::android::{CubicBezier, DrivenElement, DrivenValue, Timing};
use gpui::prelude::*;
use gpui::{AnyView, App, Div, Entity, Window, div, px};
use gpui_android_components::LoadingIndicator;

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Loading",
	view,
};

const PROGRESSES: [f32; 3] = [0., 0.5, 1.];

/// How long holding "Hold to load" takes to fill the driven indicator, and letting go to empty it.
const HOLD: Duration = Duration::from_secs(1);

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| {
		let hold = Timing::tween(HOLD, CubicBezier::LINEAR);
		Loading {
			held: cx.new(|cx| DrivenValue::pressed(hold, hold, cx)),
		}
	})
	.into()
}

/// The loading indicators, and the value that holding a press fills one with on the host.
struct Loading {
	held: Entity<DrivenValue>,
}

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
			.child(
				div()
					.flex()
					.items_center()
					.gap(px(16.))
					.child(
						div()
							.id("hold")
							.p(px(16.))
							.child("Hold to load")
							.presses(&self.held),
					)
					.child(LoadingIndicator::driven("driven", "Driven", &self.held)),
			)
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
