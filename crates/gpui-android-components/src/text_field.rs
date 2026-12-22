// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TextField.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/OutlinedTextField.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TextFieldDefaults.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/TextFieldImpl.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FilledTextFieldTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/OutlinedTextFieldTokens.kt`.
//
// Copyright 2021 The Android Open Source Project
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

//! Material's text fields.

use std::fmt;

use gpui::android::{
	Accessibility, AccessibleElement, Animated, BlendMode, FrameElement, FrameHandle, ImeAction,
	InputType, StyledExt, TextInput, TextInputState, TransitionElement, WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, Edges, ElementId, Entity, Hsla, Interactivity, Pixels, Point, ReadGlobal,
	SharedString, Stateful, StyleRefinement, Window, black, div, point, px, relative,
};

use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::{ColorScheme, MotionScheme, Theme, TypeStyleExt, Typography};

const MIN_WIDTH: f32 = 280.;
const MIN_HEIGHT: f32 = 56.;
const TEXT_FIELD_PADDING: f32 = 16.;
const WITH_LABEL_VERTICAL_PADDING: f32 = 8.;
/// Material icon width in dp; the extra room in its 48 dp box counts toward adjacent padding.
const ICON_SIZE: f32 = 24.;
const SUPPORTING_TOP_PADDING: f32 = 4.;
const PREFIX_SUFFIX_TEXT_PADDING: f32 = 2.;
const UNFOCUSED_INDICATOR_THICKNESS: f32 = 1.;
const FOCUSED_INDICATOR_THICKNESS: f32 = 2.;
const OUTLINED_LABEL_PADDING: f32 = 4.;
const DISABLED_OPACITY: f32 = 0.38;
const DISABLED_OUTLINE_OPACITY: f32 = 0.12;
const TEXT_SELECTION_BACKGROUND_OPACITY: f32 = 0.4;

/// [Material Design text field](https://m3.material.io/components/text-fields/overview).
///
/// Text fields allow users to enter text into a UI. They typically appear in forms and dialogs.
/// A text field is [filled](Self::filled) or [outlined](Self::outlined).
///
/// The text is the [`TextInputState`]'s, which the user and the app both change, and which tells
/// the app of each edit and submit. The field's label shows in its container in
/// [`body_large`](crate::Typography::body_large) while the field is empty and not focused, and
/// otherwise is minimized, in [`body_small`](crate::Typography::body_small): above the input in a
/// filled field, and in a gap in the outline along the top of an outlined one. It moves and
/// changes color with the theme's motion as the field takes or loses focus or text.
///
/// A text field takes up a box at least 48 dp wide and tall. A box as wide as its content is at
/// least 280 dp wide, and wider for a longer text, but one that its parent or the app's style
/// sizes can be narrower, so that the field fits a narrower parent that stretches it across, such
/// as an [`AlertDialog`](crate::AlertDialog)'s text on a phone, or a row that is short of room.
/// Its container fills the box's width, is at least 56 dp tall and grows with the text, and its
/// supporting text is under it. An outlined field with a label has half a line of `body_small`
/// above its container, which its minimized label reaches into. The style the app gives the text
/// field is the box's, as [the crate's docs](crate) say.
///
/// An icon is any element, centered over the input in a box 48 dp wide. A text in an icon's place
/// is in Material's icon color, and an `svg` is in its own text color, as GPUI's are. A
/// [prefix](Self::prefix) and a [suffix](Self::suffix) are any elements too, beside the input's
/// text.
///
/// An accessibility service reads the field as one edit box: its text, and its label and its
/// supporting text as the input's label. The supporting text of a field in error is the input's
/// error instead. It reads the icons, the prefix and the suffix on their own.
///
/// What the field does not set of its input, such as a [mask](TextInput::mask) or
/// [autofill hints](TextInput::autofill_hints), the app sets with
/// [`configure_input`](Self::configure_input).
#[derive(IntoElement)]
#[must_use]
#[expect(
	clippy::struct_excessive_bools,
	reason = "upstream's isError, enabled, readOnly and singleLine, which an app sets in any combination"
)]
pub struct TextField {
	kind: Kind,
	id: ElementId,
	state: Entity<TextInputState>,
	label: Option<SharedString>,
	placeholder: Option<SharedString>,
	leading_icon: Option<AnyElement>,
	trailing_icon: Option<AnyElement>,
	prefix: Option<AnyElement>,
	suffix: Option<AnyElement>,
	supporting_text: Option<SharedString>,
	error: bool,
	disabled: bool,
	read_only: bool,
	single_line: bool,
	max_lines: Option<usize>,
	input_type: InputType,
	ime_action: ImeAction,
	configure_input: Option<ConfigureInput>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

/// What changes the input of a text field or a search bar once the component has set it up.
pub(crate) type ConfigureInput = Box<dyn FnOnce(TextInput) -> TextInput>;

impl fmt::Debug for TextField {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("TextField")
			.field("kind", &self.kind)
			.field("id", &self.id)
			.field("label", &self.label)
			.field("placeholder", &self.placeholder)
			.field("supporting_text", &self.supporting_text)
			.field("error", &self.error)
			.field("disabled", &self.disabled)
			.field("read_only", &self.read_only)
			.field("single_line", &self.single_line)
			.field("max_lines", &self.max_lines)
			.field("input_type", &self.input_type)
			.field("ime_action", &self.ime_action)
			.finish_non_exhaustive()
	}
}

