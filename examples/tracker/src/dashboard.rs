use std::time::Duration;

use gpui::android::{
	AccessibleElement, Animated, AppExt, CubicBezier, Drag, DrivenElement, DrivenValue,
	HapticFeedback, HostCalendar, RangeAction, RippleElement, Timing, TransitionElement, WindowExt,
};
use gpui::components::{FilterChip, Theme, TypeStyleExt};
use gpui::material_symbols::{ARROW_DOWNWARD, ARROW_UPWARD, CHECK};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Axis, Entity, FontWeight, Hsla, ReadGlobal, ScrollHandle, SharedString,
	Subscription, Window, div, px,
};

use crate::badge::badge;
use crate::charts::{ChartColors, PLOT_LEFT, PLOT_RIGHT, Rings, Segments, Trend, small};
use crate::day::Day;
use crate::journal::{Entry, Journal, MINUTES_IN_DAY, MINUTES_PER_POINT, Period, clock};
use crate::metric::{Metric, whole};

const SWEEP: Duration = Duration::from_millis(1100);
const EMPHASIZED_DECELERATE: CubicBezier = CubicBezier::new(0.05, 0.7, 0.1, 1.);
const RECENT: usize = 4;
const CATEGORY_SHADES: [f32; 4] = [1., 0.7, 0.45, 0.25];

pub struct Dashboard {
	journal: Entity<Journal>,
	period: Period,
	metric: Metric,
	selected: usize,
	scrub: Entity<DrivenValue>,
	reveal: Entity<DrivenValue>,
	sweep: f32,
	scroll: ScrollHandle,
	_scrubbing: Subscription,
	_journal: Subscription,
}

impl Dashboard {
	/// A dashboard of the week's sleep, whose content scrolls with `scroll`.
	pub fn new(journal: Entity<Journal>, scroll: ScrollHandle, cx: &mut Context<Self>) -> Self {
		let period = Period::Week;
		let last = period.points() - 1;
		let scrub = cx.new(|cx| DrivenValue::free(small(last), cx));
		let mut dashboard = Self {
			_scrubbing: cx.observe(&scrub, |dashboard, scrub, cx| {
				let number = scrub.read(cx).number();
				dashboard.scrub_to(nearest(number, dashboard.period.points()), cx);
			}),
			_journal: cx.observe(&journal, |_, _, cx| cx.notify()),
			journal,
			period,
			metric: Metric::Sleep,
			selected: last,
			scrub,
			reveal: cx.new(|cx| DrivenValue::free(0., cx)),
			sweep: 0.,
			scroll,
		};
		dashboard.sweep_rings(cx);
		dashboard
	}

	pub fn period(&self) -> Period {
		self.period
	}

	pub fn metric(&self) -> Metric {
		self.metric
	}

	/// Shows `metric` over `period`, as the app kept them across process death.
	pub fn restore(&mut self, period: Period, metric: Metric, cx: &mut Context<Self>) {
		self.metric = metric;
		self.select_period(period, cx);
	}

	/// Shows `metric` up to its latest point, as after the user logs some of it.
	pub fn show(&mut self, metric: Metric, cx: &mut Context<Self>) {
		self.metric = metric;
		self.select_last(cx);
		self.sweep_rings(cx);
		cx.notify();
	}

	fn select_period(&mut self, period: Period, cx: &mut Context<Self>) {
		self.period = period;
		self.select_last(cx);
		self.sweep_rings(cx);
		cx.notify();
	}

	fn select_metric(&mut self, metric: Metric, cx: &mut Context<Self>) {
		self.metric = metric;
		cx.notify();
	}

	fn select_last(&mut self, cx: &mut Context<Self>) {
		let last = self.period.points() - 1;
		self.selected = last;
		self.scrub
			.update(cx, |scrub, cx| scrub.set(small(last), cx));
	}

	fn scrub_to(&mut self, index: usize, cx: &mut Context<Self>) {
		if index != self.selected {
			self.selected = index;
			cx.perform_haptic_feedback(HapticFeedback::SegmentTick);
			cx.notify();
		}
	}

