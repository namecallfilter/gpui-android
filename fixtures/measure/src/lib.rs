//! Exercises `on_layout` frame reporting on a resizable box and `uniform_list` rows, toggling
//! measurement, host-driven `FrameHandle` bars that follow or detach from the box's frame under
//! transitions, bars that follow the height of a header whose title grows (one in a `list` row,
//! whose refresh offset follows it too, one that the strip's scrolling slides by a fraction of
//! it, one padded down by it, and one that the strip's scrolling moves no further than it),
//! `on_layout_in_window` on a box in a strip that scrolls, and `on_text_layout` on a quote that the
//! sidebar cuts, a text that a wide sidebar hides and one that it has cut in another place.

use std::ops::Range;
use std::time::Duration;

use gpui::android::{
	AccessibleElement, Animated, Bound, CubicBezier, DrivenElement, DrivenValue, FrameElement,
	FrameHandle, ListElement, MeasuredElement, SafeAreaElement, StyledTextExt, TextMetrics, Timing,
	TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Axis, Bounds, Div, Entity, ListAlignment, ListState, Pixels,
	Result, ScrollHandle, Stateful, StyledText, Window, WindowHandle, WindowOptions, div, list, px,
	relative, rgb, uniform_list, white,
};

const ROWS: usize = 3;
const BAR: f32 = 24.;
const MOVE: Duration = Duration::from_millis(600);
const STRIP: f32 = 64.;
const TITLE: &str = "Header";
const LONG_TITLE: &str = "Header\nover two lines";
/// Room for the header with its long title.
const HEADER_ROOM: f32 = 64.;
const QUOTE: &str = "Über allen Gipfeln ist Ruh, in allen Wipfeln spürest du kaum einen Hauch; die Vögelein schweigen im Walde";
const CUT_NOTE: &str = "Cut in the middle while wide";

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Measure {
	wide: bool,
	measuring: bool,
	frame: Option<Bounds<Pixels>>,
	told: usize,
	rows: [Option<Bounds<Pixels>>; ROWS],
	box_frame: FrameHandle,
	bar: Bar,
	header_frame: FrameHandle,
	long_title: bool,
	beside_header: ListState,
	placed: Option<Bounds<Pixels>>,
	strip: ScrollHandle,
	strip_scrolled: Entity<DrivenValue>,
	strip_moved: Entity<DrivenValue>,
	quote: Option<TextMetrics>,
	most_lines: usize,
	shown_to: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bar {
	Following,
	Own,
	Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
	Start,
	End,
}

impl Render for Measure {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let measured = cx.listener(|measure: &mut Self, frame: &Bounds<Pixels>, _, cx| {
			measure.frame = Some(*frame);
			measure.told += 1;
			cx.notify();
		});
		let rows = cx.processor(|measure: &mut Self, rows: Range<usize>, _, cx| {
			rows.map(|row| measure.row(row, cx)).collect::<Vec<_>>()
		});
		let placed = cx.listener(|measure: &mut Self, placed: &Bounds<Pixels>, _, cx| {
			measure.placed = Some(*placed);
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(8.))
			.bg(white())
			.child(
				div()
					.flex()
					.gap_x(px(8.))
					.h(px(80.))
					.child(self.sidebar(cx))
					.child(
						div()
							.flex_1()
							.min_w(px(0.))
							.track_frame(&self.box_frame)
							.bg(rgb(0x3b_6ea5))
							.text_color(white())
							.when(self.measuring, |measured_box| {
								measured_box.on_layout(measured)
							})
							.child(said(self.frame)),
					),
			)
			.child(button("narrow", "Narrow sidebar").on_click(cx.listener(
				|measure: &mut Self, _, _, cx| {
					measure.wide = false;
					cx.notify();
				},
			)))
			.child(button("wide", "Wide sidebar").on_click(cx.listener(
				|measure: &mut Self, _, _, cx| {
					measure.wide = true;
					cx.notify();
				},
			)))
			.child(
				button(
					"measuring",
					if self.measuring {
						"Stop measuring"
					} else {
						"Measure the box"
					},
				)
				.on_click(cx.listener(|measure: &mut Self, _, _, cx| {
					measure.measuring = !measure.measuring;
					cx.notify();
				})),
			)
			.child(format!("Frames the box was told of: {}", self.told))
			.children(self.bar_buttons(cx))
			.children([Edge::Start, Edge::End].map(|edge| {
				div()
					.relative()
					.h(px(8.))
					.when(self.bar != Bar::Hidden, |row| {
						row.child(self.render_bar(edge))
					})
			}))
			.child(
				div()
					.id("strip")
					.h(px(STRIP))
					.overflow_y_scroll()
					.track_scroll(&self.strip)
					.bg(rgb(0xee_eeee))
					.child(
						div()
							.mt(px(16.))
							.ml(px(24.))
							.p(px(8.))
							.bg(rgb(0x3b_6ea5))
							.text_color(white())
							.on_layout_in_window(placed)
							.child(format!("In the window: {}", said(self.placed))),
					)
					.child(div().h(px(2. * STRIP))),
			)
			.child(self.render_header(cx))
			.child(uniform_list("rows", ROWS, rows).flex_grow_1())
			.child(self.notes(cx))
	}
}

impl Measure {
	fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
		let quoted = cx.listener(|measure: &mut Self, quote: &TextMetrics, _, cx| {
			measure.quote = Some(*quote);
			cx.notify();
		});
		div()
			.w(px(if self.wide { 200. } else { 100. }))
			.bg(rgb(0xdd_dddd))
			.text_size(px(10.))
			.child(
				div()
					.line_clamp(2)
					.text_ellipsis()
					.child(StyledText::new(QUOTE).on_text_layout(quoted)),
			)
			.children(self.quote.map(|quote| {
				format!(
					"{:.1} x {:.1}, {} lines, {} bytes{}",
					f32::from(quote.size.width),
					f32::from(quote.size.height),
					quote.line_count,
					quote.visible_end,
					if quote.truncated { ", cut" } else { "" }
				)
			}))
	}

	fn notes(&self, cx: &mut Context<Self>) -> impl IntoElement {
		let hidden = cx.listener(|measure: &mut Self, note: &TextMetrics, _, cx| {
			measure.most_lines = measure.most_lines.max(note.line_count);
			cx.notify();
		});
		let cut = cx.listener(|measure: &mut Self, note: &TextMetrics, _, cx| {
			measure.shown_to = note.visible_end;
			cx.notify();
		});
		div()
			.absolute()
			.bottom_0()
			.text_size(px(10.))
			.child(
				div()
					.when(self.wide, Styled::hidden)
					.child(StyledText::new("Hidden while wide").on_text_layout(hidden)),
			)
			.child(
				div()
					.w(px(60.))
					.truncate()
					.when(self.wide, Styled::text_ellipsis_middle)
					.child(StyledText::new(CUT_NOTE).on_text_layout(cut)),
			)
			.child(format!(
				"At most {} lines, shown to {}",
				self.most_lines, self.shown_to
			))
	}

	fn bar_buttons(&self, cx: &mut Context<Self>) -> [Stateful<Div>; 2] {
		[
			button(
				"bar",
				if self.bar == Bar::Hidden {
					"Show the bar"
				} else {
					"Hide the bar"
				},
			)
			.on_click(cx.listener(|measure: &mut Self, _, _, cx| {
				measure.bar = if measure.bar == Bar::Hidden {
					Bar::Following
				} else {
					Bar::Hidden
				};
				cx.notify();
			})),
			button(
				"following",
				if self.bar == Bar::Following {
					"Stop following"
				} else {
					"Follow the box"
				},
			)
			.on_click(cx.listener(|measure: &mut Self, _, _, cx| {
				measure.bar = if measure.bar == Bar::Following {
					Bar::Own
				} else {
					Bar::Following
				};
				cx.notify();
			})),
		]
	}

	fn render_bar(&self, edge: Edge) -> impl IntoElement {
		let tween = || Timing::tween(MOVE, CubicBezier::LINEAR);
		let (id, label) = match edge {
			Edge::Start => ("bar-under", "Bar"),
			Edge::End => ("bar-at-end", "Bar at the end"),
		};
		div()
			.id(id)
			.absolute()
			.top_0()
			.map(|bar| match edge {
				Edge::Start => bar.left_0(),
				Edge::End => bar.right_0(),
			})
			.h_full()
			.w(px(BAR))
			.bg(rgb(0xe0_6c2f))
			.accessibility(|a| a.label(label))
			.transition(Animated::Size, tween())
			.transition(Animated::Translate, tween())
			.when(self.bar == Bar::Following, |bar| {
				bar.w_frame(self.box_frame.width())
					.translate_x_frame(self.box_frame.left())
			})
	}

	/// A header that tracks [`header_frame`](Self::header_frame), whose title a tap makes longer
	/// or shorter, and beside it a bar as tall as the header, one drawn under it, one that slides
	/// under it as the strip scrolls by [`STRIP`], a list whose one row is as tall as it, a bar under
	/// a padding as tall as it, and one that the strip's scrolling moves down as far as it is tall.
	fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
		let bar = || div().w(px(BAR)).bg(rgb(0xe0_6c2f));
		let height = self.header_frame.height();
		let row = move |_, _: &mut Window, _: &mut App| {
			bar()
				.h_frame(height)
				.accessibility(|a| a.label("As tall as the header, in a list"))
				.into_any_element()
		};
		div()
			.relative()
			.h(px(HEADER_ROOM))
			.child(
				div()
					.id("header")
					.absolute()
					.top_0()
					.left_0()
					.w_1_2()
					.p(px(4.))
					.bg(rgb(0x3b_6ea5))
					.text_color(white())
					.track_frame(&self.header_frame)
					.on_click(cx.listener(|measure: &mut Self, _, _, cx| {
						measure.long_title = !measure.long_title;
						cx.notify();
					}))
					.child(if self.long_title { LONG_TITLE } else { TITLE }),
			)
			.child(
				div()
					.absolute()
					.top_0()
					.right_0()
					.flex()
					.gap_x(px(8.))
					.child(
						bar()
							.h_frame(height)
							.accessibility(|a| a.label("As tall as the header")),
					)
					.child(
						bar()
							.h(px(4.))
							.translate_y_frame(height)
							.accessibility(|a| a.label("Under the header")),
					)
					.child(
						bar()
							.h(px(4.))
							.translate_y_relative_to(height)
							.bind(
								&self.strip_scrolled,
								Bound::translate_y([(0., relative(0.)), (STRIP, relative(1.))]),
							)
							.accessibility(|a| a.label("Slid under the header")),
					)
					.child(
						div().w(px(BAR)).pt_frame(height).child(
							bar()
								.h(px(4.))
								.accessibility(|a| a.label("Padded under the header")),
						),
					)
					.child(
						bar()
							.h(px(4.))
							.bind(
								&self.strip_moved,
								Bound::translate_y([(0., px(0.)), (HEADER_ROOM, px(HEADER_ROOM))]),
							)
							.accessibility(|a| a.label("Moved as far as the header is tall")),
					)
					.child(
						list(self.beside_header.clone(), row)
							.refresh_offset_frame(height)
							.w(px(BAR))
							.h(px(HEADER_ROOM)),
					),
			)
	}

	fn row(&self, row: usize, cx: &mut Context<Self>) -> AnyElement {
		let measured = cx.listener(move |measure: &mut Self, frame: &Bounds<Pixels>, _, cx| {
			measure.rows[row] = Some(*frame);
			cx.notify();
		});
		div()
			.mx(px(16.))
			.p(px(8.))
			.bg(rgb(0xdd_dddd))
			.on_layout(measured)
			.child(format!("Row {row}: {}", said(self.rows[row])))
			.into_any_element()
	}
}

