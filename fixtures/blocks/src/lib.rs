//! Controls that aren't Material's, built as an app or an outside crate builds them: from the
//! public API of `gpui-android` alone, without its components. Each new building block of the
//! engine adds a use of it here.

mod action_sheet;
mod appointment;
mod brew_timer;
mod day_strip;
mod extras_menu;
mod fader;
mod lit_words;
mod mentions;
mod paged_list;

use std::f32::consts::TAU;
use std::iter;
use std::ops::RangeInclusive;
use std::rc::Rc;

pub use action_sheet::ActionSheet;
pub use appointment::Appointment;
pub use brew_timer::BrewTimer;
pub use day_strip::DayStrip;
pub use extras_menu::ExtrasMenu;
pub use fader::Fader;
use gpui::android::{
	Accessibility, AccessibleElement, BlendMode, BlendedDrawing, Bound, Brush, BrushDrawing,
	BrushStop, ColorFilter, Drag, DragReleased, DrawnElement, DrivenElement, DrivenValue, Hyphens,
	Layer, LayeredDrawing, LineBreak, MeasuredElement, PointerAction, PointerClaim, PointerEvent,
	PointerEventElement, PointerOptions, Role, SafeAreaElement, StrokeTrim, StyledExt,
	StyledTextExt, TextDirection, TextInputState, TextMetrics, Timing, WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Axis, Bounds, BoxShadow, ClickEvent, Corners, Entity, FontWeight,
	LinearColorStop, Path, PathBuilder, Pixels, Point, PromptLevel, Result, SharedString,
	StyledText, Subscription, TextStyle, Window, WindowHandle, WindowOptions, black, canvas, div,
	fill, linear_color_stop, pattern_slash, point, px, rgb, size, white,
};
pub use lit_words::LitWords;
pub use mentions::Mentions;
pub use paged_list::{PageButtons, PagedList};

const GREEN: u32 = 0x34_c759;
const RED: u32 = 0xff_3b30;
const TRACK: u32 = 0xe9_e9ea;
const MUTED: u32 = 0xae_aeb2;
const BLUE: u32 = 0x00_7aff;
const MARKER: u32 = 0xff_f3a3;
const PERIODS: [&str; 3] = ["Day", "Week", "Month"];
const SIZES: [(&str, f32); 3] = [("Small", 14.), ("Normal", 16.), ("Large", 20.)];
const SLIDE_WIDTH: f32 = 280.;
const KNOB: f32 = 40.;
const KNOB_INSET: f32 = 2.;
const PHOTO: f32 = 72.;
const PHOTO_COLUMNS: usize = 4;
const PHOTOS: usize = 8;
const STICKER_REACH: f32 = 1000.;
const LONG_NOTE: &str = "Coffee keeps most people awake for about five hours, and half of what is in \
                         a cup at noon is still there in the evening. Two cups a day are fine for \
                         nearly everyone, and a third is best drunk before lunch.";
const SHORT_NOTE: &str = "Tea counts too.";
const MOTTO: &str = "Tea or sleep";
const MOTTO_WIDTH: Pixels = px(280.);
const MOTTO_SIZES: [f32; 4] = [57., 45., 36., 28.];

/// What a control calls with the value that a tap asks for.
type Handler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen, which scrolls, with each control and what is set with them.
#[derive(Debug)]
pub struct Blocks {
	wifi: bool,
	period: usize,
	cups: u32,
	size: usize,
	/// How high everything on the page is, as it was last laid out.
	laid_out: Pixels,
	/// How high everything on the page was once it was laid out in the size it has.
	height: Option<Pixels>,
	timer: Entity<BrewTimer>,
	words: Entity<LitWords>,
	slide: Entity<SlideToConfirm>,
	photos: Entity<PhotoGrid>,
	sticker: Entity<Sticker>,
	own_prompts: bool,
	signature: Entity<Signature>,
	extras: Entity<ExtrasMenu>,
	fader: Entity<Fader>,
	days: Entity<DayStrip>,
	rows: Entity<PagedList>,
	message: Entity<Mentions>,
}