impl TextField {
	/// A [Material Design filled text field](https://m3.material.io/components/text-fields/overview),
	/// which shows and edits the text of `state`.
	///
	/// Filled text fields have more visual emphasis than outlined text fields, making them stand
	/// out when surrounded by other content and components.
	pub fn filled(id: impl Into<ElementId>, state: &Entity<TextInputState>) -> Self {
		Self::new(Kind::Filled, id.into(), state)
	}

	/// A [Material Design outlined text field](https://m3.material.io/components/text-fields/overview),
	/// which shows and edits the text of `state`.
	///
	/// Outlined text fields have less visual emphasis than filled text fields. When they appear in
	/// places like forms, where many text fields are placed together, their reduced emphasis helps
	/// simplify the layout.
	pub fn outlined(id: impl Into<ElementId>, state: &Entity<TextInputState>) -> Self {
		Self::new(Kind::Outlined, id.into(), state)
	}

	fn new(kind: Kind, id: ElementId, state: &Entity<TextInputState>) -> Self {
		Self {
			kind,
			id,
			state: state.clone(),
			label: None,
			placeholder: None,
			leading_icon: None,
			trailing_icon: None,
			prefix: None,
			suffix: None,
			supporting_text: None,
			error: false,
			disabled: false,
			read_only: false,
			single_line: false,
			max_lines: None,
			input_type: InputType::Text,
			ime_action: ImeAction::Done,
			configure_input: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// The label to be displayed with this text field.
	pub fn label(mut self, label: impl Into<SharedString>) -> Self {
		self.label = Some(label.into());
		self
	}

	/// The placeholder to be displayed when the text field is in focus and the input text is
	/// empty, or whenever it is empty if the field has no label.
	pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
		self.placeholder = Some(placeholder.into());
		self
	}

	/// The leading icon to be displayed at the beginning of the text field container.
	pub fn leading_icon(mut self, icon: impl IntoElement) -> Self {
		self.leading_icon = Some(icon.into_any_element());
		self
	}

	/// The trailing icon to be displayed at the end of the text field container.
	pub fn trailing_icon(mut self, icon: impl IntoElement) -> Self {
		self.trailing_icon = Some(icon.into_any_element());
		self
	}

	/// Shows `prefix`, such as a currency sign, 2 dp before the input's text, in the input's type
	/// style and Material's prefix color. It shows while the label is minimized, or always in a
	/// field without a label, and fades in and out with the theme's `fast_effects`. A tap on it
	/// focuses the input, as one on the input's padding does, unless the field is disabled.
	pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
		self.prefix = Some(prefix.into_any_element());
		self
	}

