// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ListItem.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ListItemDefaults.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ListTokens.kt`.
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

//! Material's list items.

use std::fmt;

use gpui::android::{AccessibleElement, Animated, RippleElement, Role, TransitionElement};
use gpui::prelude::*;
use gpui::{
	AlignSelf, AnyElement, App, ClickEvent, ElementId, Hsla, Interactivity, ReadGlobal,
	StyleRefinement, Window, div, px,
};

use crate::interactive::{ChangeHandler, MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::{ColorScheme, Theme, TypeStyle, TypeStyleExt, state};

const LINE_HEIGHTS: [f32; 3] = [56., 72., 88.];
const LEADING_SPACE: f32 = 16.;
const TRAILING_SPACE: f32 = 16.;
const TOP_SPACE: f32 = 10.;
const BOTTOM_SPACE: f32 = 10.;
const BETWEEN_SPACE: f32 = 12.;
const DISABLED_CONTENT_OPACITY: f32 = 0.38;

/// [Material Design standard list item](https://m3.material.io/components/lists/overview).
///
/// Lists are continuous, vertical indexes of text or images.
///
/// A list item shows its main content, also known as the headline or label, with optional
/// leading content, such as an icon or avatar, trailing content, such as a checkbox, switch, or
/// icon, and content above and below the main content. One-line list items have a singular line
/// of headline content. Two-line list items additionally have either supporting or overline
/// content. Three-line list items have both.
/// - See [`ListItem::new`] for a list item that does not handle any interaction events, or that
///   is clicked.
/// - See [`ListItem::selectable`] for a single-selection item, analogous to a radio button.
/// - See [`ListItem::toggleable`] for a multi-selection item, analogous to a checkbox.
///
/// Each slot takes any element. Text in a slot is in the slot's color and type style, as
/// Material has it, and an `svg` is in its own text color, as GPUI's are. A click on an element
/// in a slot that is itself clicked, such as a checkbox, also clicks the list item, as a click on
/// a GPUI element does its parents, unless the element's listener calls
/// [`App::stop_propagation`].
///
/// A list item takes up a box at least 48 dp wide and tall, which stretches across a flex column
/// or a block that it is in unless the app's style sets its width. Its container fills the box's
/// width and is at least 56, 72 or 88 dp tall for one, two or three lines, and grows with its
/// content. The leading and trailing content keep their width, and the rest is the main
/// content's, in which its text wraps. The container's corners round more while it is pressed or
/// selected. The style the app gives the list item is the box's, as [the crate's docs](crate)
/// say.
///
/// An accessibility service is told a selectable list item is a radio button, checked when it
/// is selected, and a toggleable one a checkbox, checked or not, and reads the text in it.
#[derive(IntoElement)]
#[must_use]
pub struct ListItem {
	id: ElementId,
	kind: Kind,
	content: AnyElement,
	leading: Option<AnyElement>,
	trailing: Option<AnyElement>,
	overline: Option<AnyElement>,
	supporting: Option<AnyElement>,
	on_click: Option<ClickHandler>,
	on_change: Option<ChangeHandler>,
	disabled: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl fmt::Debug for ListItem {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ListItem")
			.field("id", &self.id)
			.field("kind", &self.kind)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
	Standard,
	Selectable { selected: bool },
	Toggleable { checked: bool },
}

impl ListItem {
	/// A list item, which shows `content` as its main content.
	///
	/// It is clicked if it is given a listener with [`ListItem::on_click`], and otherwise does
	/// not handle any interaction events.
	pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
		Self::of(id, Kind::Standard, content)
	}

	/// A list item that represents a single-selection item, analogous to a radio button, which
	/// shows `content` as its main content, and whether it is `selected`.
	pub fn selectable(id: impl Into<ElementId>, content: impl IntoElement, selected: bool) -> Self {
		Self::of(id, Kind::Selectable { selected }, content)
	}

	/// A list item that represents a multi-selection (toggleable) item, analogous to a checkbox,
	/// which shows `content` as its main content, and whether it is `checked`.
	pub fn toggleable(id: impl Into<ElementId>, content: impl IntoElement, checked: bool) -> Self {
		Self::of(id, Kind::Toggleable { checked }, content)
	}

	fn of(id: impl Into<ElementId>, kind: Kind, content: impl IntoElement) -> Self {
		Self {
			id: id.into(),
			kind,
			content: content.into_any_element(),
			leading: None,
			trailing: None,
			overline: None,
			supporting: None,
			on_click: None,
			on_change: None,
			disabled: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Shows `leading` before the main content, such as an icon or avatar.
	pub fn leading(mut self, leading: impl IntoElement) -> Self {
		self.leading = Some(leading.into_any_element());
		self
	}

	/// Shows `trailing` after the main content, such as a checkbox, switch, or icon.
	pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
		self.trailing = Some(trailing.into_any_element());
		self
	}

	/// Shows `overline` above the main content.
	pub fn overline(mut self, overline: impl IntoElement) -> Self {
		self.overline = Some(overline.into_any_element());
		self
	}

	/// Shows `supporting` below the main content.
	pub fn supporting(mut self, supporting: impl IntoElement) -> Self {
		self.supporting = Some(supporting.into_any_element());
		self
	}

	/// Called when this list item is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Called with the state that a toggleable list item is to have when it is clicked: checked
	/// if it is not, and not if it is. A list item of another kind has no state to change, and
	/// never calls it.
	pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
		self.on_change = Some(Box::new(handler));
		self
	}

	/// Whether this list item does nothing for now. A disabled list item does not respond to
	/// user input, and it appears visually disabled and disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}
}

impl Styled for ListItem {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ListItem {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ListItem {}

impl RenderOnce for ListItem {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let typography = &theme.typography;
		let colors = Colors::of(&theme.colors.scheme(window), self.kind, self.disabled);
		let lines = usize::from(self.overline.is_some()) + usize::from(self.supporting.is_some());
		let three_lines = lines == 2;
		let clickable = self.kind != Kind::Standard || self.on_click.is_some();
		let listener = listener(self.kind, self.on_click, self.on_change);
		let slot = |color: Hsla, style: TypeStyle| div().text_color(color).type_style(style);
		let main = div()
			.flex()
			.flex_col()
			.flex_1()
			.min_w(px(0.))
			.when_some(self.overline, |main, overline| {
				main.child(slot(colors.supporting, typography.label_small).child(overline))
			})
			.child(self.content)
			.when_some(self.supporting, |main, supporting| {
				main.child(slot(colors.supporting, typography.body_medium).child(supporting))
			});
		let container = div()
			.id(self.id)
			.flex()
			.flex_grow_1()
			.min_w(px(0.))
			.map(|container| {
				if three_lines {
					container.items_start()
				} else {
					container.items_center()
				}
			})
			.min_h(px(LINE_HEIGHTS[lines]))
			.pl(px(LEADING_SPACE))
			.pr(px(TRAILING_SPACE))
			.pt(px(TOP_SPACE))
			.pb(px(BOTTOM_SPACE))
			.rounded(if self.kind.selected() {
				theme.shapes.large
			} else {
				theme.shapes.extra_small
			})
			.bg(colors.container)
			.text_color(colors.headline)
			.type_style(typography.body_large)
			.transition(Animated::Background, theme.motion.default_effects)
			.transition(Animated::CornerRadii, theme.motion.fast_spatial)
			.accessibility(|a| {
				let a = a.disabled(self.disabled);
				match self.kind {
					Kind::Standard => a,
					Kind::Selectable { selected } => a.role(Role::RadioButton).selected(selected),
					Kind::Toggleable { checked } => a.role(Role::Checkbox).checked(checked),
				}
			})
			.when(clickable && !self.disabled, |container| {
				container
					.ripple(state::ripple(colors.headline))
					.active(|style| style.rounded(theme.shapes.large))
					.when_some(listener, StatefulInteractiveElement::on_click)
			})
			.merged(self.interactivity)
			.when_some(self.leading, |container, leading| {
				container.child(
					slot(colors.supporting, typography.title_medium)
						.flex_none()
						.pr(px(BETWEEN_SPACE))
						.child(leading),
				)
			})
			.child(main)
			.when_some(self.trailing, |container, trailing| {
				container.child(
					slot(colors.supporting, typography.label_small)
						.flex_none()
						.pl(px(BETWEEN_SPACE))
						.child(trailing),
				)
			});
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window)
			// Stretched, where a width of 100% would be the parent's width beside the item's margins.
			.when(self.style.size.width.is_none(), |mut item| {
				item.style().align_self = Some(AlignSelf::Stretch);
				item
			})
			.child(container)
	}
}

impl Kind {
	fn selected(self) -> bool {
		match self {
			Self::Standard => false,
			Self::Selectable { selected } => selected,
			Self::Toggleable { checked } => checked,
		}
	}
}

/// What a click on a list item of `kind` calls, if it calls anything: `on_click`, and then
/// `on_change` with the state that the list item is to have if it is toggleable.
fn listener(
	kind: Kind, on_click: Option<ClickHandler>, on_change: Option<ChangeHandler>,
) -> Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static> {
	let toggled = match kind {
		Kind::Toggleable { checked } => Some(!checked),
		Kind::Standard | Kind::Selectable { .. } => None,
	};
	let on_change = on_change.zip(toggled);
	(on_click.is_some() || on_change.is_some()).then_some(
		move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
			if let Some(on_click) = &on_click {
				on_click(event, window, cx);
			}
			if let Some((on_change, checked)) = &on_change {
				on_change(checked, window, cx);
			}
		},
	)
}

struct Colors {
	container: Hsla,
	headline: Hsla,
	supporting: Hsla,
}

impl Colors {
	fn of(scheme: &ColorScheme, kind: Kind, disabled: bool) -> Self {
		match (kind.selected(), disabled) {
			(_, true) => {
				let content = Hsla::from(scheme.on_surface).alpha(DISABLED_CONTENT_OPACITY);
				Self {
					container: scheme.surface.into(),
					headline: content,
					supporting: content,
				}
			}
			(true, false) => Self {
				container: scheme.secondary_container.into(),
				headline: scheme.on_secondary_container.into(),
				supporting: scheme.on_secondary_container.into(),
			},
			(false, false) => Self {
				container: scheme.surface.into(),
				headline: scheme.on_surface.into(),
				supporting: scheme.on_surface_variant.into(),
			},
		}
	}
}
