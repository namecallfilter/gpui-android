// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Chip.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Surface.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ChipsTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ElevationTokens.kt`.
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

//! What chips of every kind have, and how they draw it.

use std::fmt;

use gpui::android::{
	AccessibleElement, Animated, RippleElement, Role, StyledExt, TouchTargetElement,
	TransitionElement, WindowExt,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Div, ElementId, Hsla, Interactivity, Pixels, ReadGlobal, Rgba,
	SharedString, Stateful, StyleRefinement, Window, div, px, transparent_black,
};

use crate::icon_slot::Icon;
use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::{ColorScheme, MotionScheme, Theme, TypeStyle, TypeStyleExt, state};

const CONTAINER_HEIGHT: f32 = 32.;
const ICON_SIZE: f32 = 18.;
const OUTLINE_WIDTH: f32 = 1.;
pub(super) const HORIZONTAL_PADDING: f32 = 8.;
const HORIZONTAL_SPACING: f32 = 8.;
const COMPACT_HORIZONTAL_SPACING: f32 = 4.;
const DISABLED_CONTENT_OPACITY: f32 = 0.38;
const DISABLED_CONTAINER_OPACITY: f32 = 0.12;
const DISABLED_OUTLINE_OPACITY: f32 = 0.12;
const ELEVATED_CONTAINER_ELEVATION: f32 = 1.;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub(super) struct Parts {
	id: ElementId,
	label: SharedString,
	pub(super) leading: Option<Slot>,
	pub(super) trailing: Option<Icon>,
	pub(super) on_click: Option<ClickHandler>,
	pub(super) disabled: bool,
	pub(super) style: StyleRefinement,
	pub(super) interactivity: Interactivity,
}

