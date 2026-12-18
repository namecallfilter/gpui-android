// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/carousel/Strategy.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/carousel/KeylineSnapPosition.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/carousel/Carousel.kt`.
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

//! How a carousel's keylines shift as it scrolls to its ends, where it settles for each item, and
//! where and how large each item is shown at a scroll offset.

use std::borrow::Cow;

use super::keylines::{Keyline, KeylineList, float, lerp};

/// How far apart, in dp, the scroll offsets where the keylines shift are sampled.
const SAMPLE: f32 = 2.;
/// How near, in dp, two sampled scroll offsets are taken for one.
const SAME: f32 = 0.001;

/// A carousel's keylines at rest, and the steps that shift its focal range to its start and to
/// its end, one keyline at a time, so that every item is focal somewhere.
#[derive(Debug)]
pub(super) struct Strategy {
	default: KeylineList,
	/// From the default keylines to those with the focal range at the start.
	start_steps: Vec<KeylineList>,
	/// From the default keylines to those with the focal range at the end.
	end_steps: Vec<KeylineList>,
	spacing: f32,
	/// How far the carousel scrolls through the start steps, and the share of it at each step.
	start_shift: f32,
	start_points: Vec<f32>,
	end_shift: f32,
	end_points: Vec<f32>,
}

impl Strategy {
	pub(super) fn new(default: KeylineList, size: f32, spacing: f32) -> Self {
		let start_steps = start_steps(&default, size, spacing);
		let end_steps = end_steps(&default, size, spacing);
		let start_shift = start_steps.last().map_or(0., |shifted| {
			(first(shifted).unadjusted_offset - first(&default).unadjusted_offset).max(0.)
		});
		let end_shift = end_steps.last().map_or(0., |shifted| {
			(last(&default).unadjusted_offset - last(shifted).unadjusted_offset).max(0.)
		});
		let start_points = points(start_shift, &start_steps, |from, to| {
			first(to).unadjusted_offset - first(from).unadjusted_offset
		});
		let end_points = points(end_shift, &end_steps, |from, to| {
			last(from).unadjusted_offset - last(to).unadjusted_offset
		});
		Self {
			default,
			start_steps,
			end_steps,
			spacing,
			start_shift,
			start_points,
			end_shift,
			end_points,
		}
	}

	pub(super) fn item_size(&self) -> f32 {
		self.default.first_focal().size
	}

	pub(super) fn pitch(&self) -> f32 {
		self.item_size() + self.spacing
	}

	/// Where the scroll offsets at which the keylines shift start and end: the carousel shifts to
	/// its start below the first, and to its end above the second, of `max_scroll`.
	fn shifts(&self, max_scroll: f32) -> (f32, f32) {
		(self.start_shift, (max_scroll - self.end_shift).max(0.))
	}

	/// The scroll offsets, from 0 to `max_scroll`, at which to place `count` items for the host to
	/// move them straight between: every [`SAMPLE`] dp where the keylines shift, as an item's place
	/// curves there, where they shift from one step to the next, and where an item's center
	/// crosses a keyline in between, where its place turns.
	pub(super) fn samples(&self, count: usize, max_scroll: f32) -> Vec<f32> {
		let (start, end) = self.shifts(max_scroll);
		let mut samples = vec![0., max_scroll, start.min(max_scroll), end];
		samples.extend(
			self.start_points
				.iter()
				.map(|point| (start * (1. - point)).min(max_scroll)),
		);
		samples.extend(
			self.end_points
				.iter()
				.map(|point| end + (max_scroll - end) * point),
		);
		let mut shifted = |from: f32, to: f32| {
			let mut scroll = from;
			while scroll < to {
				samples.push(scroll);
				scroll += SAMPLE;
			}
		};
		shifted(0., start.min(max_scroll));
		shifted(end, max_scroll);
		for index in 0..count {
			let center = float(index) * self.pitch() + self.item_size() / 2.;
			for keyline in self.default.keylines() {
				let scroll = center - keyline.unadjusted_offset;
				if (start..=end).contains(&scroll) {
					samples.push(scroll);
				}
			}
		}
		samples.sort_by(f32::total_cmp);
		samples.dedup_by(|next, kept| *next - *kept < SAME);
		samples
	}

