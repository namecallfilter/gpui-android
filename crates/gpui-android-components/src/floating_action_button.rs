// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Surface.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ElevationTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ExtendedFabLargeTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ExtendedFabMediumTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ExtendedFabPrimaryTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ExtendedFabSmallTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FabBaselineTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FabLargeTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FabMediumTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FabPrimaryContainerTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FabSmallTokens.kt`.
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

//! Material's floating action buttons and extended floating action buttons.

use std::fmt;

use gpui::android::{
	Accessibility, AccessibleElement, Bound, DrivenElement, DrivenValue, MeasuredElement,
	RippleElement, Role, StyledExt, Timing, TouchTargetElement,
};
use gpui::prelude::*;
use gpui::{
	App, ClickEvent, Div, ElementId, Entity, Hsla, Interactivity, Pixels, ReadGlobal, SharedString,
	Stateful, StyleRefinement, Window, div, px,
};

use crate::expansion::Expansion;
use crate::icon_slot::Icon;
use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::laid_out_width::{LaidOutWidth, keep_width};
use crate::motion::lerped;
use crate::{
	ColorScheme, IconSlot, MotionScheme, Shapes, Theme, TypeStyle, TypeStyleExt, Typography, state,
};

const CONTAINER_ELEVATION: f32 = 6.;

