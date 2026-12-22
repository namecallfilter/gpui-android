//! Exercises host-driven property transitions (tween and spring) for translation, opacity,
//! background, `:active` pressed styles, border widths/overlay/gap, and text/input/SVG tinting,
//! including delayed style changes while pressed and blocking the app thread during transitions.

use std::borrow::Cow;
use std::thread;
use std::time::Duration;

use gpui::android::{
	AccessibleElement, Animated, CubicBezier, Edge, StyledExt, TextInputState, Timing,
	TransitionElement, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, AssetSource, Div, Entity, FontWeight, Result, SharedString, Window,
	WindowHandle, WindowOptions, div, px, relative, rgb, svg, transparent_black, white,
};

const SQUARE: &str = "icons/square.svg";

/// The example's assets: its icon.
#[derive(Debug)]
pub struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		let square = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;
		Ok((path == SQUARE).then_some(Cow::Borrowed(square.as_bytes())))
	}

	fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
		Ok(vec![SQUARE.into()])
	}
}

#[gpui::android::main]
fn main() {
	Application::new().with_assets(Icons).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const RED: u32 = 0xc0_3030;
const BLUE: u32 = 0x3b_6ea5;
const GREEN: u32 = 0x30_a050;
const ORANGE: u32 = 0xe0_8020;
const PURPLE: u32 = 0x80_40c0;

const SIZE: f32 = 40.;
const MOVED: f32 = 160.;
const GAP: f32 = 40.;
const GAP_START: f32 = 60.;
const TWEEN: Duration = Duration::from_secs(1);
const BLOCKED: Duration = Duration::from_secs(2);
const TINTED: f32 = 32.;
const PRESSED_SCALE: f32 = 1.25;
const CHANGE_DELAY: Duration = Duration::from_secs(2);

/// The app's one screen.
#[derive(Debug)]
pub struct Transitions {
	moved: bool,
	input: Entity<TextInputState>,
	woken: u32,
	recolored: bool,
	repressed: bool,
}

impl Transitions {
	fn toggle(&mut self, cx: &mut Context<Self>) {
		self.moved = !self.moved;
		cx.notify();
	}

	fn wake(&mut self, cx: &mut Context<Self>) {
		self.woken += 1;
		cx.notify();
	}

	fn change_later(cx: &mut Context<Self>, change: fn(&mut Self)) {
		let timers = cx.background_executor().clone();
		cx.spawn(async move |transitions, cx| {
			timers.timer(CHANGE_DELAY).await;
			transitions
				.update(cx, |transitions, cx| {
					change(transitions);
					cx.notify();
				})
				.ok();
		})
		.detach();
	}

	#[expect(deprecated, reason = "a gap is drawn until it is removed")]
	fn outlines(&self, bounce: Timing) -> Div {
		let moved = self.moved;
		let outlined = div()
			.w(px(3. * SIZE))
			.h(px(SIZE))
			.rounded(px(8.))
			.border_color(rgb(BLUE))
			.border_overlay()
			.when(!moved, Styled::border_4)
			.border_gap(Edge::Top, px(if moved { GAP_START } else { 0. }), px(GAP))
			.text_color(transparent_black())
			.child("Outlined")
			.transition(Animated::BorderWidths, bounce)
			.transition(Animated::BorderGap, bounce);
		let bordered = div()
			.relative()
			.size(px(SIZE))
			.border_color(rgb(BLUE))
			.when(moved, StyledExt::border_overlay)
			.when(!moved, Styled::border_4)
			.transition(Animated::BorderWidths, bounce)
			.child(
				div()
					.absolute()
					.inset_0()
					.bg(white())
					.text_color(transparent_black())
					.child("Bordered"),
			);
		let framed = div()
			.relative()
			.size(px(SIZE))
			.border_color(rgb(BLUE))
			.when(!moved, Styled::border_4)
			.when(moved, Styled::border_8)
			.transition(Animated::BorderWidths, bounce)
			.child(
				div()
					.absolute()
					.inset_0()
					.bg(white())
					.text_color(transparent_black())
					.child("Framed"),
			);
		stage()
			.gap_x(px(16.))
			.p(px(8.))
			.child(outlined)
			.child(bordered)
			.child(framed)
	}

	fn tinted(&self) -> Div {
		let color = rgb(if self.moved { BLUE } else { RED });
		let tint = Timing::tween(TWEEN, CubicBezier::LINEAR);
		div()
			.flex()
			.gap_x(px(16.))
			.text_size(px(TINTED))
			.font_weight(FontWeight::BOLD)
			.text_color(color)
			.transition(Animated::TextColor, tint)
			.child(div().child("Tinted"))
			.child(text_input(&self.input).w(px(120.)))
			.child(
				div()
					.size(px(TINTED))
					.accessibility(|a| a.label("Icon"))
					.child(
						// SVGs do not inherit text-color transitions from their parent.
						svg()
							.path(SQUARE)
							.size_full()
							.text_color(color)
							.transition(Animated::TextColor, tint),
					),
			)
	}
}

impl Render for Transitions {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let moved = self.moved;
		let bounce = Timing::spring(16., 0.4);
		let tweened = labelled("Tweened", if moved { BLUE } else { RED })
			.size(px(SIZE))
			.when(moved, |tweened| tweened.translate_x(relative(MOVED / SIZE)))
			.transition(
				Animated::Translate,
				Timing::tween(TWEEN, CubicBezier::EASE_IN),
			)
			.transition(
				Animated::Background,
				Timing::tween(TWEEN, CubicBezier::LINEAR),
			);
		let sprung = labelled("Sprung", GREEN)
			.size(px(SIZE))
			.translate_x(px(if moved { MOVED } else { 0. }))
			.opacity(if moved { 1. } else { 0.5 })
			.transition(Animated::Translate, bounce)
			.transition(Animated::Opacity, bounce);
		let faded = div()
			.size(px(SIZE))
			.when(!moved, |faded| faded.bg(rgb(RED)))
			.text_color(transparent_black())
			.child("Faded")
			.transition(
				Animated::Background,
				Timing::tween(TWEEN, CubicBezier::LINEAR),
			);
		let pressed_color = if self.repressed { PURPLE } else { BLUE };
		let pressed = labelled("Pressed", if self.recolored { ORANGE } else { GREEN })
			.id("pressed")
			.size(px(SIZE))
			.active(move |style| style.bg(rgb(pressed_color)).scale(PRESSED_SCALE))
			.transition(
				Animated::Background,
				Timing::tween(TWEEN, CubicBezier::LINEAR),
			)
			.transition(Animated::Scale, Timing::tween(TWEEN, CubicBezier::LINEAR));
		let block = cx.listener(|transitions: &mut Self, _, _, cx| {
			transitions.toggle(cx);
			let timers = cx.background_executor().clone();
			cx.spawn(async move |transitions, cx| {
				// Let the render that moves the boxes reach the host first.
				timers.timer(Duration::from_millis(50)).await;
				thread::sleep(BLOCKED);
				transitions.update(cx, Self::wake).ok();
			})
			.detach();
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.p(px(16.))
			.bg(white())
			.text_xs()
			.child(stage().child(tweened))
			.child(stage().child(sprung))
			.child(stage().child(pressed))
			.child(stage().child(faded))
			.child(self.outlines(bounce))
			.child(format!("Moved: {}", yes_or_no(moved)))
			.child(format!("Woken: {}", self.woken))
			.child(format!("Recolored: {}", yes_or_no(self.recolored)))
			.child(format!("Repressed: {}", yes_or_no(self.repressed)))
			.child(div().id("move").child("Move").on_click(cx.listener(
				|transitions: &mut Self, _, _, cx| {
					transitions.toggle(cx);
				},
			)))
			.child(div().id("block").child("Move and block").on_click(block))
			.child(
				div()
					.id("recolor")
					.child("Recolor in a while")
					.on_click(cx.listener(|_: &mut Self, _, _, cx| {
						Self::change_later(cx, |transitions| {
							transitions.recolored = !transitions.recolored;
						});
					})),
			)
			.child(
				div()
					.id("repress")
					.child("Repress in a while")
					.on_click(cx.listener(|_: &mut Self, _, _, cx| {
						Self::change_later(cx, |transitions| {
							transitions.repressed = !transitions.repressed;
						});
					})),
			)
			.child(self.tinted())
	}
}

fn yes_or_no(value: bool) -> &'static str {
	if value { "yes" } else { "no" }
}

fn stage() -> Div {
	div().flex().w(px(300.)).bg(rgb(GRAY))
}

fn labelled(label: &'static str, color: u32) -> Div {
	div()
		.bg(rgb(color))
		.text_color(transparent_black())
		.child(label)
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Transitions>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Transitions {
			moved: false,
			input: cx.new(TextInputState::new),
			woken: 0,
			recolored: false,
			repressed: false,
		})
	})
}