	pub(super) fn keylines(&self, scroll: f32, max_scroll: f32) -> Cow<'_, KeylineList> {
		let scroll = scroll.max(0.);
		let (start_shift, end_shift) = self.shifts(max_scroll);
		if (start_shift..=end_shift).contains(&scroll) {
			return Cow::Borrowed(&self.default);
		}
		let at_end = scroll > end_shift;
		let (interpolation, points, steps) = if at_end {
			let interpolation = lerp_between(0., 1., end_shift, max_scroll, scroll);
			// Shifting to the end from the start of the carousel goes from the last start step to
			// the last end step, past the default keylines.
			let steps: Cow<'_, [KeylineList]> =
				if end_shift < 0.01 && self.start_steps.len() == 2 && self.end_steps.len() == 2 {
					Cow::Owned(vec![self.start_steps[1].clone(), self.end_steps[1].clone()])
				} else {
					Cow::Borrowed(&self.end_steps)
				};
			(interpolation, &self.end_points, steps)
		} else {
			let interpolation = lerp_between(1., 0., 0., start_shift, scroll);
			(
				interpolation,
				&self.start_points,
				Cow::Borrowed(&self.start_steps[..]),
			)
		};
		for (index, pair) in points.windows(2).enumerate() {
			let [lower, upper] = [pair[0], pair[1]];
			if interpolation <= upper {
				let fraction = lerp_between(0., 1., lower, upper, interpolation);
				return Cow::Owned(steps[index].lerp(&steps[index + 1], fraction));
			}
		}
		Cow::Owned(steps[0].clone())
	}

	/// How far a carousel of `count` items scrolls for item `index` to be focal: from where the
	/// default keylines, or the start or the end step that the item is focal at, put its start.
	pub(super) fn snap_offset(&self, index: usize, count: usize) -> f32 {
		let focal_start = |keylines: &KeylineList, last: bool| {
			let keyline = if last {
				keylines.last_focal()
			} else {
				keylines.first_focal()
			};
			keyline.unadjusted_offset - self.item_size() / 2.
		};
		let mut offset = focal_start(&self.default, false);
		let start_last = self.start_steps.len() - 1;
		if index <= start_last {
			offset = focal_start(&self.start_steps[start_last - index], false);
		}
		let end_last = self.end_steps.len() - 1;
		if index + end_last + 1 >= count && count > self.default.focal_count() {
			let step = end_last.saturating_sub(count - 1 - index);
			offset = focal_start(&self.end_steps[step], true);
		}
		float(index) * self.pitch() - offset
	}

	pub(super) fn item(&self, keylines: &KeylineList, index: usize, scroll: f32) -> Item {
		let item_size = self.item_size();
		let center = float(index) * self.pitch() + item_size / 2. - scroll;
		let before = keylines.keyline_before(center);
		let after = keylines.keyline_after(center);
		let out_of_bounds = before == after;
		let progress = if out_of_bounds {
			1.
		} else {
			(center - before.unadjusted_offset)
				/ (after.unadjusted_offset - before.unadjusted_offset)
		};
		let keyline = before.lerp(after, progress);
		let mut translation = keyline.offset - center;
		if out_of_bounds {
			// Upstream's, which adds a distance divided by a size.
			translation += (center - keyline.unadjusted_offset) / keyline.size;
		}
		Item {
			translation,
			size: keyline.size,
		}
	}
}

/// How far an item is drawn from where it is laid out, and the size of the middle of it that is
/// shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Item {
	pub(super) translation: f32,
	pub(super) size: f32,
}

fn first(keylines: &KeylineList) -> Keyline {
	keylines.keylines()[0]
}

fn last(keylines: &KeylineList) -> Keyline {
	*keylines
		.keylines()
		.last()
		.expect("a keyline list has keylines")
}

/// The steps from `default` that move the keyline at the start of the focal range after it, one
/// at a time, until the first focal keyline is at the start of a carousel `size` long.
fn start_steps(default: &KeylineList, size: f32, spacing: f32) -> Vec<KeylineList> {
	let mut steps = vec![default.clone()];
	if default.first_focal_at_start() {
		return steps;
	}
	let start = default.first_non_anchor_index();
	let count = default.first_focal_index().saturating_sub(start);
	if count == 0 {
		if default.first_focal().cutoff > 0. {
			steps.push(default.moved(0, 0, size, spacing));
		}
		return steps;
	}
	let keylines = default.keylines();
	for step in 0..count {
		let previous = steps
			.last()
			.expect("the steps start with the default keylines");
		let original = start + step;
		let to = if original > 0 {
			previous.first_index_after_focal_range_with_size(keylines[original - 1].size) - 1
		} else {
			keylines.len() - 1
		};
		let next = previous.moved(start, to, size, spacing);
		steps.push(next);
	}
	steps
}

/// The steps from `default` that move the keyline at the end of the focal range before it, one
/// at a time, until the last focal keyline is at the end of a carousel `size` long.
fn end_steps(default: &KeylineList, size: f32, spacing: f32) -> Vec<KeylineList> {
	let mut steps = vec![default.clone()];
	if default.last_focal_at_end(size) {
		return steps;
	}
	let start = default.last_focal_index();
	let end = default.last_non_anchor_index();
	let count = end.saturating_sub(start);
	if count == 0 {
		if default.last_focal().cutoff > 0. {
			steps.push(default.moved(0, 0, size, spacing));
		}
		return steps;
	}
	let keylines = default.keylines();
	for step in 0..count {
		let previous = steps
			.last()
			.expect("the steps start with the default keylines");
		let original = end - step;
		let to = if original < keylines.len() - 1 {
			previous.last_index_before_focal_range_with_size(keylines[original + 1].size) + 1
		} else {
			0
		};
		let next = previous.moved(end, to, size, spacing);
		steps.push(next);
	}
	steps
}