/// [Material Design floating action
/// button](https://m3.material.io/components/floating-action-button/overview).
///
/// The FAB represents the most important action on a screen. It puts key actions within reach.
///
/// - See [`FloatingActionButton::new`] for a FAB 56 dp square.
/// - See [`FloatingActionButton::small`], [`FloatingActionButton::medium`] and
///   [`FloatingActionButton::large`] for one 40, 80 or 96 dp square.
///
/// A FAB's container is centered in a box at least 48 dp wide and tall, and takes touches in at
/// least the 48 dp around it. The style the app gives the FAB is the box's, as [the crate's
/// docs](crate) say.
///
/// An accessibility service is told the FAB is a button, and reads its label.
#[derive(IntoElement)]
#[must_use]
pub struct FloatingActionButton {
	id: ElementId,
	size: Size,
	label: SharedString,
	icon: Icon,
	on_click: Option<ClickHandler>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl fmt::Debug for FloatingActionButton {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("FloatingActionButton")
			.field("id", &self.id)
			.field("size", &self.size)
			.field("label", &self.label)
			.finish_non_exhaustive()
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Size {
	Baseline,
	Small,
	Medium,
	Large,
}

impl FloatingActionButton {
	/// A FAB, which shows `icon` and whose `label` accessibility services read.
	pub fn new(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::sized(id, Size::Baseline, label, icon)
	}

	/// A small FAB, which shows `icon` and whose `label` accessibility services read.
	pub fn small(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::sized(id, Size::Small, label, icon)
	}

	/// A medium FAB, which shows `icon` and whose `label` accessibility services read.
	pub fn medium(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::sized(id, Size::Medium, label, icon)
	}

	/// A large FAB, which shows `icon` and whose `label` accessibility services read.
	pub fn large(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self::sized(id, Size::Large, label, icon)
	}

	fn sized(
		id: impl Into<ElementId>, size: Size, label: impl Into<SharedString>,
		icon: impl Into<IconSlot>,
	) -> Self {
		Self {
			id: id.into(),
			size,
			label: label.into(),
			icon: Icon::new(icon),
			on_click: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called when this FAB is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// What a floating toolbar draws of this FAB, which the toolbar sizes: its container as `raised`
	/// says, with a FAB's corners among `shapes`, and its icon, 24 dp square. The FAB's size and
	/// style are the toolbar's.
	pub(crate) fn in_toolbar(self, raised: Raised, shapes: &Shapes) -> Stateful<Div> {
		let size = Size::Baseline;
		self::raised(self.id, raised, self.on_click)
			.flex_none()
			.rounded(size.shape(shapes))
			.accessibility(|a| a.role(Role::Button).label(self.label))
			.merged(self.interactivity)
			.child(
				self.icon
					.flex_none()
					.size(px(size.icon()))
					.text_color(raised.content),
			)
	}
}

impl Styled for FloatingActionButton {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for FloatingActionButton {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for FloatingActionButton {}

impl RenderOnce for FloatingActionButton {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let container = raised(self.id, Raised::fab(&scheme), self.on_click)
			.flex_none()
			.size(px(self.size.container()))
			.rounded(self.size.shape(&theme.shapes))
			.accessibility(|a| a.role(Role::Button).label(self.label))
			.merged(self.interactivity)
			.child(
				self.icon
					.flex_none()
					.size(px(self.size.icon()))
					.text_color(scheme.on_primary_container),
			);
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window)
			.justify_center()
			.child(container)
	}
}

/// [Material Design extended floating action
/// button](https://m3.material.io/components/extended-fab/overview).
///
/// Extended FABs help people take primary actions. They're wider than FABs to accommodate a text
/// label and larger target area.
///
/// - See [`ExtendedFloatingActionButton::new`] for an extended FAB 56 dp tall.
/// - See [`ExtendedFloatingActionButton::small`], [`ExtendedFloatingActionButton::medium`] and
///   [`ExtendedFloatingActionButton::large`] for one 56, 80 or 96 dp tall.
///
/// An extended FAB's container fills the width of a box at least as wide as the container's least
/// width, and the style the app gives the extended FAB is the box's, as [the crate's docs](crate)
/// say. Its text wraps where the box is narrower than the extended FAB.
///
/// The app can [collapse](Self::expanded) one with an [`icon`](Self::icon) to its icon, which its
/// container narrows to as its text fades, and expand it again.
///
/// An accessibility service is told the extended FAB is a button, and reads its text, whether it
/// is expanded or not.
#[derive(IntoElement)]
#[must_use]
pub struct ExtendedFloatingActionButton {
	id: ElementId,
	size: Size,
	text: SharedString,
	icon: Option<Icon>,
	expanded: bool,
	on_click: Option<ClickHandler>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for ExtendedFloatingActionButton {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ExtendedFloatingActionButton")
			.field("id", &self.id)
			.field("size", &self.size)
			.field("text", &self.text)
			.field("expanded", &self.expanded)
			.finish_non_exhaustive()
	}
}

impl ExtendedFloatingActionButton {
	/// An extended FAB, which shows `text`, after its [`icon`](Self::icon) if it has one.
	pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
		Self::sized(id, Size::Baseline, text)
	}

	/// A small extended FAB, which shows `text`, after its [`icon`](Self::icon) if it has one.
	pub fn small(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
		Self::sized(id, Size::Small, text)
	}

	/// A medium extended FAB, which shows `text`, after its [`icon`](Self::icon) if it has one.
	pub fn medium(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
		Self::sized(id, Size::Medium, text)
	}

	/// A large extended FAB, which shows `text`, after its [`icon`](Self::icon) if it has one.
	pub fn large(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
		Self::sized(id, Size::Large, text)
	}

	fn sized(id: impl Into<ElementId>, size: Size, text: impl Into<SharedString>) -> Self {
		Self {
			id: id.into(),
			size,
			text: text.into(),
			icon: None,
			expanded: true,
			on_click: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Shows `icon` before the text, at the FAB's icon size and in the color of its content. An
	/// extended FAB with no icon is padded at its left as at its right.
	pub fn icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.icon = Some(Icon::new(icon));
		self
	}

	/// Controls the expansion state of this FAB. In an expanded state, the FAB will show both the
	/// icon and text. In a collapsed state, the FAB will show only the icon. An extended FAB with no
	/// icon is always expanded.
	pub fn expanded(mut self, expanded: bool) -> Self {
		self.expanded = expanded;
		self
	}

	/// Called when this extended FAB is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}
}

impl Styled for ExtendedFloatingActionButton {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ExtendedFloatingActionButton {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ExtendedFloatingActionButton {}

impl RenderOnce for ExtendedFloatingActionButton {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let expanded = self.expanded || self.icon.is_none();
		let timings = self
			.size
			.extended_timings(&Theme::global(cx).motion, expanded);
		let expansion =
			window.use_keyed_state(self.id.clone(), cx, |_, cx| Expansion::new(expanded, cx));
		let laid_out = window.use_keyed_state(self.id.clone(), cx, |_, _| LaidOutWidth(None));
		let text_width = laid_out.read(cx).0;
		// The row moves by the width of the text, and goes where it is going at once while the host
		// has not laid the text out.
		expansion.update(cx, |expansion, cx| {
			if text_width.is_some() {
				expansion.go_to(expanded, [timings.width, timings.alpha], cx);
			} else {
				expansion.jump_to(expanded, cx);
			}
		});
		let layout = Layout::of(expansion.read(cx), text_width);
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let spaces = self.size.extended_spaces();
		let (leading, icon_width) = if self.icon.is_some() {
			(spaces.leading, self.size.icon() + spaces.icon_label)
		} else {
			(spaces.trailing, 0.)
		};
		let text = div()
			.id("text")
			.on_layout(keep_width(laid_out))
			.accessibility(Accessibility::hidden)
			.child(self.text.clone());
		// What is in the container is in a row that it centers, which is narrower than what is in it
		// while the FAB moves or is collapsed, and shows that from its start, as upstream's is.
		let row = div()
			.flex()
			.items_center()
			.min_w(px(0.))
			.gap_x(px(spaces.icon_label))
			.pl(px(leading))
			.pr(px(spaces.trailing))
			.children(self.icon.map(|icon| {
				icon.flex_none()
					.size(px(self.size.icon()))
					.text_color(scheme.on_primary_container)
			}));
		// A collapsed row is as wide as it is tall, as upstream's is.
		let collapsed = self.size.extended_height();
		let row = match layout {
			Layout::Expanded => row.child(text.min_w(px(0.))),
			Layout::Collapsed => row.w(px(collapsed)).child(unwrapped(text).invisible()),
			Layout::Moving {
				width,
				alpha,
				text_width,
			} => {
				let content = leading + icon_width + text_width + spaces.trailing;
				let expanded = content.max(self.size.extended_min_width());
				row.bind(width, Bound::width(lerped(collapsed, expanded)))
					.child(unwrapped(text).bind(alpha, Bound::opacity([(0., 0.), (1., 1.)])))
			}
		};
		let least_width = match layout {
			Layout::Expanded => self.size.extended_min_width(),
			Layout::Collapsed => collapsed,
			// A spring narrows the row past its collapsed width, which the container follows down to
			// its box's least.
			Layout::Moving { .. } => MINIMUM_INTERACTIVE_SIZE,
		};
		let container = raised(self.id, Raised::fab(&scheme), self.on_click)
			.flex_grow_1()
			.min_w(px(0.))
			.min_h(px(self.size.extended_height()))
			.overflow_hidden()
			.rounded(self.size.extended_shape(&theme.shapes))
			.text_color(scheme.on_primary_container)
			.type_style(self.size.label(&theme.typography))
			.accessibility(|a| a.role(Role::Button).label(self.text))
			.merged(self.interactivity)
			.child(row);
		interactive_box(&self.style, least_width, window).child(container)
	}
}

fn unwrapped(text: Stateful<Div>) -> Stateful<Div> {
	text.flex_none().whitespace_nowrap()
}

/// How an extended FAB is laid out.
#[derive(Clone, Copy)]
enum Layout<'a> {
	/// At rest, expanded.
	Expanded,
	/// At rest, collapsed: its row as wide as it is tall, with only its icon shown.
	Collapsed,
	/// Moving between the two: its row's width bound to `width`, from collapsed to as wide as an
	/// expanded FAB with its text `text_width` dp wide on one line, and its text's opacity to
	/// `alpha`.
	Moving {
		width: &'a Entity<DrivenValue>,
		alpha: &'a Entity<DrivenValue>,
		text_width: f32,
	},
}

impl<'a> Layout<'a> {
	/// How an extended FAB that `expansion` moves is laid out, with its text `text_width` dp wide
	/// once the host has laid it out.
	fn of(expansion: &'a Expansion<2>, text_width: Option<f32>) -> Self {
		match text_width {
			Some(text_width) if expansion.moving() => {
				let [width, alpha] = expansion.values();
				Self::Moving {
					width,
					alpha,
					text_width,
				}
			}
			_ if expansion.expanded() => Self::Expanded,
			_ => Self::Collapsed,
		}
	}
}

#[derive(Clone, Copy)]
struct Timings {
	width: Timing,
	alpha: Timing,
}

/// The container of a FAB or an extended FAB with `id`: a row that centers what is in it, in the
/// colors of `raised` and as far above its parent as it says, which takes touches in at least 48 dp
/// around it and ripples and runs `on_click` when it is clicked.
fn raised(id: ElementId, raised: Raised, on_click: Option<ClickHandler>) -> Stateful<Div> {
	div()
		.id(id)
		.flex()
		.items_center()
		.justify_center()
		.bg(raised.container)
		.elevation(px(raised.elevation))
		.touch_target(px(MINIMUM_INTERACTIVE_SIZE))
		.ripple(state::ripple(raised.content))
		.when_some(on_click, |container, on_click| container.on_click(on_click))
}

#[derive(Clone, Copy)]
pub(crate) struct Raised {
	pub(crate) container: Hsla,
	pub(crate) content: Hsla,
	pub(crate) elevation: f32,
}

impl Raised {
	fn fab(scheme: &ColorScheme) -> Self {
		Self {
			container: scheme.primary_container.into(),
			content: scheme.on_primary_container.into(),
			elevation: CONTAINER_ELEVATION,
		}
	}
}

struct Spaces {
	leading: f32,
	icon_label: f32,
	trailing: f32,
}

impl Size {
	pub(crate) const fn container(self) -> f32 {
		match self {
			Self::Baseline => 56.,
			Self::Small => 40.,
			Self::Medium => 80.,
			Self::Large => 96.,
		}
	}

	fn shape(self, shapes: &Shapes) -> Pixels {
		match self {
			Self::Baseline => shapes.large,
			Self::Small => shapes.medium,
			Self::Medium => shapes.large_increased,
			Self::Large => shapes.extra_large,
		}
	}

	/// The size of the icon, in dp. A large FAB's is 36, which upstream's defaults give in place
	/// of its tokens' 32.
	fn icon(self) -> f32 {
		match self {
			Self::Baseline | Self::Small => 24.,
			Self::Medium => 28.,
			Self::Large => 36.,
		}
	}

	fn extended_height(self) -> f32 {
		match self {
			Self::Baseline | Self::Small => 56.,
			Self::Medium => 80.,
			Self::Large => 96.,
		}
	}

	fn extended_min_width(self) -> f32 {
		match self {
			Self::Baseline | Self::Medium => 80.,
			Self::Small => 56.,
			Self::Large => 96.,
		}
	}

	/// The spaces in an extended FAB's container. A medium or a large one's space between the
	/// icon and the text is 12 or 16 dp, which upstream gives in place of its tokens' 16 and 20.
	fn extended_spaces(self) -> Spaces {
		let (leading, icon_label, trailing) = match self {
			Self::Baseline => (16., 12., 20.),
			Self::Small => (16., 8., 16.),
			Self::Medium => (26., 12., 26.),
			Self::Large => (28., 16., 28.),
		};
		Spaces {
			leading,
			icon_label,
			trailing,
		}
	}

	/// The timings among `motion` that an extended FAB moves with to where it is `expanded` or not.
	/// A baseline one's are those of upstream's `AnimatedVisibility`, whose text grows with
	/// `FastSpatial` and fades in with `DefaultEffects`, and shrinks with `DefaultSpatial` and
	/// fades out with `FastEffects`.
	fn extended_timings(self, motion: &MotionScheme, expanded: bool) -> Timings {
		let (width, alpha) = match self {
			Self::Baseline if expanded => (motion.fast_spatial, motion.default_effects),
			Self::Baseline => (motion.default_spatial, motion.fast_effects),
			Self::Small | Self::Medium | Self::Large => (motion.fast_spatial, motion.fast_effects),
		};
		Timings { width, alpha }
	}

	fn extended_shape(self, shapes: &Shapes) -> Pixels {
		match self {
			Self::Baseline | Self::Small => shapes.large,
			Self::Medium => shapes.large_increased,
			Self::Large => shapes.extra_large,
		}
	}

	fn label(self, typography: &Typography) -> TypeStyle {
		match self {
			Self::Baseline => typography.label_large,
			Self::Small => typography.title_medium,
			Self::Medium => typography.title_large,
			Self::Large => typography.headline_small,
		}
	}
}
