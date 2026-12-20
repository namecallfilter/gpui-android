// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Button.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Surface.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ToggleButton.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonXSmallTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonSmallTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonMediumTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonLargeTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonXLargeTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ElevatedButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ElevationTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FilledButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FilledTonalButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/OutlinedButtonTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TextButtonTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TonalButtonTokens.kt`.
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

//! Material's buttons.

use std::fmt;

use gpui::android::{
	Accessibility, AccessibleElement, Animated, RippleElement, Role, StyledExt, TouchTargetElement,
	TransitionElement, WindowExt,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Div, ElementId, Hsla, Interactivity, Pixels, ReadGlobal, Rgba,
	SharedString, Stateful, StyleRefinement, Window, div, px, transparent_black,
};

use crate::icon_slot::Icon;
use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::{ButtonSize, ColorScheme, IconSlot, Theme, ToggleRole, TypeStyle, TypeStyleExt, state};

pub(crate) const MIN_WIDTH: f32 = 58.;

/// Upstream's `outlinedButtonBorder` uses 1 dp at every size, even though the large and extra-large
/// tokens specify 2 dp and 3 dp.
const OUTLINED_OUTLINE_WIDTH: f32 = 1.;

const DISABLED_CONTENT_OPACITY: f32 = 0.38;
const ELEVATED_CONTAINER_ELEVATION: f32 = 1.;
const ELEVATED_DISABLED_CONTAINER_OPACITY: f32 = 0.1;
const FILLED_DISABLED_CONTAINER_OPACITY: f32 = 0.1;
const TONAL_DISABLED_CONTAINER_OPACITY: f32 = 0.12;
const OUTLINED_DISABLED_OUTLINE_OPACITY: f32 = 0.1;
const TONAL_TOGGLE_DISABLED_CONTAINER_OPACITY: f32 = 0.1;
const OUTLINED_TOGGLE_DISABLED_CONTAINER_OPACITY: f32 = 0.1;