	fn step(&mut self, action: RangeAction, cx: &mut Context<Self>) {
		let last = self.period.points() - 1;
		let index = match action {
			RangeAction::Set(number) => nearest(number, last + 1),
			RangeAction::Increment => (self.selected + 1).min(last),
			RangeAction::Decrement => self.selected.saturating_sub(1),
			_ => return,
		};
		self.scrub_to(index, cx);
		self.scrub
			.update(cx, |scrub, cx| scrub.set(small(index), cx));
	}

	fn sweep_rings(&mut self, cx: &mut Context<Self>) {
		// Each sweep draws the rings from nothing at the last sweep's end to full at its own, so
		// that one animation, with no jump back first, moves them.
		self.sweep += 1.;
		let sweep = self.sweep;
		let timing = Timing::tween(SWEEP, EMPHASIZED_DECELERATE);
		self.reveal
			.update(cx, |reveal, cx| reveal.animate_to(sweep, timing, cx))
			.detach();
	}

	fn periods(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
		div()
			.flex()
			.gap(px(8.))
			.children(Period::ALL.into_iter().enumerate().map(|(index, period)| {
				let selected = period == self.period;
				FilterChip::new(("period", index), period.name(), selected)
					.when(selected, |chip| chip.leading_icon(CHECK.svg()))
					.on_click(cx.listener(move |dashboard, _, _, cx| {
						dashboard.select_period(period, cx);
					}))
			}))
	}

	fn goals(&self, journal: &Journal, window: &Window, cx: &Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let goals = journal.goals();
		let rows = Metric::ALL.map(|metric| {
			let value = journal.summary(metric, self.period);
			let goal = goals.of(metric);
			(metric, value, goal, value / goal)
		});
		let progress = rows.map(|(_, _, _, progress)| progress);
		// Sleep and steps score up to their goals, and spending scores full while it is within
		// the budget.
		let scores = [
			progress[0].min(1.),
			progress[1].min(1.),
			(1. / progress[2]).min(1.),
		];
		let score = whole(scores.iter().sum::<f32>() / 3. * 100.);
		let rings = Rings {
			progress,
			colors: Metric::ALL.map(|metric| metric.accent(&scheme)),
			score: score.to_string().into(),
			text: scheme.on_surface.into(),
			muted: scheme.on_surface_variant.into(),
		};
		let legend = rows.map(|(metric, value, goal, _)| {
			div()
				.flex()
				.items_center()
				.gap(px(10.))
				.child(
					div()
						.size(px(10.))
						.rounded_full()
						.bg(metric.accent(&scheme)),
				)
				.child(
					div()
						.flex()
						.flex_col()
						.child(
							div()
								.type_style(type_scale.label_large)
								.child(metric.name()),
						)
						.child(
							div()
								.type_style(type_scale.body_small)
								.text_color(scheme.on_surface_variant)
								.child(format!(
									"{} of {}",
									metric.amount(value),
									metric.amount(goal)
								)),
						),
				)
		});
		div()
			.flex()
			.items_center()
			.gap(px(20.))
			.p(px(20.))
			.rounded(theme.shapes.extra_large)
			.bg(scheme.surface_container_low)
			.accessibility(|a| a.label(format!("Wellness score {score}")))
			.child(
				Rings::canvas(rings, &self.reveal, self.sweep)
					.flex_none()
					.size(px(148.)),
			)
			.child(
				div()
					.flex_1()
					.flex()
					.flex_col()
					.gap(px(12.))
					.child(
						div()
							.flex()
							.flex_col()
							.child(
								div()
									.type_style(type_scale.title_medium_emphasized)
									.child("Daily goals"),
							)
							.child(
								div()
									.type_style(type_scale.body_small)
									.text_color(scheme.on_surface_variant)
									.child(average_of(self.period)),
							),
					)
					.children(legend),
			)
	}

