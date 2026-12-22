//! Controls that aren't Material's, built as an app or an outside crate builds them: from the
//! public API of `gpui-android` alone, without its components. Each new building block of the
//! engine adds a use of it here.

use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui::android::{
	Accessibility, AccessibleElement, Bound, Brush, BrushDrawing, Drag, DragReleased,
	DrivenElement, DrivenValue, Role, SafeAreaElement, StrokeTrim, StyledExt,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Axis, Bounds, Entity, FontWeight, LinearColorStop, Path, PathBuilder, Pixels,
	Result, SharedString, Subscription, Window, WindowHandle, WindowOptions, canvas, div,
	linear_color_stop, point, px, rgb, size, white,
};

const GREEN: u32 = 0x34_c759;
const RED: u32 = 0xff_3b30;
const TRACK: u32 = 0xe9_e9ea;
const PERIODS: [&str; 3] = ["Day", "Week", "Month"];
const SLIDE_WIDTH: f32 = 280.;
const KNOB: f32 = 40.;
const KNOB_INSET: f32 = 2.;

/// What a control calls with the value that a tap asks for.
type Handler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen: a headline, a switch, a segmented control, a stepper and a meter and a ring
/// of what it counts, and what they are set to, and a slide to confirm.
#[derive(Debug)]
pub struct Blocks {
	wifi: bool,
	period: usize,
	cups: u32,
	slide: Entity<SlideToConfirm>,
}

impl Render for Blocks {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let wifi = Switch::new(
			"wifi",
			self.wifi,
			cx.listener(|blocks: &mut Self, on: &bool, _, cx| {
				blocks.wifi = *on;
				cx.notify();
			}),
		);
		let period = Segmented::new(
			"period",
			PERIODS,
			self.period,
			cx.listener(|blocks: &mut Self, index: &usize, _, cx| {
				blocks.period = *index;
				cx.notify();
			}),
		);
		let cups = Stepper::new(
			"cups",
			self.cups,
			0..=3,
			cx.listener(|blocks: &mut Self, cups: &u32, _, cx| {
				blocks.cups = *cups;
				cx.notify();
			}),
		);
		let level = f32::from(u8::try_from(self.cups).expect("the stepper stops at 3 cups")) / 3.;
		let wifi_state = if self.wifi { "on" } else { "off" };
		div()
			.flex()
			.flex_col()
			.gap_4()
			.size_full()
			.safe_area_padding()
			.p_4()
			.bg(white())
			.child(Headline::new("Your day"))
			.child(labelled("Wi-Fi", wifi))
			.child(period)
			.child(labelled("Cups", cups))
			.child(labelled("Level", Meter::new(level)))
			.child(labelled("Round", Ring::new(level)))
			.child(div().child(format!(
				"Wi-Fi {wifi_state}, {}, {} cups",
				PERIODS[self.period], self.cups
			)))
			.child(self.slide.clone())
	}
}

fn labelled(label: &'static str, control: impl IntoElement) -> impl IntoElement {
	div()
		.flex()
		.items_center()
		.justify_between()
		.child(label)
		.child(control)
}

/// A headline that one gradient fills from its first letter to its last.
#[derive(IntoElement)]
pub struct Headline {
	words: SharedString,
}

impl Headline {
	/// A headline of `words`.
	#[must_use]
	pub fn new(words: impl Into<SharedString>) -> Self {
		Self {
			words: words.into(),
		}
	}
}

impl RenderOnce for Headline {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		// A text in a row is as wide as its letters, which is the box that its brush fills.
		div()
			.flex()
			.text_size(px(28.))
			.font_weight(FontWeight::BOLD)
			.text_brush(Brush::linear_gradient(90., red_to_green()))
			.child(self.words)
	}
}

/// A switch in the style of iOS: a green track when it is on, with its knob at the end.
#[derive(IntoElement)]
pub struct Switch {
	id: SharedString,
	on: bool,
	on_toggle: Handler<bool>,
}

impl Switch {
	/// A switch that calls `on_toggle` with the state that a tap asks for. Its test tag is `id`.
	#[must_use]
	pub fn new(
		id: impl Into<SharedString>, on: bool,
		on_toggle: impl Fn(&bool, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			id: id.into(),
			on,
			on_toggle: Rc::new(on_toggle),
		}
	}
}

impl RenderOnce for Switch {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let Self { id, on, on_toggle } = self;
		div()
			.id(id.clone())
			.test_tag(id)
			.flex()
			.items_center()
			.when(on, Styled::justify_end)
			.w(px(51.))
			.h(px(31.))
			.p(px(2.))
			.rounded_full()
			.bg(rgb(if on { GREEN } else { TRACK }))
			.accessibility(|a| a.role(Role::Switch).checked(on))
			.on_click(move |_, window, cx| on_toggle(&!on, window, cx))
			.child(div().size(px(27.)).rounded_full().bg(white()).shadow_sm())
	}
}