impl Blocks {
	/// Shows how high the page is once it is laid out as it now is.
	fn measure(window: &mut Window, cx: &Context<Self>) {
		cx.on_next_frame(window, |blocks, _, cx| {
			blocks.height = Some(blocks.laid_out);
			cx.notify();
		});
	}

	/// Sets how big a rem is, which the page's lengths in rems follow, and its texts, which are a rem
	/// big unless they say otherwise.
	fn size_picker(&self, cx: &Context<Self>) -> Segmented {
		Segmented::new(
			"size",
			SIZES.map(|(name, _)| name),
			self.size,
			cx.listener(|blocks: &mut Self, index: &usize, window, cx| {
				blocks.size = *index;
				window.set_rem_size(px(SIZES[*index].1));
				Self::measure(window, cx);
				cx.notify();
			}),
		)
	}

	fn show_own_prompts(&mut self, own: bool, cx: &mut Context<Self>) {
		self.own_prompts = own;
		if own {
			cx.set_prompt_builder(|_, message, _, answers, prompt, window, cx| {
				let sheet = cx.new(|cx| ActionSheet::new(message, answers, cx));
				prompt.with_view(sheet, window, cx)
			});
		} else {
			cx.reset_prompt_builder();
		}
		cx.notify();
	}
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
		let own_prompts = Switch::new(
			"own-prompts",
			self.own_prompts,
			cx.listener(|blocks: &mut Self, own: &bool, _, cx| blocks.show_own_prompts(*own, cx)),
		);
		let level = f32::from(u8::try_from(self.cups).expect("the stepper stops at 3 cups")) / 3.;
		let wifi_state = if self.wifi { "on" } else { "off" };
		let laid_out = cx.listener(|blocks: &mut Self, bounds: &Bounds<Pixels>, _, _| {
			blocks.laid_out = bounds.size.height;
		});
		let blocks = div()
			.flex()
			.flex_col()
			.gap_4()
			.p_4()
			.on_layout(laid_out)
			.child(
				div()
					.flex()
					.items_center()
					.justify_between()
					.child(Headline::new("Your day"))
					.child(Avatar::new("AL", self.wifi)),
			)
			.child(Appointment)
			.child(labelled("Wi-Fi", wifi))
			.child(period)
			.child(labelled("Cups", cups))
			.child(labelled("Level", Meter::new(level, level + 1. / 3.)))
			.child(labelled("Round", Ring::new(level, 3)))
			.child(div().child(format!(
				"Wi-Fi {wifi_state}, {}, {} cups",
				PERIODS[self.period], self.cups
			)))
			.child(FittedText {
				text: MOTTO.into(),
				width: MOTTO_WIDTH,
				sizes: &MOTTO_SIZES,
			})
			.child(Excerpt::new("long-note", LONG_NOTE, 2))
			.child(Excerpt::new("short-note", SHORT_NOTE, 2))
			.child(self.words.clone())
			.child(self.message.clone())
			.child(self.size_picker(cx))
			.child(match self.height {
				Some(height) => format!("The page is {:.0} high", f32::from(height)),
				None => "Measuring the page".to_owned(),
			})
			.child(self.timer.clone())
			.child(self.slide.clone())
			.child(self.photos.clone())
			.child(labelled("Hold to move", self.sticker.clone()))
			.child(labelled("Prompts of its own", own_prompts))
			.child(self.signature.clone())
			.child(self.extras.clone())
			.child(self.fader.clone())
			.child(self.days.clone())
			.child(self.rows.clone());
		div()
			.id("page")
			.size_full()
			.overflow_y_scroll()
			.safe_area_padding()
			.bg(white())
			.child(blocks)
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

/// A headline that one gradient fills from its first letter to its last, over the stroke of a marker
/// that reaches a little past them.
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
			.draw_behind(|bounds, window, _| {
				let stroke = Bounds {
					origin: bounds.origin + point(px(-4.), bounds.size.height * 0.6),
					size: size(bounds.size.width + px(8.), bounds.size.height * 0.3),
				};
				window.paint_quad(fill(stroke, rgb(MARKER)).corner_radii(px(4.)));
			})
			.child(self.words)
	}
}

