// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/IconButton.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/IconButtonDefaults.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Surface.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FilledIconButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FilledTonalIconButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/IconButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/OutlinedIconButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/XSmallIconButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SmallIconButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/MediumIconButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/LargeIconButtonTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/XLargeIconButtonTokens.kt`.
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

//! Material's icon buttons.

use std::fmt;

use gpui::android::{
	AccessibleElement, Animated, RippleElement, Role, TouchTargetElement, TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	App, ClickEvent, ElementId, Hsla, Interactivity, Pixels, ReadGlobal, SharedString,
	StyleRefinement, Window, div, px, transparent_black,
};

use crate::icon_slot::Icon;
use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::{ButtonSize, ColorScheme, IconSlot, Theme, state};

/// Upstream's `outlinedIconButtonVibrantBorder` uses 1 dp at every size, even though the large and
/// extra-large tokens specify 2 dp and 3 dp.
const OUTLINED_OUTLINE_WIDTH: f32 = 1.;

const DISABLED_OPACITY: f32 = 0.38;
const DISABLED_CONTAINER_OPACITY: f32 = 0.1;

/// [Material Design icon button](https://m3.material.io/components/icon-button/overview).
///
/// Icon buttons help people take supplementary actions with a single tap. They’re used when a
/// compact button is required, such as in a toolbar or image list. An icon button's corners
/// square while it is pressed.
///
/// - See [`IconButton::standard`] for an icon button with no container.
/// - See [`IconButton::filled`], [`IconButton::tonal`] and [`IconButton::outlined`] for one in a
///   container.
///
/// An icon button is one of the five [`ButtonSize`]s, small unless the app gives it another with
/// [`IconButton::button_size`], and is as wide as it is tall unless the app gives it another
/// [`IconButtonWidthOption`] with [`IconButton::width_option`].
///
/// An icon button takes up a box at least 48 dp wide and tall. Its container, 40 dp square at the
/// small size, is centered in the box, and takes touches in the 48 dp around it, or in all of it
/// where it is larger. The style the app gives the icon button is the box's, as [the crate's
/// docs](crate) say.
///
/// An accessibility service is told the icon button is a button, and reads its label.
#[derive(IntoElement)]
#[must_use]
pub struct IconButton {
	id: ElementId,
	variant: Variant,
	size: ButtonSize,
	width: IconButtonWidthOption,
	label: SharedString,
	icon: Icon,
	on_click: Option<ClickHandler>,
	checked: Option<bool>,
	disabled: bool,
	colors: Option<IconButtonColors>,
	shape: Option<Pixels>,
	content_color: Option<Hsla>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl fmt::Debug for IconButton {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("IconButton")
			.field("id", &self.id)
			.field("variant", &self.variant)
			.field("size", &self.size)
			.field("width", &self.width)
			.field("label", &self.label)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

/// How wide an [`IconButton`]'s container is: the space at each side of its icon, which is more
/// the wider the option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconButtonWidthOption {
	/// Narrower than the icon button is tall. Upstream recommends it for small screens.
	Narrow,
	/// As wide as the icon button is tall. Upstream recommends it for medium width screens.
	#[default]
	Uniform,
	/// Wider than the icon button is tall. Upstream recommends it for wide screens.
	Wide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Variant {
	Standard,
	Filled,
	Tonal,
	Outlined,
}

impl IconButton {
	/// A standard icon button, which shows `icon` and whose `label` accessibility services read.
	pub fn standard(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::new(id, Variant::Standard, label, icon)
	}

	/// A filled icon button, which shows `icon` and whose `label` accessibility services read.
	pub fn filled(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::new(id, Variant::Filled, label, icon)
	}

	/// A filled tonal icon button, which shows `icon` and whose `label` accessibility services
	/// read.
	///
	/// A filled tonal icon button is a medium-emphasis icon button that is an alternative middle
	/// ground between the default [`IconButton::filled`] and [`IconButton::outlined`]. They can be
	/// used in contexts where the lower-priority icon button requires slightly more emphasis than an
	/// outline would give.
	pub fn tonal(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::new(id, Variant::Tonal, label, icon)
	}

	/// An outlined icon button, which shows `icon` and whose `label` accessibility services read.
	///
	/// Use this "contained" icon button when the component requires more visual separation from
	/// the background.
	pub fn outlined(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::new(id, Variant::Outlined, label, icon)
	}

	fn new(
		id: impl Into<ElementId>, variant: Variant, label: impl Into<SharedString>,
		icon: impl Into<IconSlot>,
	) -> Self {
		Self {
			id: id.into(),
			variant,
			size: ButtonSize::default(),
			width: IconButtonWidthOption::default(),
			label: label.into(),
			icon: Icon::new(icon),
			on_click: None,
			checked: None,
			disabled: false,
			colors: None,
			shape: None,
			content_color: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Makes this icon button `size`, which sets its height, its icon's size, the space at the
	/// sides of its icon and its corners while it is pressed.
	pub fn button_size(mut self, size: ButtonSize) -> Self {
		self.size = size;
		self
	}

	/// Makes this icon button's container `width` wide for its size.
	pub fn width_option(mut self, width: IconButtonWidthOption) -> Self {
		self.width = width;
		self
	}

	/// Called when this icon button is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Whether this icon button does nothing for now. A disabled icon button does not respond to
	/// user input, and it appears visually disabled and disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// Draws this icon button in `colors` in place of its kind's, which keeps its kind's outline. A
	/// bar does not give its content color to an icon button with colors of its own.
	pub fn colors(mut self, colors: IconButtonColors) -> Self {
		self.colors = Some(colors);
		self
	}

	/// Rounds this icon button's corners by `radius`, whether it is pressed or not, in place of its
	/// full corners that square while it is pressed.
	pub fn shape(mut self, radius: Pixels) -> Self {
		self.shape = Some(radius);
		self
	}

	/// Draws this icon button's icon, and its ripple, in `color` if it is a standard or an outlined
	/// one, as upstream's take the content color of what they are in, and in `color` dimmed while it
	/// is disabled. A filled or a tonal one keeps its kind's colors.
	pub(crate) fn content_color(mut self, color: Hsla) -> Self {
		self.content_color = Some(color);
		self
	}
}

impl Styled for IconButton {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for IconButton {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for IconButton {}

impl RenderOnce for IconButton {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let mut colors = self.variant.colors(&scheme, self.disabled);
		if let Some(checked) = self.checked {
			// A checked toggle has no outline, and a disabled one its kind's disabled colors.
			colors.outline = colors.outline.filter(|_| !checked);
			if let Some(toggled) = self
				.variant
				.toggled(&scheme, checked)
				.filter(|_| !self.disabled)
			{
				(colors.container, colors.content) = toggled;
			}
		}
		if let Some(custom) = self.colors {
			(colors.container, colors.content) = custom.picked(self.disabled);
		} else if let Some(color) = self.content_color
			&& matches!(self.variant, Variant::Standard | Variant::Outlined)
		{
			colors.content = if self.disabled {
				color.alpha(DISABLED_OPACITY)
			} else {
				color
			};
		}
		let metrics = Metrics::new(self.size, theme);
		let height = self.size.container_height();
		let corner = if self.checked == Some(true) {
			metrics.checked_corner
		} else {
			px(height / 2.)
		};
		let container = div()
			.id(self.id)
			.flex()
			.flex_none()
			.items_center()
			.justify_center()
			.w(px(metrics.width(self.width)))
			.h(px(height))
			.rounded(self.shape.unwrap_or(corner))
			.bg(colors.container)
			.when_some(colors.outline, |container, outline| {
				container
					.border(px(OUTLINED_OUTLINE_WIDTH))
					.border_color(outline)
			})
			.touch_target(px(MINIMUM_INTERACTIVE_SIZE))
			.accessibility(|a| {
				let a = a.label(self.label).disabled(self.disabled);
				match self.checked {
					Some(checked) => a.role(Role::Checkbox).checked(checked),
					None => a.role(Role::Button),
				}
			})
			.when(!self.disabled, |container| {
				container
					.ripple(state::ripple(colors.content))
					.active(|style| style.rounded(self.shape.unwrap_or(metrics.pressed_corner)))
					.transition(Animated::CornerRadii, theme.motion.default_effects)
					.when_some(self.on_click, |container, on_click| {
						container.on_click(on_click)
					})
			})
			.merged(self.interactivity)
			.child(
				self.icon
					.flex_none()
					.size(px(metrics.icon_size))
					.text_color(colors.content),
			);
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window)
			.justify_center()
			.child(container)
	}
}

#[derive(Debug, Clone, Copy)]
struct Metrics {
	icon_size: f32,
	narrow_space: f32,
	uniform_space: f32,
	wide_space: f32,
	pressed_corner: Pixels,
	checked_corner: Pixels,
}

impl Metrics {
	fn new(size: ButtonSize, theme: &Theme) -> Self {
		let shapes = &theme.shapes;
		match size {
			ButtonSize::ExtraSmall => Self {
				icon_size: 20.,
				narrow_space: 4.,
				uniform_space: 6.,
				wide_space: 10.,
				pressed_corner: shapes.small,
				checked_corner: shapes.medium,
			},
			ButtonSize::Small => Self {
				icon_size: 24.,
				narrow_space: 4.,
				uniform_space: 8.,
				wide_space: 14.,
				pressed_corner: shapes.small,
				checked_corner: shapes.medium,
			},
			ButtonSize::Medium => Self {
				icon_size: 24.,
				narrow_space: 12.,
				uniform_space: 16.,
				wide_space: 24.,
				pressed_corner: shapes.medium,
				checked_corner: shapes.large,
			},
			ButtonSize::Large => Self {
				icon_size: 32.,
				narrow_space: 16.,
				uniform_space: 32.,
				wide_space: 48.,
				pressed_corner: shapes.large,
				checked_corner: shapes.extra_large,
			},
			ButtonSize::ExtraLarge => Self {
				icon_size: 40.,
				narrow_space: 32.,
				uniform_space: 48.,
				wide_space: 72.,
				pressed_corner: shapes.large,
				checked_corner: shapes.extra_large,
			},
		}
	}

	fn width(self, width: IconButtonWidthOption) -> f32 {
		let space = match width {
			IconButtonWidthOption::Narrow => self.narrow_space,
			IconButtonWidthOption::Uniform => self.uniform_space,
			IconButtonWidthOption::Wide => self.wide_space,
		};
		self.icon_size + 2. * space
	}
}

struct Colors {
	container: Hsla,
	content: Hsla,
	outline: Option<Hsla>,
}

impl Variant {
	fn colors(self, scheme: &ColorScheme, disabled: bool) -> Colors {
		let (colors, outline) = match self {
			Self::Standard => (IconButtonColors::standard(scheme), None),
			Self::Filled => (IconButtonColors::filled(scheme), None),
			Self::Tonal => (IconButtonColors::tonal(scheme), None),
			Self::Outlined => {
				let outline = Hsla::from(scheme.outline_variant);
				let outline = if disabled {
					outline.alpha(DISABLED_OPACITY)
				} else {
					outline
				};
				(IconButtonColors::outlined(scheme), Some(outline))
			}
		};
		let (container, content) = colors.picked(disabled);
		Colors {
			container,
			content,
			outline,
		}
	}

	/// The container's and the icon's colors of an enabled toggle of this kind that is `checked`
	/// or not, where they are not its kind's, as Compose's `IconButtonDefaults` toggle colors are.
	fn toggled(self, scheme: &ColorScheme, checked: bool) -> Option<(Hsla, Hsla)> {
		let color = Hsla::from;
		match (self, checked) {
			(Self::Standard | Self::Tonal | Self::Outlined, false) | (Self::Filled, true) => None,
			(Self::Standard, true) => Some((transparent_black(), color(scheme.primary))),
			(Self::Filled, false) => Some((
				color(scheme.surface_container),
				color(scheme.on_surface_variant),
			)),
			(Self::Tonal, true) => Some((color(scheme.secondary), color(scheme.on_secondary))),
			(Self::Outlined, true) => Some((
				color(scheme.inverse_surface),
				color(scheme.inverse_on_surface),
			)),
		}
	}
}

/// [Material Design icon toggle button](https://m3.material.io/components/icon-buttons/overview):
/// an [`IconButton`] that is checked or not, as the app renders it, and that switches between its
/// kind's colors for each.
///
/// - A standard one's icon is in the primary color while it is checked.
/// - A filled one is in a surface container while it is not, and in the primary color while it is.
/// - A tonal one is in the secondary container color while it is not, and in the secondary color
///   while it is.
/// - An outlined one has its outline while it is not, and is in the inverse surface color while it
///   is.
///
/// Its corners are full while it is not checked, and square while it is, and further while it is
/// pressed: at its small size, to the theme's medium shape checked and its small shape pressed. An
/// icon toggle button is laid out as an icon button is, and an accessibility service is told it is
/// a checkbox, whether it is checked, and its label.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct IconToggleButton {
	button: IconButton,
}

impl IconToggleButton {
	/// A standard icon toggle button, which shows `icon`, is `checked` or not, and whose `label`
	/// accessibility services read.
	pub fn standard(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
		checked: bool,
	) -> Self {
		Self::new(IconButton::standard(id, label, icon), checked)
	}

	/// A filled icon toggle button, as [`standard`](Self::standard) makes one.
	pub fn filled(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
		checked: bool,
	) -> Self {
		Self::new(IconButton::filled(id, label, icon), checked)
	}

	/// A filled tonal icon toggle button, as [`standard`](Self::standard) makes one.
	pub fn tonal(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
		checked: bool,
	) -> Self {
		Self::new(IconButton::tonal(id, label, icon), checked)
	}

	/// An outlined icon toggle button, as [`standard`](Self::standard) makes one.
	pub fn outlined(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
		checked: bool,
	) -> Self {
		Self::new(IconButton::outlined(id, label, icon), checked)
	}

	fn new(mut button: IconButton, checked: bool) -> Self {
		button.checked = Some(checked);
		Self { button }
	}

	/// Makes this icon toggle button `size`, as [`IconButton::button_size`] does, which sets its
	/// corners while it is checked too.
	pub fn button_size(mut self, size: ButtonSize) -> Self {
		self.button = self.button.button_size(size);
		self
	}

	/// Makes this icon toggle button's container `width` wide for its size.
	pub fn width_option(mut self, width: IconButtonWidthOption) -> Self {
		self.button = self.button.width_option(width);
		self
	}

	/// Whether this icon toggle button does nothing for now, as a disabled icon button does. It
	/// then has its kind's disabled colors, checked or not.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.button = self.button.disabled(disabled);
		self
	}

	/// Called when the icon toggle button is clicked, with whether it is to be checked: the
	/// opposite of whether it is. The button stays as the app renders it.
	pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
		let toggled = self.button.checked != Some(true);
		self.button = self
			.button
			.on_click(move |_, window, cx| handler(&toggled, window, cx));
		self
	}
}

impl Styled for IconToggleButton {
	fn style(&mut self) -> &mut StyleRefinement {
		self.button.style()
	}
}

impl InteractiveElement for IconToggleButton {
	fn interactivity(&mut self) -> &mut Interactivity {
		self.button.interactivity()
	}
}

impl StatefulInteractiveElement for IconToggleButton {}

impl RenderOnce for IconToggleButton {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		self.button
	}
}

