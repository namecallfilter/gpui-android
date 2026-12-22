//! A gpui-android app that shows a list that comes down as it is pulled to refresh, over the word
//! [`REFRESHING`], which shows while the list refreshes. The list follows the finger for
//! [`DISTANCE`] dp, from where on letting go refreshes it, and then goes [`FARTHER`] dp more by
//! the time that it is pulled [`LIMIT`] times as far. The app is done refreshing once the "Done"
//! button is clicked. The other button has the pull either move the list or lay it out lower.

use std::time::Duration;

use gpui::android::{
	Bound, CubicBezier, DrivenElement, DrivenValue, ListElement, RefreshEvent, RefreshIndicator,
	SafeAreaElement, Timing,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Entity, ListAlignment, ListState, Result, Stateful, Window,
	WindowHandle, WindowOptions, div, list, px, rgb, white,
};

/// How far the finger pulls the list for letting go to refresh it, in dp.
pub const DISTANCE: f32 = 96.;
/// How many times that distance a pull counts for at most.
pub const LIMIT: f32 = 2.;
/// How much lower than [`DISTANCE`] the list goes, in dp.
pub const FARTHER: f32 = 48.;
/// How long the list takes to settle.
pub const SETTLE: Duration = Duration::from_secs(1);
/// The first row that is a button, as all those after it are.
pub const FIRST_BUTTON: usize = 7;
/// What the list shows above it while it refreshes.
pub const REFRESHING: &str = "Refreshing";

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Messages {
	list: ListState,
	pull: Entity<DrivenValue>,
	shown: Entity<DrivenValue>,
	refreshing: bool,
	refreshes: usize,
	laid_out: bool,
}

impl Messages {
	fn new(cx: &mut App) -> Self {
		let at_once = Timing::tween(Duration::ZERO, CubicBezier::LINEAR);
		Self {
			list: ListState::new(50, ListAlignment::Top, px(0.)),
			pull: cx.new(DrivenValue::refresh_pull),
			shown: cx.new(|cx| DrivenValue::pressed(at_once, at_once, cx)),
			refreshing: false,
			refreshes: 0,
			laid_out: false,
		}
	}
}

fn button(
	label: &'static str, change: impl Fn(&mut Messages) + 'static, cx: &Context<Messages>,
) -> Stateful<Div> {
	div()
		.id(label)
		.p_3()
		.bg(rgb(0x58_65f2))
		.on_click(cx.listener(move |messages: &mut Messages, _, _, cx| {
			change(messages);
			cx.notify();
		}))
		.child(label)
}

impl Render for Messages {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let kind = if self.laid_out { "Laid out" } else { "Moved" };
		let refresh = cx.listener(|messages, _: &RefreshEvent, _, cx| {
			messages.refreshing = true;
			messages.refreshes += 1;
			cx.notify();
		});
		let down = [
			(0., px(0.)),
			(1., px(DISTANCE)),
			(LIMIT, px(DISTANCE + FARTHER)),
		];
		let rows = list(self.list.clone(), |row, _, _| {
			let item = div().p_4().child(format!("Row {row}"));
			if row < FIRST_BUTTON {
				item.into_any_element()
			} else {
				item.id(row).on_click(|_, _, _| {}).into_any_element()
			}
		})
		.size_full()
		.on_refresh(refresh)
		.refreshing(self.refreshing)
		.refresh_indicator(RefreshIndicator::Hidden)
		.refresh_pull(&self.pull)
		.refresh_presses(&self.shown)
		.refresh_distance(px(DISTANCE))
		.refresh_limit(LIMIT)
		.refresh_settle(Timing::tween(SETTLE, CubicBezier::LINEAR));
		let moved = div().id("moved").flex_1().min_h_0().child(rows);
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.flex()
					.gap_2()
					.p_4()
					.child(button("Done", |messages| messages.refreshing = false, cx))
					.child(button(
						kind,
						|messages| messages.laid_out = !messages.laid_out,
						cx,
					))
					.child(format!("Refreshed {}", self.refreshes)),
			)
			.child(
				div()
					.id("area")
					.relative()
					.flex()
					.flex_col()
					.flex_1()
					.min_h_0()
					.overflow_hidden()
					.child(
						div()
							.id(REFRESHING)
							.absolute()
							.top_0()
							.left_0()
							.p_4()
							.child(REFRESHING)
							.bind(&self.shown, Bound::opacity([(0., 0.), (1., 1.)])),
					)
					.when(self.laid_out, |area| {
						area.child(
							div()
								.id("room")
								.flex_none()
								.bind(&self.pull, Bound::height(down)),
						)
					})
					.child(if self.laid_out {
						moved
					} else {
						moved.bind(&self.pull, Bound::translate_y(down))
					}),
			)
	}
}

/// Opens the app's window, with the list as it starts.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Messages>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Messages::new(cx))
	})
}
