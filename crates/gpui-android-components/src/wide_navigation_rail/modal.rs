// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRailState.kt`, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/WideNavigationRail.android.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationRailExpandedTokens.kt`.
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

//! Material's modal wide navigation rail.

use std::rc::Rc;
use std::{fmt, mem};

use gpui::android::{
	AccessibleElement, Animated, BackHandlingElement, Bound, Drag, DragEnded, DrivenElement,
	DrivenValue, MeasuredElement, Overlay, Timing, TransitionElement, WindowExt, overlay,
};
use gpui::prelude::*;
use gpui::{
	App, Axis, Bounds, Div, ElementId, Entity, Hsla, Interactivity, Pixels, ReadGlobal,
	SharedString, Size, Stateful, StyleRefinement, Subscription, Window, div, relative,
};

use super::{VerticalArrangement, WideNavigationRail, WideNavigationRailItem};
use crate::bottom_sheet::{BACK_SETTLE_DAMPING_RATIO, BACK_SETTLE_STIFFNESS};
use crate::dialog::{DismissHandler, SCRIM_OPACITY};
use crate::expansion::Expansion;
use crate::interactive::MergedElement;
use crate::side_back::{BackDistances, BackScale, Edge};
use crate::{DismissRequest, Theme};

const VELOCITY_THRESHOLD: f32 = 125.;

/// How much a back gesture scales an expanded rail: 24 dp wider or narrower,
/// `PredictiveBackMaxScaleXDistance`, and 48 dp shorter, `PredictiveBackMaxScaleYDistance`.
const BACK_DISTANCES: BackDistances = BackDistances {
	grow: 24.,
	shrink: 24.,
	height: 48.,
};

/// [Material Design modal wide navigation rail](https://m3.material.io/components/navigation-rail/overview).
///
/// Wide navigation rails provide access to primary destinations in apps when using tablet and
/// desktop screens.
///
/// The modal wide navigation rail should be used to display multiple
/// [`WideNavigationRailItem`]s, each representing a singular app destination, and, optionally, a
/// header containing a menu button, a floating action button, and/or a logo. Each destination is
/// typically represented by an icon and a text label.
///
/// The modal rail when collapsed behaves like a collapsed [`WideNavigationRail`], in the layout.
/// When the app expands it, it expands over the window's content from the collapsed rail, in a
/// layer of its own over a scrim that dims the content, and takes all input. It doesn't affect the
/// layout: the collapsed rail stays where it is, without its items. The expanded rail is on the
/// theme's surface container color, with the theme's large corners, and moves as a
/// [`WideNavigationRail`] does. When the app collapses it, it collapses back into the layout's
/// rail, and leaves its layer once it has.
///
/// A rail that [hides on collapse](Self::hide_on_collapse) has nothing in the layout, and slides
/// in from off the window's left edge, expanded, as the app expands it, and out again as the app
/// collapses it, with the theme's `default_spatial`. A finger drags it toward that edge, and it
/// settles hidden or shown as Compose's anchored drags settle, by the way the finger flings it
/// at 125 dp a second or faster, and else by which is nearer.
///
/// The rail does not collapse itself. It asks the app to collapse it, which the app does by
/// rendering it collapsed: on a tap on the scrim, on back, when an accessibility service dismisses
/// it, and when a drag leaves a rail that hides on collapse hidden. Android's predictive back
/// gesture scales the expanded rail toward its edge as it moves, and a rail that the app keeps
/// expanded after it asked goes back to where it was. While the rail collapses, it asks nothing.
///
/// Accessibility services see only the expanded rail while the rail is expanded, and are told the
/// rail is a pane titled as the app gives it with [`pane_title`](Self::pane_title), which they
/// can dismiss. They do not see the scrim.
///
/// The style that the app gives the rail is that of what it has in the layout: the collapsed rail,
/// or an empty box for a rail that hides on collapse.
#[derive(IntoElement)]
#[must_use]
pub struct ModalWideNavigationRail {
	rail: WideNavigationRail,
	on_collapse_request: DismissHandler,
	hide_on_collapse: bool,
	expanded_header_top_padding: Option<Pixels>,
	pane_title: Option<SharedString>,
}

