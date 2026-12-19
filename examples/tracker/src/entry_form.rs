use gpui::android::{
	Accessibility, AccessibleElement, Animated, AppExt, HapticFeedback, ImeAction, InputType,
	LiveRegion, RippleElement, Role, StyledExt, TextInputState, TransitionElement, WindowExt,
};
use gpui::components::{
	Button, DatePicker, DatePickerIcons, DatePickerState, DismissRequest, FilterChip, IconButton,
	LinearProgressIndicator, ModalBottomSheet, SheetState, Slider, SuggestionChip, TextField,
	Theme, TimePicker, TimePickerState, TypeStyleExt,
};
use gpui::material_symbols::{
	ARROW_BACK, ARROW_DROP_DOWN, ARROW_FORWARD, CALENDAR_TODAY, CHECK, CHECK_CIRCLE, EDIT,
	KEYBOARD_ARROW_LEFT, KEYBOARD_ARROW_RIGHT, SCHEDULE,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, Entity, EventEmitter, Hsla, ReadGlobal, ScrollHandle, Subscription,
	Window, div, px, transparent_black,
};

use crate::badge::badge;
use crate::charts::small;
use crate::day::Day;
use crate::draft::{Draft, Problems, Step};
use crate::journal::{Entry, Journal, clock};
use crate::metric::{Metric, snapped, whole};

const MOST_HOURS: f32 = 12.;

/// What the form emits once the user saves the entry.
#[derive(Debug, Clone)]
pub struct Logged(pub Entry);

pub struct EntryForm {
	journal: Entity<Journal>,
	step: Step,
	metric: Option<Metric>,
	category: usize,
	hours: f32,
	date: Entity<TextInputState>,
	time: Entity<TextInputState>,
	amount: Entity<TextInputState>,
	note: Entity<TextInputState>,
	checking: bool,
	picker: Option<Picker>,
	scroll: ScrollHandle,
	_changes: [Subscription; 5],
}

struct Picker {
	sheet: Entity<SheetState>,
	kind: PickerKind,
}

enum PickerKind {
	Date(Entity<DatePickerState>),
	Time(Entity<TimePickerState>),
}

impl EventEmitter<Logged> for EntryForm {}

impl EntryForm {
	/// An empty form of an entry for `journal`, whose steps scroll with `scroll`.
	pub fn new(journal: Entity<Journal>, scroll: ScrollHandle, cx: &mut Context<Self>) -> Self {
		let [date, time, amount, note] = [(); 4].map(|()| cx.new(TextInputState::new));
		let [date_changes, time_changes, amount_changes, note_changes] =
			[&date, &time, &amount, &note].map(|input| cx.observe(input, |_, _, cx| cx.notify()));
		Self {
			_changes: [
				cx.observe(&journal, |_, _, cx| cx.notify()),
				date_changes,
				time_changes,
				amount_changes,
				note_changes,
			],
			journal,
			step: Step::Kind,
			metric: None,
			category: 0,
			hours: 0.,
			date,
			time,
			amount,
			note,
			checking: false,
			picker: None,
			scroll,
		}
	}

	fn today(&self, cx: &App) -> Day {
		self.journal.read(cx).today()
	}

	/// What the user has entered so far.
	pub fn draft(&self, cx: &App) -> Draft {
		let text = |input: &Entity<TextInputState>| input.read(cx).text().to_string();
		Draft {
			step: self.step,
			metric: self.metric,
			category: self.category,
			date: text(&self.date),
			time: text(&self.time),
			amount: text(&self.amount),
			hours: self.hours,
			note: text(&self.note),
		}
	}

	/// Fills the form in as `draft` has it.
	pub fn restore(&mut self, draft: Draft, cx: &mut Context<Self>) {
		self.step = draft.step;
		self.metric = draft.metric;
		self.category = draft.category;
		self.hours = draft.hours;
		for (input, text) in [
			(&self.date, draft.date),
			(&self.time, draft.time),
			(&self.amount, draft.amount),
			(&self.note, draft.note),
		] {
			input.update(cx, |input, cx| input.replace_text(text, cx));
		}
		self.checking = false;
		cx.notify();
	}

	/// Empties the form, to start another entry.
	pub fn reset(&mut self, cx: &mut Context<Self>) {
		self.restore(Draft::default(), cx);
	}

	fn choose(&mut self, metric: Metric, cx: &mut Context<Self>) {
		if self.metric != Some(metric) {
			self.metric = Some(metric);
			self.category = 0;
			self.amount
				.update(cx, |amount, cx| amount.replace_text("", cx));
		}
		cx.notify();
	}