/// The share of `shift` scrolled by each of `steps`, from 0 at the first to 1 at the last, with
/// `shifted` how far the keylines shift from one step to the next.
fn points(
	shift: f32, steps: &[KeylineList], shifted: impl Fn(&KeylineList, &KeylineList) -> f32,
) -> Vec<f32> {
	let mut points = vec![0.];
	if shift == 0. {
		return points;
	}
	for index in 1..steps.len() {
		let point = if index == steps.len() - 1 {
			1.
		} else {
			points[index - 1] + shifted(&steps[index - 1], &steps[index]) / shift
		};
		points.push(point);
	}
	points
}

fn lerp_between(
	output_min: f32, output_max: f32, input_min: f32, input_max: f32, value: f32,
) -> f32 {
	if value <= input_min {
		output_min
	} else if value >= input_max {
		output_max
	} else {
		lerp(
			output_min,
			output_max,
			(value - input_min) / (input_max - input_min),
		)
	}
}

#[cfg(test)]
mod tests {
	use std::ops::RangeInclusive;

	use super::*;
	use crate::carousel::keylines;

	const SMALL: RangeInclusive<f32> = 40.0..=56.;
	const WIDTH: f32 = 412.;
	const SPACING: f32 = 8.;
	const COUNT: usize = 10;

	/// Where the center of each item is shown, and how large, with the carousel settled at it.
	fn settled(keylines: KeylineList) -> Vec<(f32, f32)> {
		let strategy = Strategy::new(keylines, WIDTH, SPACING);
		let max_scroll = float(COUNT) * strategy.pitch() - SPACING - WIDTH;
		(0..COUNT)
			.map(|index| {
				let scroll = strategy.snap_offset(index, COUNT).clamp(0., max_scroll);
				let item = strategy.item(&strategy.keylines(scroll, max_scroll), index, scroll);
				let laid_out = float(index) * strategy.pitch() + strategy.item_size() / 2. - scroll;
				(laid_out + item.translation, item.size)
			})
			.collect()
	}

	fn assert_near(actual: f32, expected: f32, what: &str) {
		assert!(
			(actual - expected).abs() < 0.01,
			"{what}: {actual}, not {expected}"
		);
	}

	#[test]
	fn each_item_of_a_multi_browse_carousel_settles_large_from_its_start_to_its_end() {
		let keylines = keylines::multi_browse(WIDTH, 186., SPACING, COUNT, SMALL)
			.expect("the carousel has a size");
		let large = keylines.first_focal().size;
		let settled = settled(keylines);
		for (index, &(_, size)) in settled.iter().enumerate() {
			assert_near(size, large, &format!("the size of item {index} settled at"));
		}
		assert_near(settled[0].0, large / 2., "the center of the first item");
		assert_near(
			settled[COUNT - 1].0,
			WIDTH - large / 2.,
			"the center of the last item",
		);
	}

	#[test]
	fn each_item_of_a_centered_hero_carousel_but_its_ends_settles_large_in_its_middle() {
		let keylines =
			keylines::hero(WIDTH, None, SPACING, COUNT, SMALL).expect("the carousel has a size");
		let large = keylines.first_focal().size;
		let settled = settled(keylines);
		for (index, &(_, size)) in settled.iter().enumerate() {
			assert_near(size, large, &format!("the size of item {index} settled at"));
		}
		for (index, &(center, _)) in settled.iter().enumerate().take(COUNT - 1).skip(1) {
			assert_near(center, WIDTH / 2., &format!("the center of item {index}"));
		}
		assert_near(settled[0].0, large / 2., "the center of the first item");
		assert_near(
			settled[COUNT - 1].0,
			WIDTH - large / 2.,
			"the center of the last item",
		);
	}

	#[test]
	fn the_host_is_given_the_offsets_where_the_keylines_shift_from_one_step_to_the_next() {
		let (width, spacing, count) = (360., 0., 3);
		let keylines = keylines::multi_browse(width, 186., spacing, count, SMALL)
			.expect("the carousel has a size");
		let strategy = Strategy::new(keylines, width, spacing);
		let max_scroll = float(count) * strategy.pitch() - spacing - width;
		let samples = strategy.samples(count, max_scroll);
		for index in 0..count {
			let settled = strategy.snap_offset(index, count).clamp(0., max_scroll);
			assert!(
				samples
					.iter()
					.any(|&sample| (sample - settled).abs() < SAME),
				"item {index} settles at {settled}, not in {samples:?}"
			);
		}
	}
}