/// A segmented control in the style of iOS: its options side by side in a grey track, the chosen
/// one on a white thumb.
#[derive(IntoElement)]
pub struct Segmented {
	id: SharedString,
	options: Vec<SharedString>,
	selected: usize,
	on_select: Handler<usize>,
}

impl Segmented {
	/// A control that calls `on_select` with the index of the option that is tapped. The test tag
	/// of each option is `id`, a dash and its index.
	#[must_use]
	pub fn new(
		id: impl Into<SharedString>, options: impl IntoIterator<Item = impl Into<SharedString>>,
		selected: usize, on_select: impl Fn(&usize, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			id: id.into(),
			options: options.into_iter().map(Into::into).collect(),
			selected,
			on_select: Rc::new(on_select),
		}
	}
}

impl RenderOnce for Segmented {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let Self {
			id,
			options,
			selected,
			on_select,
		} = self;
		div()
			.flex()
			.p(px(2.))
			.rounded(px(9.))
			.bg(rgb(TRACK))
			.accessibility(Accessibility::selectable_group)
			.children(options.into_iter().enumerate().map(|(index, option)| {
				let on_select = Rc::clone(&on_select);
				let chosen = index == selected;
				div()
					.id(index)
					.test_tag(format!("{id}-{index}"))
					.flex_1()
					.py(px(6.))
					.rounded(px(7.))
					.text_center()
					.when(chosen, |segment| segment.bg(white()).shadow_sm())
					.accessibility(|a| a.role(Role::RadioButton).checked(chosen))
					.on_click(move |_, window, cx| on_select(&index, window, cx))
					.child(option)
			}))
	}
}

/// A stepper in the style of iOS: a minus and a plus that move a count within its bounds, each
/// dimmed and inert at its bound.
#[derive(IntoElement)]
pub struct Stepper {
	id: SharedString,
	value: u32,
	bounds: RangeInclusive<u32>,
	on_change: Handler<u32>,
}

impl Stepper {
	/// A stepper that calls `on_change` with the count that a tap asks for. The test tags of its
	/// buttons are `id` followed by `-decrease` and `-increase`.
	#[must_use]
	pub fn new(
		id: impl Into<SharedString>, value: u32, bounds: RangeInclusive<u32>,
		on_change: impl Fn(&u32, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			id: id.into(),
			value,
			bounds,
			on_change: Rc::new(on_change),
		}
	}
}

impl RenderOnce for Stepper {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let Self {
			id,
			value,
			bounds,
			on_change,
		} = self;
		let step = |name: &str, label: &'static str, sign: &'static str, to: Option<u32>| {
			let on_change = Rc::clone(&on_change);
			let to = to.filter(|to| bounds.contains(to));
			div()
				.id(SharedString::from(format!("{id}-{name}")))
				.test_tag(format!("{id}-{name}"))
				.w(px(47.))
				.py(px(4.))
				.text_center()
				.when(to.is_none(), |button| button.opacity(0.3))
				.accessibility(|a| a.role(Role::Button).label(label).disabled(to.is_none()))
				.when_some(to, |button, to| {
					button.on_click(move |_, window, cx| on_change(&to, window, cx))
				})
				.child(sign)
		};
		div()
			.flex()
			.rounded(px(8.))
			.bg(rgb(TRACK))
			.child(step("decrease", "Decrease", "−", value.checked_sub(1)))
			.child(step("increase", "Increase", "+", value.checked_add(1)))
	}
}

/// A meter in the style of a battery's level: a faint track, and a bar along it to the fraction
/// that is full. One gradient spans the whole track, from red at its start to green at its end, so
/// a bar part of the way along has only the colors up to there.
#[derive(IntoElement)]
pub struct Meter {
	full: f32,
}

impl Meter {
	/// A meter `full` of the way along, from 0 to 1.
	#[must_use]
	pub fn new(full: f32) -> Self {
		Self {
			full: full.clamp(0., 1.),
		}
	}
}

impl RenderOnce for Meter {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let Self { full } = self;
		canvas(
			|_, _, _| (),
			move |track, (), window, _| {
				let level =
					Brush::linear_gradient_between(point(0., 0.5), point(1., 0.5), red_to_green())
						.relative_to(track);
				window.paint_path_brush(bar(track), &level.opacity(0.25));
				let filled = size(track.size.width * full, track.size.height);
				window.paint_path_brush(bar(Bounds::new(track.origin, filled)), &level);
			},
		)
		.w(px(120.))
		.h(px(6.))
		.accessibility(move |a| a.role(Role::ProgressIndicator).range(0.0..=1.0, full))
	}
}