/// The colors of an [`IconButton`] while it is enabled and while it is disabled, as Compose's
/// `IconButtonColors` are, which [`IconButton::colors`] draws it in.
///
/// Each kind of icon button's colors in a scheme are a constructor, from which the app changes
/// what it wants: `IconButtonColors { content: ..., ..IconButtonColors::standard(&scheme) }`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconButtonColors {
	/// The container's color while the icon button is enabled.
	pub container: Hsla,
	/// The icon's color while the icon button is enabled.
	pub content: Hsla,
	/// The container's color while the icon button is disabled.
	pub disabled_container: Hsla,
	/// The icon's color while the icon button is disabled.
	pub disabled_content: Hsla,
}

impl IconButtonColors {
	/// A [standard](IconButton::standard) icon button's colors in `scheme`, as Compose's
	/// `IconButtonDefaults.iconButtonColors` are outside a bar.
	#[must_use]
	pub fn standard(scheme: &ColorScheme) -> Self {
		Self {
			container: transparent_black(),
			content: scheme.on_surface_variant.into(),
			disabled_container: transparent_black(),
			disabled_content: Hsla::from(scheme.on_surface).alpha(DISABLED_OPACITY),
		}
	}

	/// A [filled](IconButton::filled) icon button's colors in `scheme`, as Compose's
	/// `IconButtonDefaults.filledIconButtonColors` are.
	#[must_use]
	pub fn filled(scheme: &ColorScheme) -> Self {
		Self::contained(scheme, scheme.primary.into(), scheme.on_primary.into())
	}