/// Initials on a gradient, in a ring that another goes round, as apps mark who has a new story. Who is
/// online has a dot in a gap cut out of both, whatever the avatar is on, and who is not is gray.
#[derive(IntoElement)]
pub struct Avatar {
	initials: SharedString,
	online: bool,
}

impl Avatar {
	/// The avatar of who has the `initials`.
	#[must_use]
	pub fn new(initials: impl Into<SharedString>, online: bool) -> Self {
		Self {
			initials: initials.into(),
			online,
		}
	}
}

impl RenderOnce for Avatar {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let [red, green] = red_to_green();
		let round = [
			red,
			LinearColorStop {
				percentage: 0.5,
				..green
			},
			linear_color_stop(rgb(RED), 1.),
		];
		let round_corner = |reach: f32, across: f32| {
			div()
				.absolute()
				.right(px(-reach))
				.bottom(px(-reach))
				.size(px(across))
				.rounded_full()
		};
		let gap = round_corner(5., 20.)
			.bg(black())
			.blend_mode(BlendMode::DestinationOut);
		let initials = div()
			.flex()
			.items_center()
			.justify_center()
			.size(px(56.))
			.rounded_full()
			.bg(Brush::linear_gradient(180., [green, red]).opacity(0.25))
			.border(px(3.))
			.border_brush(Brush::sweep_gradient(point(0.5, 0.5), 0., round))
			.child(self.initials);
		let avatar = div().relative();
		if self.online {
			avatar
				.child(initials.layer().child(gap))
				.child(round_corner(-1., 14.).bg(rgb(GREEN)))
		} else {
			avatar.child(initials.color_filter(gray()))
		}
	}
}

/// Each color as gray as it is bright.
fn gray() -> ColorFilter {
	#[rustfmt::skip]
	let matrix = [
		0.213, 0.715, 0.072, 0., 0.,
		0.213, 0.715, 0.072, 0., 0.,
		0.213, 0.715, 0.072, 0., 0.,
		0., 0., 0., 1., 0.,
	];
	ColorFilter::matrix(matrix)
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

/// A meter in the style of a battery's level: a faint, sunken track, and a bar along it to the
/// fraction that is full. One gradient spans the whole track, from red at its start to green at its
/// end, so a bar part of the way along has only the colors up to there. Stripes go on from the bar
/// to the fraction that is expected.
#[derive(IntoElement)]
pub struct Meter {
	full: f32,
	expected: f32,
}

impl Meter {
	/// A meter `full` of the way along, from 0 to 1, that is expected to be `expected` of it.
	#[must_use]
	pub fn new(full: f32, expected: f32) -> Self {
		Self {
			full: full.clamp(0., 1.),
			expected: expected.clamp(0., 1.),
		}
	}
}

impl RenderOnce for Meter {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let Self { full, expected } = self;
		canvas(
			|_, _, _| (),
			move |track, (), window, _| {
				let level =
					Brush::linear_gradient_between(point(0., 0.5), point(1., 0.5), red_to_green())
						.relative_to(track);
				window.paint_path_brush(bar(track), &level.opacity(0.25));
				let sunken = BoxShadow::new(px(0.), px(1.), black().opacity(0.25)).inset();
				window.paint_inset_shadows(track, Corners::default(), &[sunken]);
				let reached = |fraction| Bounds {
					size: size(track.size.width * fraction, track.size.height),
					..track
				};
				let stripes = pattern_slash(rgb(MUTED), 2., 2.);
				window.paint_quad(fill(reached(expected), stripes));
				window.paint_path_brush(bar(reached(full)), &level);
			},
		)
		.w(px(120.))
		.h(px(6.))
		.accessibility(move |a| a.role(Role::ProgressIndicator).range(0.0..=1.0, full))
	}
}