	/// Shows `suffix`, such as a unit, 2 dp after the input's text, as a [prefix](Self::prefix)
	/// shows before it.
	pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
		self.suffix = Some(suffix.into_any_element());
		self
	}

	/// The supporting text to be displayed below the text field.
	pub fn supporting_text(mut self, text: impl Into<SharedString>) -> Self {
		self.supporting_text = Some(text.into());
		self
	}

	/// Whether the text field's current value is in error. If so, the label, the indicator or the
	/// outline, the supporting text and a text in the trailing icon's place are displayed in the
	/// error color, and the supporting text is what accessibility services read as the error.
	pub fn error(mut self, error: bool) -> Self {
		self.error = error;
		self
	}

	/// Whether the text field is disabled: it does not respond to user input, and it appears
	/// visually disabled and disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// Whether the text field is read-only: it cannot be modified, but a user can focus it and
	/// copy text from it. Read-only text fields are usually used to display pre-filled forms that
	/// a user cannot edit.
	pub fn read_only(mut self, read_only: bool) -> Self {
		self.read_only = read_only;
		self
	}

	/// Makes the text field a single horizontally scrolling line instead of wrapping onto
	/// multiple lines. The keyboard then shows [`ImeAction`] in place of the return key.
	pub fn single_line(mut self) -> Self {
		self.single_line = true;
		self
	}

	/// The most lines that a text field that is not [single-line](Self::single_line) grows to,
	/// past which it scrolls its text to keep the cursor in sight. With none, which is the
	/// default, it grows with all of its text.
	///
	/// # Panics
	///
	/// Panics if `lines` is 0.
	pub fn max_lines(mut self, lines: usize) -> Self {
		assert!(lines > 0, "a text field shows at least one line");
		self.max_lines = Some(lines);
		self
	}

	/// What is typed in the text field, which is [`InputType::Text`] unless this says otherwise.
	/// A change of it keeps the text, the cursor and the keyboard of a focused field.
	pub fn input_type(mut self, input_type: InputType) -> Self {
		self.input_type = input_type;
		self
	}

	/// The action key of the keyboard of a single-line text field, which is
	/// [`ImeAction::Done`] unless this says otherwise.
	pub fn ime_action(mut self, action: ImeAction) -> Self {
		self.ime_action = action;
		self
	}

	/// Has `configure` change the field's input once the field has set it up, for what the field
	/// does not set itself, such as a [mask](TextInput::mask),
	/// [autofill hints](TextInput::autofill_hints) or a
	/// [test tag](AccessibleElement::test_tag). What it sets takes the place of what the field
	/// set, but the field places its label for its own padding and type style.
	pub fn configure_input(
		mut self, configure: impl FnOnce(TextInput) -> TextInput + 'static,
	) -> Self {
		self.configure_input = Some(Box::new(configure));
		self
	}

	/// The field's input, `padding` inside the container, with `colors`, which shows its
	/// placeholder while `focused` if the field has a label, and tells accessibility services the
	/// field's label and supporting text, or its error.
	fn input(
		&self, padding: Edges<Pixels>, colors: &Colors, focused: bool, typography: &Typography,
	) -> TextInput {
		let hint = match &self.placeholder {
			Some(placeholder) if self.label.is_none() || focused => placeholder.clone(),
			_ => SharedString::default(),
		};
		let supporting = self.supporting_text.iter().filter(|_| !self.error);
		let read: Vec<&str> = self
			.label
			.iter()
			.chain(supporting)
			.map(SharedString::as_ref)
			.collect();
		let error = self
			.error
			.then(|| self.supporting_text.clone().unwrap_or_default());
		text_input(&self.state)
			.hint(hint)
			.hint_color(colors.placeholder)
			.input_type(self.input_type)
			.ime_action(self.ime_action)
			.read_only(self.read_only)
			.disabled(self.disabled)
			.cursor_color(colors.cursor)
			.selection_color(colors.selection)
			.when(!self.single_line, TextInput::multi_line)
			.when_some(self.max_lines, TextInput::max_lines)
			.flex_1()
			.min_w(px(0.))
			.pt(padding.top)
			.pr(padding.right)
			.pb(padding.bottom)
			.pl(padding.left)
			.text_color(colors.input)
			.type_style(typography.body_large)
			.accessibility(|a| {
				let a = a.label(read.join(", "));
				match error {
					Some(error) => a.error(error),
					None => a,
				}
			})
	}
}

