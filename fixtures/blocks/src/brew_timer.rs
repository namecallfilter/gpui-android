use std::time::Duration;

use gpui::android::{AccessibleElement, Role};
use gpui::prelude::*;
use gpui::{ClickEvent, Task, Window, div, rgb};

use crate::TRACK;

const SECOND: Duration = Duration::from_secs(1);

/// A timer for the tea: a tap starts it, or stops it and starts it anew. It counts the seconds that
/// the user has the window in front of them, and ends with the window.
#[derive(Debug, Default)]
pub struct BrewTimer {
	seconds: u32,
	running: Option<Task<()>>,
}

impl BrewTimer {
	fn tapped(&mut self, window: &Window, cx: &Context<Self>) {
		if self.running.take().is_some() {
			return;
		}
		self.seconds = 0;
		self.running = Some(cx.spawn_in(window, async |timer, cx| {
			let count = |timer: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
				if window.is_window_active() {
					timer.seconds += 1;
					cx.notify();
				}
			};
			loop {
				cx.background_executor().timer(SECOND).await;
				if timer.update_in(cx, count).is_err() {
					return;
				}
			}
		}));
	}
}

impl Render for BrewTimer {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let tapped = cx.listener(|timer: &mut Self, _: &ClickEvent, window, cx| {
			timer.tapped(window, cx);
			cx.notify();
		});
		let doing = if self.running.is_some() {
			"Brewing"
		} else {
			"Brewed"
		};
		div()
			.id("brew")
			.test_tag("brew")
			.p_2()
			.rounded_lg()
			.bg(rgb(TRACK))
			.accessibility(|a| a.role(Role::Button))
			.on_click(tapped)
			.child(format!("{doing} for {} s", self.seconds))
	}
}
