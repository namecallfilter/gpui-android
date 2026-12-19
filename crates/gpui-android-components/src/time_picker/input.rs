// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TimePicker.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TimeInputTokens.kt`.
//
// Copyright 2023 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Material's time input: fields that the user types the hour and the minute into.

use std::ops::Range;

use gpui::android::{
	AccessibleElement, Animated, ImeAction, InputType, LiveRegion, StyledExt, TextInputEvent,
	TextInputState, TransitionElement, WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Context, Div, ElementId, Entity, FocusHandle, Hsla, Interactivity, ReadGlobal,
	Refineable, SharedString, StyleRefinement, Subscription, Window, div, px,
};

use super::parts::{self, SELECTOR_WIDTH};
use super::state::{TimePickerSelectionMode, TimePickerState};
use crate::{Theme, TypeStyleExt};

const FIELD_HEIGHT: f32 = 72.;
const SUPPORTING_TOP: f32 = 7.;
const SUPPORTING_LINES: f32 = 2.;
const FOCUSED_OUTLINE: f32 = 2.;
const UNFOCUSED_OUTLINE: f32 = 1.;
const SELECTION_OPACITY: f32 = 0.4;

/// [Material Design time picker](https://m3.material.io/components/time-pickers/overview).
///
/// Time pickers help users select and set a specific time.
///
/// Shows a time input that allows the user to enter the time via two text fields, one for minutes
/// and one for hours. Subscribe to updates through [`TimePickerState`].
///
/// The field of the hour or the minute that the state picks is an outlined text field that takes
/// a number of up to two digits, and the other is a box that shows its number and has the state
/// pick it when it is clicked, which focuses its field. The field that the state picks is focused
/// when the input is first shown, and whenever the state picks the other. Under each is "Hour" or
/// "Minute", or the error of a number that the clock does not have, in the user's language, and
/// on the 12-hour clock AM and PM buttons are beside them. Typing two digits of an hour, or one
/// from 2 to 9 on the 12-hour clock, moves on to the minute, unless touch exploration is on, as
/// does the keyboard's Next key. The input keeps its fields with [`Window::use_keyed_state`] by
/// its id.
///
/// Accessibility services read each field as "for hour" or "for minutes", in the user's language,
/// and a field whose number the clock does not have as one in error. The time shows from left to
/// right in a window laid out from right to left too.
#[derive(IntoElement)]
#[must_use]
pub struct TimeInput {
	id: ElementId,
	state: Entity<TimePickerState>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl TimeInput {
	/// A time input of `state`, whose `id` keeps its fields.
	pub fn new(id: impl Into<ElementId>, state: &Entity<TimePickerState>) -> Self {
		Self {
			id: id.into(),
			state: state.clone(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl Styled for TimeInput {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for TimeInput {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for TimeInput {}

impl RenderOnce for TimeInput {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let auto_advance = !window.is_touch_exploration_enabled();
		let fields =
			window.use_keyed_state(self.id.clone(), cx, |_, cx| Fields::new(&self.state, cx));
		let focus = fields.update(cx, |fields, cx| {
			fields.follow(&self.state, auto_advance, cx)
		});
		if let Some(focus) = focus {
			window.focus(&focus, cx);
		}
		let hour = field(
			TimePickerSelectionMode::Hour,
			&fields,
			&self.state,
			window,
			cx,
		);
		let minute = field(
			TimePickerSelectionMode::Minute,
			&fields,
			&self.state,
			window,
			cx,
		);
		let display = parts::clock_display(
			hour,
			minute,
			FIELD_HEIGHT,
			Theme::global(cx).typography.display_medium,
			&self.state,
			window,
			cx,
		);
		let mut root = div();
		root.style().refine(&self.style);
		root.interactivity().merge(self.interactivity);
		root.id(self.id).flex().items_start().child(display)
	}
}

/// The field of the hour or the minute, as `selection` says, with the text under it.
fn field(
	selection: TimePickerSelectionMode, fields: &Entity<Fields>, state: &Entity<TimePickerState>,
	window: &Window, cx: &App,
) -> Div {
	let picker = state.read(cx);
	let valid = match selection {
		TimePickerSelectionMode::Hour => picker.is_hour_input_valid(),
		TimePickerSelectionMode::Minute => picker.is_minute_input_valid(),
	};
	let shown: AnyElement = if picker.selection() == selection {
		let input = &fields.read(cx).field(selection).input;
		text_field(selection, input, valid, window, cx).into_any_element()
	} else {
		let value = match selection {
			TimePickerSelectionMode::Hour if valid => picker.hour_for_display(),
			TimePickerSelectionMode::Hour => picker.hour_input(),
			TimePickerSelectionMode::Minute => picker.minute_input(),
		};
		parts::time_selector(selection, value, valid, FIELD_HEIGHT, state, window, cx)
			.into_any_element()
	};
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let strings = window.host_strings();
	let (supporting, color) = match (valid, selection) {
		(true, TimePickerSelectionMode::Hour) => (&strings.hour, scheme.on_surface_variant),
		(true, TimePickerSelectionMode::Minute) => (&strings.minute, scheme.on_surface_variant),
		(false, TimePickerSelectionMode::Hour) if picker.is_24_hour() => {
			(&strings.hour_error_24h, scheme.error)
		}
		(false, TimePickerSelectionMode::Hour) => (&strings.hour_error, scheme.error),
		(false, TimePickerSelectionMode::Minute) => (&strings.minute_error, scheme.error),
	};
	let style = theme.typography.body_small;
	let supporting = div()
		.pt(px(SUPPORTING_TOP))
		.text_color(color)
		.type_style(style)
		.accessibility(|a| {
			if valid {
				a.hidden()
			} else {
				a.live_region(LiveRegion::Polite)
			}
		})
		.child(
			div()
				.min_h(style.line_height * SUPPORTING_LINES)
				.child(supporting.clone()),
		);
	div()
		.flex()
		.flex_col()
		.flex_none()
		.w(px(SELECTOR_WIDTH))
		.child(shown)
		.child(supporting)
}

/// The outlined text field of the hour or the minute, as `selection` says, which edits `input`,
/// in the colors of an error unless it is `valid`.
fn text_field(
	selection: TimePickerSelectionMode, input: &Entity<TextInputState>, valid: bool,
	window: &Window, cx: &App,
) -> impl IntoElement {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let focused = input.read(cx).focus_handle().is_focused(window);
	let (container, outline, text) = match (valid, focused) {
		(false, _) => (scheme.error_container, scheme.error, scheme.error),
		(true, true) => (
			scheme.primary_container,
			scheme.outline,
			scheme.on_primary_container,
		),
		(true, false) => (
			scheme.surface_container_highest,
			scheme.outline,
			scheme.on_primary_container,
		),
	};
	let strings = window.host_strings();
	let (id, label, action) = match selection {
		TimePickerSelectionMode::Hour => ("hour field", &strings.hour_text_field, ImeAction::Next),
		TimePickerSelectionMode::Minute => {
			("minute field", &strings.minute_text_field, ImeAction::Done)
		}
	};
	let label = label.clone();
	let input = text_input(input)
		.input_type(InputType::Number)
		.ime_action(action)
		.cursor_color(scheme.primary)
		.selection_color(Hsla::from(scheme.primary).alpha(SELECTION_OPACITY))
		.w_full()
		.text_center()
		.text_color(text)
		.accessibility(|a| {
			let a = a.label(label);
			if valid {
				a
			} else {
				a.error(SharedString::default())
			}
		});
	let thickness = if focused {
		FOCUSED_OUTLINE
	} else {
		UNFOCUSED_OUTLINE
	};
	let outline = div()
		.absolute()
		.inset_0()
		.rounded(theme.shapes.small)
		.border(px(thickness))
		.border_overlay()
		.border_color(outline)
		.transition(Animated::BorderWidths, theme.motion.fast_spatial)
		.transition(Animated::BorderColor, theme.motion.fast_effects);
	div()
		.id(id)
		.relative()
		.flex()
		.items_center()
		.w(px(SELECTOR_WIDTH))
		.h(px(FIELD_HEIGHT))
		.rounded(theme.shapes.small)
		.bg(container)
		.transition(Animated::Background, theme.motion.fast_effects)
		.child(input)
		.child(outline)
}

/// What a time input keeps between renders: the inputs of its fields, which it takes the user's
/// edits of, and the field it last focused.
struct Fields {
	state: Entity<TimePickerState>,
	hour: Field,
	minute: Field,
	/// The hour and the minute that the texts of the fields were last made from or typed into.
	shown_hour: u8,
	shown_minute: u8,
	/// Which field the input last focused.
	focused: Option<TimePickerSelectionMode>,
	auto_advance: bool,
	_subscriptions: [Subscription; 4],
}

/// A field's input, and the text and the selection that it had before the user's next edit,
/// which an edit that the field does not take puts back.
struct Field {
	input: Entity<TextInputState>,
	text: SharedString,
	selection: Range<usize>,
}

impl Field {
	/// A field with `text`, and the cursor before it.
	fn new(text: SharedString, cx: &mut App) -> Self {
		let input = cx.new(|cx| {
			let mut input = TextInputState::new(cx);
			input.set_text(text.clone(), cx);
			input.set_selection(0..0, cx);
			input
		});
		Self {
			input,
			text,
			selection: 0..0,
		}
	}

	/// Gives the field `text`, unless it has it, with the cursor before it.
	fn show(&mut self, text: SharedString, cx: &mut App) {
		if text == self.text {
			return;
		}
		self.text = text.clone();
		self.selection = 0..0;
		self.input.update(cx, |input, cx| {
			input.set_text(text, cx);
			input.set_selection(0..0, cx);
		});
	}
}

impl Fields {
	fn new(state: &Entity<TimePickerState>, cx: &mut Context<Self>) -> Self {
		let picker = state.read(cx);
		let (hour_text, minute_text) = (hour_text(picker), minute_text(picker));
		let (shown_hour, shown_minute) = (picker.hour(), picker.minute());
		let hour = Field::new(hour_text, cx);
		let minute = Field::new(minute_text, cx);
		let subscriptions = [
			cx.observe(&hour.input, |fields, _, cx| {
				fields.moved(TimePickerSelectionMode::Hour, cx);
			}),
			cx.observe(&minute.input, |fields, _, cx| {
				fields.moved(TimePickerSelectionMode::Minute, cx);
			}),
			cx.subscribe(&hour.input, |fields, _, event: &TextInputEvent, cx| {
				fields.heard(TimePickerSelectionMode::Hour, event, cx);
			}),
			cx.subscribe(&minute.input, |fields, _, event: &TextInputEvent, cx| {
				fields.heard(TimePickerSelectionMode::Minute, event, cx);
			}),
		];
		Self {
			state: state.clone(),
			hour,
			minute,
			shown_hour,
			shown_minute,
			focused: None,
			auto_advance: true,
			_subscriptions: subscriptions,
		}
	}

	fn field(&self, selection: TimePickerSelectionMode) -> &Field {
		match selection {
			TimePickerSelectionMode::Hour => &self.hour,
			TimePickerSelectionMode::Minute => &self.minute,
		}
	}

	/// Takes what the input renders with, gives each field the text of an hour or a minute that
	/// the state was given other than by the field, and returns the focus handle of the field that
	/// the state picks once it picks another than the one last focused.
	fn follow(
		&mut self, state: &Entity<TimePickerState>, auto_advance: bool, cx: &mut Context<Self>,
	) -> Option<FocusHandle> {
		if self.state != *state {
			self.state = state.clone();
		}
		self.auto_advance = auto_advance;
		let picker = self.state.read(cx);
		let (hour, minute) = (picker.hour(), picker.minute());
		let (hour_text, minute_text) = (hour_text(picker), minute_text(picker));
		let selection = picker.selection();
		if hour != self.shown_hour {
			self.shown_hour = hour;
			self.hour.show(hour_text, cx);
		}
		if minute != self.shown_minute {
			self.shown_minute = minute;
			self.minute.show(minute_text, cx);
		}
		(self.focused != Some(selection)).then(|| {
			self.focused = Some(selection);
			self.field(selection).input.read(cx).focus_handle().clone()
		})
	}

	/// Keeps where the cursor of the field of `selection` is, or what is selected, while its text
	/// is the one it took last.
	fn moved(&mut self, selection: TimePickerSelectionMode, cx: &mut Context<Self>) {
		let field = match selection {
			TimePickerSelectionMode::Hour => &mut self.hour,
			TimePickerSelectionMode::Minute => &mut self.minute,
		};
		let input = field.input.read(cx);
		if *input.text() == field.text {
			field.selection = input.selection();
		}
	}

	/// Takes `event` of the input of the field of `selection`.
	fn heard(
		&mut self, selection: TimePickerSelectionMode, event: &TextInputEvent,
		cx: &mut Context<Self>,
	) {
		match event {
			TextInputEvent::Changed => self.edited(selection, cx),
			TextInputEvent::Submit { .. } if selection == TimePickerSelectionMode::Hour => {
				self.state.update(cx, |state, cx| {
					if state.is_hour_input_valid() {
						state.set_selection(TimePickerSelectionMode::Minute, cx);
					}
				});
			}
			_ => {}
		}
	}

	/// Takes the user's edit of the field of `selection`, or puts back its text if it does not
	/// take it.
	fn edited(&mut self, selection: TimePickerSelectionMode, cx: &mut Context<Self>) {
		let Self {
			state,
			hour,
			minute,
			auto_advance,
			..
		} = self;
		let field = match selection {
			TimePickerSelectionMode::Hour => hour,
			TimePickerSelectionMode::Minute => minute,
		};
		let input = field.input.read(cx);
		let after = input.text().clone();
		let cursor = input.selection().end;
		let typed = match edit(&field.text, field.selection.clone(), &after, cursor) {
			Edit::Revert => {
				let (text, selected) = (field.text.clone(), field.selection.clone());
				field.input.update(cx, |input, cx| {
					input.set_text(text, cx);
					input.set_selection(selected, cx);
				});
				return;
			}
			Edit::Empty => {
				field.text = after;
				None
			}
			Edit::Number(typed) => {
				if typed.text != after {
					let text = typed.text.clone();
					field.input.update(cx, |input, cx| input.set_text(text, cx));
				}
				field.text = typed.text.clone();
				Some(typed)
			}
		};
		field.selection = field.input.read(cx).selection();
		let auto_advance = *auto_advance;
		state.update(cx, |state, cx| match selection {
			TimePickerSelectionMode::Hour => typed_hour(state, typed.as_ref(), auto_advance, cx),
			TimePickerSelectionMode::Minute => {
				state.set_minute_input(typed.map_or(0, |typed| typed.number), cx);
			}
		});
		let picker = self.state.read(cx);
		self.shown_hour = picker.hour();
		self.shown_minute = picker.minute();
	}
}

/// Takes what the user `typed` into the field of the hour, or an empty field without it, as the
/// hour of the half of the day that `state` is in. Typing two digits of a valid hour, or one from 2
/// to 9 on the 12-hour clock, has the state pick the minute if `auto_advance`.
fn typed_hour(
	state: &mut TimePickerState, typed: Option<&Typed>, auto_advance: bool,
	cx: &mut Context<TimePickerState>,
) {
	let twelve_hour_pm = !state.is_24_hour() && state.is_pm();
	let Some(&Typed {
		ref text,
		number,
		inserted,
	}) = typed
	else {
		state.set_hour_input(if twelve_hour_pm { 12 } else { 0 }, cx);
		return;
	};
	let hour = match number {
		_ if state.is_24_hour() => number,
		12 if state.is_pm() => 12,
		12 => 0,
		_ if state.is_pm() => number + 12,
		_ => number,
	};
	state.set_hour_input(hour, cx);
	let one_digit_hour = inserted && !state.is_24_hour() && (2..=9).contains(&number);
	if (text.len() == 2 || one_digit_hour) && auto_advance && state.is_hour_input_valid() {
		state.set_selection(TimePickerSelectionMode::Minute, cx);
	}
}

#[derive(Debug, PartialEq, Eq)]
enum Edit {
	Revert,
	Empty,
	Number(Typed),
}

/// A number of up to two digits that the user typed into a field.
#[derive(Debug, PartialEq, Eq)]
struct Typed {
	text: SharedString,
	number: u8,
	/// Whether the text is longer than the text before the edit, but for what was selected then.
	inserted: bool,
}

/// What a field takes of the user's edit of `before`, of which `selected` was selected, to
/// `after`, with the cursor at `cursor`: digits, of which only the one typed into a field that
/// had two, and no more than two.
fn edit(before: &str, selected: Range<usize>, after: &str, cursor: usize) -> Edit {
	if after.is_empty() {
		return Edit::Empty;
	}
	if !after.bytes().all(|byte| byte.is_ascii_digit()) {
		return Edit::Revert;
	}
	let inserted = after.len() + selected.len() > before.len();
	let replaced = selected.is_empty() && before.len() == 2 && after.len() == 3;
	let text = match cursor {
		1..=3 if replaced => &after[cursor - 1..cursor],
		_ => after,
	};
	if text.len() > 2 {
		return Edit::Revert;
	}
	Edit::Number(Typed {
		text: text.to_owned().into(),
		number: text
			.parse()
			.expect("one or two digits are a number below 100"),
		inserted,
	})
}

/// The text of the field of the hour of `picker`: as the clock shows it, or as the user typed it
/// while it is not valid.
fn hour_text(picker: &TimePickerState) -> SharedString {
	let hour = if picker.is_hour_input_valid() {
		picker.hour_for_display()
	} else {
		picker.hour_input()
	};
	format!("{hour:02}").into()
}

fn minute_text(picker: &TimePickerState) -> SharedString {
	format!("{:02}", picker.minute_input()).into()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_field_takes_up_to_two_digits() {
		let number = |text: &str, number, inserted| {
			Edit::Number(Typed {
				text: SharedString::from(text.to_owned()),
				number,
				inserted,
			})
		};
		assert_eq!(edit("0", 1..1, "07", 2), number("07", 7, true));
		assert_eq!(edit("07", 0..2, "5", 1), number("5", 5, true));
		assert_eq!(edit("07", 2..2, "0", 1), number("0", 0, false));
		assert_eq!(edit("07", 2..2, "", 0), Edit::Empty);
		assert_eq!(edit("07", 2..2, "07a", 3), Edit::Revert);
		assert_eq!(edit("07", 0..1, "1237", 3), Edit::Revert);
	}

	#[test]
	fn a_digit_typed_into_a_full_field_replaces_its_text() {
		let number = |text: &str, number| {
			Edit::Number(Typed {
				text: SharedString::from(text.to_owned()),
				number,
				inserted: true,
			})
		};
		assert_eq!(edit("07", 0..0, "307", 1), number("3", 3));
		assert_eq!(edit("07", 1..1, "037", 2), number("3", 3));
		assert_eq!(edit("07", 2..2, "073", 3), number("3", 3));
	}
}