	/// A [tonal](IconButton::tonal) icon button's colors in `scheme`, as Compose's
	/// `IconButtonDefaults.filledTonalIconButtonColors` are.
	#[must_use]
	pub fn tonal(scheme: &ColorScheme) -> Self {
		Self::contained(
			scheme,
			scheme.secondary_container.into(),
			scheme.on_secondary_container.into(),
		)
	}

	/// An [outlined](IconButton::outlined) icon button's colors in `scheme`, as Compose's
	/// `IconButtonDefaults.outlinedIconButtonColors` are outside a bar.
	#[must_use]
	pub fn outlined(scheme: &ColorScheme) -> Self {
		Self::standard(scheme)
	}

	/// The colors of an icon button with a `container` and `content` in it, whose container is
	/// the on surface color at 10% while it is disabled.
	fn contained(scheme: &ColorScheme, container: Hsla, content: Hsla) -> Self {
		Self {
			container,
			content,
			disabled_container: Hsla::from(scheme.on_surface).alpha(DISABLED_CONTAINER_OPACITY),
			..Self::standard(scheme)
		}
	}

	/// The container's color and the icon's color of an icon button that is `disabled` or not.
	fn picked(self, disabled: bool) -> (Hsla, Hsla) {
		if disabled {
			(self.disabled_container, self.disabled_content)
		} else {
			(self.container, self.content)
		}
	}
}
