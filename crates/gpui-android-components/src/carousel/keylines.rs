// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/carousel/Keylines.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/carousel/KeylineList.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/carousel/Arrangement.kt`.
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

//! Keylines: the places along a carousel where an item is shown at a given size, for the
//! multi-browse and the hero arrangements.

use std::ops::RangeInclusive;

/// `CarouselDefaults.AnchorSize`: the size of the keylines just out of sight at each end.
const ANCHOR_SIZE: f32 = 10.;

/// A place along a carousel, where an item whose center is at `unadjusted_offset` in the carousel
/// laid out end to end, every item at the focal size, has its center at `offset` and is `size`
/// long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Keyline {
	pub(super) size: f32,
	pub(super) offset: f32,
	pub(super) unadjusted_offset: f32,
	/// Whether an item here is shown whole.
	pub(super) focal: bool,
	/// Whether the keyline stays at its end of the carousel as the others shift.
	pub(super) anchor: bool,
	/// Whether the other keylines were placed from this one.
	pub(super) pivot: bool,
	/// How far an item here reaches past an edge of the carousel, when it is partly in sight.
	pub(super) cutoff: f32,
}

impl Keyline {
	pub(super) fn lerp(self, to: Self, fraction: f32) -> Self {
		let half = fraction < 0.5;
		Self {
			size: lerp(self.size, to.size, fraction),
			offset: lerp(self.offset, to.offset, fraction),
			unadjusted_offset: lerp(self.unadjusted_offset, to.unadjusted_offset, fraction),
			focal: if half { self.focal } else { to.focal },
			anchor: if half { self.anchor } else { to.anchor },
			pivot: if half { self.pivot } else { to.pivot },
			cutoff: lerp(self.cutoff, to.cutoff, fraction),
		}
	}
}

/// Keylines from the start of a carousel to its end, of which at least one is focal and one is
/// the pivot.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct KeylineList(Vec<Keyline>);

impl KeylineList {
	pub(super) fn keylines(&self) -> &[Keyline] {
		&self.0
	}

	pub(super) fn pivot_index(&self) -> usize {
		self.index_of(|keyline| keyline.pivot)
	}

	pub(super) fn first_non_anchor_index(&self) -> usize {
		self.index_of(|keyline| !keyline.anchor)
	}

	pub(super) fn last_non_anchor_index(&self) -> usize {
		self.last_index_of(|keyline| !keyline.anchor)
	}

	pub(super) fn first_focal_index(&self) -> usize {
		self.index_of(|keyline| keyline.focal)
	}

	pub(super) fn last_focal_index(&self) -> usize {
		self.last_index_of(|keyline| keyline.focal)
	}

	pub(super) fn first_focal(&self) -> Keyline {
		self.0[self.first_focal_index()]
	}

	pub(super) fn last_focal(&self) -> Keyline {
		self.0[self.last_focal_index()]
	}

	pub(super) fn focal_count(&self) -> usize {
		self.last_focal_index() - self.first_focal_index() + 1
	}

	/// Whether the first focal item starts in sight and no keyline but an anchor is before it, so
	/// that the focal range cannot shift any nearer the start.
	pub(super) fn first_focal_at_start(&self) -> bool {
		let first = self.first_focal();
		first.offset - first.size / 2. >= 0.
			&& self.first_focal_index() == self.first_non_anchor_index()
	}

	/// Whether the last focal item ends in sight and no keyline but an anchor is after it, so that
	/// the focal range cannot shift any nearer the end of a carousel `size` long.
	pub(super) fn last_focal_at_end(&self, size: f32) -> bool {
		let last = self.last_focal();
		last.offset + last.size / 2. <= size
			&& self.last_focal_index() == self.last_non_anchor_index()
	}

	/// The first index from the last focal keyline on of a keyline `size` long, or the last index.
	pub(super) fn first_index_after_focal_range_with_size(&self, size: f32) -> usize {
		(self.last_focal_index()..self.0.len())
			.find(|&index| same(self.0[index].size, size))
			.unwrap_or(self.0.len() - 1)
	}

	/// The last index before the first focal keyline of a keyline `size` long, or 0.
	pub(super) fn last_index_before_focal_range_with_size(&self, size: f32) -> usize {
		(0..self.first_focal_index())
			.rev()
			.find(|&index| same(self.0[index].size, size))
			.unwrap_or(0)
	}

	/// The last keyline before `unadjusted_offset`, or the first.
	pub(super) fn keyline_before(&self, unadjusted_offset: f32) -> Keyline {
		self.0
			.iter()
			.rev()
			.find(|keyline| keyline.unadjusted_offset < unadjusted_offset)
			.copied()
			.unwrap_or(self.0[0])
	}