	fn metrics(&self, journal: &Journal, window: &Window, cx: &Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let cards = Metric::ALL.map(|metric| {
			let selected = metric == self.metric;
			let value = journal.summary(metric, self.period);
			let before = journal.previous_summary(metric, self.period);
			let (background, foreground): (Hsla, Hsla) = if selected {
				metric.container(&scheme)
			} else {
				(
					scheme.surface_container_low.into(),
					scheme.on_surface.into(),
				)
			};
			let change = (before > 0.).then(|| (value - before) / before);
			let change_text = change.map_or_else(
				|| "New".to_owned(),
				|change| format!("{}%", whole(change.abs() * 100.)),
			);
			let arrow = change.map(|change| {
				let arrow = if change < 0. {
					ARROW_DOWNWARD
				} else {
					ARROW_UPWARD
				};
				arrow
					.svg()
					.size(px(14.))
					.text_color(foreground.opacity(0.8))
			});
			div()
				.id(metric.name())
				.flex_1()
				.flex()
				.flex_col()
				.gap(px(8.))
				.p(px(14.))
				.rounded(px(24.))
				.bg(background)
				.text_color(foreground)
				.transition(Animated::Background, theme.motion.default_effects)
				.ripple(foreground.opacity(0.12))
				.accessibility(|a| {
					a.selected(selected).state_description(format!(
						"{} {}",
						change_text,
						self.period.before()
					))
				})
				.on_click(cx.listener(move |dashboard, _, _, cx| {
					dashboard.select_metric(metric, cx);
				}))
				.child(
					badge(metric, px(36.), &scheme)
						.when(selected, |badge| badge.bg(scheme.surface)),
				)
				.child(
					div()
						.flex()
						.flex_col()
						.child(
							div()
								.type_style(type_scale.title_medium_emphasized)
								.child(metric.amount(value)),
						)
						.child(
							div()
								.type_style(type_scale.label_medium)
								.text_color(foreground.opacity(0.8))
								.child(metric.name()),
						),
				)
				.child(
					div()
						.flex()
						.items_center()
						.gap(px(2.))
						.type_style(type_scale.label_small)
						.text_color(foreground.opacity(0.8))
						.children(arrow)
						.child(change_text),
				)
		});
		div()
			.flex()
			.flex_col()
			.gap(px(8.))
			.child(div().flex().gap(px(8.)).children(cards))
			.child(
				div()
					.px(px(4.))
					.type_style(type_scale.body_small)
					.text_color(scheme.on_surface_variant)
					.child(format!("Changes since {}", self.period.before())),
			)
	}

	fn trend(&self, journal: &Journal, window: &Window, cx: &Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let calendar = window.host_calendar();
		let (metric, period, today) = (self.metric, self.period, journal.today());
		let points = journal.series(metric, period);
		let last = points.len() - 1;
		let selected = self.selected.min(last);
		let value = metric.amount(points[selected]);
		let when = point_name(period, today, selected, calendar);
		let trend = Trend {
			metric,
			labels: axis_labels(period, today, calendar),
			points,
			selected,
			callout: value.clone().into(),
			colors: ChartColors {
				accent: metric.accent(&scheme),
				grid: scheme.outline_variant.into(),
				label: scheme.on_surface_variant.into(),
				surface: scheme.surface_container_low.into(),
				callout: scheme.inverse_surface.into(),
				on_callout: scheme.inverse_on_surface.into(),
			},
		};
		let scrub = Drag::steps(Axis::Horizontal, &self.scrub, (0..=last).map(small))
			.bounds(0.0..=small(last));
		let description = format!("{when}: {value}");
		div()
			.flex()
			.flex_col()
			.gap(px(4.))
			.pt(px(20.))
			.px(px(12.))
			.pb(px(12.))
			.rounded(theme.shapes.extra_large)
			.bg(scheme.surface_container_low)
			.child(
				div()
					.px(px(8.))
					.flex()
					.flex_col()
					.child(
						div()
							.type_style(type_scale.label_large)
							.text_color(scheme.on_surface_variant)
							.child(format!("{} · {}", metric.name(), span_of(period))),
					)
					.child(
						div()
							.type_style(type_scale.headline_medium_emphasized)
							.text_color(metric.accent(&scheme))
							.child(value),
					)
					.child(
						div()
							.type_style(type_scale.body_medium)
							.text_color(scheme.on_surface_variant)
							.child(when),
					),
			)
			.child(
				div()
					.relative()
					.w_full()
					.h(px(220.))
					.child(
						trend
							.canvas()
							.size_full()
							.transition(Animated::Drawing, theme.motion.fast_spatial),
					)
					.child(
						div()
							.id("trend-scrub")
							.test_tag("trend-scrub")
							.absolute()
							.top_0()
							.bottom_0()
							.left(px(PLOT_LEFT))
							.right(px(PLOT_RIGHT))
							.drag(scrub)
							.accessibility(|a| {
								a.label(format!("{} trend", metric.name()))
									.range(0.0..=small(last), small(selected))
									.state_description(description)
							})
							.on_range_action(cx.listener(|dashboard, action, _, cx| {
								dashboard.step(*action, cx);
							})),
					),
			)
	}

