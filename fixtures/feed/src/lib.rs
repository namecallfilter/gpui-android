//! A gpui-android app that shows a feed: a few hundred posts with the newest at the top, a button
//! that brings a new one, a button that hides the one at the top of those in sight, a button
//! that brings post [`REVEALED`] into full sight and a button that has the feed draw its own
//! indicator that it refreshes in place of the host's, or the host's again. Pulling the feed down
//! from its top brings a new one too, and shows that the feed refreshes [`REFRESH_OFFSET`] below
//! its top, in [`REFRESH_COLOR`] on [`REFRESH_CONTAINER_COLOR`], with accessibility services told
//! [`REFRESH_LABEL`]. Above the feed are how many scroll states it was told of and the last three,
//! and [`PULL_MARK`], an invisible text that is as opaque as the feed is pulled: not at all at
//! rest, and fully half again as far as letting go refreshes it from.

use gpui::android::{
	Bound, DrivenElement, DrivenValue, ListElement, ListScrollState, RefreshEvent,
	RefreshIndicator, SafeAreaElement,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, ClickEvent, Entity, ListAlignment, ListState, Pixels, Result,
	Window, WindowHandle, WindowOptions, div, list, px, rgb, transparent_black, white,
};

/// How many posts the feed starts with.
pub const START: usize = 300;
/// The post that the third button brings into full sight.
pub const REVEALED: usize = 150;
/// How far below the feed's top it shows that it refreshes.
pub const REFRESH_OFFSET: Pixels = px(48.);
/// The color of the loading indicator that shows that the feed refreshes.
pub const REFRESH_COLOR: u32 = 0x58_65f2;
/// The color of the circle that the loading indicator is on.
pub const REFRESH_CONTAINER_COLOR: u32 = 0x2b_2d31;
/// What accessibility services are told once the feed starts to refresh.
pub const REFRESH_LABEL: &str = "Bringing new posts";
/// The text that shows how far the feed is pulled.
pub const PULL_MARK: &str = "Pull mark";

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Feed {
	posts: Vec<usize>,
	brought: usize,
	list: ListState,
	pull: Entity<DrivenValue>,
	own_indicator: bool,
	scroll_states: Vec<ListScrollState>,
}

impl Feed {
	fn new(cx: &mut App) -> Self {
		Self {
			posts: (0..START).rev().collect(),
			brought: START,
			list: ListState::new(START, ListAlignment::Top, px(0.)),
			pull: cx.new(DrivenValue::refresh_pull),
			own_indicator: false,
			scroll_states: Vec::new(),
		}
	}

	fn bring_new(&mut self) {
		self.posts.insert(0, self.brought);
		self.brought += 1;
		self.list.splice(0..0, 1);
	}

	fn hide_top(&mut self) {
		let top = self.list.logical_scroll_top().item_ix;
		if top < self.posts.len() {
			self.posts.remove(top);
			self.list.splice(top..top + 1, 0);
		}
	}

	fn reveal(&self) {
		if let Some(item) = self.posts.iter().position(|&post| post == REVEALED) {
			self.list.scroll_to_reveal_item(item);
		}
	}

	fn post(&self, item: usize) -> AnyElement {
		let number = self.posts[item];
		div()
			.px_4()
			.py_2()
			.when(number.is_multiple_of(3), Styled::py_6)
			.child(format!("Post {number}"))
			.into_any_element()
	}
}

fn button(
	label: &'static str, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
	div()
		.id(label)
		.p_3()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.on_click(on_click)
		.child(label)
}

impl Render for Feed {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let posts = cx.processor(|feed: &mut Self, item, _, _| feed.post(item));
		let indicator = if self.own_indicator {
			("Own", RefreshIndicator::Hidden)
		} else {
			("Material", RefreshIndicator::Material)
		};
		let toggle = cx.listener(|feed, _, _, cx| {
			feed.own_indicator = !feed.own_indicator;
			cx.notify();
		});
		let scrolled = cx.listener(|feed, state: &ListScrollState, _, cx| {
			feed.scroll_states.push(*state);
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(div().p_4().child(format!("{} posts", self.posts.len())))
			.child(
				div()
					.flex()
					.px_4()
					.pb_4()
					.child(button("New", cx.listener(|feed, _, _, _| feed.bring_new())))
					.child(button("Hide", cx.listener(|feed, _, _, _| feed.hide_top())))
					.child(button("Reveal", cx.listener(|feed, _, _, _| feed.reveal())))
					.child(button(indicator.0, toggle)),
			)
			.child(
				div()
					.flex()
					.px_4()
					.pb_4()
					.child(format!(
						"Scroll states: {}, the last {:?}",
						self.scroll_states.len(),
						&self.scroll_states[self.scroll_states.len().saturating_sub(3)..]
					))
					.child(
						div()
							.text_color(transparent_black())
							.child(PULL_MARK)
							.bind(&self.pull, Bound::opacity([(0., 0.), (1.5, 1.)])),
					),
			)
			.child(
				list(self.list.clone(), posts)
					.on_refresh(cx.listener(|feed, _: &RefreshEvent, _, _| feed.bring_new()))
					.refresh_offset(REFRESH_OFFSET)
					.refresh_color(rgb(REFRESH_COLOR))
					.refresh_container_color(rgb(REFRESH_CONTAINER_COLOR))
					.refresh_label(REFRESH_LABEL)
					.refresh_indicator(indicator.1)
					.refresh_pull(&self.pull)
					.on_scroll_state(scrolled)
					.flex_grow_1(),
			)
	}
}

/// Opens the app's window, with the feed as it starts.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Feed>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(|cx| Feed::new(cx)))
}
