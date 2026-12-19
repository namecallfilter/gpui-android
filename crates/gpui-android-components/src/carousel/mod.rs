// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/carousel/Carousel.kt`.
//
// Copyright 2023 The Android Open Source Project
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

//! Material's carousels: the multi-browse and the centered hero carousel.

mod keylines;
mod strategy;

use std::fmt;
use std::ops::RangeInclusive;

use gpui::android::{Bound, DrivenElement, DrivenValue, MeasuredElement, ScrollSnapElement};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Axis, Div, ElementId, Entity, Interactivity, Pixels, ReadGlobal, Refineable,
	ScrollHandle, StyleRefinement, Window, div, px,
};

use self::keylines::{KeylineList, float};
use self::strategy::{Item, Strategy};
use crate::Theme;
use crate::laid_out_width::{LaidOutWidth, keep_width};

/// `CarouselDefaults.MinSmallItemSize` to `MaxSmallItemSize`: the sizes a small item can take.
const SMALL_ITEM_SIZES: RangeInclusive<f32> = 40.0..=56.;

/// How far, in dp, an item may be drawn from where upstream's is between two scroll offsets that
/// the host moves it straight between.
const TOLERANCE: f32 = 0.1;

/// [Material Design carousel](https://m3.material.io/components/carousel/overview): items that
/// scroll sideways, laid out at the size of a large item and masked to grow and shrink between
/// large, medium and small as they move along the carousel. A fling moves it one item, and it
/// settles with an item focal.
///
/// Its children are its items, each laid out as wide as a large item and as tall as the carousel,
/// whose height the app gives through `Styled`. The carousel shows no items until the host has
/// laid it out, as its arrangement follows its width, and keeps how far it is scrolled and how
/// wide it is by its `id` with [`Window::use_keyed_state`].
#[derive(IntoElement)]
#[must_use]
pub struct Carousel {
	id: ElementId,
	arrangement: Arrangement,
	item_spacing: Pixels,
	items: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for Carousel {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Carousel")
			.field("id", &self.id)
			.field("arrangement", &self.arrangement)
			.field("item_spacing", &self.item_spacing)
			.finish_non_exhaustive()
	}
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Arrangement {
	MultiBrowse { preferred_item_width: f32 },
	CenteredHero { preferred_item_width: Option<f32> },
}

impl Arrangement {
	fn keylines(self, width: f32, spacing: f32, count: usize) -> Option<KeylineList> {
		match self {
			Self::MultiBrowse {
				preferred_item_width,
			} => keylines::multi_browse(
				width,
				preferred_item_width,
				spacing,
				count,
				SMALL_ITEM_SIZES,
			),
			Self::CenteredHero {
				preferred_item_width,
			} => keylines::hero(
				width,
				preferred_item_width,
				spacing,
				count,
				SMALL_ITEM_SIZES,
			),
		}
	}
}

impl Carousel {
	/// A multi-browse carousel, which shows many items at once for quick browsing of smaller
	/// content like album art or photo thumbnails: large items from its start, then a medium and
	/// a small one. Large items are as near `preferred_item_width` as a whole number of items fits
	/// in the carousel, with small ones from 40 to 56 dp and a medium one between.
	pub fn multi_browse(id: impl Into<ElementId>, preferred_item_width: Pixels) -> Self {
		Self::new(id, Arrangement::MultiBrowse {
			preferred_item_width: f32::from(preferred_item_width),
		})
	}

	/// A centered hero carousel, which shows one large item in its middle with a small one at
	/// each side, for content to focus on one at a time. Large items are as near
	/// `preferred_item_width` as fits, or fill what the small ones leave if it is `None`. A
	/// carousel of two items has the large one at its start, and one of a single item that item
	/// alone.
	pub fn centered_hero(id: impl Into<ElementId>, preferred_item_width: Option<Pixels>) -> Self {
		Self::new(id, Arrangement::CenteredHero {
			preferred_item_width: preferred_item_width.map(f32::from),
		})
	}