	fn next(&mut self, cx: &mut Context<Self>) {
		let (draft, today) = (self.draft(cx), self.today(cx));
		if draft.problems(today).block(self.step) {
			self.checking = true;
			cx.perform_haptic_feedback(HapticFeedback::Reject);
		} else if let Some(next) = self.step.next() {
			self.step = next;
			self.checking = false;
		} else if let Some(entry) = draft.entry(today) {
			cx.perform_haptic_feedback(HapticFeedback::Confirm);
			cx.emit(Logged(entry));
			self.reset(cx);
		}
		cx.notify();
	}

	fn back(&mut self, cx: &mut Context<Self>) {
		if let Some(previous) = self.step.previous() {
			self.step = previous;
			self.checking = false;
			cx.notify();
		}
	}

	fn add_amount(&mut self, more: f32, cx: &mut Context<Self>) {
		let typed: f32 = self.amount.read(cx).text().parse().unwrap_or(0.);
		let amount = typed + more;
		self.amount.update(cx, |input, cx| {
			input.replace_text(whole(amount).to_string(), cx);
		});
	}

	fn open_date_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let (today, typed) = (self.today(cx), Day::from_typed(self.date.read(cx).text()));
		let oldest = today.minus(365);
		let state = cx.new(|cx| {
			let mut state = DatePickerState::new(window, cx)
				.year_range(oldest.date().year()..=today.date().year(), window)
				.selectable_dates(move |date| (oldest..=today).contains(&Day::of(date)));
			let date = typed.unwrap_or(today).date();
			state.set_selected_date(Some(date), window, cx);
			state.set_displayed_month(date, cx);
			state
		});
		self.open_picker(PickerKind::Date(state), cx);
	}

	fn open_time_picker(&mut self, cx: &mut Context<Self>) {
		let minute = self.draft(cx).time_of_day().unwrap_or(12 * 60);
		let hour = u8::try_from(minute / 60).expect("a day has 24 hours");
		let minute = u8::try_from(minute % 60).expect("an hour has 60 minutes");
		let state = cx.new(|_| TimePickerState::new(hour, minute, true));
		self.open_picker(PickerKind::Time(state), cx);
	}

	fn open_picker(&mut self, kind: PickerKind, cx: &mut Context<Self>) {
		let sheet = cx.new(|cx| SheetState::new(cx).skip_partially_expanded());
		self.picker = Some(Picker { sheet, kind });
		cx.notify();
	}

	fn confirm_picker(&mut self, cx: &mut Context<Self>) {
		let Some(picker) = &self.picker else {
			return;
		};
		let (input, text) = match &picker.kind {
			PickerKind::Date(state) => {
				let Some(date) = state.read(cx).selected_date() else {
					return self.close_picker(cx);
				};
				(&self.date, Day::of(date).typed())
			}
			PickerKind::Time(state) => {
				let state = state.read(cx);
				(
					&self.time,
					format!("{:02}:{:02}", state.hour(), state.minute()),
				)
			}
		};
		input.update(cx, |input, cx| input.replace_text(text, cx));
		self.close_picker(cx);
	}

	fn close_picker(&mut self, cx: &mut Context<Self>) {
		let Some(picker) = &self.picker else {
			return;
		};
		let sheet = picker.sheet.clone();
		let hidden = sheet.update(cx, SheetState::hide);
		cx.spawn(async move |form, cx| {
			hidden.await;
			let _ = form.update(cx, |form, cx| {
				if form
					.picker
					.as_ref()
					.is_some_and(|picker| picker.sheet == sheet)
				{
					form.picker = None;
					cx.notify();
				}
			});
		})
		.detach();
	}

	fn kind_step(&self, problems: Problems, window: &Window, cx: &Context<Self>) -> AnyElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let options = Metric::ALL.into_iter().enumerate().map(|(index, metric)| {
			let selected = self.metric == Some(metric);
			let (background, foreground): (Hsla, Hsla) = if selected {
				metric.container(&scheme)
			} else {
				(
					scheme.surface_container_low.into(),
					scheme.on_surface.into(),
				)
			};
			let border: Hsla = if selected {
				metric.accent(&scheme)
			} else {
				transparent_black()
			};
			div()
				.id(("kind", index))
				.flex()
				.items_center()
				.gap(px(16.))
				.p(px(16.))
				.rounded(px(24.))
				.border_2()
				.border_color(border)
				.bg(background)
				.text_color(foreground)
				.transition(Animated::Background, theme.motion.default_effects)
				.transition(Animated::BorderColor, theme.motion.default_effects)
				.ripple(foreground.opacity(0.12))
				.accessibility(|a| a.role(Role::RadioButton).checked(selected))
				.on_click(cx.listener(move |form, _, _, cx| form.choose(metric, cx)))
				.child(
					badge(metric, px(48.), &scheme)
						.when(selected, |badge| badge.bg(scheme.surface)),
				)
				.child(
					div()
						.flex_1()
						.flex()
						.flex_col()
						.child(
							div()
								.type_style(type_scale.title_medium_emphasized)
								.child(metric.name()),
						)
						.child(
							div()
								.type_style(type_scale.body_medium)
								.text_color(foreground.opacity(0.8))
								.child(metric.prompt()),
						),
				)
				.when(selected, |option| {
					option.child(
						CHECK_CIRCLE
							.svg_filled()
							.size(px(24.))
							.text_color(metric.accent(&scheme)),
					)
				})
		});
		let categories = self.metric.map(|metric| {
			div()
				.flex()
				.flex_col()
				.gap(px(8.))
				.pt(px(8.))
				.child(
					div()
						.type_style(type_scale.title_small)
						.text_color(scheme.on_surface_variant)
						.child("Kind"),
				)
				.child(div().flex().flex_wrap().gap(px(8.)).children(
					metric.categories().iter().enumerate().map(|(index, name)| {
						let selected = index == self.category;
						FilterChip::new(("category", index), *name, selected)
							.when(selected, |chip| chip.leading_icon(CHECK.svg()))
							.on_click(cx.listener(move |form, _, _, cx| {
								form.category = index;
								cx.notify();
							}))
					}),
				))
		});
		div()
			.flex()
			.flex_col()
			.gap(px(12.))
			.accessibility(Accessibility::selectable_group)
			.children(options)
			.children(categories)
			.children(self.problem(problems.metric, window, cx))
			.into_any_element()
	}

	fn when_step(&self, problems: Problems, cx: &Context<Self>) -> AnyElement {
		let today = self.today(cx);
		let date = TextField::filled("date", &self.date)
			.label("Date")
			.placeholder("MM/DD/YYYY")
			.single_line()
			.input_type(InputType::Number)
			.ime_action(ImeAction::Next)
			.configure_input(|input| input.test_tag("date").mask("##/##/####"))
			.trailing_icon(
				IconButton::standard("pick-date", "Pick a date", CALENDAR_TODAY.svg())
					.on_click(cx.listener(|form, _, window, cx| form.open_date_picker(window, cx))),
			)
			.supporting_text("Month, day and year");
		let date = self.flagged(date, problems.date);
		let shortcuts = [("Today", 0), ("Yesterday", 1)].map(|(label, ago)| {
			let typed = today.minus(ago).typed();
			SuggestionChip::new(label, label).on_click(cx.listener(move |form, _, _, cx| {
				form.date
					.update(cx, |date, cx| date.replace_text(typed.clone(), cx));
			}))
		});
		let time = TextField::filled("time", &self.time)
			.label("Time")
			.placeholder("HH:MM")
			.single_line()
			.input_type(InputType::Number)
			.ime_action(ImeAction::Done)
			.configure_input(|input| input.test_tag("time").mask("##:##"))
			.trailing_icon(
				IconButton::standard("pick-time", "Pick a time", SCHEDULE.svg())
					.on_click(cx.listener(|form, _, _, cx| form.open_time_picker(cx))),
			)
			.supporting_text("24-hour clock");
		let time = self.flagged(time, problems.time);
		div()
			.flex()
			.flex_col()
			.gap(px(16.))
			.child(date)
			.child(div().flex().gap(px(8.)).children(shortcuts))
			.child(time)
			.into_any_element()
	}

	fn amount_step(&self, problems: Problems, window: &Window, cx: &Context<Self>) -> AnyElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let metric = self.metric.unwrap_or(Metric::Sleep);
		let amount = if metric == Metric::Sleep {
			let (container, on_container) = metric.container(&scheme);
			div()
				.flex()
				.flex_col()
				.gap(px(8.))
				.child(
					div()
						.flex()
						.flex_col()
						.items_center()
						.py(px(20.))
						.rounded(theme.shapes.extra_large)
						.bg(container)
						.text_color(on_container)
						.child(
							div()
								.type_style(type_scale.display_medium_emphasized)
								.child(format!("{:.2}", self.hours)),
						)
						.child(div().type_style(type_scale.label_large).child("hours")),
				)
				.child(
					Slider::new("hours", "Hours slept", self.hours)
						.range(0.0..=MOST_HOURS)
						.on_change(cx.listener(|form, hours: &f32, _, cx| {
							form.hours = snapped(*hours, 0.25);
							cx.notify();
						})),
				)
				.children(self.problem(problems.amount, window, cx))
				.into_any_element()
		} else {
			let (label, hint, adds): (_, _, [(&'static str, f32); 3]) = match metric {
				Metric::Steps => ("Steps", "How many steps", [
					("+1,000", 1000.),
					("+2,500", 2500.),
					("+5,000", 5000.),
				]),
				_ => ("Amount in dollars", "How many dollars", [
					("+$5", 5.),
					("+$10", 10.),
					("+$20", 20.),
				]),
			};
			let field = TextField::filled("amount", &self.amount)
				.label(label)
				.placeholder(hint)
				.single_line()
				.input_type(InputType::Number)
				.ime_action(ImeAction::Next)
				.configure_input(|input| input.test_tag("amount"));
			let field = self.flagged(field, problems.amount);
			let chips = adds.map(|(label, more)| {
				SuggestionChip::new(label, label)
					.on_click(cx.listener(move |form, _, _, cx| form.add_amount(more, cx)))
			});
			div()
				.flex()
				.flex_col()
				.gap(px(12.))
				.child(field)
				.child(div().flex().gap(px(8.)).children(chips))
				.into_any_element()
		};
		let note = TextField::filled("note", &self.note)
			.label("Note")
			.placeholder("Optional")
			.single_line()
			.ime_action(ImeAction::Done)
			.configure_input(|input| input.test_tag("note"));
		div()
			.flex()
			.flex_col()
			.gap(px(20.))
			.child(amount)
			.child(note)
			.into_any_element()
	}

	fn review_step(&self, draft: &Draft, window: &Window, cx: &Context<Self>) -> AnyElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let Some(entry) = draft.entry(self.today(cx)) else {
			return problem_line("Some answers need fixing. Go back to them.", window, cx)
				.into_any_element();
		};
		let calendar = window.host_calendar();
		let note = if entry.note.is_empty() {
			"None".to_owned()
		} else {
			entry.note.clone()
		};
		let rows = [
			(
				"When",
				format!("{}, {}", entry.day.long(calendar), clock(entry.minute)),
			),
			("Amount", entry.metric.amount(entry.amount)),
			("Note", note),
		]
		.map(|(label, value)| {
			div()
				.flex()
				.items_center()
				.justify_between()
				.gap(px(16.))
				.child(
					div()
						.type_style(type_scale.body_medium)
						.text_color(scheme.on_surface_variant)
						.child(label),
				)
				.child(
					div()
						.flex_1()
						.text_right()
						.type_style(type_scale.body_large)
						.child(value),
				)
		});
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
					.items_center()
					.gap(px(16.))
					.child(badge(entry.metric, px(56.), &scheme))
					.child(
						div()
							.flex()
							.flex_col()
							.child(
								div()
									.type_style(type_scale.title_large_emphasized)
									.child(entry.metric.logged(entry.amount, entry.category)),
							)
							.child(
								div()
									.type_style(type_scale.body_medium)
									.text_color(scheme.on_surface_variant)
									.child(format!(
										"{} · {}",
										entry.metric.name(),
										entry.category_name()
									)),
							),
					),
			)
			.children(rows)
			.into_any_element()
	}

	fn checked(&self, problem: Option<&'static str>) -> Option<&'static str> {
		problem.filter(|_| self.checking)
	}

	/// `field` in error with `problem` in place of its supporting text, once the form checks it.
	fn flagged(&self, field: TextField, problem: Option<&'static str>) -> TextField {
		match self.checked(problem) {
			Some(problem) => field.supporting_text(problem).error(true),
			None => field,
		}
	}

	fn problem(&self, problem: Option<&'static str>, window: &Window, cx: &App) -> Option<Div> {
		self.checked(problem)
			.map(|problem| problem_line(problem, window, cx))
	}

	fn progress(&self, window: &Window, cx: &App) -> Div {
		let theme = Theme::global(cx);
		let (index, count) = (self.step.index(), Step::ALL.len());
		div()
			.flex()
			.flex_col()
			.gap(px(8.))
			.px(px(24.))
			.pt(px(4.))
			.child(
				div()
					.type_style(theme.typography.label_large)
					.text_color(theme.colors.scheme(window).primary)
					.child(format!("Step {} of {count}", index + 1)),
			)
			.child(
				LinearProgressIndicator::determinate(
					"form-progress",
					"Entry progress",
					small(index + 1) / small(count),
				)
				.w_full(),
			)
	}

	fn actions(&self, cx: &Context<Self>) -> Div {
		let back = self.step.previous().map(|_| {
			Button::text("back", "Back")
				.icon(ARROW_BACK.svg())
				.on_click(cx.listener(|form, _, _, cx| form.back(cx)))
		});
		let next = if self.step == Step::Review {
			Button::filled("save", "Save entry").icon(CHECK.svg())
		} else {
			Button::filled("next", "Next").icon(ARROW_FORWARD.svg())
		}
		.on_click(cx.listener(|form, _, _, cx| form.next(cx)));
		div()
			.flex()
			.items_center()
			.gap(px(12.))
			.px(px(24.))
			.py(px(12.))
			.children(back)
			.child(div().flex_1())
			.child(next)
	}

	fn picker_sheet(&self, window: &Window, cx: &Context<Self>) -> Option<ModalBottomSheet> {
		let picker = self.picker.as_ref()?;
		let sheet = Theme::global(cx)
			.colors
			.scheme(window)
			.surface_container_low;
		let (title, content) = match &picker.kind {
			PickerKind::Date(state) => (
				"Pick a date",
				DatePicker::new("date-picker", state, date_picker_icons())
					.bg(sheet)
					.into_any_element(),
			),
			PickerKind::Time(state) => (
				"Pick a time",
				div()
					.flex()
					.justify_center()
					.pt(px(16.))
					.child(TimePicker::new("time-picker", state))
					.into_any_element(),
			),
		};
		let dismissed = cx.listener(|form, _: &DismissRequest, _, cx| {
			form.picker = None;
			cx.notify();
		});
		Some(
			ModalBottomSheet::new(&picker.sheet, dismissed)
				.pane_title(title)
				.child(content)
				.child(
					div()
						.flex()
						.justify_end()
						.gap(px(8.))
						.px(px(24.))
						.pt(px(8.))
						.pb(px(16.))
						.child(
							Button::text("cancel-pick", "Cancel")
								.on_click(cx.listener(|form, _, _, cx| form.close_picker(cx))),
						)
						.child(
							Button::filled("confirm-pick", "OK")
								.on_click(cx.listener(|form, _, _, cx| form.confirm_picker(cx))),
						),
				),
		)
	}
}