impl fmt::Debug for Parts {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Parts")
			.field("id", &self.id)
			.field("label", &self.label)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

pub(super) enum Slot {
	Icon(Icon),
	Avatar(AnyElement),
}

pub(super) struct Look {
	pub(super) content: Content,
	pub(super) elevated: bool,
	pub(super) kind: Kind,
	pub(super) spacing: Spacing,
}

pub(super) enum Kind {
	Button,
	Selectable { selected: bool },
}

pub(super) struct Content {
	pub(super) label: Rgba,
	pub(super) leading: Rgba,
	pub(super) trailing: Rgba,
}

pub(super) struct Spacing {
	start: f32,
	before_label: f32,
	after_label: f32,
	end: f32,
}

impl Spacing {
	pub(super) const STANDARD: Self = Self {
		start: HORIZONTAL_PADDING,
		before_label: HORIZONTAL_SPACING,
		after_label: HORIZONTAL_SPACING,
		end: HORIZONTAL_PADDING,
	};
}

impl Parts {
	pub(super) fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self {
			id: id.into(),
			label: label.into(),
			leading: None,
			trailing: None,
			on_click: None,
			disabled: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// The spacing of a filter or input chip that is `start` and `end` from its container, which is
	/// compact beside its content, as Compose's `horizontalArrangement` with the chip's content
	/// has it. Where only trailing content is there, Compose's `ChipArrangement` puts the compact
	/// spacing before the label and the other after it.
	pub(super) fn compact_spacing(&self, start: f32, end: f32) -> Spacing {
		let spacing = |compact: bool| {
			if compact {
				COMPACT_HORIZONTAL_SPACING
			} else {
				HORIZONTAL_SPACING
			}
		};
		let leading = self.leading.is_some();
		let trailing = self.trailing.is_some();
		Spacing {
			start,
			before_label: spacing(leading || trailing),
			after_label: spacing(leading && trailing),
			end,
		}
	}

	pub(super) fn render(
		self, look: &Look, scheme: &ColorScheme, window: &mut Window, cx: &mut App,
	) -> Div {
		let disabled = self.disabled;
		let colors = Colors::of(scheme, look, disabled);
		let spacing = &look.spacing;
		let slot_states = match look.kind {
			Kind::Button => None,
			Kind::Selectable { .. } => Some(track_slots(
				&self.id,
				ChipSlots {
					leading_kept: self.leading.is_some(),
					trailing_kept: self.trailing.is_some(),
				},
				window,
				cx,
			)),
		};
		let theme = Theme::global(cx);
		let (leading_mode, trailing_mode) = slot_modes(slot_states, &theme.motion);
		let container = div()
			.id(self.id)
			.flex()
			.flex_grow_1()
			.min_w(px(0.))
			.items_center()
			.min_h(px(CONTAINER_HEIGHT))
			.pl(px(spacing.start))
			.pr(px(spacing.end))
			.when_some(colors.outline, |container, outline| {
				container
					.border(px(OUTLINE_WIDTH))
					.border_overlay()
					.border_color(outline)
			})
			.bg(colors.container)
			.elevation(px(colors.elevation))
			.text_color(colors.label)
			.type_style(theme.typography.label_large)
			.touch_target(px(MINIMUM_INTERACTIVE_SIZE))
			.map(|container| match look.kind {
				Kind::Button => container
					.rounded(theme.shapes.small)
					.accessibility(|a| a.role(Role::Button).disabled(disabled)),
				Kind::Selectable { selected } => container
					.rounded(if selected {
						full_corner(theme.typography.label_large, window.font_scale())
					} else {
						theme.shapes.medium
					})
					.transition(Animated::CornerRadii, theme.motion.fast_spatial)
					.accessibility(|a| a.role(Role::Checkbox).selected(selected).disabled(disabled))
					.when(!disabled, |container| {
						container.active(|style| style.rounded(theme.shapes.small))
					}),
			})
			.when(!disabled, |container| {
				container
					.ripple(state::ripple(colors.label))
					.when_some(self.on_click, StatefulInteractiveElement::on_click)
			})
			.merged(self.interactivity)
			.children(slot("leading", self.leading, colors.leading, leading_mode))
			.child(
				div()
					.flex_grow_1()
					.min_w(px(0.))
					.ml(px(spacing.before_label))
					.mr(px(spacing.after_label))
					.child(self.label),
			)
			.children(
				slot(
					"trailing",
					self.trailing.map(Slot::Icon),
					colors.trailing,
					trailing_mode,
				)
				.map(Styled::justify_end),
			);
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window).child(container)
	}
}

#[derive(Clone, Copy)]
struct ChipSlots {
	leading_kept: bool,
	trailing_kept: bool,
}

#[derive(Clone, Copy)]
struct SlotPresence {
	mounted: bool,
	start_closed: bool,
}

fn track_slots(
	id: &ElementId, shown: ChipSlots, window: &mut Window, cx: &mut App,
) -> (SlotPresence, SlotPresence) {
	let state = window.with_id(id.clone(), |window| {
		window.use_keyed_state("slots", cx, |_, _| shown)
	});
	let prev = *state.read(cx);
	let leading_enter = shown.leading_kept && !prev.leading_kept;
	let trailing_enter = shown.trailing_kept && !prev.trailing_kept;
	if leading_enter || trailing_enter {
		state.update(cx, |slots, _| {
			slots.leading_kept |= shown.leading_kept;
			slots.trailing_kept |= shown.trailing_kept;
		});
		window.request_animation_frame();
	}
	(
		SlotPresence {
			mounted: shown.leading_kept || prev.leading_kept,
			start_closed: leading_enter,
		},
		SlotPresence {
			mounted: shown.trailing_kept || prev.trailing_kept,
			start_closed: trailing_enter,
		},
	)
}

fn slot_modes(
	presence: Option<(SlotPresence, SlotPresence)>, motion: &MotionScheme,
) -> (SlotMode<'_>, SlotMode<'_>) {
	let Some((leading, trailing)) = presence else {
		return (SlotMode::Static, SlotMode::Static);
	};
	let mode = |slot: SlotPresence| {
		if slot.mounted {
			SlotMode::Opening {
				motion,
				start_closed: slot.start_closed,
			}
		} else {
			SlotMode::Omitted
		}
	};
	(mode(leading), mode(trailing))
}

#[derive(Clone, Copy)]
enum SlotMode<'a> {
	Static,
	Omitted,
	Opening {
		motion: &'a MotionScheme,
		start_closed: bool,
	},
}