	fn new(id: impl Into<ElementId>, arrangement: Arrangement) -> Self {
		Self {
			id: id.into(),
			arrangement,
			item_spacing: px(0.),
			items: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// The space between items, 0 by default.
	pub fn item_spacing(mut self, spacing: Pixels) -> Self {
		self.item_spacing = spacing;
		self
	}
}

impl Styled for Carousel {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for Carousel {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for Carousel {}

impl ParentElement for Carousel {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.items.extend(elements);
	}
}

struct Scrolled {
	handle: ScrollHandle,
	offset: Entity<DrivenValue>,
}

impl RenderOnce for Carousel {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let (scrolled, width) = window.with_id(self.id.clone(), |window| {
			let scrolled = window.use_keyed_state("scrolled", cx, |_, cx| {
				let handle = ScrollHandle::new();
				let offset = cx.new(|cx| DrivenValue::scroll_offset(&handle, Axis::Horizontal, cx));
				Scrolled { handle, offset }
			});
			let width = window.use_keyed_state("width", cx, |_, _| LaidOutWidth(None));
			(scrolled, width)
		});
		let spacing = f32::from(self.item_spacing);
		let count = self.items.len();
		let laid_out = width.read(cx).0;
		let Scrolled { handle, offset } = scrolled.read(cx);
		let mut root = div()
			.id(self.id)
			.flex()
			.gap(self.item_spacing)
			.overflow_x_scroll()
			.track_scroll(handle)
			.on_layout(keep_width(width));
		root.style().refine(&self.style);
		root.interactivity().merge(self.interactivity);
		let Some((strategy, width)) = laid_out.and_then(|width| {
			let keylines = self.arrangement.keylines(width, spacing, count)?;
			Some((Strategy::new(keylines, width, spacing), width))
		}) else {
			return root;
		};
		let item_size = strategy.item_size();
		let max_scroll =
			(float(count) * item_size + float(count.saturating_sub(1)) * spacing - width).max(0.);
		let mut snaps: Vec<f32> = (0..count)
			.map(|index| strategy.snap_offset(index, count).clamp(0., max_scroll))
			.collect();
		snaps.dedup_by(|next, kept| *next <= *kept);
		let corner = Theme::global(cx).shapes.extra_large;
		let places = places(&strategy, count, max_scroll);
		root.snap_offsets(snaps).children(
			self.items
				.into_iter()
				.zip(places)
				.map(|(item, places)| slot(item, &places, item_size, corner, offset)),
		)
	}
}

/// Where each of `count` items is drawn at the scroll offsets that the strategy samples, with
/// those that the host can move it straight between left out.
fn places(strategy: &Strategy, count: usize, max_scroll: f32) -> Vec<Vec<(f32, Item)>> {
	let samples = strategy.samples(count, max_scroll);
	let mut places = vec![Vec::with_capacity(samples.len()); count];
	for &scroll in &samples {
		let keylines = strategy.keylines(scroll, max_scroll);
		for (index, item) in places.iter_mut().enumerate() {
			item.push((scroll, strategy.item(&keylines, index, scroll)));
		}
	}
	places.iter().map(|item| straightened(item)).collect()
}

/// `places` without each that is within [`TOLERANCE`] of the straight line between the ones
/// kept on either side of it.
fn straightened(places: &[(f32, Item)]) -> Vec<(f32, Item)> {
	let Some((&last, _)) = places.split_last() else {
		return Vec::new();
	};
	let mut kept = vec![places[0]];
	let mut from = 0;
	for to in 2..places.len() {
		let straight = places[from + 1..to]
			.iter()
			.all(|&between| on_line(places[from], places[to], between));
		if !straight {
			from = to - 1;
			kept.push(places[from]);
		}
	}
	if places.len() > 1 {
		kept.push(last);
	}
	kept
}

fn on_line(from: (f32, Item), to: (f32, Item), between: (f32, Item)) -> bool {
	let fraction = (between.0 - from.0) / (to.0 - from.0);
	let near = |at: fn(Item) -> f32| {
		(keylines::lerp(at(from.1), at(to.1), fraction) - at(between.1)).abs() <= TOLERANCE
	};
	near(|item| item.translation) && near(|item| item.size)
}

/// The place of `item` in the carousel, as wide as a large item, with a mask that `offset` moves
/// to `places` with rounded `corner`s, over the item moved so that the mask shows its middle.
fn slot(
	item: AnyElement, places: &[(f32, Item)], item_size: f32, corner: Pixels,
	offset: &Entity<DrivenValue>,
) -> Div {
	let hidden = |place: &Item| (item_size - place.size) / 2.;
	let mask_left = places
		.iter()
		.map(|(scroll, place)| (*scroll, px(place.translation + hidden(place))));
	let mask_width = places
		.iter()
		.map(|(scroll, place)| (*scroll, px(place.size)));
	let item_left = places
		.iter()
		.map(|(scroll, place)| (*scroll, px(-hidden(place))));
	div()
		.relative()
		.flex_none()
		.w(px(item_size))
		.h_full()
		.child(
			div()
				.absolute()
				.top_0()
				.bottom_0()
				.left_0()
				.overflow_hidden()
				.rounded(corner)
				.bind(offset, Bound::translate_x(mask_left))
				.bind(offset, Bound::width(mask_width))
				.child(
					div()
						.absolute()
						.top_0()
						.bottom_0()
						.left_0()
						.w(px(item_size))
						.bind(offset, Bound::translate_x(item_left))
						.child(item),
				),
		)
}