impl Render for EntryForm {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let draft = self.draft(cx);
		let problems = draft.problems(self.today(cx));
		let index = self.step.index();
		let content = match self.step {
			Step::Kind => self.kind_step(problems, window, cx),
			Step::When => self.when_step(problems, cx),
			Step::Amount => self.amount_step(problems, window, cx),
			Step::Review => self.review_step(&draft, window, cx),
		};
		div()
			.flex_1()
			.min_h(px(0.))
			.flex()
			.flex_col()
			.child(self.progress(window, cx))
			.child(
				div()
					.id("entry-form")
					.track_scroll(&self.scroll)
					.flex_1()
					.min_h(px(0.))
					.overflow_y_scroll()
					.child(
						div()
							.id(("step", index))
							.flex()
							.flex_col()
							.gap(px(20.))
							.px(px(24.))
							.py(px(20.))
							.transition(Animated::Opacity, theme.motion.default_effects)
							.transition(Animated::Translate, theme.motion.default_spatial)
							.entrance(|style| style.opacity(0.).translate_x(px(24.)))
							.child(
								div()
									.flex()
									.flex_col()
									.gap(px(4.))
									.child(
										div()
											.type_style(type_scale.headline_small_emphasized)
											.accessibility(|a| a.role(Role::Heading))
											.child(self.step.title()),
									)
									.child(
										div()
											.type_style(type_scale.body_medium)
											.text_color(scheme.on_surface_variant)
											.child(self.step.subtitle()),
									),
							)
							.child(content),
					),
			)
			.child(self.actions(cx))
			.children(self.picker_sheet(window, cx))
	}
}

fn date_picker_icons() -> DatePickerIcons {
	DatePickerIcons {
		previous_month: KEYBOARD_ARROW_LEFT.svg(),
		next_month: KEYBOARD_ARROW_RIGHT.svg(),
		year_menu: ARROW_DROP_DOWN.svg(),
		input_mode: EDIT.svg(),
		picker_mode: CALENDAR_TODAY.svg(),
	}
}

fn problem_line(problem: &'static str, window: &Window, cx: &App) -> Div {
	let theme = Theme::global(cx);
	div()
		.px(px(4.))
		.type_style(theme.typography.body_medium)
		.text_color(theme.colors.scheme(window).error)
		.accessibility(|a| a.live_region(LiveRegion::Polite))
		.child(problem)
}
