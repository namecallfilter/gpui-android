// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationItem.kt`.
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

//! How a moving rail's width and its items' parts follow the rail's value, as upstream's layout
//! has them at each point between collapsed and expanded.

use gpui::android::{Bound, DrivenValue, Edge};
use gpui::{Axis, Entity, px};

use super::{
	COLLAPSED_INDICATOR_VERTICAL_SPACE, COLLAPSED_ITEM_MIN_HEIGHT, COLLAPSED_ITEM_SPACE,
	COLLAPSED_WIDTH, EXPANDED_INDICATOR_VERTICAL_SPACE, EXPANDED_ITEM_MIN_HEIGHT,
	EXPANDED_MAX_WIDTH, EXPANDED_MIN_WIDTH, ExpandedWidths, ICON_TO_LABEL, INDICATOR_SIDE_SPACE,
	INDICATOR_TO_LABEL, ITEM_SIDE_SPACE,
};
use crate::expansion::Expansion;
use crate::navigation_item::ICON_SIZE;

/// How many equal parts a moving rail's bindings cut the way between its ends into, with a stop
/// at the end of each.
const STEPS: u16 = 16;

/// The sizes of an item's labels that its places depend on, in dp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Labels {
	pub(super) under_height: f32,
	pub(super) beside_width: f32,
	pub(super) beside_height: f32,
}

/// What a moving rail binds to its value: the rail's width and the space between its items, and
/// where each item's parts are.
pub(super) struct Moves {
	pub(super) value: Entity<DrivenValue>,
	pub(super) expanding: bool,
	pub(super) rail: RailMoves,
	pub(super) items: Vec<ItemMoves>,
}

impl Moves {
	/// What a rail binds to its value while `expansion` moves, whose items' labels are laid out as
	/// `labels` says and whose header is `header_width` dp wide, 0 if it has none. The rail is as
	/// wide expanded as `widths` lets it be, as at rest.
	pub(super) fn of(
		expansion: &Expansion, labels: Vec<Labels>, header_width: f32, widths: ExpandedWidths,
	) -> Option<Self> {
		if !expansion.moving() {
			return None;
		}
		let widest = labels
			.iter()
			.map(|labels| ItemMoves::expanded_width(labels.beside_width) + ITEM_SIDE_SPACE)
			.fold(header_width, f32::max);
		let expanding = expansion.expanded();
		Some(Self {
			value: expansion.value().clone(),
			expanding,
			rail: RailMoves {
				expanded_width: widest.clamp(widths.least, widths.greatest),
				full_range: widest > widths.least,
			},
			items: labels
				.into_iter()
				.map(|labels| ItemMoves { labels, expanding })
				.collect(),
		})
	}
}

/// How a moving rail's width and the space between its items follow its value.
pub(super) struct RailMoves {
	/// How wide the rail is expanded, in dp.
	expanded_width: f32,
	/// Whether the rail's widest item or its header is wider than an expanded rail's least width.
	full_range: bool,
}

impl RailMoves {
	/// The rail's width. Upstream springs a least width from 96 to 220 dp and a full range from 96
	/// to 360 dp, each no wider than the window: a rail whose widest item or header is wider than
	/// its least width is as wide as the full range until that gets to the rail's expanded width,
	/// and another is as wide as the least width until that does.
	pub(super) fn width(&self) -> Bound {
		let end = if self.full_range {
			EXPANDED_MAX_WIDTH
		} else {
			EXPANDED_MIN_WIDTH
		};
		let expanded = self.expanded_width;
		let reached = (expanded - COLLAPSED_WIDTH) / (end - COLLAPSED_WIDTH);
		let collapsed = (0., px(COLLAPSED_WIDTH));
		if reached < 1. {
			Bound::width([collapsed, (reached, px(expanded)), (1., px(expanded))])
		} else {
			Bound::width([collapsed, (1., px(expanded))])
		}
	}

	pub(super) fn item_space() -> Bound {
		Bound::gap(Axis::Vertical, [
			(0., px(COLLAPSED_ITEM_SPACE)),
			(1., px(0.)),
		])
	}
}

/// How a moving item's parts follow its rail's value, as upstream's animated item lays them out
/// at each point between collapsed and expanded.
pub(super) struct ItemMoves {
	labels: Labels,
	expanding: bool,
}

impl ItemMoves {
	/// How wide an item of an expanded rail is whose label beside its icon is `label_width` wide.
	pub(super) const fn expanded_width(label_width: f32) -> f32 {
		ITEM_SIDE_SPACE + 2. * INDICATOR_SIDE_SPACE + ICON_SIZE + ICON_TO_LABEL + label_width
	}

	fn indicator_vertical_space(at: f32) -> f32 {
		lerp(
			COLLAPSED_INDICATOR_VERTICAL_SPACE,
			EXPANDED_INDICATOR_VERTICAL_SPACE,
			at,
		)
	}

