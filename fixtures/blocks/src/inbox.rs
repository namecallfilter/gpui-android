use std::time::Duration;

use gpui::android::{
	Bound, CubicBezier, DrivenElement, DrivenValue, ListElement, RefreshEvent, RefreshIndicator,
	Repeat, Timing,
};
use gpui::prelude::*;
use gpui::{Entity, ListAlignment, ListState, Window, div, list, px, rgb};

use crate::{BLUE, TRACK};

/// How far the list comes down for its ring to be in sight.
const ROOM: f32 = 44.;

/// A list of messages that comes down from over a ring as it is pulled to refresh. The ring grows
/// with the pull and pulses from when the finger lets go until the messages are in.
#[derive(Debug)]
pub struct Inbox {
	messages: ListState,
	pull: Entity<DrivenValue>,
	refreshing: Entity<DrivenValue>,
	pulse: Entity<DrivenValue>,
}

impl Inbox {
	pub(crate) fn new(cx: &mut Context<Self>) -> Self {
		let fade = Timing::tween(Duration::from_millis(150), CubicBezier::EASE_OUT);
		Self {
			messages: ListState::new(1, ListAlignment::Top, px(0.)),
			pull: cx.new(DrivenValue::refresh_pull),
			refreshing: cx.new(|cx| DrivenValue::pressed(fade, fade, cx)),
			pulse: cx
				.new(|cx| DrivenValue::looping(Duration::from_millis(600), Repeat::Reverse, cx)),
		}
	}

	fn ring(&self) -> impl IntoElement {
		let ring = div()
			.size(px(28.))
			.rounded_full()
			.border(px(4.))
			.border_color(rgb(TRACK))
			.bind(&self.pull, Bound::scale_x([(0., 0.), (1., 1.)]))
			.bind(&self.pull, Bound::scale_y([(0., 0.), (1., 1.)]));
		let pulsing = div()
			.size(px(28.))
			.rounded_full()
			.bg(rgb(BLUE))
			.bind(&self.pulse, Bound::opacity([(0., 0.3), (1., 1.)]));
		div()
			.absolute()
			.top(px(8.))
			.w_full()
			.flex()
			.justify_center()
			.child(ring)
			.child(
				div()
					.absolute()
					.child(pulsing)
					.bind(&self.refreshing, Bound::hidden_at(0.))
					.bind(&self.refreshing, Bound::opacity([(0., 0.), (1., 1.)])),
			)
	}
}

impl Render for Inbox {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let down = [(0., px(0.)), (1., px(ROOM)), (2., px(1.5 * ROOM))];
		let messages = list(self.messages.clone(), |index, _, _| {
			div()
				.h(px(44.))
				.child(format!("Message {index}"))
				.into_any_element()
		})
		.size_full()
		.on_refresh(cx.listener(|inbox, _: &RefreshEvent, _, _| inbox.messages.splice(0..0, 1)))
		.refresh_indicator(RefreshIndicator::Hidden)
		.refresh_pull(&self.pull)
		.refresh_distance(px(2. * ROOM))
		.refresh_limit(2.)
		.refresh_settle(Timing::spring(400., 1.))
		.refresh_presses(&self.refreshing);
		div()
			.relative()
			.h(px(132.))
			.overflow_hidden()
			.child(self.ring())
			.child(
				div()
					.size_full()
					.child(messages)
					.bind(&self.pull, Bound::translate_y(down)),
			)
	}
}