	fn breakdown(
		&self, journal: &Journal, window: &Window, cx: &Context<Self>,
	) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let metric = self.metric;
		let totals = journal.breakdown(metric, self.period);
		let sum: f32 = totals.iter().sum();
		let shares: Vec<f32> = totals
			.iter()
			.map(|total| if sum > 0. { total / sum } else { 0. })
			.collect();
		let accent = metric.accent(&scheme);
		let colors: Vec<Hsla> = CATEGORY_SHADES
			.iter()
			.take(totals.len())
			.map(|&shade| accent.opacity(shade))
			.collect();
		let rows: Vec<AnyElement> = metric
			.categories()
			.iter()
			.enumerate()
			.map(|(index, name)| {
				div()
					.flex()
					.items_center()
					.gap(px(12.))
					.child(div().size(px(12.)).rounded_full().bg(colors[index]))
					.child(
						div()
							.flex_1()
							.type_style(type_scale.body_medium)
							.child(*name),
					)
					.child(
						div()
							.type_style(type_scale.label_large)
							.child(metric.amount(totals[index])),
					)
					.child(
						div()
							.w(px(44.))
							.text_right()
							.type_style(type_scale.label_medium)
							.text_color(scheme.on_surface_variant)
							.child(format!("{}%", whole(shares[index] * 100.))),
					)
					.into_any_element()
			})
			.collect();
		let segments = Segments {
			shares,
			colors,
			empty: scheme.surface_container_highest.into(),
		};
		div()
			.flex()
			.flex_col()
			.gap(px(16.))
			.p(px(20.))
			.rounded(theme.shapes.extra_large)
			.bg(scheme.surface_container_low)
			.child(
				div()
					.flex()
					.flex_col()
					.child(
						div()
							.type_style(type_scale.title_medium_emphasized)
							.child("By category"),
					)
					.child(
						div()
							.type_style(type_scale.body_small)
							.text_color(scheme.on_surface_variant)
							.child(format!(
								"{} in total · {}",
								metric.amount(sum),
								span_of(self.period).to_lowercase()
							)),
					),
			)
			.child(
				segments
					.canvas()
					.w_full()
					.h(px(20.))
					.transition(Animated::Drawing, theme.motion.default_spatial),
			)
			.child(div().flex().flex_col().gap(px(10.)).children(rows))
	}

	fn recent(&self, journal: &Journal, window: &Window, cx: &Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let calendar = window.host_calendar();
		let rows = journal
			.recent(self.metric, RECENT)
			.into_iter()
			.map(|entry| recent_row(entry, journal.today(), calendar, window, cx));
		div()
			.flex()
			.flex_col()
			.gap(px(4.))
			.child(
				div()
					.px(px(4.))
					.pb(px(4.))
					.type_style(type_scale.title_medium_emphasized)
					.child(format!("Latest {}", self.metric.name().to_lowercase())),
			)
			.child(
				div()
					.flex()
					.flex_col()
					.py(px(8.))
					.rounded(theme.shapes.extra_large)
					.bg(scheme.surface_container_low)
					.children(rows),
			)
	}
}

