use gpui::android::{Accessibility, AccessibleElement, Role};
use gpui::prelude::*;
use gpui::{ScrollAnchor, ScrollHandle, SharedString, Window, div, px, rgb};

use crate::GREEN;

const DAYS: usize = 31;
const TODAY: usize = 14;

/// A strip of a month's days that scrolls sideways, as a calendar has above its events. A day that
/// is tapped is scrolled all into sight if it is cut off, and a button brings today back to the
/// strip's start.
#[derive(Debug)]
pub struct DayStrip {
	scroll: ScrollHandle,
	today: ScrollAnchor,
	chosen: usize,
}

impl DayStrip {
	pub(crate) fn new() -> Self {
		let scroll = ScrollHandle::new();
		Self {
			today: ScrollAnchor::for_handle(scroll.clone()),
			scroll,
			chosen: TODAY,
		}
	}

	fn choose(&mut self, day: usize, cx: &mut Context<Self>) {
		self.chosen = day;
		self.scroll.scroll_to_item(day);
		cx.notify();
	}

	fn day(&self, day: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		let chosen = day == self.chosen;
		div()
			.id(day)
			.test_tag(format!("day-{day}"))
			.anchor_scroll((day == TODAY).then(|| self.today.clone()))
			.flex_none()
			.w(px(44.))
			.py(px(8.))
			.rounded(px(9.))
			.text_center()
			.when(chosen, |day| day.bg(rgb(GREEN)))
			.accessibility(|a| a.role(Role::RadioButton).checked(chosen))
			.on_click(cx.listener(move |strip, _, _, cx| strip.choose(day, cx)))
			.child(SharedString::from((day + 1).to_string()))
	}
}

impl Render for DayStrip {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.items_center()
			.gap_2()
			.child(
				div()
					.id("today")
					.test_tag("today")
					.accessibility(|a| a.role(Role::Button))
					.on_click(cx.listener(|strip, _, window, cx| strip.today.scroll_to(window, cx)))
					.child("Today"),
			)
			.child(
				div()
					.id("days")
					.test_tag("days")
					.track_scroll(&self.scroll)
					.flex()
					.flex_1()
					.min_w(px(0.))
					.overflow_x_scroll()
					.accessibility(Accessibility::selectable_group)
					.children((0..DAYS).map(|day| self.day(day, cx))),
			)
	}
}
