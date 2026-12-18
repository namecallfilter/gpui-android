//! Exercises host-driven `DrivenValue` bindings (free, looping, and press-driven) across
//! translation, opacity, background, visibility, width, rotation, scale, margin, and text/SVG
//! tinting. Covers animation settlement (`Settled::Completed`/`Interrupted`), rebinding between
//! values and transitions, unhooking/hiding press sources, and blocking the app thread while host
//! values keep running.

use std::borrow::Cow;
use std::thread;
use std::time::Duration;

use gpui::android::{
	Animated, BackHandlingElement, Bound, CubicBezier, DrivenElement, DrivenValue, Edge, Repeat,
	Settled, Timing, TouchTargetElement, TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	App, Application, AssetSource, DefiniteLength, Div, Entity, FontWeight, Result, SharedString,
	Stateful, Window, WindowHandle, WindowOptions, black, div, px, relative, rgb, svg,
	transparent_black, white,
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

const TARGET: f32 = 96.;
const STAGE: f32 = 300.;
const PANEL: f32 = 200.;
const BAR: f32 = 8.;
const SPINNER: f32 = 48.;
const TINT: f32 = 32.;
const PUSH: f32 = 16.;
const SLIDE: Duration = Duration::from_secs(2);

/// The app's one screen.
#[derive(Debug)]
pub struct Values {
	shown: Entity<DrivenValue>,
	turned: Entity<DrivenValue>,
	pressed: Entity<DrivenValue>,
	// Separate view so spinner re-renders in Values leave these bindings untouched.
	tints: Entity<Tints>,
	right_presses: bool,
	rest: Rest,
	right_shown: bool,
	bar: Bar,
	spinning: bool,
	renders: u32,
	slides: u32,
	slid: Option<Settled>,
}

#[derive(Clone, Copy, Debug)]
enum Rest {
	Near,
	Far,
}

#[derive(Clone, Copy, Debug)]
enum Bar {
	Panel,
	Press,
}

impl Values {
	fn show(&mut self, number: f32, cx: &mut Context<Self>) {
		self.shown.update(cx, |shown, cx| shown.set(number, cx));
	}

	fn slide_in(&mut self, cx: &mut Context<Self>) {
		let timing = Timing::tween(SLIDE, CubicBezier::LINEAR);
		let slid = self
			.shown
			.update(cx, |shown, cx| shown.animate_to(1., timing, cx));
		cx.spawn(async move |values, cx| {
			let slid = slid.await;
			values
				.update(cx, |values, cx| {
					values.slides += 1;
					values.slid = Some(slid);
					cx.notify();
				})
				.ok();
		})
		.detach();
	}

	fn squeeze(&self, cx: &mut Context<Self>) -> Div {
		let pressed = &self.pressed;
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.child(
				div()
					.flex()
					.gap_x(px(16.))
					.child(button("Left").presses(pressed))
					.when(self.right_shown, |row| {
						row.child(button("Right").touch_target(px(TARGET)).when_else(
							self.right_presses,
							|right| {
								right
									.presses(pressed)
									.bind(pressed, Bound::opacity([(0., 1.), (1., 0.5)]))
							},
							|right| right.rounded(px(8.)),
						))
					})
					.child(
						labelled("Squeezed")
							.size(px(SPINNER))
							.bg(rgb(RED))
							.bind(pressed, Bound::scale_x([(0., 1.), (1., 0.5)]))
							.when_else(
								self.right_presses,
								|squeezed| {
									squeezed.bind(
										pressed,
										Bound::margin(Edge::Left, [(0., px(0.)), (1., px(PUSH))]),
									)
								},
								|squeezed| {
									squeezed
										.ml(px(match self.rest {
											Rest::Near => PUSH / 2.,
											Rest::Far => PUSH * 0.75,
										}))
										.transition(
											Animated::Margin,
											Timing::tween(SLIDE, CubicBezier::LINEAR),
										)
								},
							),
					),
			)
			.child(format!("Pressed: {:.2}", pressed.read(cx).number()))
			.child(self.controls(cx))
	}

	fn controls(&self, cx: &mut Context<Self>) -> Div {
		div()
			.flex()
			.gap_x(px(16.))
			.child(
				div()
					.id("hook")
					.child(if self.right_presses { "Unhook" } else { "Hook" })
					.on_click(cx.listener(|values: &mut Self, _, _, cx| {
						values.right_presses = !values.right_presses;
						cx.notify();
					})),
			)
			.child(
				div()
					.id("further")
					.child(match self.rest {
						Rest::Near => "Further",
						Rest::Far => "Nearer",
					})
					.on_click(cx.listener(|values: &mut Self, _, _, cx| {
						values.rest = match values.rest {
							Rest::Near => Rest::Far,
							Rest::Far => Rest::Near,
						};
						cx.notify();
					})),
			)
			.child(
				div()
					.id("hide")
					.child(if self.right_shown { "Hide" } else { "Show" })
					.on_click(cx.listener(|values: &mut Self, _, _, cx| {
						values.right_shown = !values.right_shown;
						cx.notify();
					})),
			)
			.child(
				div()
					.id("follow")
					.child(match self.bar {
						Bar::Panel => "Follow press",
						Bar::Press => "Follow panel",
					})
					.on_click(cx.listener(|values: &mut Self, _, _, cx| {
						values.bar = match values.bar {
							Bar::Panel => Bar::Press,
							Bar::Press => Bar::Panel,
						};
						cx.notify();
					})),
			)
	}

	fn stage(&self, cx: &mut Context<Self>) -> Div {
		let shown = &self.shown;
		let grown = match self.bar {
			Bar::Panel => shown,
			Bar::Press => &self.pressed,
		};
		let scrim = labelled("Scrim")
			.absolute()
			.top_0()
			.left_0()
			.size_full()
			.bg(black())
			.bind(shown, Bound::opacity([(0.25, 0.), (1., 0.5)]));
		let out: DefiniteLength = relative(1.);
		let panel = labelled("Panel")
			.absolute()
			.top_0()
			.left_0()
			.size(px(PANEL))
			.bind(shown, Bound::translate_x([(0., out), (1., px(0.).into())]))
			.bind(shown, Bound::background([(0., rgb(RED)), (1., rgb(BLUE))]))
			.bind(shown, Bound::hidden_at(0.))
			.on_back(cx.listener(|values: &mut Self, _, _, cx| values.show(0., cx)));
		let bar = labelled("Bar")
			.absolute()
			.bottom_0()
			.left_0()
			.h(px(BAR))
			.bg(rgb(BLUE))
			.bind(
				grown,
				Bound::width([(0., px(0.).into()), (1., relative(1.))]),
			);
		div()
			.relative()
			.size(px(STAGE))
			.bg(rgb(GRAY))
			.child(scrim)
			.child(panel)
			.child(bar)
	}
}

impl Render for Values {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		let turned = &self.turned;
		let spinner = div().when(!self.spinning, Styled::invisible).child(
			labelled("Spinner")
				.size(px(SPINNER))
				.bg(rgb(BLUE))
				.bind(turned, Bound::rotate([(0., 0.), (1., 360.)]))
				.bind(turned, Bound::hidden_at(0.)),
		);
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.p(px(16.))
			.bg(white())
			.text_xs()
			.child(self.stage(cx))
			.child(format!("Renders: {}", self.renders))
			.children(
				[
					("open", "Open", 1.),
					("half", "Half", 0.5),
					("close", "Close", 0.),
				]
				.map(|(id, label, number)| {
					div().id(id).child(label).on_click(cx.listener(
						move |values: &mut Self, _, _, cx| {
							values.show(number, cx);
						},
					))
				}),
			)
			.child(
				div()
					.id("slide")
					.child("Slide in")
					.on_click(cx.listener(|values: &mut Self, _, _, cx| values.slide_in(cx))),
			)
			.child(match self.slid {
				None => format!("Slides: {}", self.slides),
				Some(Settled::Completed(number)) => {
					format!("Slides: {}, completed at {number:.2}", self.slides)
				}
				Some(Settled::Interrupted(number)) => {
					format!("Slides: {}, interrupted at {number:.2}", self.slides)
				}
			})
			.child(spinner)
			.child(format!("Turned: {:.2}", turned.read(cx).number()))
			.child(
				div()
					.id("spin")
					.child(if self.spinning { "Stop" } else { "Spin" })
					.on_click(cx.listener(|values: &mut Self, _, _, cx| {
						values.spinning = !values.spinning;
						cx.notify();
					})),
			)
			.child(
				div()
					.id("block")
					.child("Block")
					.on_click(|_, _, _| thread::sleep(Duration::from_secs(2))),
			)
			.child(self.squeeze(cx))
			.child(self.tints.clone())
	}
}

