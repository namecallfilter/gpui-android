//! A gpui-android app that shows a log of rows of a fixed height, padded at its ends, that follows
//! its end: [`START`] lines at first, how many lines it has, whether it follows its end and
//! whether the app was last told that it is scrolled, and buttons that add a line at its end, add
//! [`MANY`] lines at its end, add a line above the others, grow its last line, grow its last line
//! with the log paused where it is, switch the log between following its end and not, switch it
//! between a list aligned to its top and one aligned to its bottom, hide the element around it or
//! show it again, and start the app over.

use gpui::android::{ListElement, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Div, FollowMode, ListAlignment, ListScrollEvent, ListState,
	Result, Stateful, Window, WindowHandle, WindowOptions, div, list, px, rgb, white,
};

/// How many lines the log starts with.
pub const START: usize = 3;
/// How many lines the second button adds.
pub const MANY: usize = 30;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Log {
	state: ListState,
	mode: FollowMode,
	alignment: ListAlignment,
	hidden: bool,
	/// The number of the first line.
	first: isize,
	/// How many times each line grew.
	growths: Vec<u16>,
	shows_following: bool,
	scrolled: bool,
}

impl Log {
	fn start_over(&mut self, cx: &mut Context<Self>) {
		*self = Self::new(cx);
	}

	fn new(cx: &mut Context<Self>) -> Self {
		Self {
			state: Self::list_state(ListAlignment::Top, START, FollowMode::Tail, cx),
			mode: FollowMode::Tail,
			alignment: ListAlignment::Top,
			hidden: false,
			first: 0,
			growths: vec![0; START],
			shows_following: false,
			scrolled: false,
		}
	}

	fn list_state(
		alignment: ListAlignment, items: usize, mode: FollowMode, cx: &mut Context<Self>,
	) -> ListState {
		let state = ListState::new(items, alignment, px(0.));
		state.set_follow_mode(mode);
		state.set_scroll_handler(
			cx.listener(|log: &mut Self, event: &ListScrollEvent, _, cx| {
				if log.shows_following != event.is_following_tail
					|| log.scrolled != event.is_scrolled
				{
					log.scrolled = event.is_scrolled;
					cx.notify();
				}
			}),
		);
		state
	}

	fn add(&mut self, count: usize) {
		let end = self.growths.len();
		self.growths.resize(end + count, 0);
		self.state.splice(end..end, count);
	}

	fn add_above(&mut self) {
		self.first -= 1;
		self.growths.insert(0, 0);
		self.state.splice(0..0, 1);
	}

	fn grow(&mut self) {
		if let Some(last) = self.growths.last_mut() {
			*last += 1;
		}
	}

	fn grow_paused(&mut self) {
		self.state.pause_following_tail();
		self.grow();
	}

	fn switch_mode(&mut self) {
		self.mode = match self.mode {
			FollowMode::Normal => FollowMode::Tail,
			FollowMode::Tail => FollowMode::Normal,
		};
		self.state.set_follow_mode(self.mode);
	}

	fn switch_alignment(&mut self, cx: &mut Context<Self>) {
		self.alignment = match self.alignment {
			ListAlignment::Top => ListAlignment::Bottom,
			ListAlignment::Bottom => ListAlignment::Top,
		};
		self.state = Self::list_state(self.alignment, self.growths.len(), self.mode, cx);
	}

	fn line(&self, item: usize) -> AnyElement {
		let number = self.first + isize::try_from(item).expect("a log has fewer lines than that");
		div()
			.h(px(56. + 48. * f32::from(self.growths[item])))
			.px_4()
			.pt_4()
			.child(format!("Line {number}"))
			.into_any_element()
	}
}

fn button(
	label: &'static str, change: impl Fn(&mut Log, &mut Context<Log>) + 'static, cx: &Context<Log>,
) -> Stateful<Div> {
	div()
		.id(label)
		.p_3()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.on_click(cx.listener(move |log: &mut Log, _, _, cx| {
			change(log, cx);
			cx.notify();
		}))
		.child(label)
}

impl Render for Log {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.shows_following = self.state.is_following_tail();
		let following = if self.shows_following {
			"following"
		} else {
			"not following"
		};
		let mode = match self.mode {
			FollowMode::Normal => "Normal",
			FollowMode::Tail => "Tail",
		};
		let alignment = match self.alignment {
			ListAlignment::Top => "Top",
			ListAlignment::Bottom => "Bottom",
		};
		let hide = if self.hidden { "Show" } else { "Hide" };
		let lines = cx.processor(|log: &mut Self, item, _, _| log.line(item));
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
					.justify_between()
					.p_4()
					.child(format!("{} lines, {following}", self.growths.len()))
					.child(if self.scrolled {
						"Scrolled"
					} else {
						"Not scrolled"
					}),
			)
			.child(
				div()
					.flex()
					.px_4()
					.pb_4()
					.child(button("Add", |log, _| log.add(1), cx))
					.child(button("Add many", |log, _| log.add(MANY), cx))
					.child(button("Add above", |log, _| log.add_above(), cx)),
			)
			.child(
				div()
					.flex()
					.px_4()
					.pb_4()
					.child(button("Grow", |log, _| log.grow(), cx))
					.child(button("Grow paused", |log, _| log.grow_paused(), cx))
					.child(button(mode, |log, _| log.switch_mode(), cx)),
			)
			.child(
				div()
					.flex()
					.px_4()
					.pb_4()
					.child(button(alignment, Log::switch_alignment, cx))
					.child(button(hide, |log, _| log.hidden = !log.hidden, cx))
					.child(button("Reset", Log::start_over, cx)),
			)
			.child(
				div()
					.flex()
					.flex_col()
					.flex_grow_1()
					.when(self.hidden, Styled::hidden)
					.child(
						list(self.state.clone(), lines)
							.content_padding_along(px(96.), px(40.))
							.flex_grow_1(),
					),
			)
	}
}

/// Opens the app's window, with the log as it starts.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Log>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Log::new))
}