/// A ring in the style of an activity ring: a faint circle, and an arc over it clockwise from its
/// top to the fraction that is full, colored round the turn from red to green. Both are cut into
/// parts, with what the ring is on in the gaps between them.
#[derive(IntoElement)]
pub struct Ring {
	full: f32,
	parts: u8,
}

impl Ring {
	/// A ring `full` of the way round, from 0 to 1, cut into `parts`.
	#[must_use]
	pub fn new(full: f32, parts: u8) -> Self {
		Self {
			full: full.clamp(0., 1.),
			parts,
		}
	}
}

impl RenderOnce for Ring {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let Self { full, parts } = self;
		canvas(
			|_, _, _| (),
			move |bounds, (), window, _| {
				let round =
					Brush::sweep_gradient(point(0.5, 0.5), 0., red_to_green()).relative_to(bounds);
				window.with_layer(Layer::default(), |window| {
					window.paint_path(circle(bounds, 1.), rgb(TRACK));
					window.paint_path_brush(circle(bounds, full), &round);
					window.with_blend_mode(BlendMode::DestinationOut, |window| {
						window.paint_path(spokes(bounds, parts), black());
					});
				});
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

/// A line from the center of `bounds` to its edge at the start of each of `parts`, clockwise from its
/// top.
fn spokes(bounds: Bounds<Pixels>, parts: u8) -> Path {
	let center = bounds.center();
	let mut builder = PathBuilder::stroke(px(2.));
	for part in 0..parts {
		let (sin, cos) = (TAU * f32::from(part) / f32::from(parts)).sin_cos();
		builder.move_to(center);
		builder.line_to(center + point(sin, -cos).map(|length| bounds.size.width / 2. * length));
	}
	builder.build().expect("a ring's bounds are finite")
}

/// A text on one line, in the first of `sizes` that it fits in `width` at, or cut in the last of them.
#[derive(IntoElement)]
struct FittedText {
	text: SharedString,
	width: Pixels,
	sizes: &'static [f32],
}

impl RenderOnce for FittedText {
	fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
		let Self { text, width, sizes } = self;
		let fits = |size: f32| {
			let style = TextStyle {
				font_size: px(size).into(),
				..TextStyle::default()
			};
			let layout = window.measure_text(text.clone(), &style, None);
			layout.metrics().size.width <= width
		};
		let fitting = sizes.iter().copied().find(|&size| fits(size));
		let size = fitting.or_else(|| sizes.last().copied()).unwrap_or(16.);
		div().w(width).truncate().text_size(px(size)).child(text)
	}
}

/// A text of a few lines at most, set as a page of a book is, of which the last fades out if there are
/// more, under which a "Show more" then shows the rest.
#[derive(IntoElement)]
pub struct Excerpt {
	id: SharedString,
	text: SharedString,
	lines: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct ExcerptState {
	expanded: bool,
	cut: bool,
}

impl Excerpt {
	/// An excerpt of at most `lines` lines of `text`. The test tag of its "Show more" is `id`
	/// followed by `-more`.
	#[must_use]
	pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>, lines: usize) -> Self {
		Self {
			id: id.into(),
			text: text.into(),
			lines,
		}
	}
}

impl RenderOnce for Excerpt {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let Self { id, text, lines } = self;
		let state = window.use_keyed_state(id.clone(), cx, |_, _| ExcerptState::default());
		let ExcerptState { expanded, cut } = *state.read(cx);
		let laid_out = {
			let state = state.clone();
			move |metrics: &TextMetrics, _: &mut Window, cx: &mut App| {
				state.update(cx, |state, cx| {
					if !state.expanded && state.cut != metrics.truncated {
						state.cut = metrics.truncated;
						cx.notify();
					}
				});
			}
		};
		let fade_out = Brush::linear_gradient(180., [
			BrushStop::from_end(black(), px(24.)),
			BrushStop::from_end(black().opacity(0.2), px(0.)),
		]);
		div()
			.child(
				div()
					.text_direction(TextDirection::Layout)
					.text_justify()
					.hyphens(Hyphens::Auto)
					.line_break(LineBreak::HighQuality)
					.when(!expanded, |text| text.line_clamp(lines).text_ellipsis())
					.when(cut && !expanded, |text| text.mask_brush(fade_out))
					.child(StyledText::new(text).on_text_layout(laid_out)),
			)
			.when(cut && !expanded, |excerpt| {
				let tag = SharedString::from(format!("{id}-more"));
				excerpt.child(
					div()
						.id(tag.clone())
						.test_tag(tag)
						.text_color(rgb(BLUE))
						.accessibility(|a| a.role(Role::Button))
						.on_click(move |_, _, cx| {
							state.update(cx, |state, cx| {
								state.expanded = true;
								cx.notify();
							});
						})
						.child("Show more"),
				)
			})
	}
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

/// Photos in rows, of which a tap picks one or drops it, and a finger that holds one picks it and
/// each between it and the photo that the finger is over, as photo apps do. A finger that moves
/// before then is left to what scrolls around the grid.
#[derive(Debug)]
pub struct PhotoGrid {
	bounds: Bounds<Pixels>,
	picked: [bool; PHOTOS],
	held: Option<HeldPhoto>,
}

/// The photo that a finger held, and what was picked before it did.
#[derive(Debug)]
struct HeldPhoto {
	photo: usize,
	finger: u32,
	before: [bool; PHOTOS],
}

impl PhotoGrid {
	fn new() -> Self {
		Self {
			bounds: Bounds::default(),
			picked: [false; PHOTOS],
			held: None,
		}
	}

	/// The photo that is nearest to `position` in the window.
	fn photo_at(&self, position: Point<Pixels>) -> usize {
		let place = |along: Pixels, places: usize| {
			let edges = iter::successors(Some(px(PHOTO)), |edge| Some(*edge + px(PHOTO)));
			edges
				.take(places - 1)
				.take_while(|edge| along >= *edge)
				.count()
		};
		let from = position - self.bounds.origin;
		place(from.y, PHOTOS / PHOTO_COLUMNS) * PHOTO_COLUMNS + place(from.x, PHOTO_COLUMNS)
	}

	fn touched(&mut self, event: &PointerEvent, cx: &mut Context<Self>) {
		if event.action == PointerAction::LongPress {
			self.held = Some(HeldPhoto {
				photo: self.photo_at(event.pointer().position),
				finger: event.pointer_id,
				before: self.picked,
			});
		}
		let Some(held) = &self.held else { return };
		let finger = event.pointers.iter().find(|down| down.id == held.finger);
		if event.action == PointerAction::Cancel {
			self.picked = held.before;
		} else if let Some(finger) = finger {
			let over = self.photo_at(finger.position);
			let between = held.photo.min(over)..=held.photo.max(over);
			self.picked = held.before;
			self.picked[between].fill(true);
		}
		let lifted = event.action == PointerAction::Up && event.pointer_id == held.finger;
		if lifted || event.action == PointerAction::Cancel {
			self.held = None;
		}
		cx.notify();
	}
}

impl Render for PhotoGrid {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let claim = PointerOptions {
			claim: PointerClaim::AfterLongPress,
		};
		let touched = cx.listener(|grid: &mut Self, event: &PointerEvent, _, cx| {
			grid.touched(event, cx);
		});
		let laid_out = cx.listener(|grid: &mut Self, bounds: &Bounds<Pixels>, _, _| {
			grid.bounds = *bounds;
		});
		let photos = self.picked.iter().enumerate().map(|(photo, &picked)| {
			let tapped = cx.listener(move |grid: &mut Self, _: &ClickEvent, _, cx| {
				grid.picked[photo] ^= true;
				cx.notify();
			});
			div()
				.id(photo)
				.size(px(PHOTO))
				.border_4()
				.border_color(white())
				.bg(rgb(if picked { GREEN } else { TRACK }))
				.accessibility(|a| a.label(format!("Photo {photo}")).role(Role::Checkbox))
				.on_click(tapped)
		});
		let count = self.picked.iter().filter(|&&picked| picked).count();
		div()
			.flex()
			.flex_col()
			.child(format!("{count} photos picked"))
			.child(
				div()
					.test_tag("photos")
					.flex()
					.flex_wrap()
					.w(px(PHOTO) * PHOTO_COLUMNS)
					.on_layout_in_window(laid_out)
					.on_pointer_event(claim, touched)
					.children(photos),
			)
	}
}

/// A sticker that a finger lifts once it holds it, moves both ways and leaves where it lets go.
#[derive(Debug)]
pub struct Sticker {
	x: Entity<DrivenValue>,
	y: Entity<DrivenValue>,
	lifted: Entity<DrivenValue>,
}

impl Sticker {
	fn new(cx: &mut Context<Self>) -> Self {
		let spring = Timing::spring(800., 1.);
		Self {
			x: cx.new(|cx| DrivenValue::free(0., cx)),
			y: cx.new(|cx| DrivenValue::free(0., cx)),
			lifted: cx.new(|cx| DrivenValue::pressed(spring, spring, cx)),
		}
	}
}

impl Render for Sticker {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let moved = [
			(-STICKER_REACH, px(-STICKER_REACH)),
			(STICKER_REACH, px(STICKER_REACH)),
		];
		let along = |axis, value| {
			Drag::new(axis, value)
				.bounds(-STICKER_REACH..=STICKER_REACH)
				.travel(px(2. * STICKER_REACH))
		};
		let scale = [(0., 1.), (1., 1.2)];
		div()
			.test_tag("sticker")
			.size(px(KNOB))
			.rounded_full()
			.bg(rgb(RED))
			.accessibility(|a| a.label("Sticker"))
			.bind(&self.x, Bound::translate_x(moved))
			.bind(&self.y, Bound::translate_y(moved))
			.bind(&self.lifted, Bound::scale_x(scale))
			.bind(&self.lifted, Bound::scale_y(scale))
			.drag(
				along(Axis::Horizontal, &self.x)
					.across(along(Axis::Vertical, &self.y))
					.presses(&self.lifted)
					.after_long_press(),
			)
	}
}