impl Styled for TextField {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for TextField {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for TextField {}

impl RenderOnce for TextField {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let notched = self.kind == Kind::Outlined && self.label.is_some();
		let label_frame = notched.then(|| {
			let frame = window.use_keyed_state(self.id.clone(), cx, |_, cx| FrameHandle::new(cx));
			*frame.read(cx)
		});
		let theme = Theme::global(cx);
		let typography = &theme.typography;
		let motion = &theme.motion;
		let scheme = theme.colors.scheme(window);
		let state = self.state.read(cx);
		let focused = state.focus_handle().is_focused(window);
		let minimized = focused || !state.text().is_empty();
		let look = match (self.disabled, self.error, focused) {
			(true, ..) => Look::Disabled,
			(false, true, _) => Look::Error,
			(false, false, true) => Look::Focused,
			(false, false, false) => Look::Unfocused,
		};
		let colors = Colors::of(&scheme, look);
		let placement = Placement::of(&self, typography, window);
		let input = self
			.input(placement.input, &colors, focused, typography)
			.merged(self.interactivity)
			.when_some(self.configure_input, |input, configure| configure(input));
		let shown = minimized || self.label.is_none();
		let focus = (!self.disabled).then(|| state.focus_handle().clone());
		let affix = |content, padding, id: &'static str| {
			affix(content, padding, colors.affix, shown, theme)
				.id(id)
				.when_some(focus.clone(), |affix, focus| {
					affix.on_click(move |_, window, cx| window.focus(&focus, cx))
				})
		};
		let prefix = self
			.prefix
			.map(|prefix| affix(prefix, placement.prefix, "prefix"));
		let suffix = self
			.suffix
			.map(|suffix| affix(suffix, placement.suffix, "suffix"));
		let label = self.label.map(|label| {
			let text = label_text(label, minimized, colors.accent, label_frame, theme);
			placement.label(text, minimized, motion)
		});
		let container = div()
			.id(self.id)
			.relative()
			.flex()
			.min_h(px(MIN_HEIGHT))
			.map(|container| match self.kind {
				Kind::Filled => container
					.rounded_t(theme.shapes.extra_small)
					.bg(scheme.surface_container_highest),
				Kind::Outlined => container.child(
					outline(focused, look, colors.outline, theme)
						.when_some(label_frame, |outline, label| {
							with_notch(outline, label, minimized, theme)
						}),
				),
			})
			.children(prefix)
			.child(input)
			.children(suffix)
			// The children that come and go have ids, so that none is given the node of a sibling
			// that had its place, and is moved by that sibling's transitions.
			.children(
				self.leading_icon
					.map(|leading| icon_box(leading, colors.leading).left_0().id("leading")),
			)
			.children(
				self.trailing_icon
					.map(|trailing| icon_box(trailing, colors.trailing).right_0().id("trailing")),
			)
			.children(label)
			.when(self.kind == Kind::Filled, |container| {
				container.child(indicator(focused, look, colors.accent, motion))
			});
		let supporting = self.supporting_text.map(|text| {
			div()
				.pt(px(SUPPORTING_TOP_PADDING))
				.px(px(TEXT_FIELD_PADDING))
				.text_color(colors.supporting)
				.type_style(typography.body_small)
				.accessibility(Accessibility::hidden)
				.child(text)
		});
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window).child(
			div()
				.flex()
				.flex_col()
				.flex_grow_1()
				.min_w(px(0.))
				.pt(placement.above)
				// Upstream's least width gives way to a parent that sizes the field narrower, as a
				// min-width does not: this empty line makes the content at least that wide, and is
				// no wider than the field.
				.child(div().w(px(MIN_WIDTH)).max_w_full())
				.child(container)
				.children(supporting),
		)
	}
}