fn said(frame: Option<Bounds<Pixels>>) -> String {
	frame.map_or_else(
		|| "Not laid out yet".to_owned(),
		|Bounds { origin, size }| {
			format!(
				"{:.1} by {:.1} dp at {:.1}, {:.1}",
				f32::from(size.width),
				f32::from(size.height),
				f32::from(origin.x),
				f32::from(origin.y)
			)
		},
	)
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
}

/// Opens the app's window, with a narrow sidebar, nothing laid out yet and the bar following the
/// box.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Measure>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| {
			let strip = ScrollHandle::new();
			let header_frame = FrameHandle::new(cx);
			let travel = header_frame.height();
			Measure {
				wide: false,
				measuring: true,
				frame: None,
				told: 0,
				rows: [None; ROWS],
				box_frame: FrameHandle::new(cx),
				bar: Bar::Following,
				header_frame,
				long_title: false,
				beside_header: ListState::new(1, ListAlignment::Top, px(0.)),
				placed: None,
				strip_scrolled: cx.new(|cx| DrivenValue::scroll_offset(&strip, Axis::Vertical, cx)),
				strip_moved: cx
					.new(|cx| DrivenValue::scroll_movement(&strip, Axis::Vertical, travel, cx)),
				strip,
				quote: None,
				most_lines: 0,
				shown_to: 0,
			}
		})
	})
}