impl fmt::Debug for ModalWideNavigationRail {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ModalWideNavigationRail")
			.field("rail", &self.rail)
			.field("hide_on_collapse", &self.hide_on_collapse)
			.field(
				"expanded_header_top_padding",
				&self.expanded_header_top_padding,
			)
			.field("pane_title", &self.pane_title)
			.finish_non_exhaustive()
	}
}

impl ModalWideNavigationRail {
	/// A collapsed rail with no header and no items, which calls `on_collapse_request` when the
	/// user asks to collapse it: with a tap on the scrim, back, an accessibility service's dismiss,
	/// or a drag that leaves a rail that hides on collapse hidden.
	pub fn new(
		id: impl Into<ElementId>,
		on_collapse_request: impl Fn(&DismissRequest, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			rail: WideNavigationRail::new(id),
			on_collapse_request: Rc::new(on_collapse_request),
			hide_on_collapse: false,
			expanded_header_top_padding: None,
			pane_title: None,
		}
	}

	/// Whether the rail is expanded.
	pub fn expanded(mut self, expanded: bool) -> Self {
		self.rail.expanded = expanded;
		self
	}

	/// Whether this wide navigation rail should slide offscreen when it collapses and be hidden,
	/// or stay on screen as a collapsed wide navigation rail (default).
	pub fn hide_on_collapse(mut self, hide_on_collapse: bool) -> Self {
		self.hide_on_collapse = hide_on_collapse;
		self
	}

	/// Shows `header` at the top of the rail, above its items, such as a menu button, a floating
	/// action button or a logo.
	pub fn header(mut self, header: impl IntoElement) -> Self {
		self.rail.header = Some(header.into_any_element());
		self
	}

	/// Moves the header of the expanded rail `padding` further down. It's usually needed in order
	/// to align the content of the rail between the collapsed and expanded animation.
	pub fn expanded_header_top_padding(mut self, padding: Pixels) -> Self {
		self.expanded_header_top_padding = Some(padding);
		self
	}

	/// Where the items are in the height they have.
	pub fn arrangement(mut self, arrangement: VerticalArrangement) -> Self {
		self.rail.arrangement = arrangement;
		self
	}

	/// Puts `item` at the end of the rail.
	pub fn item(mut self, item: WideNavigationRailItem) -> Self {
		self.rail.items.push(item);
		self
	}

	/// Puts `items` at the end of the rail, in order.
	pub fn items(mut self, items: impl IntoIterator<Item = WideNavigationRailItem>) -> Self {
		self.rail.items.extend(items);
		self
	}

	/// The title of the pane that accessibility services are told the expanded rail is, in place of
	/// "Navigation rail" in the user's language. A rail with an empty one is no pane.
	pub fn pane_title(mut self, pane_title: impl Into<SharedString>) -> Self {
		self.pane_title = Some(pane_title.into());
		self
	}
}

impl Styled for ModalWideNavigationRail {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.rail.style
	}
}

impl InteractiveElement for ModalWideNavigationRail {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.rail.interactivity
	}
}

impl StatefulInteractiveElement for ModalWideNavigationRail {}

