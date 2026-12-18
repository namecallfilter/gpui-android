// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Cubic.kt`.
//
// Copyright 2022 The Android Open Source Project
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

//! The cubic Bézier curves that outlines are made of.

use gpui::{Bounds, Point, point};

use super::point::{DISTANCE_EPSILON, PointExt};

/// A cubic Bézier curve from `anchor0` to `anchor1`, which `control0` and `control1` pull
/// towards themselves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cubic {
	pub(super) anchor0: Point<f32>,
	pub(super) control0: Point<f32>,
	pub(super) control1: Point<f32>,
	pub(super) anchor1: Point<f32>,
}

impl Cubic {
	/// A straight line from `from` to `to`, with its controls a third and two thirds of the way.
	pub(super) fn straight_line(from: Point<f32>, to: Point<f32>) -> Self {
		Self {
			anchor0: from,
			control0: from.interpolate(to, 1. / 3.),
			control1: from.interpolate(to, 2. / 3.),
			anchor1: to,
		}
	}

	/// About the shorter arc around `center` from `from` to `to`, which are taken to be as far
	/// from it, or a straight line where they are about the same point.
	pub(super) fn circular_arc(center: Point<f32>, from: Point<f32>, to: Point<f32>) -> Self {
		let from_direction = (from - center).direction();
		let to_direction = (to - center).direction();
		let rotated_from = from_direction.rotate90();
		let rotated_to = to_direction.rotate90();
		let clockwise = rotated_from.dot(to - center) >= 0.;
		let cosa = from_direction.dot(to_direction);
		if cosa > 0.999 {
			return Self::straight_line(from, to);
		}
		let k = (from - center).distance() * 4. / 3.
			* ((2. * (1. - cosa)).sqrt() - (1. - cosa * cosa).sqrt())
			/ (1. - cosa)
			* if clockwise { 1. } else { -1. };
		Self {
			anchor0: from,
			control0: from + rotated_from * k,
			control1: to - rotated_to * k,
			anchor1: to,
		}
	}

	pub(super) fn empty(at: Point<f32>) -> Self {
		Self {
			anchor0: at,
			control0: at,
			control1: at,
			anchor1: at,
		}
	}

	pub(super) fn point_on_curve(&self, t: f32) -> Point<f32> {
		let u = 1. - t;
		let along = |anchor0: f32, control0: f32, control1: f32, anchor1: f32| {
			anchor0 * (u * u * u)
				+ control0 * (3. * t * u * u)
				+ control1 * (3. * t * t * u)
				+ anchor1 * (t * t * t)
		};
		point(
			along(
				self.anchor0.x,
				self.control0.x,
				self.control1.x,
				self.anchor1.x,
			),
			along(
				self.anchor0.y,
				self.control0.y,
				self.control1.y,
				self.anchor1.y,
			),
		)
	}

	pub(super) fn zero_length(&self) -> bool {
		(self.anchor0.x - self.anchor1.x).abs() < DISTANCE_EPSILON
			&& (self.anchor0.y - self.anchor1.y).abs() < DISTANCE_EPSILON
	}

	/// The smallest box that holds the curve, or the first anchor of one of
	/// [no length](Self::zero_length).
	pub(super) fn bounds(&self) -> Bounds<f32> {
		if self.zero_length() {
			return Bounds::from_corners(self.anchor0, self.anchor0);
		}
		let mut min = self.anchor0.min(&self.anchor1);
		let mut max = self.anchor0.max(&self.anchor1);
		let x = turns(
			self.anchor0.x,
			self.control0.x,
			self.control1.x,
			self.anchor1.x,
		);
		for x in x.into_iter().flatten().map(|t| self.point_on_curve(t).x) {
			min.x = min.x.min(x);
			max.x = max.x.max(x);
		}
		let y = turns(
			self.anchor0.y,
			self.control0.y,
			self.control1.y,
			self.anchor1.y,
		);
		for y in y.into_iter().flatten().map(|t| self.point_on_curve(t).y) {
			min.y = min.y.min(y);
			max.y = max.y.max(y);
		}
		Bounds::from_corners(min, max)
	}

	/// The smallest box that holds the anchors and the controls, and so the curve, or the first
	/// anchor of a curve of [no length](Self::zero_length).
	pub(super) fn control_bounds(&self) -> Bounds<f32> {
		if self.zero_length() {
			return Bounds::from_corners(self.anchor0, self.anchor0);
		}
		let min = self.anchor0.min(&self.anchor1);
		let max = self.anchor0.max(&self.anchor1);
		Bounds::from_corners(
			min.min(&self.control0.min(&self.control1)),
			max.max(&self.control0.max(&self.control1)),
		)
	}

	pub(super) fn split(&self, t: f32) -> (Self, Self) {
		let u = 1. - t;
		let on_curve = self.point_on_curve(t);
		let before = Self {
			anchor0: self.anchor0,
			control0: self.anchor0 * u + self.control0 * t,
			control1: self.anchor0 * (u * u)
				+ self.control0 * (2. * u * t)
				+ self.control1 * (t * t),
			anchor1: on_curve,
		};
		let after = Self {
			anchor0: on_curve,
			control0: self.control0 * (u * u)
				+ self.control1 * (2. * u * t)
				+ self.anchor1 * (t * t),
			control1: self.control1 * u + self.anchor1 * t,
			anchor1: self.anchor1,
		};
		(before, after)
	}

	pub(super) fn reverse(&self) -> Self {
		Self {
			anchor0: self.anchor1,
			control0: self.control1,
			control1: self.control0,
			anchor1: self.anchor0,
		}
	}

	pub(super) fn transformed(&self, f: &impl Fn(Point<f32>) -> Point<f32>) -> Self {
		Self {
			anchor0: f(self.anchor0),
			control0: f(self.control0),
			control1: f(self.control1),
			anchor1: f(self.anchor1),
		}
	}
}

/// Where between its anchors, from 0 to 1, a coordinate of a curve turns back: where the
/// derivative of `anchor0`, `control0`, `control1` and `anchor1`'s cubic is 0.
fn turns(anchor0: f32, control0: f32, control1: f32, anchor1: f32) -> [Option<f32>; 2] {
	let a = -anchor0 + 3. * control0 - 3. * control1 + anchor1;
	let b = 2. * anchor0 - 4. * control0 + 2. * control1;
	let c = -anchor0 + control0;
	let roots = if a.abs() < DISTANCE_EPSILON {
		[(b != 0.).then(|| 2. * c / (-2. * b)), None]
	} else {
		let discriminant = b * b - 4. * a * c;
		if discriminant >= 0. {
			[
				Some((-b + discriminant.sqrt()) / (2. * a)),
				Some((-b - discriminant.sqrt()) / (2. * a)),
			]
		} else {
			[None, None]
		}
	};
	roots.map(|t| t.filter(|t| (0. ..=1.).contains(t)))
}