/// Where a text field's input and label are in its container.
struct Placement {
	/// The space between the container's edges and the input's text.
	padding: Edges<Pixels>,
	/// The input's padding: `padding`, but 2 dp at a side with a prefix or a suffix, whose box
	/// has the rest of it.
	input: Edges<Pixels>,
	/// The padding of a prefix's box.
	prefix: Edges<Pixels>,
	/// The padding of a suffix's box.
	suffix: Edges<Pixels>,
	/// How far below the container's top the label rests.
	rest: Pixels,
	/// How far a minimized label is moved from where it rests: so that its middle is in the
	/// middle of a line of `body_small` under a filled field's top padding, and on an outlined
	/// field's top edge, at the start of its padding.
	minimized: Point<Pixels>,
	/// The space above the container of an outlined field with a label, which its minimized label
	/// reaches into.
	above: Pixels,
}

impl Placement {
	/// Where the input and the label of `field` are, at `window`'s font scale.
	fn of(field: &TextField, typography: &Typography, window: &Window) -> Self {
		let line = f32::from(typography.body_large.line_height) * window.font_scale();
		let minimized_line = f32::from(typography.body_small.line_height) * window.font_scale();
		let icon_padding = (MINIMUM_INTERACTIVE_SIZE - ICON_SIZE) / 2.;
		let beside = |icon: &Option<AnyElement>| match icon {
			Some(_) => MINIMUM_INTERACTIVE_SIZE + TEXT_FIELD_PADDING - icon_padding,
			None => TEXT_FIELD_PADDING,
		};
		let (top, bottom) = match (field.kind, &field.label) {
			(Kind::Filled, Some(_)) => (
				WITH_LABEL_VERTICAL_PADDING + minimized_line,
				WITH_LABEL_VERTICAL_PADDING,
			),
			_ => (TEXT_FIELD_PADDING, TEXT_FIELD_PADDING),
		};
		let left = beside(&field.leading_icon);
		let filled_middle = WITH_LABEL_VERTICAL_PADDING + minimized_line / 2.;
		let rest = match (field.single_line, field.kind) {
			(true, _) => (MIN_HEIGHT.max(top + line + bottom) - line) / 2.,
			(false, Kind::Filled) => filled_middle,
			(false, Kind::Outlined) => top,
		};
		let (minimized, above) = match field.kind {
			Kind::Filled => (point(px(0.), px(filled_middle - rest - line / 2.)), 0.),
			Kind::Outlined => (
				point(px(TEXT_FIELD_PADDING - left), px(-rest - line / 2.)),
				if field.label.is_some() {
					minimized_line / 2.
				} else {
					0.
				},
			),
		};
		let padding = Edges {
			top: px(top),
			right: px(beside(&field.trailing_icon)),
			bottom: px(bottom),
			left: px(left),
		};
		let gap = px(PREFIX_SUFFIX_TEXT_PADDING);
		let side = |affix: &Option<AnyElement>, side: Pixels| match affix {
			Some(_) => gap,
			None => side,
		};
		Self {
			padding,
			input: Edges {
				left: side(&field.prefix, padding.left),
				right: side(&field.suffix, padding.right),
				..padding
			},
			prefix: Edges {
				right: gap,
				..padding
			},
			suffix: Edges {
				left: gap,
				..padding
			},
			rest: px(rest),
			minimized,
			above: px(above),
		}
	}

