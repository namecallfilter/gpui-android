use gpui::android::{Accessibility, AccessibleElement, Role};
use gpui::prelude::*;
use gpui::{ScrollAnchor, ScrollHandle, SharedString, Window, div, point, px, rgb};

use crate::GREEN;

const DAYS: usize = 31;
const TODAY: usize = 14;

/// A strip of a month's days that scrolls sideways, as a calendar has above its events. A day that
/// is tapped is scrolled all into sight if it is cut off, and a button brings today back to the
/// strip's start. Arrows page the strip by its width, each dimmed and inert where the strip can go
/// no further.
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

	/// An arrow that scrolls the strip by its width, toward its end if `on` and else its start.
	fn arrow(&self, on: bool) -> impl IntoElement + use<> {
		let scroll = self.scroll.clone();
		let offset = scroll.offset();
		let width = scroll.bounds().size.width;
		let (tag, label, sign, goes, by) = if on {
			let goes = -offset.x < scroll.max_offset().x;
			("days-on", "Later days", "›", goes, -width)
		} else {
			let goes = offset.x < px(0.);
			("days-back", "Earlier days", "‹", goes, width)
		};
		div()
			.id(tag)
			.test_tag(tag)
			.p_2()
			.when(!goes, |arrow| arrow.opacity(0.3))
			.accessibility(|a| a.role(Role::Button).label(label).disabled(!goes))
			.when(goes, |arrow| {
				arrow.on_click(move |_, _, _| scroll.set_offset(point(offset.x + by, offset.y)))
			})
			.child(sign)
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
			.child(self.arrow(false))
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
			.child(self.arrow(true))
	}
}
