//! Exercises horizontal snap scrolling, vertical scrolling with custom scrollbar colors,
//! programmatic jumps and animated scroll-to-end, nested scroll containers, pointer-down/up-out
//! tracking, and keyboard `group_focus` highlighting.

use std::iter;
use std::time::Duration;

use gpui::android::{
	CubicBezier, GroupFocusElement, SafeAreaElement, ScrollHandleExt, ScrollSnapElement, StyledExt,
	Timing,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, MouseButton, Result, ScrollHandle, SharedString, Stateful,
	Window, WindowHandle, WindowOptions, div, point, px, rgb, white,
};

/// How many chips the app shows.
pub const CHIPS: usize = 8;
const CHIP: f32 = 120.;
/// How many rows the app shows.
pub const ROWS: usize = 30;
const CHIPS_SCROLLBAR: u32 = 0xf2_b8_b5;
const ROWS_SCROLLBAR: u32 = 0x8a_b4_f8;
const GLIDE: Duration = Duration::from_millis(500);

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Scroll {
	chips: ScrollHandle,
	rows: ScrollHandle,
	last: SharedString,
	tall: bool,
	chips_light: bool,
}

impl Render for Scroll {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let scrolled = f32::from(self.rows.offset().y).abs();
		let tall = self.tall;
		let chips_light = self.chips_light;
		let chip = |chip| {
			let down = cx.listener(move |scroll: &mut Self, _, _, cx| {
				scroll.last = format!("Down on chip {chip}").into();
				cx.notify();
			});
			div()
				.flex_shrink_0()
				.w(px(CHIP))
				.p_4()
				.when(chips_light, |chip| {
					chip.group_focus("chips", |style| style.bg(rgb(0x2b_2d31)))
				})
				.on_mouse_down(MouseButton::Left, down)
				.child(format!("Chip {chip}"))
		};
		let row = |row| {
			let down = cx.listener(move |scroll: &mut Self, _, _, cx| {
				scroll.last = format!("Down on row {row}").into();
				cx.notify();
			});
			div()
				.p_4()
				.when(tall, Styled::py_8)
				.group_focus("rows", |style| style.bg(rgb(0x2b_2d31)))
				.on_mouse_down(MouseButton::Left, down)
				.child(format!("Row {row}"))
		};
		let clicked_inner = cx.listener(|scroll: &mut Self, _, _, cx| {
			scroll.last = "Clicked the inner row".into();
			cx.notify();
		});
		let up_out = cx.listener(|scroll: &mut Self, _, _, cx| {
			scroll.last = "Up outside the rows".into();
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(div().p_4().child(format!("Scrolled {scrolled:.0}")))
			.child(div().px_4().child(self.last.clone()))
			.children(buttons(cx))
			.child(
				div()
					.id("chips")
					.group("chips")
					.flex()
					.overflow_x_scroll()
					.scrollbar_color(rgb(CHIPS_SCROLLBAR))
					.track_scroll(&self.chips)
					.snap_offsets(
						iter::successors(Some(0.), |offset| Some(offset + CHIP)).take(CHIPS),
					)
					.children((1..=CHIPS).map(chip)),
			)
			.child(
				div()
					.id("rows")
					.group("rows")
					.flex_grow_1()
					.overflow_y_scroll()
					.scrollbar_color(rgb(ROWS_SCROLLBAR))
					.track_scroll(&self.rows)
					.on_mouse_up_out(MouseButton::Left, up_out)
					.children((1..=ROWS).map(row))
					.child(nested_box(clicked_inner)),
			)
			.child(
				div().p_4().child(
					button(
						"light",
						if chips_light {
							"The chips light"
						} else {
							"Light the chips"
						},
					)
					.on_click(cx.listener(|scroll: &mut Self, _, _, cx| {
						scroll.chips_light = true;
						cx.notify();
					})),
				),
			)
	}
}

fn buttons(cx: &Context<Scroll>) -> [Div; 2] {
	let to_the_end = cx.listener(|scroll: &mut Scroll, _, _, _| scroll.rows.scroll_to_bottom());
	let to_the_top = cx.listener(|scroll: &mut Scroll, _, _, cx| {
		scroll.rows.set_offset(point(px(0.), px(0.)));
		cx.notify();
	});
	let past_the_end = cx.listener(|scroll: &mut Scroll, _, _, cx| {
		scroll.rows.set_offset(point(px(0.), px(-1_000_000.)));
		cx.notify();
	});
	let glide = cx.listener(|scroll: &mut Scroll, _, _, cx| {
		let timing = Timing::tween(GLIDE, CubicBezier::EASE_IN_OUT);
		scroll
			.chips
			.animate_to(point(px(f32::NEG_INFINITY), px(0.)), timing);
		scroll
			.rows
			.animate_to(point(px(0.), px(f32::NEG_INFINITY)), timing);
		cx.notify();
	});
	let resize = cx.listener(|scroll: &mut Scroll, _, _, cx| {
		scroll.tall ^= true;
		cx.notify();
	});
	[
		div()
			.flex()
			.p_4()
			.child(button("end", "To the end").on_click(to_the_end))
			.child(div().w_4())
			.child(button("top", "To the top").on_click(to_the_top))
			.child(div().w_4())
			.child(button("past", "Past the end").on_click(past_the_end)),
		div()
			.flex()
			.px_4()
			.pb_4()
			.child(button("resize", "Resize the rows").on_click(resize))
			.child(div().w_4())
			.child(button("glide", "Glide to the ends").on_click(glide)),
	]
}

fn nested_box(
	clicked_inner: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
	div()
		.id("box")
		.h(px(120.))
		.overflow_y_scroll()
		.child(
			div().id("inner box").h(px(100.)).overflow_y_scroll().child(
				div()
					.id("inner row")
					.p_4()
					.on_click(clicked_inner)
					.child("Inner row"),
			),
		)
		.child(div().h(px(200.)))
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.p_4()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.child(label)
}

/// Opens the app's window, with the rows short and at their top, no touch made and the chips unlit.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Scroll>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Scroll {
			chips: ScrollHandle::new(),
			rows: ScrollHandle::new(),
			last: "No touch yet".into(),
			tall: false,
			chips_light: false,
		})
	})
}