	/// `text`, the field's label, where it rests in the container, or moved to where a minimized
	/// label is while `minimized`, with the theme's `fast_spatial`.
	fn label(&self, text: Div, minimized: bool, motion: &MotionScheme) -> Stateful<Div> {
		let moved = if minimized {
			self.minimized
		} else {
			Point::default()
		};
		div()
			.id("label")
			.absolute()
			.top(self.rest)
			.left(self.padding.left)
			.right(self.padding.right)
			.flex()
			.translate_x(moved.x)
			.translate_y(moved.y)
			.transition(Animated::Translate, motion.fast_spatial)
			.child(text)
	}
}

/// `content`, a prefix or a suffix, in a box padded by `padding`, in the input's type style and
/// `color`, which fades in and out with the theme's `fast_effects` as `shown` says.
fn affix(
	content: AnyElement, padding: Edges<Pixels>, color: Hsla, shown: bool, theme: &Theme,
) -> Div {
	div()
		.flex_none()
		.pt(padding.top)
		.pr(padding.right)
		.pb(padding.bottom)
		.pl(padding.left)
		.text_color(color)
		.type_style(theme.typography.body_large)
		.opacity(if shown { 1. } else { 0. })
		.transition(Animated::Opacity, theme.motion.fast_effects)
		.child(content)
}

/// The text of a label, `label`, in `color`, in `body_small` if it is `minimized`, as `shrink`
/// draws it, whose frame is the one `frame` names, if that is given.
fn label_text(
	label: SharedString, minimized: bool, color: Hsla, frame: Option<FrameHandle>, theme: &Theme,
) -> Div {
	let typography = &theme.typography;
	let motion = &theme.motion;
	div()
		.min_w(px(0.))
		.truncate()
		.text_color(color)
		.type_style(typography.body_large)
		.map(|text| shrink(text, minimized, typography))
		.transition(Animated::Translate, motion.fast_spatial)
		.transition(Animated::Scale, motion.fast_spatial)
		.transition(Animated::TextColor, motion.fast_effects)
		.accessibility(Accessibility::hidden)
		.when_some(frame, |text, frame| text.track_frame(&frame))
		.child(label)
}

/// The outline along the edges of the container of a field that looks as `look` says, thicker
/// while it is `focused` unless it is disabled, in `color`, which moves unless the field is
/// disabled. It is a view of its own because rounded corners cut what is in their view, and the
/// minimized label reaches past the container's top.
fn outline(focused: bool, look: Look, color: Hsla, theme: &Theme) -> Div {
	div()
		.absolute()
		.inset_0()
		.rounded(theme.shapes.extra_small)
		.border(px(thickness(focused, look)))
		.border_overlay()
		.border_color(color)
		.when(look != Look::Disabled, |outline| {
			outline
				.transition(Animated::BorderWidths, theme.motion.fast_spatial)
				.transition(Animated::BorderColor, theme.motion.fast_effects)
		})
}

/// `outline` with a hole for an outlined field's label in its top, which is open around the label
/// while it is `minimized`, as wide as the label laid out in `body_large`, whose frame `label` names,
/// is once it is shrunk.
fn with_notch(outline: Div, label: FrameHandle, minimized: bool, theme: &Theme) -> Div {
	let width = label.width().times(shrunk(&theme.typography)) + px(2. * OUTLINED_LABEL_PADDING);
	let hole = div()
		.absolute()
		.top_0()
		.left(px(TEXT_FIELD_PADDING - OUTLINED_LABEL_PADDING))
		.w(px(0.))
		// The outline is thicker than this for a moment as its spring overshoots.
		.h(px(2. * FOCUSED_INDICATOR_THICKNESS))
		.bg(black())
		.blend_mode(BlendMode::DestinationOut)
		.when(minimized, |hole| hole.w_frame(width))
		.transition(Animated::Size, theme.motion.fast_spatial);
	div()
		.absolute()
		.inset_0()
		.layer()
		.child(outline)
		.child(hole)
}