	/// The first keyline at or after `unadjusted_offset`, or the last.
	pub(super) fn keyline_after(&self, unadjusted_offset: f32) -> Keyline {
		self.0
			.iter()
			.find(|keyline| keyline.unadjusted_offset >= unadjusted_offset)
			.copied()
			.unwrap_or(self.0[self.0.len() - 1])
	}

	/// Each keyline `fraction` of the way to the one at its index in `to`, which has as many.
	pub(super) fn lerp(&self, to: &Self, fraction: f32) -> Self {
		Self(
			self.0
				.iter()
				.zip(&to.0)
				.map(|(from, to)| from.lerp(*to, fraction))
				.collect(),
		)
	}

	/// The keylines with the one at `from` moved to `to`, and the pivot moved one keyline
	/// towards where the moved one came from.
	pub(super) fn moved(&self, from: usize, to: usize, size: f32, spacing: f32) -> Self {
		let mut sizes: Vec<Size> = self
			.0
			.iter()
			.map(|keyline| Size {
				size: keyline.size,
				anchor: keyline.anchor,
			})
			.collect();
		let moved = sizes.remove(from);
		sizes.insert(to, moved);
		let pivot = self.0[self.pivot_index()];
		let shift = self.0[from].size - self.0[from].cutoff + spacing;
		let (index, offset) = if from > to {
			(self.pivot_index() + 1, pivot.offset + shift)
		} else {
			(self.pivot_index() - 1, pivot.offset - shift)
		};
		Self::pivoted(&sizes, size, spacing, index, offset)
	}

	fn index_of(&self, which: impl Fn(&Keyline) -> bool) -> usize {
		self.0
			.iter()
			.position(which)
			.expect("a keyline list has a pivot, a focal keyline and one that is not an anchor")
	}

	fn last_index_of(&self, which: impl Fn(&Keyline) -> bool) -> usize {
		self.0
			.iter()
			.rposition(which)
			.expect("a keyline list has a focal keyline and one that is not an anchor")
	}

	/// The keylines of `sizes`, in their order, with the first focal one placed where
	/// `alignment` puts it in a carousel `size` long.
	fn aligned(sizes: &[Size], size: f32, spacing: f32, alignment: Alignment) -> Self {
		let (first, last, focal) = focal_range(sizes);
		let pivot_offset = match alignment {
			Alignment::Start => focal / 2.,
			Alignment::Center => {
				let between = last - first;
				let split = if spacing == 0. || between % 2 == 0 {
					0.
				} else {
					spacing / 2.
				};
				size / 2. - focal / 2. * float(between) - split - float(between / 2) * spacing
			}
		};
		Self::pivoted(sizes, size, spacing, first, pivot_offset)
	}

	/// The keylines of `sizes`, in their order, placed from the one at `pivot`, whose center is
	/// at `pivot_offset` in a carousel `size` long.
	fn pivoted(sizes: &[Size], size: f32, spacing: f32, pivot: usize, pivot_offset: f32) -> Self {
		let (first, last, focal) = focal_range(sizes);
		let focal_range = first..=last;
		let pivot_size = sizes[pivot].size;
		let pivot_cutoff = if cut_off_at_start(pivot_size, pivot_offset) {
			pivot_offset - pivot_size / 2.
		} else if cut_off_at_end(pivot_size, pivot_offset, size) {
			pivot_offset + pivot_size / 2. - size
		} else {
			0.
		};
		let mut keylines = vec![Keyline {
			size: pivot_size,
			offset: pivot_offset,
			unadjusted_offset: pivot_offset,
			focal: focal_range.contains(&pivot),
			anchor: sizes[pivot].anchor,
			pivot: true,
			cutoff: pivot_cutoff,
		}];

		let mut offset = pivot_offset - focal / 2. - spacing;
		let mut unadjusted = pivot_offset - focal / 2. - spacing;
		for index in (0..pivot).rev() {
			let Size { size: own, anchor } = sizes[index];
			let center = offset - own / 2.;
			let cutoff = if cut_off_at_start(own, center) {
				(center - own / 2.).abs()
			} else {
				0.
			};
			keylines.insert(0, Keyline {
				size: own,
				offset: center,
				unadjusted_offset: unadjusted - focal / 2.,
				focal: focal_range.contains(&index),
				anchor,
				pivot: false,
				cutoff,
			});
			offset -= own + spacing;
			unadjusted -= focal + spacing;
		}

		offset = pivot_offset + focal / 2. + spacing;
		unadjusted = pivot_offset + focal / 2. + spacing;
		for (index, &Size { size: own, anchor }) in sizes.iter().enumerate().skip(pivot + 1) {
			let center = offset + own / 2.;
			let cutoff = if cut_off_at_end(own, center, size) {
				center + own / 2. - size
			} else {
				0.
			};
			keylines.push(Keyline {
				size: own,
				offset: center,
				unadjusted_offset: unadjusted + focal / 2.,
				focal: focal_range.contains(&index),
				anchor,
				pivot: false,
				cutoff,
			});
			offset += own + spacing;
			unadjusted += focal + spacing;
		}
		Self(keylines)
	}
}

