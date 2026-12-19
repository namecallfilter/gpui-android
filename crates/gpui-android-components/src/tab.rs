// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Tab.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/PrimaryNavigationTabTokens.kt`.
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

//! Material's tabs.

use std::fmt;

use gpui::android::{AccessibleElement, FrameElement, FrameHandle, RippleElement, Role, WindowExt};
use gpui::prelude::*;
use gpui::{
	App, ClickEvent, Div, ElementId, Hsla, ReadGlobal, SharedString, Stateful, Window, div, px,
};

use crate::icon_slot::Icon;
use crate::{IconSlot, Theme, TypeStyleExt, state};

const SMALL_TAB_HEIGHT: f32 = 48.;
const LARGE_TAB_HEIGHT: f32 = 72.;
pub(crate) const HORIZONTAL_TEXT_PADDING: f32 = 16.;
const SINGLE_LINE_TEXT_BASELINE_WITH_ICON: f32 = 14.;
const ICON_DISTANCE_FROM_BASELINE: f32 = 20.;
const TEXT_DISTANCE_FROM_LEADING_ICON: f32 = 8.;
const ICON_SIZE: f32 = 24.;
pub(crate) const INDICATOR_HEIGHT: f32 = 3.;

/// Baseline offset above line bottom for `TitleSmall` (14 sp / 20 sp line height in Roboto),
/// which the host does not report: half the 3.6 sp leading plus the 3.4 sp descent.
const BASELINE_ABOVE_LINE_BOTTOM: f32 = 5.2;

/// [Material Design tab](https://m3.material.io/components/tabs/overview).
///
/// Tabs organize content across different screens, data sets, and other interactions.
///
/// A tab represents a single page of content using a text label and/or icon. It represents its
/// selected state by tinting the text label and/or image with its selected content color.
///
/// A tab is shown in a [`TabRow`](crate::TabRow), which takes it with
/// [`TabRow::tab`](crate::TabRow::tab) or [`TabRow::tabs`](crate::TabRow::tabs), gives it its width
/// and height, and selects it when its place is the row's selected one. Its content is centered in
/// it, with 16 dp at each side.
///
/// An accessibility service is told a tab is a tab, whether it is selected and whether it is
/// disabled, and reads it with its text.
#[must_use]
pub struct Tab {
	id: ElementId,
	text: SharedString,
	icon: Option<Icon>,
	layout: Layout,
	on_click: Option<ClickHandler>,
	disabled: bool,
	selected_content_color: Option<Hsla>,
	unselected_content_color: Option<Hsla>,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
	Above,
	Leading,
}

impl fmt::Debug for Tab {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Tab")
			.field("id", &self.id)
			.field("text", &self.text)
			.field("layout", &self.layout)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

impl Tab {
	/// A tab that shows `text`, 48 dp tall, or 72 dp with an [`icon`](Self::icon).
	pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
		Self::with_layout(id, text, None, Layout::Above)
	}

	/// A tab that shows `icon` and then `text` in a row, 48 dp tall.
	pub fn leading_icon(
		id: impl Into<ElementId>, text: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::with_layout(id, text, Some(Icon::new(icon)), Layout::Leading)
	}

	fn with_layout(
		id: impl Into<ElementId>, text: impl Into<SharedString>, icon: Option<Icon>, layout: Layout,
	) -> Self {
		Self {
			id: id.into(),
			text: text.into(),
			icon,
			layout,
			on_click: None,
			disabled: false,
			selected_content_color: None,
			unselected_content_color: None,
		}
	}

