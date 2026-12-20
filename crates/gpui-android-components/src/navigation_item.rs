// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationItem.kt`.
//
// Copyright 2024 The Android Open Source Project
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

//! What the items of a short navigation bar and of a wide navigation rail share: their colors,
//! the indicator that shows which is selected, the ripple of a press, and what they tell
//! accessibility services. Each component lays its items out itself.

use std::fmt;

use gpui::android::{AccessibleElement, Animated, RippleElement, Role, Timing, TransitionElement};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Div, ElementId, Hsla, SharedString, Stateful, Window, div, px,
	relative,
};

use crate::icon_slot::Icon;
use crate::{Badge, BadgedBox, ColorScheme};

pub(crate) const ICON_SIZE: f32 = 24.;
const DISABLED_OPACITY: f32 = 0.38;
/// Shared press-group name so the indicator shows ripples from presses on the item.
const ITEM: &str = "navigation item";

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// An item of a navigation bar or rail: a tab with an icon and a label, selected or not.
pub(crate) struct NavigationItem {
	pub(crate) id: ElementId,
	pub(crate) label: SharedString,
	icon: Icon,
	badge: Option<Badge>,
	pub(crate) selected: bool,
	on_click: Option<ClickHandler>,
	disabled: bool,
}

impl fmt::Debug for NavigationItem {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("NavigationItem")
			.field("id", &self.id)
			.field("label", &self.label)
			.field("selected", &self.selected)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

/// Where an item's indicator grows from as the item is selected, and shrinks to as it is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grows {
	/// From the middle of its place.
	Middle,
	/// From the start of its place.
	Start,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ItemColors {
	pub(crate) icon: Hsla,
	pub(crate) label: Hsla,
}

impl NavigationItem {
	pub(crate) fn new(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: Icon, selected: bool,
	) -> Self {
		Self {
			id: id.into(),
			label: label.into(),
			icon,
			badge: None,
			selected,
			on_click: None,
			disabled: false,
		}
	}

	pub(crate) fn on_click(
		&mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) {
		self.on_click = Some(Box::new(handler));
	}

	pub(crate) fn disabled(&mut self, disabled: bool) {
		self.disabled = disabled;
	}

	pub(crate) fn badge(&mut self, badge: Badge) {
		self.badge = Some(badge);
	}

	/// The colors of the item's icon and of its label, which is beside the icon where
	/// `label_beside` and under it otherwise.
	pub(crate) fn colors(&self, scheme: &ColorScheme, label_beside: bool) -> ItemColors {
		let unselected = Hsla::from(scheme.on_surface_variant);
		match (self.disabled, self.selected) {
			(true, _) => {
				let dimmed = unselected.alpha(DISABLED_OPACITY);
				ItemColors {
					icon: dimmed,
					label: dimmed,
				}
			}
			(false, true) => {
				let icon = Hsla::from(scheme.on_secondary_container);
				ItemColors {
					icon,
					label: if label_beside {
						icon
					} else {
						scheme.secondary.into()
					},
				}
			}
			(false, false) => ItemColors {
				icon: unselected,
				label: unselected,
			},
		}
	}

	/// The item's indicator, which fills the element it is in while the item is selected and is 0
	/// wide while it is not, and grows and fades in, or shrinks and fades out, with `motion` from
	/// where `grows` says.
	pub(crate) fn indicator(&self, scheme: &ColorScheme, motion: Timing, grows: Grows) -> Div {
		let indicator = div()
			.h_full()
			.w(if self.selected {
				relative(1.)
			} else {
				px(0.).into()
			})
			.opacity(if self.selected { 1. } else { 0. })
			.rounded_full()
			.bg(scheme.secondary_container)
			.transition(Animated::Size, motion)
			.transition(Animated::Opacity, motion);
		div()
			.absolute()
			.inset_0()
			.flex()
			.map(|place| match grows {
				Grows::Middle => place.justify_center(),
				Grows::Start => place.justify_start(),
			})
			.child(indicator)
	}

	/// The item's box, a tab that tells accessibility services whether it is selected and whether
	/// it is disabled and that clicks unless it is disabled, whose press shows in its
	/// [`ripple`], with the label and the icon, 24 dp square in `icon_color` and under its badge,
	/// for the component to lay out in it.
	pub(crate) fn into_parts(self, icon_color: Hsla) -> Parts {
		let Self {
			id,
			label,
			icon,
			badge,
			selected,
			on_click,
			disabled,
		} = self;
		let interactive = !disabled && on_click.is_some();
		let root = div()
			.id(id)
			.group(ITEM)
			.accessibility(|a| a.role(Role::Tab).selected(selected).disabled(disabled))
			.when(!disabled, |item| {
				item.when_some(on_click, |item, on_click| item.on_click(on_click))
			});
		let icon = icon.flex_none().size(px(ICON_SIZE)).text_color(icon_color);
		let icon = match badge {
			Some(badge) => BadgedBox::new(badge, icon).flex_none().into_any_element(),
			None => icon.into_any_element(),
		};
		Parts {
			root,
			label,
			icon,
			interactive,
		}
	}
}

pub(crate) struct Parts {
	pub(crate) root: Stateful<Div>,
	pub(crate) label: SharedString,
	pub(crate) icon: AnyElement,
	pub(crate) interactive: bool,
}

/// What fills the element it is in, as round as it can be, with the ripple of a press on the item
/// it is in, in `color`.
pub(crate) fn ripple(color: Hsla) -> Div {
	div()
		.absolute()
		.inset_0()
		.rounded_full()
		.group_ripple(ITEM, color)
}