#[derive(Clone, Copy, Debug)]
struct Size {
	size: f32,
	anchor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alignment {
	Start,
	Center,
}

/// The keylines of a multi-browse carousel `size` long with `item_count` items, large ones as near
/// `preferred_item_size` as fits with medium and small ones from `small_sizes`, or none if the
/// carousel or its items have no size.
pub(super) fn multi_browse(
	size: f32, preferred_item_size: f32, spacing: f32, item_count: usize,
	small_sizes: RangeInclusive<f32>,
) -> Option<KeylineList> {
	if size == 0. || preferred_item_size == 0. {
		return None;
	}
	let (min_small, max_small) = (*small_sizes.start(), *small_sizes.end());
	let large = preferred_item_size.min(size);
	let small = (large / 3.).clamp(min_small, max_small);
	let targets = Targets {
		small,
		small_sizes,
		medium: f32::midpoint(large, small),
		large,
	};
	let small_counts: &[usize] = if size < min_small * 2. { &[0] } else { &[1] };
	let medium_counts = [1, 0];
	let min_large_space = size - targets.medium - max_small * float(small_counts[0]);
	let large_counts = large_counts(min_large_space, size, large);
	let mut arrangement = Arrangement::lowest_cost(
		size,
		spacing,
		&targets,
		small_counts,
		&medium_counts,
		&large_counts,
	)?;
	if arrangement.item_count() > item_count {
		let mut small_count = arrangement.small_count;
		let mut medium_count = arrangement.medium_count;
		for _ in item_count..arrangement.item_count() {
			if small_count > 0 {
				small_count -= 1;
			} else if medium_count > 1 {
				medium_count -= 1;
			}
		}
		arrangement = Arrangement::lowest_cost(
			size,
			spacing,
			&targets,
			&[small_count],
			&[medium_count],
			&large_counts,
		)?;
	}
	Some(start_aligned(size, spacing, &arrangement))
}

/// The keylines of a hero carousel `size` long with `item_count` items, with one large item in
/// the middle and a small one at each side if there are three items or more, and otherwise one
/// large at the start with a small one after it if there are two. Large items are as near
/// `preferred_item_size` as fits, or fill what the small ones leave if it is `None`.
pub(super) fn hero(
	size: f32, preferred_item_size: Option<f32>, spacing: f32, item_count: usize,
	small_sizes: RangeInclusive<f32>,
) -> Option<KeylineList> {
	if size == 0. {
		return None;
	}
	let (min_small, max_small) = (*small_sizes.start(), *small_sizes.end());
	let centered = item_count >= 3;
	let mut small_count = match item_count {
		0 | 1 => 0,
		2 => 1,
		_ => 2,
	};
	let large = preferred_item_size.unwrap_or(size).min(size);
	let targets = Targets {
		small: (large / 3.).clamp(min_small, max_small),
		small_sizes,
		medium: 0.,
		large,
	};
	if size < min_small * float(small_count) + min_small * 1.25 {
		small_count = 0;
	}
	let large_counts = large_counts(size - min_small * float(small_count), size, large);
	let arrangement =
		Arrangement::lowest_cost(size, spacing, &targets, &[small_count], &[0], &large_counts)?;
	Some(if centered && item_count >= arrangement.item_count() {
		let mut sizes = vec![anchor()];
		sizes.extend(arrangement.sizes(arrangement.small_count / 2, Arrangement::small));
		sizes.extend(arrangement.sizes(arrangement.large_count, Arrangement::large));
		sizes.extend(arrangement.sizes(arrangement.small_count / 2, Arrangement::small));
		sizes.push(anchor());
		KeylineList::aligned(&sizes, size, spacing, Alignment::Center)
	} else {
		start_aligned(size, spacing, &arrangement)
	})
}

/// The keylines of `arrangement` from the start of a carousel `size` long: an anchor, the large
/// items, the medium ones, the small ones and an anchor.
fn start_aligned(size: f32, spacing: f32, arrangement: &Arrangement) -> KeylineList {
	let mut sizes = vec![anchor()];
	sizes.extend(arrangement.sizes(arrangement.large_count, Arrangement::large));
	sizes.extend(arrangement.sizes(arrangement.medium_count, Arrangement::medium));
	sizes.extend(arrangement.sizes(arrangement.small_count, Arrangement::small));
	sizes.push(anchor());
	KeylineList::aligned(&sizes, size, spacing, Alignment::Start)
}

fn anchor() -> Size {
	Size {
		size: ANCHOR_SIZE,
		anchor: true,
	}
}

/// The counts of large items to try, most first: from as many as `size` takes of `large` ones,
/// rounded up, to as many as `min_space` takes, rounded down, and at least 1.
fn large_counts(min_space: f32, size: f32, large: f32) -> Vec<usize> {
	let min = count(min_space / large).max(1);
	let max = count((size / large).ceil());
	(min..=max).rev().collect()
}

/// The first and the last index of the focal sizes of `sizes`, the first largest of those that
/// are not anchors and those of its size right after it, and their size.
fn focal_range(sizes: &[Size]) -> (usize, usize, f32) {
	let mut first = 0;
	let mut focal = 0.;
	for (index, size) in sizes.iter().enumerate() {
		if !size.anchor && size.size > focal {
			first = index;
			focal = size.size;
		}
	}
	let last = first
		+ sizes[first + 1..]
			.iter()
			.take_while(|size| same(size.size, focal))
			.count();
	(first, last, focal)
}

fn cut_off_at_start(size: f32, offset: f32) -> bool {
	offset - size / 2. < 0. && offset + size / 2. > 0.
}

fn cut_off_at_end(size: f32, offset: f32, carousel: f32) -> bool {
	offset - size / 2. < carousel && offset + size / 2. > carousel
}

#[derive(Clone, Debug)]
struct Targets {
	small: f32,
	small_sizes: RangeInclusive<f32>,
	medium: f32,
	large: f32,
}

#[derive(Clone, Copy, Debug)]
struct Arrangement {
	/// How near the top of the order of counts tried this one is, from 1.
	priority: usize,
	small: f32,
	small_count: usize,
	medium: f32,
	medium_count: usize,
	large: f32,
	large_count: usize,
}

impl Arrangement {
	/// The share of a medium item's size by which it can grow or shrink to fit large items nearer
	/// their target.
	const MEDIUM_FLEX: f32 = 0.1;