	/// Shows `icon`, 24 dp square and in the color of the tab's content: above the text of a tab
	/// made with [`Tab::new`], which makes it 72 dp tall, and in place of the icon of one made with
	/// [`Tab::leading_icon`].
	pub fn icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.icon = Some(Icon::new(icon));
		self
	}

	/// Called when this tab is clicked, whether or not it is selected.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Whether this tab does nothing for now. A disabled tab does not respond to user input, and
	/// it is disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// The color for the content of this tab when selected, and the color of the ripple. Without
	/// it, it is the content color of the row that the tab is in.
	pub fn selected_content_color(mut self, color: impl Into<Hsla>) -> Self {
		self.selected_content_color = Some(color.into());
		self
	}

	/// The color for the content of this tab when not selected. Without it, it is the selected
	/// content color.
	pub fn unselected_content_color(mut self, color: impl Into<Hsla>) -> Self {
		self.unselected_content_color = Some(color.into());
		self
	}

	/// Has a click on this tab call `handler` after the tab's own `on_click`.
	pub(crate) fn then_on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let first = self.on_click.take();
		self.on_click = Some(Box::new(move |event, window, cx| {
			if let Some(first) = &first {
				first(event, window, cx);
			}
			handler(event, window, cx);
		}));
		self
	}

	/// The tab's id, which its row keeps its state by.
	pub(crate) fn id(&self) -> &ElementId {
		&self.id
	}

	/// What the tab draws in a row whose content color is `row_content`, selected or not, as tall as
	/// the row, for the row to size along it. The frame of its content, without the space at its
	/// sides, is the one `content_frame` names, if it is given.
	pub(crate) fn drawn(
		self, selected: bool, row_content: Hsla, content_frame: Option<&FrameHandle>,
		window: &mut Window, cx: &mut App,
	) -> Stateful<Div> {
		let theme = Theme::global(cx);
		let selected_color = self.selected_content_color.unwrap_or(row_content);
		let color = if selected {
			selected_color
		} else {
			self.unselected_content_color.unwrap_or(selected_color)
		};
		let icon = self
			.icon
			.map(|icon| icon.flex_none().size(px(ICON_SIZE)).text_color(color));
		let scale = window.font_scale();
		let content = match (self.layout, icon) {
			(Layout::Leading, icon) => div()
				.flex()
				.items_center()
				.gap_x(px(TEXT_DISTANCE_FROM_LEADING_ICON))
				.children(icon)
				.child(self.text),
			(Layout::Above, None) => div()
				.flex()
				.flex_col()
				.justify_center()
				.min_h(px(SMALL_TAB_HEIGHT))
				.py(px(ICON_DISTANCE_FROM_BASELINE * scale / 2.))
				.child(self.text),
			(Layout::Above, Some(icon)) => {
				let line_height = f32::from(theme.typography.title_small.line_height) * scale;
				let below = BASELINE_ABOVE_LINE_BOTTOM * scale;
				let bottom = SINGLE_LINE_TEXT_BASELINE_WITH_ICON + INDICATOR_HEIGHT - below;
				let between = ICON_DISTANCE_FROM_BASELINE * scale - (line_height - below);
				// Upstream's tab is as tall as its icon, its text and the icon's distance from the
				// baseline, where that is more than 72 dp.
				let top = ICON_DISTANCE_FROM_BASELINE * scale - between - bottom;
				div()
					.flex()
					.flex_col()
					.items_center()
					.justify_end()
					.min_h(px(LARGE_TAB_HEIGHT))
					.pt(px(top.max(0.)))
					.pb(px(bottom))
					.gap_y(px(between))
					.child(icon)
					.child(self.text)
			}
		}
		.id("content")
		.when_some(content_frame, FrameElement::track_frame);
		let disabled = self.disabled;
		div()
			.id(self.id)
			.flex()
			.flex_col()
			.items_center()
			.justify_center()
			.min_h(px(SMALL_TAB_HEIGHT))
			.px(px(HORIZONTAL_TEXT_PADDING))
			.text_color(color)
			.type_style(theme.typography.title_small)
			.text_center()
			.accessibility(|a| a.role(Role::Tab).selected(selected).disabled(disabled))
			.when(!disabled, |tab| {
				tab.ripple(state::ripple(selected_color))
					.when_some(self.on_click, |tab, on_click| tab.on_click(on_click))
			})
			.child(content)
	}
}
