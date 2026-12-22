//! A gpui-android app with a form that scrolls up and down and a strip that scrolls sideways.
//! Buttons scroll each to a child of it, one of which is longer than the form or the strip is, the
//! form to an element deeper in it, and the form to a field that the same click adds. One shows a
//! banner over the form, which starts its fields below that, or hides it, and scrolls to a field in
//! the same click. The app shows how many scrolls it has asked for, and what the form's handle and
//! the strip's say: how far each scrolls, where it is in the window, where its child [`TRACKED`] is
//! while it is at its start, and its first and last child in sight.

use gpui::android::{FrameElement, FrameHandle, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	App, Application, Bounds, Div, Pixels, Result, ScrollAnchor, ScrollHandle, SharedString,
	Stateful, Window, WindowHandle, WindowOptions, div, px, rgb, white,
};

/// How tall the form is, in dp.
pub const FORM: f32 = 200.;
/// How wide the strip is, in dp.
pub const STRIP: f32 = 250.;
/// How many children the form and the strip start with.
pub const COUNT: usize = 10;
/// The child of the form and of the strip that is longer than they are.
pub const LONG: usize = 5;
/// How tall a field of the form is, and the long one, in dp.
pub const FIELD: [f32; 2] = [60., 300.];
/// How wide a chip of the strip is, and the long one, in dp.
pub const CHIP: [f32; 2] = [100., 400.];
/// How far below the top of the long field the form's anchored element is, in dp.
pub const ANCHORED: f32 = 100.;
/// The child of the form and of the strip whose bounds the app shows.
pub const TRACKED: usize = 2;
/// How tall the banner over the form is, in dp.
pub const BANNER: f32 = 56.;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Reveal {
	form: ScrollHandle,
	strip: ScrollHandle,
	anchor: ScrollAnchor,
	banner: FrameHandle,
	has_banner: bool,
	fields: usize,
	asked: usize,
}

impl Reveal {
	fn new(cx: &mut Context<Self>) -> Self {
		let form = ScrollHandle::new();
		Self {
			anchor: ScrollAnchor::for_handle(form.clone()),
			form,
			strip: ScrollHandle::new(),
			banner: FrameHandle::new(cx),
			has_banner: false,
			fields: COUNT,
			asked: 0,
		}
	}

	fn field(&self, field: usize) -> Div {
		let anchored = || {
			div()
				.id("anchored")
				.anchor_scroll(Some(self.anchor.clone()))
				.child("Anchored")
		};
		div()
			.flex_none()
			.h(length(FIELD, field))
			.child(div().h(px(ANCHORED)).child(format!("Field {field}")))
			.when(field == LONG, |long| long.child(anchored()))
	}
}

fn length([short, long]: [f32; 2], child: usize) -> Pixels {
	px(if child == LONG { long } else { short })
}

/// What `handle` says of where the element that tracks it is, in dp.
fn describe(name: &str, handle: &ScrollHandle) -> String {
	let max = handle.max_offset();
	let frame = |bounds: Bounds<Pixels>| {
		let Bounds { origin, size } = bounds;
		let [x, y, width, height] = [origin.x, origin.y, size.width, size.height].map(f32::from);
		format!("{x:.1} {y:.1} {width:.1} {height:.1}")
	};
	let tracked = handle.bounds_for_item(TRACKED);
	format!(
		"{name} {} {} {:.1} {:.1} {} {}",
		handle.top_item(),
		handle.bottom_item(),
		f32::from(max.x),
		f32::from(max.y),
		frame(handle.bounds()),
		frame(tracked.unwrap_or_default()),
	)
}

fn button(
	label: impl Into<SharedString>,
	click: impl Fn(&mut Reveal, &mut Window, &mut Context<Reveal>) + 'static, cx: &Context<Reveal>,
) -> Stateful<Div> {
	let label = label.into();
	div()
		.id(label.clone())
		.p_2()
		.bg(rgb(0x58_65f2))
		.on_click(cx.listener(move |reveal: &mut Reveal, _, window, cx| {
			click(reveal, window, cx);
			reveal.asked += 1;
			cx.notify();
		}))
		.child(label)
}

/// The strip of chips, scrolled by `handle`.
fn strip(handle: &ScrollHandle) -> impl IntoElement {
	let chips = (0..COUNT).map(|chip| {
		div()
			.flex_none()
			.w(length(CHIP, chip))
			.child(format!("Chip {chip}"))
	});
	div()
		.id("strip")
		.flex()
		.w(px(STRIP))
		.overflow_x_scroll()
		.track_scroll(handle)
		.children(chips)
}

impl Render for Reveal {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let to_field = |field: usize| {
			let click = move |reveal: &mut Self, _: &mut Window, _: &mut Context<Self>| {
				reveal.form.scroll_to_item(field);
			};
			button(format!("To field {field}"), click, cx)
		};
		let to_top_of = |field: usize| {
			let click = move |reveal: &mut Self, _: &mut Window, _: &mut Context<Self>| {
				reveal.form.scroll_to_top_of_item(field);
			};
			button(format!("To top of {field}"), click, cx)
		};
		let to_chip = |chip: usize| {
			let click = move |reveal: &mut Self, _: &mut Window, _: &mut Context<Self>| {
				reveal.strip.scroll_to_item(chip);
			};
			button(format!("To chip {chip}"), click, cx)
		};
		let to_anchor = |reveal: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
			reveal.anchor.scroll_to(window, cx);
		};
		let add = |reveal: &mut Self, _: &mut Window, _: &mut Context<Self>| {
			reveal.form.scroll_to_item(reveal.fields);
			reveal.fields += 1;
		};
		let toggle_banner = |reveal: &mut Self, _: &mut Window, _: &mut Context<Self>| {
			reveal.has_banner = !reveal.has_banner;
			if reveal.has_banner {
				reveal.form.scroll_to_top_of_item(4);
			} else {
				reveal.form.scroll_to_item(4);
			}
		};
		let fields = (0..self.fields).map(|field| self.field(field));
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
					.flex_wrap()
					.gap_2()
					.children([0, 2, 4, LONG].map(to_field))
					.children([2, 9].map(to_top_of))
					.child(button("To the anchor", to_anchor, cx))
					.child(button("Add a field", add, cx))
					.child(button("Banner", toggle_banner, cx))
					.children([0, 1, 4, LONG].map(to_chip)),
			)
			.child(format!("Asked {}", self.asked))
			.child(describe("Form", &self.form))
			.child(describe("Strip", &self.strip))
			.child(
				div()
					.relative()
					.h(px(FORM))
					.child(
						div()
							.id("form")
							.absolute()
							.inset_0()
							.flex()
							.flex_col()
							.pt_frame(self.banner.height())
							.overflow_y_scroll()
							.track_scroll(&self.form)
							.children(fields),
					)
					.child(
						div()
							.absolute()
							.top_0()
							.w_full()
							.h(px(if self.has_banner { BANNER } else { 0. }))
							.track_frame(&self.banner),
					),
			)
			.child(strip(&self.strip))
	}
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Reveal>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Reveal::new))
}