impl RenderOnce for ModalWideNavigationRail {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let Self {
			rail,
			on_collapse_request,
			hide_on_collapse,
			expanded_header_top_padding,
			pane_title,
		} = self;
		let WideNavigationRail {
			id,
			expanded,
			header,
			arrangement,
			items,
			style,
			interactivity,
		} = rail;
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let motion = theme.motion;
		let corner = theme.shapes.large;
		let modal = window.use_keyed_state(id.clone(), cx, |window, cx| {
			Modal::new(Rc::clone(&on_collapse_request), window, cx)
		});
		let shown = modal.update(cx, |modal, cx| modal.ready(expanded, cx));
		let (expansion, back, size) = {
			let modal = modal.read(cx);
			(modal.expansion.clone(), modal.back.clone(), modal.size)
		};
		if hide_on_collapse {
			expansion.update(cx, |expansion, cx| {
				expansion.go_to(expanded, [motion.default_spatial], cx);
			});
		}
		let rail = |expanded, header, items| WideNavigationRail {
			id: id.clone(),
			expanded,
			header,
			arrangement,
			items,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		};
		// The rail's content is in the layer while the rail is there, and in the layout otherwise,
		// whose collapsed rail never changes width.
		let (in_layout, in_layer) = if shown {
			((None, Vec::new()), Some((header, items)))
		} else {
			((header, items), None)
		};
		let in_layout = (!hide_on_collapse).then(|| {
			let (header, items) = in_layout;
			rail(false, header, items)
				.laid_out(None, None, window, cx)
				.bg(scheme.surface)
		});
		let layer = in_layer.map(|(header, items)| {
			let moved = (!hide_on_collapse).then_some(&expansion);
			let content = rail(expanded || hide_on_collapse, header, items).laid_out(
				moved,
				expanded_header_top_padding,
				window,
				cx,
			);
			let scale = size.and_then(|size| BackScale::new(size, Edge::Left, BACK_DISTANCES));
			let content = content.when_some(scale, |content, scale| {
				content
					.bind(&back, scale.content_scale_x())
					.bind(&back, scale.content_translate_x())
			});
			let ask = asks(expanded, &on_collapse_request);
			let dismissed = Rc::clone(&ask);
			let title = pane_title.unwrap_or_else(|| window.host_strings().navigation_rail.clone());
			let container = div()
				.id(id.clone())
				.flex()
				.h_full()
				.bg(scheme.surface_container)
				.rounded(corner)
				.accessibility(|a| a.pane_title(title))
				.on_dismiss_action(move |_, window, cx| {
					dismissed(&DismissRequest::ClickOutside, window, cx);
				})
				.child(content);
			let container = backed(container, &modal, &back, scale, Rc::clone(&ask));
			let value = expansion.read(cx).value();
			let slid = div().flex().h_full().when(hide_on_collapse, |slid| {
				slides(slid, value, motion.default_spatial)
			});
			scrim_layer(expanded, scheme.scrim.into(), motion.default_effects, ask)
				.child(slid.child(container))
		});
		modal.update(cx, |modal, _| {
			modal.on_collapse_request = on_collapse_request;
		});
		let mut root = in_layout.unwrap_or_else(div).children(layer);
		root.style().refine(&style);
		root.merged(interactivity)
	}
}

/// What asks the app to collapse the rail with `on_collapse_request` while the app has it
/// `expanded`, and asks nothing while it collapses.
fn asks(expanded: bool, on_collapse_request: &DismissHandler) -> DismissHandler {
	let on_collapse_request = Rc::clone(on_collapse_request);
	Rc::new(move |request, window, cx| {
		if expanded {
			on_collapse_request(request, window, cx);
		}
	})
}

/// The layer of the expanded rail, which takes all input: over `scrim`, which dims the window
/// while the app has the rail `expanded` and fades with `fade`, where a touch outside the rail asks
/// for it to be collapsed with `ask`.
fn scrim_layer(expanded: bool, scrim: Hsla, fade: Timing, ask: DismissHandler) -> Overlay {
	overlay()
		.modal()
		.flex()
		.bg(scrim.alpha(if expanded { SCRIM_OPACITY } else { 0. }))
		.transition(Animated::Background, fade)
		.entrance(move |style| style.bg(scrim.alpha(0.)))
		.on_click_outside(move |_, window, cx| {
			ask(&DismissRequest::ClickOutside, window, cx);
		})
}

/// Has `value`, from 0 to 1, slide `rail` in from off its left edge, and a finger drag it
/// toward that edge and back, settling it hidden or shown with `settle`.
fn slides(rail: Div, value: &Entity<DrivenValue>, settle: Timing) -> Div {
	rail.bind(
		value,
		Bound::translate_x([(0., relative(-1.)), (1., relative(0.))]),
	)
	.drag(
		Drag::new(Axis::Horizontal, value)
			.travel(relative(1.))
			.snap_points([0., 1.])
			.settle(settle)
			.velocity_threshold(VELOCITY_THRESHOLD),
	)
}