/// A place to sign with a finger or a stylus, sunken in a dashed frame. Its line goes through every
/// place that the screen sensed the pointer at, and not only where it was at each frame, so that a
/// fast one stays round.
#[derive(Debug)]
pub struct Signature {
	name: Entity<TextInputState>,
	origin: Point<Pixels>,
	/// The first finger of the touch, which writes.
	pen: u32,
	strokes: Vec<Vec<Point<Pixels>>>,
}

impl Signature {
	fn new(cx: &mut Context<Self>) -> Self {
		Self {
			name: cx.new(TextInputState::new),
			origin: Point::default(),
			pen: 0,
			strokes: Vec::new(),
		}
	}

	fn touched(&mut self, event: &PointerEvent, cx: &mut Context<Self>) {
		match event.action {
			PointerAction::Down if event.pointers.len() == 1 => {
				self.pen = event.pointer_id;
				self.strokes.push(Vec::new());
			}
			PointerAction::Move => {}
			_ => return,
		}
		let pen = event.pointers.iter().find(|pointer| pointer.id == self.pen);
		let (Some(pen), Some(stroke)) = (pen, self.strokes.last_mut()) else {
			return;
		};
		let sensed = pen.history.iter().map(|sample| sample.position);
		stroke.extend(sensed.map(|position| position - self.origin));
		stroke.push(pen.position - self.origin);
		cx.notify();
	}