	fn pill(&self, at: f32) -> (f32, f32) {
		let width = 2. * INDICATOR_SIDE_SPACE
			+ lerp(
				ICON_SIZE,
				ICON_SIZE + ICON_TO_LABEL + self.labels.beside_width,
				at,
			);
		let height = lerp(ICON_SIZE, ICON_SIZE.max(self.labels.beside_height), at)
			+ 2. * Self::indicator_vertical_space(at);
		(width, height)
	}

	/// The height of what the item lays out at `at`, which it is centered in.
	fn content_height(&self, at: f32) -> f32 {
		let (_, pill) = self.pill(at);
		pill + (1. - at) * (INDICATOR_TO_LABEL + self.labels.under_height)
	}

	fn least_height(at: f32) -> f32 {
		lerp(COLLAPSED_ITEM_MIN_HEIGHT, EXPANDED_ITEM_MIN_HEIGHT, at)
	}

	/// Where the content gets as tall as the item's least height, if it does on the way.
	fn content_reaches_least_height(&self) -> Option<f32> {
		let start = self.content_height(0.) - Self::least_height(0.);
		let end = self.content_height(1.) - Self::least_height(1.);
		(start * end < 0.).then(|| start / (start - end))
	}

	fn item_height(&self, at: f32) -> f32 {
		self.content_height(at).max(Self::least_height(at))
	}

	fn content_top_at(&self, at: f32) -> f32 {
		(self.item_height(at) - self.content_height(at)) / 2.
	}

	fn icon_top_at(&self, at: f32) -> f32 {
		let space = Self::indicator_vertical_space(at);
		at * ((self.content_height(at) - ICON_SIZE) / 2. - space) + space
	}

	pub(super) fn width(&self) -> Bound {
		Bound::width(stops(&[]).map(|at| {
			let (pill, _) = self.pill(at);
			(at, px(lerp(COLLAPSED_WIDTH, pill + ITEM_SIDE_SPACE, at)))
		}))
	}

	pub(super) fn height(&self) -> Bound {
		let kink = self.content_reaches_least_height();
		Bound::height(stops(kink.as_slice()).map(|at| (at, px(self.item_height(at)))))
	}

	pub(super) fn content_top(&self) -> Bound {
		let kink = self.content_reaches_least_height();
		Bound::margin(
			Edge::Top,
			stops(kink.as_slice()).map(|at| (at, px(self.content_top_at(at)))),
		)
	}

	pub(super) fn pill_width(&self) -> Bound {
		Bound::width(stops(&[]).map(|at| (at, px(self.pill(at).0))))
	}

	pub(super) fn pill_height(&self) -> Bound {
		Bound::height(stops(&[]).map(|at| (at, px(self.pill(at).1))))
	}

	pub(super) fn icon_top(&self) -> Bound {
		Bound::margin(
			Edge::Top,
			stops(&[]).map(|at| (at, px(self.icon_top_at(at)))),
		)
	}

	pub(super) fn under_top(&self) -> Bound {
		Bound::margin(
			Edge::Top,
			stops(&[]).map(|at| {
				let top = self.icon_top_at(at)
					+ ICON_SIZE
					+ Self::indicator_vertical_space(at)
					+ INDICATOR_TO_LABEL;
				(at, px(top))
			}),
		)
	}

	/// The label under the icon fades out over the first half of the way, and the one beside it
	/// in over the second, each as upstream's one label does, at four times the square of how far
	/// the value is from halfway.
	pub(super) fn under_opacity() -> Bound {
		Bound::opacity(stops(&[]).map(|at| (at, if at < 0.5 { fade(at) } else { 0. })))
	}

	pub(super) fn beside_left(&self) -> Bound {
		let start = ITEM_SIDE_SPACE + INDICATOR_SIDE_SPACE + ICON_SIZE + ICON_TO_LABEL;
		Bound::margin(
			Edge::Left,
			stops(&[]).map(|at| {
				let back = if self.expanding {
					ITEM_SIDE_SPACE * (1. - at)
				} else {
					0.
				};
				(at, px((start - back) * at))
			}),
		)
	}

	pub(super) fn beside_top(&self) -> Bound {
		Bound::margin(
			Edge::Top,
			stops(&[]).map(|at| {
				(
					at,
					px((self.content_height(at) - self.labels.beside_height) / 2.),
				)
			}),
		)
	}

	pub(super) fn beside_opacity() -> Bound {
		Bound::opacity(stops(&[]).map(|at| (at, if at < 0.5 { 0. } else { fade(at) })))
	}
}

fn fade(at: f32) -> f32 {
	4. * (at - 0.5) * (at - 0.5)
}

fn lerp(start: f32, end: f32, at: f32) -> f32 {
	start + (end - start) * at
}

/// The numbers from 0 to 1 at which a binding has its stops: each sixteenth, and `extra`, in order.
/// The value's spring overshoots its ends a little, which the bindings hold at the ends.
fn stops(extra: &[f32]) -> impl Iterator<Item = f32> + use<> {
	let mut stops: Vec<f32> = (0..=STEPS)
		.map(|step| f32::from(step) / f32::from(STEPS))
		.chain(extra.iter().copied())
		.collect();
	stops.sort_by(f32::total_cmp);
	stops.dedup();
	stops.into_iter()
}