	/// Of each count of large items, then of medium ones, then of small ones, the arrangement fit
	/// into `space` that changes the large items' size least for its priority.
	fn lowest_cost(
		space: f32, spacing: f32, targets: &Targets, small_counts: &[usize],
		medium_counts: &[usize], large_counts: &[usize],
	) -> Option<Self> {
		let mut lowest: Option<Self> = None;
		let mut priority = 1;
		for &large_count in large_counts {
			for &medium_count in medium_counts {
				for &small_count in small_counts {
					let counts = [small_count, medium_count, large_count];
					let arrangement = Self::fit(priority, space, spacing, targets, counts);
					let cost = arrangement.cost(targets.large);
					if lowest.is_none_or(|lowest| cost < lowest.cost(targets.large)) {
						lowest = Some(arrangement);
						if cost == 0. {
							return lowest;
						}
					}
					priority += 1;
				}
			}
		}
		lowest
	}

	/// The arrangement of `counts` of small, medium and large items fit into `space`, small items
	/// changed first within their sizes, then large ones, with medium ones halfway between, and
	/// then medium ones within their flex to bring large ones back nearer their target.
	fn fit(
		priority: usize, space: f32, spacing: f32, targets: &Targets,
		[small_count, medium_count, large_count]: [usize; 3],
	) -> Self {
		let (min_small, max_small) = (*targets.small_sizes.start(), *targets.small_sizes.end());
		let count = small_count + medium_count + large_count;
		let space = space - float(count.saturating_sub(1)) * spacing;
		let mut small = targets.small.clamp(min_small, max_small);
		let taken = targets.large * float(large_count)
			+ targets.medium * float(medium_count)
			+ small * float(small_count);
		let delta = space - taken;
		if small_count > 0 && delta > 0. {
			small += (delta / float(small_count)).min(max_small - small);
		} else if small_count > 0 && delta < 0. {
			small += (delta / float(small_count)).max(min_small - small);
		}
		if small_count == 0 {
			small = 0.;
		}
		let (small_count_f, medium_count_f, large_count_f) =
			(float(small_count), float(medium_count), float(large_count));
		let mut large = (space - (small_count_f + medium_count_f / 2.) * small)
			/ (large_count_f + medium_count_f / 2.);
		let mut medium = f32::midpoint(large, small);
		if medium_count > 0 && !same(large, targets.large) {
			let adjustment = (targets.large - large) * large_count_f;
			let flex = medium * Self::MEDIUM_FLEX * medium_count_f;
			let distribute = adjustment.abs().min(flex);
			if adjustment > 0. {
				medium -= distribute / medium_count_f;
				large += distribute / large_count_f;
			} else {
				medium += distribute / medium_count_f;
				large -= distribute / large_count_f;
			}
		}
		Self {
			priority,
			small,
			small_count,
			medium,
			medium_count,
			large,
			large_count,
		}
	}

