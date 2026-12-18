use gpui_android_wire::Segment;

use crate::{Bounds, Pixels, point, px, size};

/// The smallest bounds that hold each line and curve of `segments`, or empty bounds at the
/// origin if they have none. A move that no line or curve follows covers nothing.
pub(super) fn covered(segments: &[Segment]) -> Bounds<Pixels> {
	let mut covered: Option<(f32, f32, f32, f32)> = None;
	let mut cover = |(x, y): (f32, f32)| {
		let (left, top, right, bottom) = covered.get_or_insert((x, y, x, y));
		*left = left.min(x);
		*top = top.min(y);
		*right = right.max(x);
		*bottom = bottom.max(y);
	};
	let (mut current, mut start) = ((0., 0.), (0., 0.));
	for &segment in segments {
		let from = current;
		match segment {
			Segment::MoveTo { x, y } => {
				start = (x, y);
				current = start;
			}
			Segment::Close => current = start,
			Segment::LineTo { x, y } => {
				current = (x, y);
				cover(from);
				cover(current);
			}
			Segment::QuadTo {
				control_x,
				control_y,
				x,
				y,
			} => {
				current = (x, y);
				let curve = Quad {
					start: from,
					control: (control_x, control_y),
					end: current,
				};
				cover(from);
				cover(current);
				let turns = [curve.turn(|point| point.0), curve.turn(|point| point.1)];
				for turn in turns.into_iter().flatten() {
					cover(curve.at(turn));
				}
			}
			Segment::CubicTo {
				control_a_x,
				control_a_y,
				control_b_x,
				control_b_y,
				x,
				y,
			} => {
				current = (x, y);
				let curve = Cubic {
					start: from,
					control_a: (control_a_x, control_a_y),
					control_b: (control_b_x, control_b_y),
					end: current,
				};
				cover(from);
				cover(current);
				let turns = [curve.turns(|point| point.0), curve.turns(|point| point.1)];
				for turn in turns.into_iter().flatten().flatten() {
					cover(curve.at(turn));
				}
			}
		}
	}
	let (left, top, right, bottom) = covered.unwrap_or_default();
	Bounds::new(
		point(px(left), px(top)),
		size(px(right - left), px(bottom - top)),
	)
}

struct Quad {
	start: (f32, f32),
	control: (f32, f32),
	end: (f32, f32),
}

impl Quad {
	/// Where strictly between its ends the curve turns back along the axis `axis` picks, as the
	/// fraction of the way along it that the curve's parameter is there.
	fn turn(&self, axis: impl Fn((f32, f32)) -> f32) -> Option<f32> {
		let (start, control, end) = (axis(self.start), axis(self.control), axis(self.end));
		inside((start - control) / (start - 2. * control + end))
	}

	fn at(&self, along: f32) -> (f32, f32) {
		let rest = 1. - along;
		let mix = |axis: fn((f32, f32)) -> f32| {
			rest * rest * axis(self.start)
				+ 2. * rest * along * axis(self.control)
				+ along * along * axis(self.end)
		};
		(mix(|point| point.0), mix(|point| point.1))
	}
}

struct Cubic {
	start: (f32, f32),
	control_a: (f32, f32),
	control_b: (f32, f32),
	end: (f32, f32),
}

impl Cubic {
	/// Where strictly between its ends the curve turns back along the axis `axis` picks, as
	/// [`Quad::turn`] has it: where its derivative, a quadratic, is zero.
	fn turns(&self, axis: impl Fn((f32, f32)) -> f32) -> [Option<f32>; 2] {
		let (start, control_a) = (axis(self.start), axis(self.control_a));
		let (control_b, end) = (axis(self.control_b), axis(self.end));
		let square = 3. * (control_a - control_b) + end - start;
		let linear = 2. * (start - 2. * control_a + control_b);
		let constant = control_a - start;
		if square == 0. {
			return [inside(-constant / linear), None];
		}
		let root = (linear * linear - 4. * square * constant).sqrt();
		[
			inside((-linear + root) / (2. * square)),
			inside((-linear - root) / (2. * square)),
		]
	}

	fn at(&self, along: f32) -> (f32, f32) {
		let rest = 1. - along;
		let mix = |axis: fn((f32, f32)) -> f32| {
			rest * rest * rest * axis(self.start)
				+ 3. * rest * rest * along * axis(self.control_a)
				+ 3. * rest * along * along * axis(self.control_b)
				+ along * along * along * axis(self.end)
		};
		(mix(|point| point.0), mix(|point| point.1))
	}
}

/// `along`, if it is strictly between 0 and 1, which an infinity or a NaN from a division by
/// zero or a square root of a negative number is not.
fn inside(along: f32) -> Option<f32> {
	(along > 0. && along < 1.).then_some(along)
}