/// Has back ask for the rail in `container` to be collapsed with `on_collapse_request`, and
/// `back`, the back value of `modal`, scale the container as `scale` says while a gesture moves
/// it.
fn backed(
	container: Stateful<Div>, modal: &Entity<Modal>, back: &Entity<DrivenValue>,
	scale: Option<BackScale>, on_collapse_request: DismissHandler,
) -> Stateful<Div> {
	let laid_out = modal.clone();
	let backed = modal.clone();
	container
		.on_layout(move |bounds: &Bounds<Pixels>, _, cx| {
			laid_out.update(cx, |modal, cx| modal.laid_out(bounds.size, cx));
		})
		.on_back(move |event, window, cx| {
			if event.settled {
				backed.update(cx, |modal, cx| {
					modal.backed = true;
					cx.notify();
				});
			}
			on_collapse_request(&DismissRequest::Back, window, cx);
		})
		.back_value(back)
		.when_some(scale, |container, scale| {
			container
				.bind(back, scale.scale_x())
				.bind(back, scale.translate_x())
				.bind(back, scale.scale_y())
		})
}

struct Modal {
	expansion: Entity<Expansion>,
	back: Entity<DrivenValue>,
	/// Size laid out in the modal layer while not collapsing, for predictive back scaling.
	size: Option<Size<Pixels>>,
	expanded: bool,
	backed: bool,
	on_collapse_request: DismissHandler,
	_moves: Subscription,
	_drags: Subscription,
}

impl Modal {
	fn new(
		on_collapse_request: DismissHandler, window: &mut Window, cx: &mut Context<Self>,
	) -> Self {
		let expansion = cx.new(|cx| Expansion::new(false, cx));
		let settle = Timing::spring(BACK_SETTLE_STIFFNESS, BACK_SETTLE_DAMPING_RATIO);
		let back = cx.new(|cx| DrivenValue::back(settle, cx));
		let moves = cx.observe(&expansion, |_, _, cx| cx.notify());
		let value = expansion.read(cx).value().clone();
		let drags = cx.subscribe_in(&value, window, |modal, _, ended: &DragEnded, window, cx| {
			modal.dragged(*ended, window, cx);
		});
		Self {
			expansion,
			back,
			size: None,
			expanded: false,
			backed: false,
			on_collapse_request,
			_moves: moves,
			_drags: drags,
		}
	}

	/// Readies the rail for a render that has it `expanded` or not, and returns whether it is in
	/// its layer: from when the app expands it until it has collapsed or slid away.
	fn ready(&mut self, expanded: bool, cx: &mut Context<Self>) -> bool {
		let was_shown = {
			let expansion = self.expansion.read(cx);
			expansion.expanded() || expansion.moving()
		};
		let was_expanded = mem::replace(&mut self.expanded, expanded);
		let expanding = expanded && !was_expanded;
		let backed = mem::take(&mut self.backed);
		// A completed back gesture leaves the value at 1 or -1, which the rail undoes when the app
		// keeps it expanded or expands it again.
		if (expanding || expanded && backed) && self.back.read(cx).number() != 0. {
			if was_shown {
				let settle = Timing::spring(BACK_SETTLE_STIFFNESS, BACK_SETTLE_DAMPING_RATIO);
				self.back
					.update(cx, |back, cx| back.animate_to(0., settle, cx))
					.detach();
			} else {
				self.back.update(cx, |back, cx| back.set(0., cx));
			}
		}
		expanded || was_shown
	}

	/// Records the size that the host laid the rail out at in its layer, unless the rail is
	/// collapsing, so that a back gesture on its next expand scales it from where it rests. Draws
	/// the rail by it once the rail stops moving, so that a move does not render it on every frame.
	fn laid_out(&mut self, size: Size<Pixels>, cx: &mut Context<Self>) {
		let expansion = self.expansion.read(cx);
		if !expansion.expanded() || self.size == Some(size) {
			return;
		}
		self.size = Some(size);
		if !expansion.moving() {
			cx.notify();
		}
	}

	/// Records where a drag of a rail that hides on collapse settled it, and asks the app to
	/// collapse it if the drag left hidden a rail that the app has expanded.
	fn dragged(&mut self, ended: DragEnded, window: &mut Window, cx: &mut Context<Self>) {
		let DragEnded::Settled { number, .. } = ended else {
			// A command took the rail from the finger, and its motion's end tells where it is.
			return;
		};
		let hidden = number <= 0.;
		self.expansion
			.update(cx, |expansion, cx| expansion.rest_at(!hidden, cx));
		if hidden && self.expanded {
			(self.on_collapse_request)(&DismissRequest::Drag, window, cx);
		}
	}
}
