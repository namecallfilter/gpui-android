//! Exercises host-driven entrance and exit transitions on dynamically added/removed cards (up to
//! five visible), nested overlays whose exit is superseded by their parent card's exit, a
//! standalone exiting overlay, and blocking the app thread while transitions run.

use std::thread;
use std::time::Duration;

use gpui::android::{
	AnchorAlign, AnchorSide, Animated, CubicBezier, StyledExt, Timing, TransitionElement, overlay,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Div, Result, Stateful, StyleRefinement, Window, WindowHandle,
	WindowOptions, black, div, px, relative, rgb, transparent_black, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const RED: u32 = 0xc0_3030;
const BLUE: u32 = 0x3b_6ea5;

const SIZE: f32 = 40.;
const RISE: f32 = 24.;
const STRIPE: f32 = 8.;
const TWEEN: Duration = Duration::from_secs(1);
const BLOCKED: Duration = Duration::from_secs(2);
const SHOWN: u32 = 5;

/// The app's one screen.
#[derive(Debug)]
pub struct Presence {
	added: u32,
	woken: u32,
	noted: bool,
}

impl Presence {
	fn add(&mut self, cx: &mut Context<Self>) {
		self.added += 1;
		cx.notify();
	}

	fn undo(&mut self, cx: &mut Context<Self>) {
		self.added = (self.added - 1).max(1);
		cx.notify();
	}

	fn wake(&mut self, cx: &mut Context<Self>) {
		self.woken += 1;
		cx.notify();
	}
}

impl Render for Presence {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let first = self.added.saturating_sub(SHOWN - 1).max(1);
		let block = cx.listener(|presence: &mut Self, _, _, cx| {
			presence.add(cx);
			let timers = cx.background_executor().clone();
			cx.spawn(async move |presence, cx| {
				// Let the render that adds the card reach the host first.
				timers.timer(Duration::from_millis(50)).await;
				thread::sleep(BLOCKED);
				presence.update(cx, Self::wake).ok();
			})
			.detach();
		});
		let note = cx.listener(|presence: &mut Self, _, _, cx| {
			presence.noted = !presence.noted;
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.p(px(16.))
			.bg(white())
			.text_xs()
			.child(
				div().w(px(300.)).h(px(SIZE + RISE)).bg(rgb(GRAY)).child(
					div()
						.flex()
						.items_start()
						.gap_x(px(8.))
						.h_full()
						.children((first..=self.added).map(card)),
				),
			)
			.child(format!("Added: {}", self.added))
			.child(format!("Woken: {}", self.woken))
			.child(
				div()
					.id("add")
					.child("Add")
					.on_click(cx.listener(|presence: &mut Self, _, _, cx| presence.add(cx))),
			)
			.child(div().id("block").child("Add and block").on_click(block))
			.child(div().id("note").child("Note").on_click(note))
			.children(self.noted.then(note_overlay))
			.child(
				div()
					.id("undo")
					.child("Undo")
					.on_click(cx.listener(|presence: &mut Self, _, _, cx| presence.undo(cx))),
			)
	}
}

fn card(number: u32) -> Stateful<Div> {
	let tween = Timing::tween(TWEEN, CubicBezier::LINEAR);
	let away = |style: StyleRefinement| {
		style
			.opacity(0.)
			.translate_y(relative(RISE / SIZE))
			.bg(rgb(RED))
	};
	div()
		.id(("card", number))
		.size(px(SIZE))
		.bg(rgb(BLUE))
		.text_color(transparent_black())
		.child(format!("Card {number}"))
		.child(
			div()
				.absolute()
				.left(px(0.))
				.bottom(px(0.))
				.w(px(SIZE))
				.h(px(STRIPE))
				.p(px(2.))
				.child(div().size_full().bg(white()))
				.entrance(|style| style.opacity(0.)),
		)
		.child(
			overlay()
				.anchor(AnchorSide::Bottom, AnchorAlign::Start)
				.child(
					div()
						.size(px(8.))
						.bg(black())
						.text_color(transparent_black())
						.child(format!("Badge {number}")),
				)
				.exit(|style| style.opacity(0.))
				.transition(Animated::Opacity, tween),
		)
		.entrance(away)
		.exit(away)
		.transition(Animated::Opacity, tween)
		.transition(Animated::Translate, tween)
		.transition(Animated::Background, tween)
}

fn note_overlay() -> AnyElement {
	overlay()
		.flex()
		.flex_col()
		.justify_end()
		.p(px(16.))
		.child(
			div()
				.p(px(12.))
				.bg(black())
				.text_color(white())
				.child("A note"),
		)
		.exit(|style| style.opacity(0.))
		.transition(Animated::Opacity, Timing::tween(TWEEN, CubicBezier::LINEAR))
		.into_any_element()
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Presence>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Presence {
			added: 1,
			woken: 0,
			noted: false,
		})
	})
}