/// The box that `icon` is centered in, as wide as the least interactive size and as tall as the
/// container, over the input's padding, so that a tap on it that the icon does not take focuses
/// the input. A text in it is in `color`.
pub(crate) fn icon_box(icon: AnyElement, color: Hsla) -> Div {
	div()
		.absolute()
		.top_0()
		.bottom_0()
		.flex()
		.items_center()
		.justify_center()
		.w(px(MINIMUM_INTERACTIVE_SIZE))
		.text_color(color)
		.child(icon)
}

/// The thickness of the indicator line or the outline of a field that looks as `look` says,
/// thicker while it is `focused` unless it is disabled.
fn thickness(focused: bool, look: Look) -> f32 {
	if focused && look != Look::Disabled {
		FOCUSED_INDICATOR_THICKNESS
	} else {
		UNFOCUSED_INDICATOR_THICKNESS
	}
}

/// The indicator line along the bottom of the container of a filled field that looks as `look`
/// says, thicker while it is `focused` unless it is disabled, in `color`, which moves with
/// `motion` unless the field is disabled.
fn indicator(focused: bool, look: Look, color: Hsla, motion: &MotionScheme) -> Div {
	div()
		.absolute()
		.left_0()
		.right_0()
		.bottom_0()
		.h(px(thickness(focused, look)))
		.bg(color)
		.when(look != Look::Disabled, |indicator| {
			indicator
				.transition(Animated::Size, motion.fast_spatial)
				.transition(Animated::Background, motion.fast_effects)
		})
}

/// Draws `label`, laid out in `body_large` where the label of an empty field that is not focused
/// is, in `body_small` if it is `minimized`: scaled about its middle and moved back by half of
/// what its width loses, so that it starts where it is laid out.
fn shrink(label: Div, minimized: bool, typography: &Typography) -> Div {
	let (scale, x) = if minimized {
		let scale = shrunk(typography);
		(scale, -(1. - scale) / 2.)
	} else {
		(1., 0.)
	};
	label.scale(scale).translate_x(relative(x))
}

fn shrunk(typography: &Typography) -> f32 {
	f32::from(typography.body_small.size) / f32::from(typography.body_large.size)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
	Filled,
	Outlined,
}

/// What a text field's colors follow, as upstream's colors take it: whether the field is
/// disabled, else whether it is in error, else whether it is focused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
	Disabled,
	Error,
	Focused,
	Unfocused,
}

struct Colors {
	input: Hsla,
	placeholder: Hsla,
	cursor: Hsla,
	selection: Hsla,
	accent: Hsla,
	outline: Hsla,
	leading: Hsla,
	trailing: Hsla,
	affix: Hsla,
	supporting: Hsla,
}

impl Colors {
	fn of(scheme: &ColorScheme, look: Look) -> Self {
		let variant = Hsla::from(scheme.on_surface_variant);
		let primary = Hsla::from(scheme.primary);
		let error = Hsla::from(scheme.error);
		let selection = primary.alpha(TEXT_SELECTION_BACKGROUND_OPACITY);
		match look {
			Look::Disabled => {
				let on_surface = Hsla::from(scheme.on_surface);
				let content = on_surface.alpha(DISABLED_OPACITY);
				Self {
					input: content,
					placeholder: content,
					cursor: primary,
					selection,
					accent: content,
					outline: on_surface.alpha(DISABLED_OUTLINE_OPACITY),
					leading: content,
					trailing: content,
					affix: variant.alpha(DISABLED_OPACITY),
					supporting: content,
				}
			}
			Look::Error => Self {
				input: scheme.on_surface.into(),
				placeholder: variant,
				cursor: error,
				selection,
				accent: error,
				outline: error,
				leading: variant,
				trailing: error,
				affix: variant,
				supporting: error,
			},
			Look::Focused | Look::Unfocused => Self {
				input: scheme.on_surface.into(),
				placeholder: variant,
				cursor: primary,
				selection,
				accent: if look == Look::Focused {
					primary
				} else {
					variant
				},
				outline: if look == Look::Focused {
					primary
				} else {
					scheme.outline.into()
				},
				leading: variant,
				trailing: variant,
				affix: variant,
				supporting: variant,
			},
		}
	}
}
