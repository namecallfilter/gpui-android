//! Exercises overflow clipping, elevation shadows, parent opacity fading, offscreen/clipped
//! accessibility pruning, border clipping (standard, transparent, and overlay), and clipped scroll
//! and `list` containers.

use gpui::android::{SafeAreaElement, StyledExt};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, ClickEvent, Div, ListAlignment, ListOffset, ListState, Result,
	ScrollHandle, SharedString, Window, WindowHandle, WindowOptions, div, list, point, px, rgb,
	rgba, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const BLUE: u32 = 0x3b_6ea5;
const RED: u32 = 0xff_0000;

const SHADE: u32 = 0x0000_0080;
const FADED: f32 = 0.5;
const ELEVATION: f32 = 8.;
const SCROLLED: f32 = 20.;
const ROW: f32 = 40.;
const ROWS: usize = 6;

/// The app's one screen.
#[derive(Debug)]
pub struct Overflow {
	scroll: ScrollHandle,
	list: ListState,
	cut: bool,
	faded: bool,
}

impl Render for Overflow {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let toggle_cut = cx.listener(|screen: &mut Self, _: &ClickEvent, _, cx| {
			screen.cut = !screen.cut;
			cx.notify();
		});
		let toggle_fade = cx.listener(|screen: &mut Self, _: &ClickEvent, _, cx| {
			screen.faded = !screen.faded;
			cx.notify();
		});
		let raised = |label| labelled(label, 64.).bg(white()).elevation(px(ELEVATION));
		let moved = |label| labelled(label, 40.).bg(rgb(BLUE)).translate_x(px(40.));
		div()
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.flex()
			.flex_col()
			.gap(px(32.))
			.bg(white())
			.text_xs()
			.child(
				div()
					.flex()
					.gap(px(24.))
					.child(area(parent().child(raised("Up"))))
					.child(area(parent().child(moved("Moved"))))
					.child(area(parent().overflow_hidden().child(raised("Up cut"))))
					.child(area(
						parent()
							// Across alone, so that the toggle changes one axis of the parent's
							// overflow, which the host redraws the parent for by itself.
							.when(self.cut, Div::overflow_x_hidden)
							.child(moved("Moved cut")),
					)),
			)
			.child(
				div()
					.flex()
					.gap(px(24.))
					.child(div().id("toggle").child("Toggle cut").on_click(toggle_cut))
					.child(div().id("fade").child("Toggle fade").on_click(toggle_fade)),
			)
			.child(
				div()
					.flex()
					.gap(px(24.))
					.child(area(parent().opacity(FADED).child(raised("Up faded"))))
					.child(area(parent().opacity(FADED).child(moved("Moved faded"))))
					.child(area(parent().overflow_hidden().child(
						labelled("Out cut", 40.).bg(rgb(BLUE)).translate_x(px(64.)),
					)))
					.child(area(
						parent().child(
							labelled("Off screen", 40.)
								.bg(rgb(BLUE))
								.translate_x(px(4000.)),
						),
					)),
			)
			.child(
				div()
					.flex()
					.flex_wrap()
					.gap(px(24.))
					.child(cutting("Visible", |parent| parent))
					.child(cutting("Both", Div::overflow_hidden))
					.child(cutting("Across", Div::overflow_x_hidden))
					.child(cutting("Down", Div::overflow_y_hidden))
					.child(cutting("Clear", |parent| {
						parent.overflow_hidden().border_color(rgba(0))
					}))
					.child(cutting("Overlay", |parent| {
						parent.overflow_hidden().border_overlay()
					})),
			)
			.child(
				div().child(band("Scroll band")).child(
					div()
						.id("scrolls")
						.h(px(3. * ROW))
						.overflow_y_scroll()
						.track_scroll(&self.scroll)
						.bg(rgb(GRAY))
						.when(self.faded, |scrolls| scrolls.opacity(FADED))
						.children((0..ROWS).map(|row| raised_row(format!("Scrolled {row}"), row))),
				),
			)
			.child(
				div().child(band("List band")).child(
					list(self.list.clone(), list_row)
						.h(px(3. * ROW))
						.bg(rgb(GRAY))
						.when(self.faded, |list| list.opacity(FADED)),
				),
			)
	}
}

fn area(parent: Div) -> Div {
	div().w(px(64.)).h(px(40.)).bg(rgb(GRAY)).child(parent)
}

fn parent() -> Div {
	div().w(px(64.)).h(px(40.))
}

fn cutting(label: &'static str, style: impl FnOnce(Div) -> Div) -> Div {
	let parent = div()
		.relative()
		.w(px(56.))
		.h(px(40.))
		.bg(rgb(GRAY))
		.border(px(4.))
		.border_color(rgba(SHADE));
	style(parent).child(
		div()
			.absolute()
			.top(px(-12.))
			.left(px(-12.))
			.right(px(-12.))
			.bottom(px(-12.))
			.flex()
			.items_center()
			.justify_center()
			.bg(rgb(RED))
			.child(label),
	)
}

fn band(label: &'static str) -> Div {
	div()
		.flex()
		.items_center()
		.justify_center()
		.h(px(ROW))
		.bg(rgb(BLUE))
		.child(label)
}

fn labelled(label: impl Into<SharedString>, width: f32) -> Div {
	div()
		.flex()
		.flex_none()
		.items_center()
		.justify_center()
		.w(px(width))
		.h(px(ROW))
		.child(label.into())
}

fn list_row(row: usize, _: &mut Window, _: &mut App) -> AnyElement {
	raised_row(format!("Row {row}"), row).into_any_element()
}

fn raised_row(label: String, row: usize) -> Div {
	div()
		.flex()
		.w_full()
		.h(px(ROW))
		.when(row % 2 == 1, Div::justify_end)
		.child(labelled(label, 80.).bg(white()).elevation(px(ELEVATION)))
}

/// Opens the app's window, with the element that scrolls and the list scrolled half a row down.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Overflow>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		let scroll = ScrollHandle::new();
		scroll.set_offset(point(px(0.), px(-SCROLLED)));
		let list = ListState::new(ROWS, ListAlignment::Top, px(0.));
		list.scroll_to(ListOffset {
			item_ix: 0,
			offset_in_item: px(SCROLLED),
		});
		cx.new(|_| Overflow {
			scroll,
			list,
			cut: true,
			faded: false,
		})
	})
}