	/// Asks the user first, as a signature is not undone.
	fn clear(window: &mut Window, cx: &mut Context<Self>) {
		let message = "Clear your signature?";
		let answer = window.prompt(PromptLevel::Info, message, None, &["Clear", "Cancel"], cx);
		cx.spawn(async move |signature, cx| {
			if answer.await != Ok(0) {
				return;
			}
			_ = signature.update(cx, |signature, cx| {
				signature.strokes.clear();
				cx.notify();
			});
		})
		.detach();
	}
}

impl Render for Signature {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let claim = PointerOptions {
			claim: PointerClaim::OnDown,
		};
		let touched = cx.listener(|signature: &mut Self, event: &PointerEvent, _, cx| {
			signature.touched(event, cx);
		});
		let laid_out = cx.listener(|signature: &mut Self, bounds: &Bounds<Pixels>, _, _| {
			signature.origin = bounds.origin;
		});
		let points: usize = self.strokes.iter().map(Vec::len).sum();
		let label = if points == 0 {
			"Sign here".to_owned()
		} else {
			format!("Signed in {points} points")
		};
		let ink = ink(&self.strokes);
		let sunken = BoxShadow::new(px(0.), px(2.), black().opacity(0.25))
			.blur_radius(px(3.))
			.inset();
		let pad = div()
			.test_tag("signature")
			.relative()
			.h(px(96.))
			.bg(rgb(TRACK))
			.border_2()
			.border_overlay()
			.border_dashed()
			.border_color(rgb(MUTED))
			.shadow(vec![sunken])
			.on_layout_in_window(laid_out)
			.on_pointer_event(claim, touched)
			.child(label)
			.child(
				canvas(
					|_, _, _| (),
					move |_, (), window, _| window.paint_path(ink, rgb(RED)),
				)
				.absolute()
				.inset_0(),
			);
		let clear = cx.listener(|_, _: &ClickEvent, window, cx| Self::clear(window, cx));
		let name = text_input(&self.name).hint("Your name").p_2();
		div().child(name).child(pad).when(points > 0, |signature| {
			signature.child(
				div()
					.id("clear")
					.test_tag("clear")
					.py_2()
					.text_color(rgb(BLUE))
					.accessibility(|a| a.role(Role::Button))
					.on_click(clear)
					.child("Clear"),
			)
		})
	}
}

