// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ButtonGroup.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonGroupSmallTokens.kt`.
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

//! Material's button groups.

use std::fmt;

use gpui::android::{Bound, DrivenElement, DrivenValue, Edge, MeasuredElement};
use gpui::prelude::*;
use gpui::{App, ElementId, Entity, Interactivity, ReadGlobal, StyleRefinement, Window, div, px};

use crate::Theme;
use crate::button::{Button, Drawn, MIN_WIDTH};
use crate::interactive::{interactive_box, pressed_value};
use crate::laid_out_width::{LaidOutWidth, keep_width};

const BETWEEN_SPACE: f32 = 12.;
const EXPANDED_RATIO: f32 = 0.15;

/// [Material Design button group](https://m3.material.io/components/button-groups/overview).
///
/// A button group puts buttons in a row, 12 dp apart. While one of its buttons is pressed, the
/// button widens by 15% of its width and its neighbors narrow by as much, so that the group keeps
/// its width: a button at either end of the row widens into its one neighbor, and one between
/// them by half as much into each. A button widens into a neighbor by no more than the neighbor's
/// trailing space, 16 dp at the small size. It widens and narrows back with the theme's
/// `fast_spatial`.
///
/// The buttons can be of any [`ButtonSize`](crate::ButtonSize), and the group's space and
/// widening are the same at each.
///
/// The group lays its buttons out itself, so it takes them with [`button`](Self::button) and
/// [`buttons`](Self::buttons) rather than as children. Each button keeps its label on one line,
/// and the group is as wide as its buttons need: one wider than its parent is not cut short.
///
/// The style that the app gives the group is its row's, and the style that it gives a button is
/// the button's box's, as [the crate's docs](crate) say. A button's box in a group is no wider than
/// the button needs. A width, least width or share of the row that the app gives a button's box
/// holds the button to it, so that the button widens and narrows only as far as that leaves it
/// room.
///
/// The group keeps each button's press and the width of its label with
/// [`Window::use_keyed_state`] by the button's id inside the group's `id`, so that two groups keep
/// theirs apart.
#[derive(IntoElement)]
#[must_use]
pub struct ButtonGroup {
	id: ElementId,
	buttons: Vec<Button>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for ButtonGroup {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ButtonGroup")
			.field("id", &self.id)
			.field("buttons", &self.buttons)
			.finish_non_exhaustive()
	}
}