/// A ring in the style of an activity ring: a faint circle, and an arc over it clockwise from its
/// top to the fraction that is full, colored round the turn from red to green.
#[derive(IntoElement)]
pub struct Ring {
	full: f32,
}

impl Ring {
	/// A ring `full` of the way round, from 0 to 1.
	#[must_use]
	pub fn new(full: f32) -> Self {
		Self {
			full: full.clamp(0., 1.),
		}
	}
}

impl RenderOnce for Ring {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let Self { full } = self;
		canvas(
			|_, _, _| (),
			move |bounds, (), window, _| {
				window.paint_path(circle(bounds, 1.), rgb(TRACK));
				let round =
					Brush::sweep_gradient(point(0.5, 0.5), 0., red_to_green()).relative_to(bounds);
				window.paint_path_brush(circle(bounds, full), &round);
			},
		)
		.size(px(28.))
		.accessibility(move |a| a.role(Role::ProgressIndicator).range(0.0..=1.0, full))
	}
}

fn red_to_green() -> [LinearColorStop; 2] {
	[
		linear_color_stop(rgb(RED), 0.),
		linear_color_stop(rgb(GREEN), 1.),
	]
}

/// A stroke round the circle in the square `bounds`, clockwise from its top, `round` of the way.
fn circle(bounds: Bounds<Pixels>, round: f32) -> Path {
	let width = px(4.);
	let radius = (bounds.size.width - width) / 2.;
	let radii = point(radius, radius);
	let center = bounds.center();
	let top = point(center.x, center.y - radius);
	let bottom = point(center.x, center.y + radius);
	let mut builder = PathBuilder::stroke(width).trim(0., round);
	builder.move_to(top);
	builder.arc_to(radii, px(0.), false, true, bottom);
	builder.arc_to(radii, px(0.), false, true, top);
	builder.build().expect("a ring's bounds are finite")
}

fn bar(bounds: Bounds<Pixels>) -> Path {
	let mut builder = PathBuilder::fill();
	let corners = [
		bounds.origin,
		bounds.top_right(),
		bounds.bottom_right(),
		bounds.bottom_left(),
	];
	builder.add_polygon(&corners, true);
	builder.build().expect("a meter's bounds are finite")
}

/// A slide to confirm in the style of iOS: a knob that the finger drags along a track to its end,
/// and that springs back if it is let go short of it. It confirms as the finger lets the knob go
/// toward the end, before the knob gets there.
#[derive(Debug)]
pub struct SlideToConfirm {
	knob: Entity<DrivenValue>,
	confirmed: bool,
	_released: Subscription,
}

impl SlideToConfirm {
	fn new(cx: &mut Context<Self>) -> Self {
		let knob = cx.new(|cx| DrivenValue::free(0., cx));
		let released = cx.subscribe(&knob, |slide: &mut Self, _, released: &DragReleased, cx| {
			slide.confirmed = released.snap == Some(1) && !released.cancelled;
			cx.notify();
		});
		Self {
			knob,
			confirmed: false,
			_released: released,
		}
	}
}

impl Render for SlideToConfirm {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let travel = px(SLIDE_WIDTH - KNOB - 2. * KNOB_INSET);
		let label = if self.confirmed {
			"Confirmed"
		} else {
			"Slide to confirm"
		};
		div()
			.test_tag("slide")
			.relative()
			.flex()
			.items_center()
			.justify_center()
			.w(px(SLIDE_WIDTH))
			.h(px(KNOB + 2. * KNOB_INSET))
			.rounded_full()
			.bg(rgb(if self.confirmed { GREEN } else { TRACK }))
			.accessibility(|a| a.label(label))
			.child(label)
			.child(
				div()
					.absolute()
					.left(px(KNOB_INSET))
					.size(px(KNOB))
					.rounded_full()
					.bg(white())
					.shadow_sm()
					.bind(&self.knob, Bound::translate_x([(0., px(0.)), (1., travel)])),
			)
			.drag(
				Drag::new(Axis::Horizontal, &self.knob)
					.travel(travel)
					.snap_points([0., 1.]),
			)
	}
}

/// Opens the app's window, with Wi-Fi off, a week chosen and two cups.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Blocks>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Blocks {
			wifi: false,
			period: 1,
			cups: 2,
			slide: cx.new(SlideToConfirm::new),
		})
	})
}
