//! Exercises host-driven scroll bindings (`DrivenValue` for scroll offset, scroll movement, and
//! list movement) across a fading header, sliding toolbars, a width-animated gauge, a collapsing
//! footer, and a `list` bar that continue moving while the app thread is blocked.

use std::thread;
use std::time::Duration;

use gpui::android::{
	Bound, DrivenElement, DrivenValue, ListElement, ListStateExt, SafeAreaElement,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Axis, Div, Entity, ListAlignment, ListOffset, ListState, Result,
	ScrollHandle, Stateful, Window, WindowHandle, WindowOptions, div, list, point, px, rgb,
	transparent_black, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const BLUE: u32 = 0x3b_6ea5;
const PAGE: f32 = 280.;
const LINES: usize = 30;
const MESSAGES: usize = 40;
const LINE: f32 = 40.;
const FADE: f32 = 80.;
const BAR: f32 = 40.;
const GAUGE: f32 = 16.;
const NOTES: u8 = 10;
const NOTE_BOX: f32 = 80.;

/// The app's one screen.
#[derive(Debug)]
pub struct Bars {
	page: ScrollHandle,
	tracked: bool,
	scrolled: Entity<DrivenValue>,
	tools: Entity<DrivenValue>,
	notes: ScrollHandle,
	notes_scrolled: Entity<DrivenValue>,
	messages: ListState,
	bar: Entity<DrivenValue>,
	count: usize,
}

impl Render for Bars {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let lines = (1..=LINES).map(|line| row(format!("Line {line}")));
		let page = div()
			.relative()
			.h(px(PAGE))
			.bg(rgb(GRAY))
			.child(
				div()
					.id("page")
					.size_full()
					.overflow_y_scroll()
					.when(self.tracked, |page| page.track_scroll(&self.page))
					.children(lines),
			)
			.child(
				bar("Header")
					.top_0()
					.bind(&self.scrolled, Bound::opacity([(0., 1.), (FADE, 0.)])),
			)
			.child(bar("Tools").bottom_0().bind(&self.tools, slide()));
		let count = self.count;
		let messages = list(self.messages.clone(), move |item, _, _| {
			row(format!("Message {}", count - item)).into_any_element()
		})
		.animated()
		.size_full();
		let gauge = div()
			.h(px(GAUGE))
			.overflow_hidden()
			.bg(rgb(BLUE))
			.text_color(transparent_black())
			.child("Gauge")
			.bind(
				&self.scrolled,
				Bound::width([(0., px(0.)), (FADE, px(FADE))]),
			);
		let scrolled = self.scrolled.read(cx).number();
		let out = self.bar.read(cx).number();
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.bg(white())
			.text_xs()
			.child(page)
			.child(gauge)
			.child(notes(&self.notes, &self.notes_scrolled))
			.child(format!(
				"Scrolled: {scrolled:.0}, bar out: {out:.0}, messages: {count}"
			))
			.child(buttons(self.tracked, count, cx))
			.child(
				div()
					.relative()
					.flex_1()
					.child(messages)
					.child(bar("Bar").bottom_0().bind(&self.bar, slide())),
			)
	}
}

fn buttons(tracked: bool, count: usize, cx: &mut Context<Bars>) -> Div {
	div()
		.flex()
		.gap_x(px(24.))
		.px(px(16.))
		.child(
			div()
				.id("block")
				.child("Block")
				.on_click(|_, _, _| thread::sleep(Duration::from_secs(3))),
		)
		.child(
			div()
				.id("top")
				.child("Top")
				.on_click(cx.listener(|bars: &mut Bars, _, _, _| {
					bars.page.set_offset(point(px(0.), px(0.)));
					bars.notes.set_offset(point(px(0.), px(0.)));
					bars.messages.scroll_to(ListOffset::default());
				})),
		)
		.child(div().id("glide").child("Glide").on_click(cx.listener(
			|bars: &mut Bars, _, _, _| {
				bars.messages.animate_scroll_to(ListOffset::default());
			},
		)))
		.child(
			div()
				.id("end")
				.child("End")
				.on_click(cx.listener(|bars: &mut Bars, _, _, _| {
					bars.notes
						.set_offset(point(px(0.), px(-f32::from(NOTES) * LINE)));
				})),
		)
		.child(div().id("message").child("Message").on_click(cx.listener(
			|bars: &mut Bars, _, _, _| {
				bars.count += 1;
				bars.messages.splice(0..0, 1);
			},
		)))
		.child(clear(count, cx))
		.child(
			div()
				.id("track")
				.child(if tracked { "Untrack" } else { "Track" })
				.on_click(cx.listener(|bars: &mut Bars, _, _, cx| {
					bars.tracked = !bars.tracked;
					cx.notify();
				})),
		)
}

fn clear(count: usize, cx: &mut Context<Bars>) -> Stateful<Div> {
	div()
		.id("clear")
		.child(if count == 0 { "Fill" } else { "Clear" })
		.on_click(cx.listener(|bars, _, _, cx| {
			let shown = bars.count;
			bars.count = if shown == 0 { MESSAGES } else { 0 };
			bars.messages.splice(0..shown, bars.count);
			cx.notify();
		}))
}

fn notes(handle: &ScrollHandle, scrolled: &Entity<DrivenValue>) -> Div {
	let end = f32::from(NOTES) * LINE - (NOTE_BOX - BAR);
	div()
		.flex()
		.flex_col()
		.h(px(NOTE_BOX))
		.bg(rgb(GRAY))
		.child(
			div()
				.id("notes")
				.flex_1()
				.overflow_y_scroll()
				.track_scroll(handle)
				.children((1..=NOTES).map(|note| row(format!("Note {note}")))),
		)
		.child(
			div()
				.overflow_hidden()
				.bg(rgb(BLUE))
				.text_color(transparent_black())
				.child("Footer")
				.bind(
					scrolled,
					Bound::height([(end - 2. * BAR, px(BAR)), (end, px(0.))]),
				),
		)
}

fn row(text: String) -> Div {
	div().h(px(LINE)).px(px(16.)).child(text)
}

// Transparent labels on bars, gauge, and footer let UI tests locate them.
fn bar(label: &'static str) -> Div {
	div()
		.occlude()
		.absolute()
		.left_0()
		.w_full()
		.h(px(BAR))
		.bg(rgb(BLUE))
		.text_color(transparent_black())
		.child(label)
}

fn slide() -> Bound {
	Bound::translate_y([(0., px(0.)), (BAR, px(BAR))])
}

/// Opens the app's window, with the page at its top and the bars in.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Bars>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| {
			let page = ScrollHandle::new();
			let notes = ScrollHandle::new();
			let messages = ListState::new(MESSAGES, ListAlignment::Top, px(0.));
			Bars {
				scrolled: cx.new(|cx| DrivenValue::scroll_offset(&page, Axis::Vertical, cx)),
				tools: cx
					.new(|cx| DrivenValue::scroll_movement(&page, Axis::Vertical, 0.0..=BAR, cx)),
				bar: cx.new(|cx| DrivenValue::list_movement(&messages, 0.0..=BAR, cx)),
				notes_scrolled: cx.new(|cx| DrivenValue::scroll_offset(&notes, Axis::Vertical, cx)),
				page,
				tracked: true,
				notes,
				messages,
				count: MESSAGES,
			}
		})
	})
}