impl ButtonGroup {
	/// A group with no buttons yet.
	pub fn new(id: impl Into<ElementId>) -> Self {
		Self {
			id: id.into(),
			buttons: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Puts `button` at the end of the group.
	pub fn button(mut self, button: Button) -> Self {
		self.buttons.push(button);
		self
	}

	/// Puts `buttons` at the end of the group, in order.
	pub fn buttons(mut self, buttons: impl IntoIterator<Item = Button>) -> Self {
		self.buttons.extend(buttons);
		self
	}
}

impl Styled for ButtonGroup {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ButtonGroup {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ButtonGroup {}

impl RenderOnce for ButtonGroup {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let motion = Theme::global(cx).motion.fast_spatial;
		let (members, press_values): (Vec<Member>, Vec<Entity<DrivenValue>>) =
			window.with_id(self.id, |window| {
				self.buttons
					.into_iter()
					.map(|button| {
						let drawn = button.drawn(window, cx);
						let press = pressed_value(drawn.id.clone(), motion, motion, window, cx);
						let label =
							window.use_keyed_state(drawn.id.clone(), cx, |_, _| LaidOutWidth(None));
						let laid_out = label.read(cx).0;
						let member = Member {
							drawn,
							label,
							laid_out,
						};
						(member, press)
					})
					.unzip()
			});
		let trailing_space = |index: Option<usize>| {
			index
				.and_then(|index| members.get(index))
				.map(|member| member.drawn.metrics.side_space)
		};
		let pressed: Vec<Pressed> = press_values
			.into_iter()
			.zip(&members)
			.enumerate()
			.map(|(index, (press, member))| {
				let growth = member.laid_out.map_or_else(Growth::default, |laid_out| {
					let before = trailing_space(index.checked_sub(1));
					let after = trailing_space(Some(index + 1));
					Growth::new(member.drawn.width(laid_out), before, after)
				});
				Pressed { press, growth }
			})
			.collect();
		let mut row = div().flex().items_start().gap_x(px(BETWEEN_SPACE));
		row.style().refine(&self.style);
		row.interactivity().merge(self.interactivity);
		let grouped = members.into_iter().enumerate().map(|(index, member)| {
			let Member {
				drawn,
				label,
				laid_out,
			} = member;
			let own = &pressed[index];
			// The space at each side of the button's content, half of it in each of the two
			// elements that its neighbors narrow. A neighbor narrows the button by as much as it
			// widens into it, half of that at each side.
			let space = laid_out.map_or(drawn.metrics.side_space, |laid_out| {
				drawn.side_space(laid_out)
			});
			let half = space / 2.;
			let before = index.checked_sub(1).map(|before| {
				let before = &pressed[before];
				(&before.press, half - before.growth.after / 2.)
			});
			let after = pressed
				.get(index + 1)
				.map(|after| (&after.press, half - after.growth.before / 2.));
			let label = div()
				.id("label")
				.whitespace_nowrap()
				.on_layout(keep_width(label))
				.child(drawn.label);
			// The button widens by margins outside its content, so that its label stays where it
			// is in the content, and the host reports the label's frame only when the label's
			// width changes.
			let widened = [
				(0., px(0.)),
				(1., px(own.growth.before.midpoint(own.growth.after))),
			];
			let content = div()
				.flex()
				.items_center()
				.gap_x(px(drawn.metrics.icon_label_space))
				.children(drawn.icon)
				.child(label)
				.bind(&own.press, Bound::margin(Edge::Left, widened))
				.bind(&own.press, Bound::margin(Edge::Right, widened));
			let container = drawn
				.container
				.when(!drawn.disabled, |container| container.presses(&own.press))
				.when(laid_out.is_none(), |container| {
					container.min_w(px(MIN_WIDTH))
				});
			let container = sides(container, half, before);
			let inner = sides(div().flex().items_center(), half, after);
			interactive_box(&drawn.style, 0., window).child(container.child(inner.child(content)))
		});
		row.children(grouped)
	}
}

struct Member {
	drawn: Drawn,
	label: Entity<LaidOutWidth>,
	laid_out: Option<f32>,
}

struct Pressed {
	press: Entity<DrivenValue>,
	growth: Growth,
}

#[derive(Debug, Clone, Copy, Default)]
struct Growth {
	before: f32,
	after: f32,
}

impl Growth {
	/// How far a button `width` dp wide widens, where the button before it and the one after it,
	/// if it has them, have trailing spaces of `before` and `after` dp: one at either end of the
	/// row into its one neighbor, and one between them by half as much into each, by no more than
	/// a neighbor's trailing space into it.
	fn new(width: f32, before: Option<f32>, after: Option<f32>) -> Self {
		let ratio = if before.is_some() && after.is_some() {
			EXPANDED_RATIO / 2.
		} else {
			EXPANDED_RATIO
		};
		let growth = ratio * width;
		let into = |space: Option<f32>| space.map_or(0., |space| growth.min(space));
		Self {
			before: into(before),
			after: into(after),
		}
	}
}

/// `element` with `space` dp of padding at its left and right, or, with `narrowed`, a value and
/// the padding at its sides once the value is at 1, the padding that the value goes through from
/// `space` at 0.
fn sides<E: DrivenElement + Styled>(
	element: E, space: f32, narrowed: Option<(&Entity<DrivenValue>, f32)>,
) -> E {
	let Some((press, narrowed)) = narrowed else {
		return element.px(px(space));
	};
	let stops = [(0., px(space)), (1., px(narrowed))];
	element
		.bind(press, Bound::padding(Edge::Left, stops))
		.bind(press, Bound::padding(Edge::Right, stops))
}