	fn valid(&self) -> bool {
		if self.large_count > 0 && self.small_count > 0 && self.medium_count > 0 {
			self.large > self.medium && self.medium > self.small
		} else if self.large_count > 0 && self.small_count > 0 {
			self.large > self.small
		} else {
			true
		}
	}

	fn cost(&self, target: f32) -> f32 {
		if self.valid() {
			(target - self.large).abs() * float(self.priority)
		} else {
			f32::MAX
		}
	}

	fn item_count(&self) -> usize {
		self.large_count + self.medium_count + self.small_count
	}

	fn small(&self) -> f32 {
		self.small
	}

	fn medium(&self) -> f32 {
		self.medium
	}

	fn large(&self) -> f32 {
		self.large
	}

	fn sizes(&self, count: usize, size: fn(&Self) -> f32) -> impl Iterator<Item = Size> {
		let size = size(self);
		(0..count).map(move |_| Size {
			size,
			anchor: false,
		})
	}
}

/// Whether two sizes are the same number, as upstream compares them.
#[expect(
	clippy::float_cmp,
	reason = "upstream compares sizes that are copied from one keyline to another to the bit"
)]
fn same(a: f32, b: f32) -> bool {
	a == b
}

pub(super) fn lerp(from: f32, to: f32, fraction: f32) -> f32 {
	from + (to - from) * fraction
}

#[expect(
	clippy::cast_precision_loss,
	reason = "counts of items and keylines are far below 2^24"
)]
pub(super) fn float(count: usize) -> f32 {
	count as f32
}

#[expect(
	clippy::cast_possible_truncation,
	clippy::cast_sign_loss,
	reason = "a whole number of items, which saturates at 0 below it"
)]
fn count(whole: f32) -> usize {
	whole.floor() as usize
}

#[cfg(test)]
mod tests {
	use super::*;

	const SMALL: RangeInclusive<f32> = 40.0..=56.;

	#[test]
	fn a_multi_browse_carousel_fills_its_width_with_large_items_a_medium_and_a_small_one() {
		let keylines = multi_browse(412., 186., 8., 10, SMALL).expect("the carousel has a size");
		let shown: Vec<f32> = keylines
			.keylines()
			.iter()
			.map(|keyline| keyline.size)
			.collect();
		let in_sight = &shown[1..shown.len() - 1];
		let taken: f32 = in_sight.iter().sum::<f32>() + 8. * float(in_sight.len() - 1);
		assert!((taken - 412.).abs() < 0.01, "{shown:?} fill 412: {taken}");
		assert!(
			in_sight.windows(2).all(|pair| pair[0] >= pair[1]),
			"{shown:?} shrink to the end"
		);
		assert_eq!(keylines.first_focal_index(), 1);
		assert!(keylines.first_focal_at_start());
	}

	#[test]
	fn a_multi_browse_carousel_of_fewer_items_than_its_arrangement_drops_its_small_item() {
		let keylines = multi_browse(412., 186., 8., 2, SMALL).expect("the carousel has a size");
		let non_anchors = keylines
			.keylines()
			.iter()
			.filter(|keyline| !keyline.anchor)
			.count();
		assert_eq!(non_anchors, 2);
	}

	#[test]
	fn a_hero_carousel_of_three_items_centers_a_large_one_between_two_small_ones() {
		let keylines = hero(412., None, 8., 3, SMALL).expect("the carousel has a size");
		let [before, small, large, after_small, after] = keylines.keylines() else {
			panic!("{keylines:?} are an anchor, small, large, small and an anchor");
		};
		assert!(before.anchor && after.anchor);
		assert!(large.focal && !small.focal && !after_small.focal);
		assert!(
			(large.offset - 206.).abs() < 0.01,
			"{large:?} is in the middle"
		);
		assert!((small.size - after_small.size).abs() < 0.01);
	}

	#[test]
	fn a_carousel_with_no_width_has_no_keylines() {
		assert_eq!(multi_browse(0., 186., 8., 10, SMALL), None);
		assert_eq!(hero(0., None, 8., 10, SMALL), None);
	}
}