impl Render for Dashboard {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let journal = self.journal.read(cx);
		div()
			.id("dashboard")
			.track_scroll(&self.scroll)
			.flex_1()
			.min_h(px(0.))
			.overflow_y_scroll()
			.child(
				div()
					.flex()
					.flex_col()
					.gap(px(16.))
					.px(px(16.))
					.pt(px(8.))
					// Room for the floating action button under the last entry.
					.pb(px(96.))
					.child(self.periods(cx))
					.child(self.goals(journal, window, cx))
					.child(self.metrics(journal, window, cx))
					.child(self.trend(journal, window, cx))
					.child(self.breakdown(journal, window, cx))
					.child(self.recent(journal, window, cx)),
			)
	}
}

fn recent_row(
	entry: &Entry, today: Day, calendar: &HostCalendar, window: &Window, cx: &App,
) -> impl IntoElement {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let type_scale = &theme.typography;
	let mut supporting = format!(
		"{} · {}",
		entry.day.relative(today, calendar),
		clock(entry.minute)
	);
	if !entry.note.is_empty() {
		supporting = format!("{supporting} · {}", entry.note);
	}
	div()
		.flex()
		.items_center()
		.gap(px(16.))
		.px(px(16.))
		.py(px(10.))
		.child(badge(entry.metric, px(40.), &scheme))
		.child(
			div()
				.flex_1()
				.min_w(px(0.))
				.flex()
				.flex_col()
				.child(
					div()
						.type_style(type_scale.body_large)
						.child(entry.category_name()),
				)
				.child(
					div()
						.truncate()
						.type_style(type_scale.body_medium)
						.text_color(scheme.on_surface_variant)
						.child(supporting),
				),
		)
		.child(
			div()
				.type_style(type_scale.label_large)
				.font_weight(FontWeight::SEMIBOLD)
				.child(entry.metric.amount(entry.amount)),
		)
}

fn nearest(number: f32, count: usize) -> usize {
	(0..count)
		.min_by(|&a, &b| {
			(small(a) - number)
				.abs()
				.total_cmp(&(small(b) - number).abs())
		})
		.expect("a trend has points")
}

fn span_of(period: Period) -> &'static str {
	match period {
		Period::Day => "Today",
		Period::Week => "Last 7 days",
		Period::Month => "Last 30 days",
	}
}

fn average_of(period: Period) -> &'static str {
	match period {
		Period::Day => "So far today",
		Period::Week => "Daily average, last 7 days",
		Period::Month => "Daily average, last 30 days",
	}
}

fn axis_labels(period: Period, today: Day, calendar: &HostCalendar) -> Vec<(usize, SharedString)> {
	match period {
		Period::Day => ["12 AM", "6 AM", "12 PM", "6 PM", "12 AM"]
			.into_iter()
			.enumerate()
			.map(|(index, label)| (index * 2, label.into()))
			.collect(),
		Period::Week => (0..period.points())
			.map(|index| {
				let day = day_of(period, today, index);
				(index, calendar.narrow_weekdays[day.weekday()].clone())
			})
			.collect(),
		Period::Month => [0, 7, 14, 21, 29]
			.into_iter()
			.map(|index| (index, day_of(period, today, index).short(calendar).into()))
			.collect(),
	}
}

fn point_name(period: Period, today: Day, index: usize, calendar: &HostCalendar) -> String {
	match period {
		Period::Day => {
			let minute = u16::try_from(index)
				.ok()
				.and_then(|index| index.checked_mul(MINUTES_PER_POINT))
				.expect("a day's points are within the day");
			match minute {
				0 => "Today at midnight".to_owned(),
				MINUTES_IN_DAY => "All of today".to_owned(),
				minute => format!("Today by {}", clock(minute)),
			}
		}
		Period::Week | Period::Month => {
			let day = day_of(period, today, index);
			match today.0 - day.0 {
				0 | 1 => day.relative(today, calendar),
				_ => format!(
					"{}, {}",
					calendar.weekdays[day.weekday()],
					day.short(calendar)
				),
			}
		}
	}
}

fn day_of(period: Period, today: Day, index: usize) -> Day {
	let from_end = period.points() - 1 - index;
	today.minus(i64::try_from(from_end).expect("a period is a few days long"))
}
