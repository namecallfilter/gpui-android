// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AlertDialog.kt`, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/AndroidAlertDialog.android.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/DialogTokens.kt`.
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

//! Material's dialogs.

use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use gpui::android::{
	AccessibleElement, Animated, BackHandlingElement, CubicBezier, KeyboardAvoidingElement,
	SafeAreaElement, StyledExt, Timing, TransitionElement, WindowExt, overlay,
};
use gpui::prelude::*;
use gpui::{
	AlignSelf, AnyElement, App, Div, Hsla, Interactivity, ReadGlobal, SharedString,
	StyleRefinement, Window, div, px,
};

use crate::icon_slot::Icon;
use crate::{IconSlot, Theme, TypeStyleExt};

const MIN_WIDTH: f32 = 280.;
const MAX_WIDTH: f32 = 560.;
const PADDING: f32 = 24.;
const ICON_SIZE: f32 = 24.;
const ICON_AND_TITLE_SPACE: f32 = 16.;
const TEXT_SPACE: f32 = 24.;

/// Horizontal spacing between dialog buttons, in dp. Wrapped rows have 0 gap because the buttons'
/// 48 dp touch-target boxes already provide the 8 dp vertical spacing.
const BUTTONS_SPACE: f32 = 8.;

pub(crate) const SCRIM_OPACITY: f32 = 0.32;

/// Android's `popup_enter_animation_from_y_delta` rise distance, in dp.
const ENTER_RISE: f32 = 20.;

/// Android's `config_activityDefaultDur` used by `popup_enter_material`.
const ENTER_DURATION: Duration = Duration::from_millis(220);

/// Android's `standard` interpolator.
const ENTER_EASING: CubicBezier = CubicBezier::new(0.2, 0., 0., 1.);

/// What asks for a dialog, a menu or a bottom sheet to be dismissed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DismissRequest {
	/// A touch outside the dialog or the menu.
	ClickOutside,
	/// The system's back.
	Back,
	/// A drag that leaves a bottom sheet hidden.
	Drag,
	/// A click on a bottom sheet's drag handle, or an accessibility service's dismiss of it.
	DragHandle,
}

pub(crate) type DismissHandler = Rc<dyn Fn(&DismissRequest, &mut Window, &mut App)>;

/// [Material Design basic dialog](https://m3.material.io/components/dialogs/overview).
///
/// Dialogs provide important prompts in a user flow. They can require an action, communicate
/// information, or help users accomplish a task.
///
/// The dialog will position its buttons, typically [`Button::text`](crate::Button::text)s, based
/// on the available space. By default it will try to place them horizontally next to each other
/// and fall back to vertical placement if not enough space is available.
///
/// - See [`BasicAlertDialog`] for a dialog of any content.
///
/// The dialog is shown while it is rendered, over the window's content and a scrim that dims it,
/// and takes all input while it is: a touch outside it or the system's back asks the app to
/// dismiss it, and the app does so by no longer rendering it. It takes input focus from the
/// element that has it, and gives it back when it goes. It is as wide as its content, between
/// 280 and 560 dp, and no wider than the window's safe area or the platform's
/// [preferred dialog width](gpui::android::WindowExt::preferred_dialog_width), 320 dp on a phone,
/// in the middle of the window and inside its safe area, above the keyboard. Text that does not
/// fit in the height left is cut off. It fades in as it rises 20 dp into place, and fades out. The
/// style that the app gives the dialog is that of the box that its container fills, as a
/// [`BasicAlertDialog`]'s is.
///
/// Accessibility services see only the dialog while it is shown. They are told it is a pane,
/// titled with its title or the pane title that the app gives it, or "Dialog" in the user's
/// language for a dialog with neither, and when it appears and when it goes.
#[derive(IntoElement)]
#[must_use]
pub struct AlertDialog {
	on_dismiss_request: DismissHandler,
	confirm_button: AnyElement,
	dismiss_button: Option<AnyElement>,
	icon: Option<Icon>,
	title: Option<SharedString>,
	title_content: Option<AnyElement>,
	text: Option<AnyElement>,
	pane_title: Option<SharedString>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for AlertDialog {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("AlertDialog")
			.field("title", &self.title)
			.field("pane_title", &self.pane_title)
			.finish_non_exhaustive()
	}
}