/// Lines through the points of each of `strokes`.
fn ink(strokes: &[Vec<Point<Pixels>>]) -> Path {
	let mut ink = PathBuilder::stroke(px(3.));
	for stroke in strokes {
		ink.move_to(stroke[0]);
		for &point in &stroke[1..] {
			ink.line_to(point);
		}
	}
	ink.build().expect("the points are finite")
}

/// Opens the app's window, with each control as it starts.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Blocks>> {
	cx.open_window(WindowOptions::default(), |window, cx| {
		cx.new(|cx| {
			Blocks::measure(window, cx);
			Blocks {
				wifi: false,
				period: 1,
				cups: 2,
				size: 1,
				laid_out: px(0.),
				height: None,
				timer: cx.new(|_| BrewTimer::default()),
				words: cx.new(|_| LitWords::default()),
				slide: cx.new(SlideToConfirm::new),
				photos: cx.new(|_| PhotoGrid::new()),
				sticker: cx.new(Sticker::new),
				own_prompts: false,
				signature: cx.new(Signature::new),
				extras: cx.new(|cx| ExtrasMenu::new(window, cx)),
				fader: cx.new(|_| Fader::new()),
				days: cx.new(|_| DayStrip::new()),
				rows: cx.new(PagedList::new),
				message: cx.new(Mentions::new),
			}
		})
	})
}