#[derive(Debug)]
struct Tints {
	shown: Entity<DrivenValue>,
}

impl Render for Tints {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let shown = &self.shown;
		let icon = |label, from, to| {
			labelled(label).relative().size(px(TINT)).child(
				svg()
					.path(SQUARE)
					.absolute()
					.top_0()
					.left_0()
					.size_full()
					.bind(shown, Bound::text_color([(0., rgb(from)), (1., rgb(to))])),
			)
		};
		div()
			.flex()
			.gap_x(px(16.))
			.child(
				div()
					.text_size(px(TINT))
					.font_weight(FontWeight::BOLD)
					.bind(shown, Bound::text_color([(0., rgb(RED)), (1., rgb(BLUE))]))
					.child("Tinted"),
			)
			.child(icon("Bluing", RED, BLUE))
			.child(icon("Reddening", BLUE, RED))
	}
}

fn button(label: &'static str) -> Stateful<Div> {
	div().id(label).p(px(16.)).bg(rgb(GRAY)).child(label)
}

fn labelled(label: &'static str) -> Div {
	div().text_color(transparent_black()).child(label)
}

/// Opens the app's window, with the panel out and the spinner hidden.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Values>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| {
			let shown = cx.new(|cx| DrivenValue::free(0., cx));
			let tints = cx.new(|_| Tints {
				shown: shown.clone(),
			});
			Values {
				shown,
				tints,
				turned: cx
					.new(|cx| DrivenValue::looping(Duration::from_secs(1), Repeat::Restart, cx)),
				pressed: cx.new(|cx| {
					DrivenValue::pressed(Timing::spring(800., 1.), Timing::spring(200., 1.), cx)
				}),
				right_presses: true,
				rest: Rest::Near,
				right_shown: true,
				bar: Bar::Panel,
				spinning: false,
				renders: 0,
				slides: 0,
				slid: None,
			}
		})
	})
}
