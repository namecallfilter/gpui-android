// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/DateInput.kt`.
//
// Copyright 2022 The Android Open Source Project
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

//! A date picker's field that a date is typed in.

use gpui::android::{ImeAction, InputType, WindowExt};
use gpui::prelude::*;
use gpui::{App, Entity, Window, px};

use super::DatePickerState;
use super::format::InputFormat;
use crate::TextField;

const SIDE_PADDING: f32 = 24.;
const TOP_PADDING: f32 = 10.;
const BOTTOM_PADDING: f32 = 16.;
/// `InputTextNonErroneousBottomPadding` minus the supporting text's top padding.
const ERROR_BOTTOM_PADDING: f32 = 12.;

/// The field of `state`, in which the user types a date's digits in the locale's short pattern:
/// Compose's `DateInputContent`. It shows the pattern while it is empty, and the error of a whole
/// date that is not one or cannot be selected.
pub(super) fn date_input(state: &Entity<DatePickerState>, window: &Window, cx: &App) -> TextField {
	let strings = window.host_strings();
	let format = InputFormat::new(&window.host_calendar().short_date_pattern);
	let picker = state.read(cx);
	let input = picker.input();
	let error = picker.entered(input.read(cx).text(), window).err();
	let bottom = if error.is_some() {
		ERROR_BOTTOM_PADDING
	} else {
		BOTTOM_PADDING
	};
	TextField::outlined("date", input)
		.label(strings.date_input_label.clone())
		.placeholder(format.shown())
		.single_line()
		.input_type(InputType::Number)
		.ime_action(ImeAction::Done)
		.when_some(error, |field, error| {
			field.supporting_text(error).error(true)
		})
		.mx(px(SIDE_PADDING))
		.mt(px(TOP_PADDING))
		.mb(px(bottom))
}