impl AlertDialog {
	/// An alert dialog with `confirm_button`, which calls `on_dismiss_request` when the user tries
	/// to dismiss it by clicking outside or pressing the back button. It is not called when the
	/// dismiss button is clicked.
	///
	/// `confirm_button` is the button which is meant to confirm a proposed action, thus resolving
	/// what triggered the dialog. The dialog does not set up any events for this button so they
	/// need to be set up by the caller.
	pub fn new(
		on_dismiss_request: impl Fn(&DismissRequest, &mut Window, &mut App) + 'static,
		confirm_button: impl IntoElement,
	) -> Self {
		Self {
			on_dismiss_request: Rc::new(on_dismiss_request),
			confirm_button: confirm_button.into_any_element(),
			dismiss_button: None,
			icon: None,
			title: None,
			title_content: None,
			text: None,
			pane_title: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// The button which is meant to dismiss the dialog. The dialog does not set up any events for
	/// this button so they need to be set up by the caller.
	pub fn dismiss_button(mut self, dismiss_button: impl IntoElement) -> Self {
		self.dismiss_button = Some(dismiss_button.into_any_element());
		self
	}

	/// The icon that will appear above the [title](Self::title) or above the
	/// [text](Self::text), in case a title was not provided. The dialog gives it its size and its
	/// color.
	pub fn icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.icon = Some(Icon::new(icon));
		self
	}

	/// The title, which should specify the purpose of the dialog. The title is not mandatory,
	/// because there may be sufficient information inside the [text](Self::text). It is also the
	/// dialog's pane title, unless the app gives it [another](Self::pane_title).
	pub fn title(mut self, title: impl Into<SharedString>) -> Self {
		self.title = Some(title.into());
		self
	}

	/// Draws `content` where the title is, in place of its text, in the title's color and type
	/// style. The dialog is still titled with its [title](Self::title) or its
	/// [pane title](Self::pane_title) for accessibility services.
	pub fn title_content(mut self, content: impl IntoElement) -> Self {
		self.title_content = Some(content.into_any_element());
		self
	}

	/// The text which presents the details regarding the dialog's purpose. Text in it is in the
	/// dialog's text color and type style. It is as wide as its content, but no wider than the
	/// dialog inside its padding.
	pub fn text(mut self, text: impl IntoElement) -> Self {
		self.text = Some(text.into_any_element());
		self
	}

	/// The title of the pane that accessibility services are told the dialog is, in place of its
	/// [title](Self::title). A dialog with an empty one is no pane.
	pub fn pane_title(mut self, pane_title: impl Into<SharedString>) -> Self {
		self.pane_title = Some(pane_title.into());
		self
	}
}

impl Styled for AlertDialog {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for AlertDialog {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for AlertDialog {}

impl RenderOnce for AlertDialog {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let centered = self.icon.is_some();
		let icon = self.icon.map(|icon| {
			aligned(div().pb(px(ICON_AND_TITLE_SPACE)), AlignSelf::Center).child(
				icon.flex_none()
					.size(px(ICON_SIZE))
					.text_color(scheme.secondary),
			)
		});
		let title = self
			.title_content
			.or_else(|| self.title.clone().map(IntoElement::into_any_element));
		let title = title.map(|title| {
			let align = if centered {
				AlignSelf::Center
			} else {
				AlignSelf::Start
			};
			aligned(div().pb(px(ICON_AND_TITLE_SPACE)), align)
				.text_color(scheme.on_surface)
				.type_style(typography.headline_small)
				.child(title)
		});
		let text = self.text.map(|text| {
			aligned(div(), AlignSelf::Start)
				.max_w_full()
				.min_h(px(0.))
				.overflow_hidden()
				.mb(px(TEXT_SPACE))
				.text_color(scheme.on_surface_variant)
				.type_style(typography.body_medium)
				.child(text)
		});
		// The confirm button comes before the dismiss button when they wrap, but after it when
		// they are side by side.
		let buttons = div()
			.flex()
			.flex_row_reverse()
			.flex_wrap()
			.gap_x(px(BUTTONS_SPACE))
			.child(self.confirm_button)
			.children(self.dismiss_button);
		let content = div()
			.flex()
			.flex_col()
			.min_h(px(0.))
			.p(px(PADDING))
			.rounded(theme.shapes.extra_large)
			.bg(scheme.surface_container_high)
			.children(icon)
			.children(title)
			.children(text)
			.child(
				aligned(div(), AlignSelf::End)
					.text_color(scheme.primary)
					.type_style(typography.label_large)
					.child(buttons),
			);
		let pane_title = self
			.pane_title
			.or(self.title)
			.unwrap_or_else(|| window.host_strings().dialog.clone());
		BasicAlertDialog {
			pane_title,
			on_dismiss_request: self.on_dismiss_request,
			children: vec![content.into_any_element()],
			style: self.style,
			interactivity: self.interactivity,
		}
	}
}

/// [Basic alert dialog](https://m3.material.io/components/dialogs/overview).
///
/// Dialogs provide important prompts in a user flow. They can require an action, communicate
/// information, or help users accomplish a task.
///
/// This basic alert dialog expects an arbitrary content that is defined by the caller, as its
/// children. Note that your content will need to define its own styling.
///
/// Its children are laid out in a column that is as wide as the widest of them, between 280 and
/// 560 dp and no wider than the window's safe area or the platform's preferred dialog width,
/// which stretches them across it. The style that the app gives the dialog is the column's.
///
/// It is shown, takes input and focus, and tells accessibility services of itself as an
/// [`AlertDialog`] does, with the pane title that the app gives it.
#[derive(IntoElement)]
#[must_use]
pub struct BasicAlertDialog {
	pane_title: SharedString,
	on_dismiss_request: DismissHandler,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for BasicAlertDialog {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("BasicAlertDialog")
			.field("pane_title", &self.pane_title)
			.finish_non_exhaustive()
	}
}

impl BasicAlertDialog {
	/// A dialog of the children that it is given, which accessibility services are told is a pane
	/// titled `pane_title`, and which calls `on_dismiss_request` when the user tries to dismiss it
	/// by clicking outside or pressing the back button.
	pub fn new(
		pane_title: impl Into<SharedString>,
		on_dismiss_request: impl Fn(&DismissRequest, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			pane_title: pane_title.into(),
			on_dismiss_request: Rc::new(on_dismiss_request),
			children: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl ParentElement for BasicAlertDialog {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for BasicAlertDialog {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for BasicAlertDialog {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for BasicAlertDialog {}

impl RenderOnce for BasicAlertDialog {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let scrim = Hsla::from(Theme::global(cx).colors.scheme(window).scrim).alpha(SCRIM_OPACITY);
		let safe_area = window.safe_area_insets();
		let room = window.viewport_size().width - safe_area.left - safe_area.right;
		let widest = px(MAX_WIDTH).min(window.preferred_dialog_width());
		let pane_title = self.pane_title;
		let enter = Timing::tween(ENTER_DURATION, ENTER_EASING);
		let on_click_outside = Rc::clone(&self.on_dismiss_request);
		let on_back = self.on_dismiss_request;
		let mut dialog = div()
			.flex()
			.flex_col()
			.min_w(px(MIN_WIDTH).min(room).min(widest))
			.max_w(widest)
			.max_h_full()
			.accessibility(|a| a.pane_title(pane_title))
			.transition(Animated::Translate, enter)
			.entrance(|style| style.translate_y(px(ENTER_RISE)))
			.children(self.children);
		dialog.style().refine(&self.style);
		dialog.interactivity().merge(self.interactivity);
		overlay()
			.modal()
			.safe_area_padding()
			.avoid_keyboard()
			.flex()
			.items_center()
			.justify_center()
			.bg(scrim)
			.transition(Animated::Opacity, enter)
			.entrance(|style| style.opacity(0.))
			.exit(|style| style.opacity(0.))
			.on_click_outside(move |_, window, cx| {
				on_click_outside(&DismissRequest::ClickOutside, window, cx);
			})
			.on_back(move |_, window, cx| on_back(&DismissRequest::Back, window, cx))
			.child(dialog)
	}
}

fn aligned(mut element: Div, align: AlignSelf) -> Div {
	element.style().align_self = Some(align);
	element
}