/// [Material Design button](https://m3.material.io/components/buttons/overview).
///
/// Buttons help people initiate actions, from sending an email, to sharing a document, to liking
/// a post. A button's corners square while it is pressed.
///
/// Choose the best button for an action based on the amount of emphasis it needs. The more
/// important an action is, the higher emphasis its button should be.
/// - See [`Button::filled`] for a high-emphasis button without a shadow.
/// - See [`Button::elevated`] for a [`Button::tonal`] with a shadow.
/// - See [`Button::tonal`] for a middle ground between [`Button::outlined`] and
///   [`Button::filled`].
/// - See [`Button::outlined`] for a medium-emphasis button with a border.
/// - See [`Button::text`] for a low-emphasis button with no border.
///
/// A button is one of the five [`ButtonSize`]s, small unless the app gives it another with
/// [`Button::button_size`].
///
/// A button takes up a box at least 58 dp wide and 48 dp tall. Its container, at least as tall as
/// its size, is centered in the box and fills its width, and takes touches in the 48 dp of the
/// box's height around it, or in all of it where it is taller. The style the app gives the button
/// is the box's, as [the crate's docs](crate) say. Its label wraps where the box is narrower than
/// the button, and the container grows to hold its lines.
///
/// An accessibility service is told the button is a button, and reads its label.
#[derive(IntoElement)]
#[must_use]
pub struct Button {
	id: ElementId,
	kind: Kind,
	size: ButtonSize,
	label: SharedString,
	content: Option<AnyElement>,
	icon: Option<Icon>,
	on_click: Option<ClickHandler>,
	disabled: bool,
	colors: Option<ButtonColors>,
	shape: Option<Pixels>,
	padding: Option<(Pixels, Pixels)>,
	content_color: Option<Hsla>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl fmt::Debug for Button {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Button")
			.field("id", &self.id)
			.field("kind", &self.kind)
			.field("size", &self.size)
			.field("label", &self.label)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
	Button(Variant),
	Toggle(Toggle),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Toggle {
	variant: ToggleVariant,
	checked: bool,
	role: ToggleRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Variant {
	Elevated,
	Filled,
	Tonal,
	Outlined,
	Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToggleVariant {
	Elevated,
	Filled,
	Tonal,
	Outlined,
}

impl Button {
	/// An elevated button, which shows `label`.
	///
	/// Elevated buttons are high-emphasis buttons that are essentially filled tonal buttons with a
	/// shadow. To prevent shadow creep, only use them when absolutely necessary, such as when the
	/// button requires visual separation from a patterned container.
	pub fn elevated(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self::new(id, Kind::Button(Variant::Elevated), label)
	}

	/// A filled button, which shows `label`.
	///
	/// Filled buttons are high-emphasis buttons. Filled buttons have the most visual impact after
	/// the floating action button, and should be used for important, final actions that complete
	/// a flow, like "Save", "Join now", or "Confirm".
	pub fn filled(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self::new(id, Kind::Button(Variant::Filled), label)
	}

	/// A filled tonal button, which shows `label`.
	///
	/// Filled tonal buttons are medium-emphasis buttons that is an alternative middle ground
	/// between default filled buttons and outlined buttons. They can be used in contexts where
	/// lower-priority button requires slightly more emphasis than an outline would give, such as
	/// "Next" in an onboarding flow. Tonal buttons use the secondary color mapping.
	pub fn tonal(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self::new(id, Kind::Button(Variant::Tonal), label)
	}

	/// An outlined button, which shows `label`.
	///
	/// Outlined buttons are medium-emphasis buttons. They contain actions that are important, but
	/// are not the primary action in an app. Outlined buttons pair well with filled buttons to
	/// indicate an alternative, secondary action.
	pub fn outlined(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self::new(id, Kind::Button(Variant::Outlined), label)
	}

	/// A text button, which shows `label`.
	///
	/// Text buttons are typically used for less-pronounced actions, including those located in
	/// dialogs and cards. In cards, text buttons help maintain an emphasis on card content. Text
	/// buttons are used for the lowest priority actions, especially when presenting multiple
	/// options.
	pub fn text(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self::new(id, Kind::Button(Variant::Text), label)
	}

	pub(crate) fn toggle(
		id: impl Into<ElementId>, variant: ToggleVariant, label: impl Into<SharedString>,
		checked: bool,
	) -> Self {
		Self::new(
			id,
			Kind::Toggle(Toggle {
				variant,
				checked,
				role: ToggleRole::default(),
			}),
			label,
		)
	}

	fn new(id: impl Into<ElementId>, kind: Kind, label: impl Into<SharedString>) -> Self {
		Self {
			id: id.into(),
			kind,
			size: ButtonSize::default(),
			label: label.into(),
			content: None,
			icon: None,
			on_click: None,
			disabled: false,
			colors: None,
			shape: None,
			padding: None,
			content_color: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Shows `icon` before the label, at the button's icon size and in the color of its content.
	pub fn icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.icon = Some(Icon::new(icon));
		self
	}

	/// Draws `content` in place of the label's text, after the icon, in the button's content color
	/// and type style. An accessibility service reads the label in place of any text in it.
	pub fn content(mut self, content: impl IntoElement) -> Self {
		self.content = Some(content.into_any_element());
		self
	}

	/// Makes this button `size`, which sets its height, padding, icon size, type style and
	/// pressed corners.
	pub fn button_size(mut self, size: ButtonSize) -> Self {
		self.size = size;
		self
	}

	/// Called when this button is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Whether this button does nothing for now. A disabled button does not respond to user
	/// input, and it appears visually disabled and disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// Draws this button in `colors` in place of its kind's, which keeps its kind's outline.
	pub fn colors(mut self, colors: ButtonColors) -> Self {
		self.colors = Some(colors);
		self
	}

	/// Rounds this button's corners by `radius`, whether it is pressed or not, in place of its
	/// full corners that square while it is pressed.
	pub fn shape(mut self, radius: Pixels) -> Self {
		self.shape = Some(radius);
		self
	}

	/// Puts `horizontal` between this button's sides and its content, and `vertical` above and
	/// below its content, in place of its size's padding, as Compose's
	/// `PaddingValues(horizontal, vertical)` does.
	pub fn content_padding(mut self, horizontal: Pixels, vertical: Pixels) -> Self {
		self.padding = Some((horizontal, vertical));
		self
	}

	/// Draws this button's content, and its ripple, in `color` rather than in its kind's color.
	pub(crate) fn content_color(mut self, color: Hsla) -> Self {
		self.content_color = Some(color);
		self
	}

	/// This button and a button of its kind, size and colors with the id `id` and no label,
	/// disabled where it is, as a split button's leading and trailing buttons. Neither keeps a
	/// shape or content padding, as the split button shapes and pads them itself.
	pub(crate) fn split(mut self, id: impl Into<ElementId>) -> (Self, Self) {
		let mut trailing = Self::new(id, self.kind, "")
			.button_size(self.size)
			.disabled(self.disabled);
		trailing.colors = self.colors;
		self.shape = None;
		self.padding = None;
		(self, trailing)
	}

	/// Tells an accessibility service that this toggle button is a `role`.
	pub(crate) fn toggle_role(mut self, role: ToggleRole) -> Self {
		if let Kind::Toggle(toggle) = &mut self.kind {
			toggle.role = role;
		}
		self
	}

	pub(crate) fn is_checked(&self) -> bool {
		matches!(self.kind, Kind::Toggle(Toggle { checked: true, .. }))
	}

	fn colors_in(&self, scheme: &ColorScheme) -> Colors {
		let mut colors = self.kind.colors(scheme, self.disabled);
		if let Some(custom) = self.colors {
			(colors.container, colors.content) = custom.picked(self.disabled);
		}
		colors.content = self.content_color.unwrap_or(colors.content);
		colors
	}

	fn metrics(&self, theme: &Theme) -> Metrics {
		let mut metrics = Metrics::new(self.size, theme);
		if let Some((horizontal, vertical)) = self.padding {
			metrics.side_space = horizontal.into();
			metrics.vertical_padding = vertical.into();
		}
		if let Some(shape) = self.shape {
			metrics.pressed_corner = shape;
		}
		metrics
	}

	pub(crate) fn drawn(self, window: &mut Window, cx: &mut App) -> Drawn {
		let theme = Theme::global(cx);
		let colors = self.colors_in(&theme.colors.scheme(window));
		let metrics = self.metrics(theme);
		let full_corner = metrics.full_corner(window.font_scale());
		let (corner, motion) = match self.kind {
			Kind::Button(_) => (
				self.shape.unwrap_or(full_corner),
				theme.motion.default_effects,
			),
			Kind::Toggle(Toggle { checked, .. }) => {
				let corner = if checked {
					metrics.checked_corner
				} else {
					full_corner
				};
				(corner, theme.motion.fast_spatial)
			}
		};
		let toggle = matches!(self.kind, Kind::Toggle(_));
		let outline_width = if self.is_checked() {
			0.
		} else {
			OUTLINED_OUTLINE_WIDTH
		};
		let (label, described) = match self.content {
			Some(content) => (content, Some(self.label)),
			None => (self.label.into_any_element(), None),
		};
		let container = div()
			.id(self.id.clone())
			.flex()
			.flex_grow_1()
			.min_w(px(0.))
			.items_center()
			.justify_center()
			.gap_x(px(metrics.icon_label_space))
			.min_h(px(metrics.height))
			.py(px(metrics.vertical_padding))
			.rounded(corner)
			.bg(colors.container)
			.elevation(px(self.kind.elevation(self.disabled)))
			.when_some(colors.outline, |container, outline| {
				container
					.border(px(outline_width))
					.border_overlay()
					.border_color(outline)
			})
			.text_color(colors.content)
			.type_style(metrics.type_style)
			.touch_target(px(MINIMUM_INTERACTIVE_SIZE))
			.accessibility(|a| {
				let a = self.kind.told(a).disabled(self.disabled);
				match described {
					Some(label) => a.label(label),
					None => a,
				}
			})
			.when(toggle || !self.disabled, |container| {
				container.transition(Animated::CornerRadii, motion)
			})
			.when(toggle && colors.outline.is_some(), |container| {
				container
					.transition(Animated::BorderColor, theme.motion.default_effects)
					.transition(Animated::BorderWidths, theme.motion.fast_spatial)
			})
			.when(!self.disabled, |container| {
				container
					.ripple(state::ripple(colors.content))
					.active(|style| style.rounded(metrics.pressed_corner))
					.when_some(self.on_click, |container, on_click| {
						container.on_click(on_click)
					})
			})
			.merged(self.interactivity);
		let icon = self.icon.map(|icon| {
			icon.flex_none()
				.size(px(metrics.icon_size))
				.text_color(colors.content)
		});
		Drawn {
			id: self.id,
			container,
			icon,
			label,
			style: self.style,
			disabled: self.disabled,
			colors,
			size: self.size,
			metrics,
			full_corner,
			least_width: match self.kind {
				Kind::Button(_) => MIN_WIDTH,
				Kind::Toggle(_) => MINIMUM_INTERACTIVE_SIZE,
			},
		}
	}
}

impl Styled for Button {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for Button {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for Button {}

impl RenderOnce for Button {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		self.drawn(window, cx).boxed(window)
	}
}

/// What a button draws, for a button group or a split button to lay out.
pub(crate) struct Drawn {
	/// The button's id, which is its container's.
	pub(crate) id: ElementId,
	/// The button's container, with no padding at its sides and nothing in it.
	pub(crate) container: Stateful<Div>,
	/// The button's icon, at its size and in the color of its content.
	pub(crate) icon: Option<Icon>,
	/// The button's label, or the content in its place.
	pub(crate) label: AnyElement,
	/// The style that the app gives the button.
	pub(crate) style: StyleRefinement,
	pub(crate) disabled: bool,
	pub(crate) colors: Colors,
	pub(crate) size: ButtonSize,
	/// What the button has at its size.
	pub(crate) metrics: Metrics,
	/// The radius of full corners, as a button's ends have while its label is one line.
	pub(crate) full_corner: Pixels,
	/// The least width of the button's box, in dp: a plain button's least width, or a touch
	/// target's for a toggle button.
	pub(crate) least_width: f32,
}

impl Drawn {
	/// The button laid out as a button alone is: its icon and label in its container, which is in its
	/// box.
	pub(crate) fn boxed(self, window: &Window) -> Div {
		let container = self
			.container
			.px(px(self.metrics.side_space))
			.children(self.icon)
			.child(div().min_w(px(0.)).child(self.label));
		interactive_box(&self.style, self.least_width, window).child(container)
	}

	/// The space at each side between the button's edge and its content where its label is
	/// `label` dp wide: its size's, or more where the button would be narrower than its least
	/// width.
	pub(crate) fn side_space(&self, label: f32) -> f32 {
		let space = self.metrics.side_space;
		space.max((MIN_WIDTH - self.content_width(label)) / 2.)
	}

	pub(crate) fn width(&self, label: f32) -> f32 {
		self.content_width(label) + 2. * self.side_space(label)
	}

	fn content_width(&self, label: f32) -> f32 {
		let icon = if self.icon.is_some() {
			self.metrics.icon_size + self.metrics.icon_label_space
		} else {
			0.
		};
		icon + label
	}
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Metrics {
	pub(crate) height: f32,
	pub(crate) side_space: f32,
	vertical_padding: f32,
	icon_size: f32,
	pub(crate) icon_label_space: f32,
	pub(crate) type_style: TypeStyle,
	pressed_corner: Pixels,
	checked_corner: Pixels,
}

impl Metrics {
	/// What a button of `size` has in `theme`. An extra small button's content is 12 dp from its
	/// start and end, and its icon 4 dp from its label, as upstream's `ExtraSmallContentPadding`
	/// and `ExtraSmallIconSpacing` have them, where its tokens say 16 dp and 8 dp.
	fn new(size: ButtonSize, theme: &Theme) -> Self {
		let typography = &theme.typography;
		let shapes = &theme.shapes;
		let height = size.container_height();
		match size {
			ButtonSize::ExtraSmall => Self {
				height,
				side_space: 12.,
				vertical_padding: 6.,
				icon_size: 20.,
				icon_label_space: 4.,
				type_style: typography.label_large,
				pressed_corner: shapes.small,
				checked_corner: shapes.medium,
			},
			ButtonSize::Small => Self {
				height,
				side_space: 16.,
				vertical_padding: 10.,
				icon_size: 20.,
				icon_label_space: 8.,
				type_style: typography.label_large,
				pressed_corner: shapes.small,
				checked_corner: shapes.medium,
			},
			ButtonSize::Medium => Self {
				height,
				side_space: 24.,
				vertical_padding: 16.,
				icon_size: 24.,
				icon_label_space: 8.,
				type_style: typography.title_medium,
				pressed_corner: shapes.medium,
				checked_corner: shapes.large,
			},
			ButtonSize::Large => Self {
				height,
				side_space: 48.,
				vertical_padding: 32.,
				icon_size: 32.,
				icon_label_space: 12.,
				type_style: typography.headline_small,
				pressed_corner: shapes.large,
				checked_corner: shapes.extra_large,
			},
			ButtonSize::ExtraLarge => Self {
				height,
				side_space: 64.,
				vertical_padding: 48.,
				icon_size: 40.,
				icon_label_space: 16.,
				type_style: typography.headline_large,
				pressed_corner: shapes.large,
				checked_corner: shapes.extra_large,
			},
		}
	}

	/// The radius of the full corners of a container whose label is one line at `font_scale`: half
	/// the container's height, which is more than its size's where the font scale makes the line
	/// taller than the container leaves room for.
	fn full_corner(&self, font_scale: f32) -> Pixels {
		let line = f32::from(self.type_style.line_height) * font_scale;
		px((2. * self.vertical_padding + line).max(self.height) / 2.)
	}
}

pub(crate) struct Colors {
	pub(crate) container: Hsla,
	pub(crate) content: Hsla,
	pub(crate) outline: Option<Hsla>,
}

impl Kind {
	/// `a`, with what accessibility services are told a button of this kind is.
	fn told(self, a: Accessibility) -> Accessibility {
		match self {
			Self::Button(_) => a.role(Role::Button),
			Self::Toggle(Toggle { checked, role, .. }) => match role {
				ToggleRole::Checkbox => a.role(Role::Checkbox).checked(checked),
				ToggleRole::RadioButton => a.role(Role::RadioButton).selected(checked),
				ToggleRole::Tab => a.role(Role::Tab).selected(checked),
			},
		}
	}

	fn colors(self, scheme: &ColorScheme, disabled: bool) -> Colors {
		match self {
			Self::Button(variant) => variant.colors(scheme, disabled),
			Self::Toggle(toggle) => toggle.colors(scheme, disabled),
		}
	}

	fn elevation(self, disabled: bool) -> f32 {
		let elevated = matches!(
			self,
			Self::Button(Variant::Elevated)
				| Self::Toggle(Toggle {
					variant: ToggleVariant::Elevated,
					..
				})
		);
		if elevated && !disabled {
			ELEVATED_CONTAINER_ELEVATION
		} else {
			0.
		}
	}
}

impl Variant {
	fn colors(self, scheme: &ColorScheme, disabled: bool) -> Colors {
		let (colors, outline) = match self {
			Self::Elevated => (ButtonColors::elevated(scheme), None),
			Self::Filled => (ButtonColors::filled(scheme), None),
			Self::Tonal => (ButtonColors::tonal(scheme), None),
			Self::Outlined => {
				let outline = Hsla::from(scheme.outline_variant);
				let outline = if disabled {
					outline.alpha(OUTLINED_DISABLED_OUTLINE_OPACITY)
				} else {
					outline
				};
				(ButtonColors::outlined(scheme), Some(outline))
			}
			Self::Text => (ButtonColors::text(scheme), None),
		};
		let (container, content) = colors.picked(disabled);
		Colors {
			container,
			content,
			outline,
		}
	}
}

/// The colors of a [`Button`] while it is enabled and while it is disabled, as Compose's
/// `ButtonColors` are, which [`Button::colors`] draws it in.
///
/// Each kind of button's colors in a scheme are a constructor, from which the app changes what it
/// wants: `ButtonColors { container: ..., ..ButtonColors::filled(&scheme) }`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonColors {
	/// The container's color while the button is enabled.
	pub container: Hsla,
	/// The color of the label and the icon while the button is enabled.
	pub content: Hsla,
	/// The container's color while the button is disabled.
	pub disabled_container: Hsla,
	/// The color of the label and the icon while the button is disabled.
	pub disabled_content: Hsla,
}

impl ButtonColors {
	/// A [filled](Button::filled) button's colors in `scheme`, as Compose's
	/// `ButtonDefaults.buttonColors` are.
	#[must_use]
	pub fn filled(scheme: &ColorScheme) -> Self {
		Self {
			container: scheme.primary.into(),
			content: scheme.on_primary.into(),
			disabled_container: Hsla::from(scheme.on_surface)
				.alpha(FILLED_DISABLED_CONTAINER_OPACITY),
			disabled_content: disabled_content(scheme.on_surface_variant),
		}
	}

	/// An [elevated](Button::elevated) button's colors in `scheme`, as Compose's
	/// `ButtonDefaults.elevatedButtonColors` are.
	#[must_use]
	pub fn elevated(scheme: &ColorScheme) -> Self {
		Self {
			container: scheme.surface_container_low.into(),
			content: scheme.primary.into(),
			disabled_container: Hsla::from(scheme.on_surface)
				.alpha(ELEVATED_DISABLED_CONTAINER_OPACITY),
			disabled_content: disabled_content(scheme.on_surface_variant),
		}
	}

	/// A [tonal](Button::tonal) button's colors in `scheme`, as Compose's
	/// `ButtonDefaults.filledTonalButtonColors` are.
	#[must_use]
	pub fn tonal(scheme: &ColorScheme) -> Self {
		Self {
			container: scheme.secondary_container.into(),
			content: scheme.on_secondary_container.into(),
			disabled_container: Hsla::from(scheme.on_surface)
				.alpha(TONAL_DISABLED_CONTAINER_OPACITY),
			disabled_content: disabled_content(scheme.on_surface),
		}
	}

	/// An [outlined](Button::outlined) button's colors in `scheme`, as Compose's
	/// `ButtonDefaults.outlinedButtonColors` are.
	#[must_use]
	pub fn outlined(scheme: &ColorScheme) -> Self {
		Self {
			container: transparent_black(),
			content: scheme.on_surface_variant.into(),
			disabled_container: transparent_black(),
			disabled_content: disabled_content(scheme.on_surface_variant),
		}
	}

	/// A [text](Button::text) button's colors in `scheme`, as Compose's
	/// `ButtonDefaults.textButtonColors` are.
	#[must_use]
	pub fn text(scheme: &ColorScheme) -> Self {
		Self {
			container: transparent_black(),
			content: scheme.primary.into(),
			disabled_container: transparent_black(),
			disabled_content: disabled_content(scheme.on_surface_variant),
		}
	}

	/// The container's color and the content's color of a button that is `disabled` or not.
	fn picked(self, disabled: bool) -> (Hsla, Hsla) {
		if disabled {
			(self.disabled_container, self.disabled_content)
		} else {
			(self.container, self.content)
		}
	}
}

fn disabled_content(color: Rgba) -> Hsla {
	Hsla::from(color).alpha(DISABLED_CONTENT_OPACITY)
}

impl Toggle {
	/// The colors of this toggle button in `scheme`, disabled or not.
	///
	/// A checked outlined toggle button keeps its outline, transparent, so that the outline fades
	/// out rather than going at once.
	fn colors(self, scheme: &ColorScheme, disabled: bool) -> Colors {
		let Self {
			variant, checked, ..
		} = self;
		let color = Hsla::from;
		let colors = |container: Hsla, content: Hsla| Colors {
			container,
			content,
			outline: None,
		};
		if disabled {
			let content = color(scheme.on_surface_variant).alpha(DISABLED_CONTENT_OPACITY);
			let on_surface = |opacity: f32| color(scheme.on_surface).alpha(opacity);
			return match variant {
				ToggleVariant::Elevated => {
					colors(on_surface(ELEVATED_DISABLED_CONTAINER_OPACITY), content)
				}
				ToggleVariant::Filled => {
					colors(on_surface(FILLED_DISABLED_CONTAINER_OPACITY), content)
				}
				ToggleVariant::Tonal => {
					colors(on_surface(TONAL_TOGGLE_DISABLED_CONTAINER_OPACITY), content)
				}
				ToggleVariant::Outlined => {
					let outline_variant =
						|opacity: f32| color(scheme.outline_variant).alpha(opacity);
					Colors {
						outline: Some(if checked {
							transparent_black()
						} else {
							outline_variant(OUTLINED_DISABLED_OUTLINE_OPACITY)
						}),
						..colors(
							outline_variant(OUTLINED_TOGGLE_DISABLED_CONTAINER_OPACITY),
							content,
						)
					}
				}
			};
		}
		match (variant, checked) {
			(ToggleVariant::Elevated | ToggleVariant::Filled, true) => {
				colors(color(scheme.primary), color(scheme.on_primary))
			}
			(ToggleVariant::Elevated, false) => {
				colors(color(scheme.surface_container_low), color(scheme.primary))
			}
			(ToggleVariant::Filled, false) => colors(
				color(scheme.surface_container),
				color(scheme.on_surface_variant),
			),
			(ToggleVariant::Tonal, true) => {
				colors(color(scheme.secondary), color(scheme.on_secondary))
			}
			(ToggleVariant::Tonal, false) => colors(
				color(scheme.secondary_container),
				color(scheme.on_secondary_container),
			),
			(ToggleVariant::Outlined, true) => Colors {
				outline: Some(transparent_black()),
				..colors(
					color(scheme.inverse_surface),
					color(scheme.inverse_on_surface),
				)
			},
			(ToggleVariant::Outlined, false) => Colors {
				outline: Some(color(scheme.outline_variant)),
				..colors(transparent_black(), color(scheme.on_surface_variant))
			},
		}
	}
}
