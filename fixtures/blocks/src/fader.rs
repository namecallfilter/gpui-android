use gpui::android::{AccessibleElement, MeasuredElement};
use gpui::prelude::*;
use gpui::{Bounds, ClickEvent, Pixels, Window, div, px, relative, rgb};

use crate::{BLUE, TRACK};

const MIDDLE: f32 = 0.5;

/// A fader as a mixer has it: a click moves its level to where it is made, and a double click brings
/// the level back to the middle.
#[derive(Debug)]
pub struct Fader {
	level: f32,
	/// Where in the window the fader is.
	bounds: Bounds<Pixels>,
}

impl Fader {
	pub(crate) fn new() -> Self {
		Self {
			level: MIDDLE,
			bounds: Bounds::default(),
		}
	}

	fn clicked(&mut self, click: &ClickEvent) {
		self.level = if click.click_count() == 2 {
			MIDDLE
		} else {
			let along = click.position().x - self.bounds.origin.x;
			(along / self.bounds.size.width).clamp(0., 1.)
		};
	}
}

impl Render for Fader {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let track = div()
			.id("fader")
			.test_tag("fader")
			.w(px(200.))
			.h(px(32.))
			.rounded_md()
			.bg(rgb(TRACK))
			.on_layout_in_window(cx.listener(|fader, bounds: &Bounds<Pixels>, _, _| {
				fader.bounds = *bounds;
			}))
			.on_click(cx.listener(|fader, click: &ClickEvent, _, cx| {
				fader.clicked(click);
				cx.notify();
			}))
			.child(
				div()
					.w(relative(self.level))
					.h_full()
					.rounded_md()
					.bg(rgb(BLUE)),
			);
		div()
			.flex()
			.items_center()
			.justify_between()
			.child(format!("Volume {:.0}%", self.level * 100.))
			.child(track)
	}
}