/// The slot of `content`, if it is shown, with an icon in `color`.
///
/// With the `opening` motion of a filter or input chip, a slot is omitted until content first
/// appears in it; on first dynamic appearance it mounts closed for one frame so the next frame
/// opens it with the chip's transitions, and stays mounted thereafter so it closes as content
/// fades out of it, as Compose's `AnimatingChipContent` has it. Its content is cut where the slot
/// ends.
fn slot(
	id: &'static str, content: Option<Slot>, color: Hsla, mode: SlotMode<'_>,
) -> Option<Stateful<Div>> {
	let opening = match mode {
		SlotMode::Omitted => return None,
		SlotMode::Static => None,
		SlotMode::Opening {
			motion,
			start_closed,
		} => Some((motion, start_closed)),
	};
	let shown = content.is_some();
	let open = shown && !matches!(opening, Some((_, true)));
	let width = if open {
		match content {
			Some(Slot::Icon(_)) => Some(ICON_SIZE),
			Some(Slot::Avatar(_)) => None,
			None => Some(0.),
		}
	} else {
		Some(0.)
	};
	let slot = div()
		.id(id)
		.flex()
		.flex_none()
		.items_center()
		.children(content.map(|content| {
			match content {
				Slot::Icon(icon) => icon
					.flex_none()
					.size(px(ICON_SIZE))
					.text_color(color)
					.when_some(opening, |icon, (motion, _)| {
						icon.transition(Animated::Opacity, motion.default_effects)
							.exit(|style| style.opacity(0.))
					})
					.into_any_element(),
				Slot::Avatar(avatar) => avatar,
			}
		}));
	match opening {
		None => shown.then_some(slot),
		Some((motion, _)) => Some(
			slot.overflow_hidden()
				.when_some(width, |slot, width| slot.w(px(width)))
				.opacity(if open { 1. } else { 0. })
				.transition(Animated::Size, motion.fast_spatial)
				.transition(Animated::Opacity, motion.default_effects),
		),
	}
}

/// The radius of the full corners of a container whose label is one line of `label`: half the
/// container's height, which is more than [`CONTAINER_HEIGHT`] where the font scale makes the line
/// taller.
fn full_corner(label: TypeStyle, font_scale: f32) -> Pixels {
	let line = f32::from(label.line_height) * font_scale;
	px(line.max(CONTAINER_HEIGHT) / 2.)
}

struct Colors {
	container: Hsla,
	outline: Option<Hsla>,
	label: Hsla,
	leading: Hsla,
	trailing: Hsla,
	elevation: f32,
}

impl Colors {
	fn of(scheme: &ColorScheme, look: &Look, disabled: bool) -> Self {
		let selected = matches!(look.kind, Kind::Selectable { selected: true });
		let filled = look.elevated || selected;
		let on_surface = |opacity: f32| Hsla::from(scheme.on_surface).alpha(opacity);
		let container = if disabled {
			if filled {
				on_surface(DISABLED_CONTAINER_OPACITY)
			} else {
				transparent_black()
			}
		} else if selected {
			scheme.secondary_container.into()
		} else if look.elevated {
			scheme.surface_container_low.into()
		} else {
			transparent_black()
		};
		let outline = if filled {
			None
		} else if disabled {
			Some(on_surface(DISABLED_OUTLINE_OPACITY))
		} else {
			Some(scheme.outline_variant.into())
		};
		let content = |color: Rgba| {
			if disabled {
				on_surface(DISABLED_CONTENT_OPACITY)
			} else {
				color.into()
			}
		};
		Self {
			container,
			outline,
			label: content(look.content.label),
			leading: content(look.content.leading),
			trailing: content(look.content.trailing),
			elevation: if look.elevated && !disabled {
				ELEVATED_CONTAINER_ELEVATION
			} else {
				0.
			},
		}
	}
}
