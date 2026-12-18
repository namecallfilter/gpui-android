use std::f32::consts::TAU;

use crate::{Pixels, Point, point, px};

/// The controls and end of each of the four cubic Béziers that draw the arc from `from` to `to`
/// that `radii`, `x_rotation` and `flags` pick, as
/// [`PathBuilder::arc_to`](super::PathBuilder::arc_to) has it.
pub(super) fn quarters(
	from: Point<Pixels>, radii: Point<Pixels>, x_rotation: f32, flags: ArcFlags, to: Point<Pixels>,
) -> [[Point<Pixels>; 3]; 4] {
	match Arc::new(from, radii, x_rotation, flags, to) {
		Some(arc) => arc.quarters(),
		None => straight_quarters(from, to),
	}
}

/// An elliptical arc in its center parameterization, from the SVG specification's conversion of
/// an arc between two points: <https://www.w3.org/TR/SVG11/implnote.html#ArcConversionEndpointToCenter>.
struct Arc {
	center: (f32, f32),
	radii: (f32, f32),
	/// The cosine and sine of the ellipse's rotation.
	rotation: (f32, f32),
	/// The angle on the unturned ellipse that the arc starts at, in radians.
	start: f32,
	/// The angle it turns through, in radians: positive is clockwise.
	sweep: f32,
}

/// Which of the four arcs between two points on an ellipse of given radii an arc is.
#[derive(Clone, Copy)]
pub(super) struct ArcFlags {
	/// The one that turns through more than half a turn, of the two that go that way.
	pub(super) large_arc: bool,
	/// One that goes clockwise.
	pub(super) sweep: bool,
}

impl Arc {
	/// The arc, or `None` if it is a straight line: one of its radii is zero, or its ends are
	/// the same point, where the SVG specification leaves the arc out.
	fn new(
		from: Point<Pixels>, radii: Point<Pixels>, x_rotation: f32, flags: ArcFlags,
		to: Point<Pixels>,
	) -> Option<Self> {
		let ArcFlags { large_arc, sweep } = flags;
		let (x1, y1) = (f32::from(from.x), f32::from(from.y));
		let (x2, y2) = (f32::from(to.x), f32::from(to.y));
		let (sin, cos) = x_rotation.to_radians().sin_cos();
		let (mut rx, mut ry) = (f32::from(radii.x).abs(), f32::from(radii.y).abs());
		if rx == 0. || ry == 0. || from == to {
			return None;
		}
		let (dx, dy) = ((x1 - x2) / 2., (y1 - y2) / 2.);
		let x = cos * dx + sin * dy;
		let y = -sin * dx + cos * dy;
		let reach = (x * x) / (rx * rx) + (y * y) / (ry * ry);
		if reach > 1. {
			rx *= reach.sqrt();
			ry *= reach.sqrt();
		}
		let (rx2, ry2, x2_, y2_) = (rx * rx, ry * ry, x * x, y * y);
		let factor = ((rx2 * ry2 - rx2 * y2_ - ry2 * x2_) / (rx2 * y2_ + ry2 * x2_))
			.max(0.)
			.sqrt();
		let factor = if large_arc == sweep { -factor } else { factor };
		let (center_x, center_y) = (factor * rx * y / ry, -factor * ry * x / rx);
		let center = (
			cos * center_x - sin * center_y + f32::midpoint(x1, x2),
			sin * center_x + cos * center_y + f32::midpoint(y1, y2),
		);
		let start_vector = ((x - center_x) / rx, (y - center_y) / ry);
		let end_vector = ((-x - center_x) / rx, (-y - center_y) / ry);
		let start = start_vector.1.atan2(start_vector.0);
		let mut turned = angle_between(start_vector, end_vector) % TAU;
		if !sweep && turned > 0. {
			turned -= TAU;
		} else if sweep && turned < 0. {
			turned += TAU;
		}
		Some(Self {
			center,
			radii: (rx, ry),
			rotation: (cos, sin),
			start,
			sweep: turned,
		})
	}

	/// The controls and end of each of the cubic Béziers that draw a quarter of the arc.
	fn quarters(&self) -> [[Point<Pixels>; 3]; 4] {
		let step = self.sweep / 4.;
		// The length of the tangents that best fit a circular arc of `step` radians.
		let handle = 4. / 3. * (step / 4.).tan();
		[0., 1., 2., 3.].map(|index| {
			let from = self.start + step * index;
			let (sin_from, cos_from) = from.sin_cos();
			let (sin_to, cos_to) = (from + step).sin_cos();
			[
				self.at(cos_from - handle * sin_from, sin_from + handle * cos_from),
				self.at(cos_to + handle * sin_to, sin_to - handle * cos_to),
				self.at(cos_to, sin_to),
			]
		})
	}

	/// The point (`x`, `y`) of the unit circle, stretched to the ellipse and turned with it.
	fn at(&self, x: f32, y: f32) -> Point<Pixels> {
		let (rx, ry) = self.radii;
		let (cos, sin) = self.rotation;
		let (x, y) = (x * rx, y * ry);
		point(
			px(self.center.0 + cos * x - sin * y),
			px(self.center.1 + sin * x + cos * y),
		)
	}
}

/// The controls and end of each of four cubic Béziers that go in a straight line from `from` to
/// `to`, a quarter of the way each.
fn straight_quarters(from: Point<Pixels>, to: Point<Pixels>) -> [[Point<Pixels>; 3]; 4] {
	let along = |fraction: f32| from + (to - from) * fraction;
	[0., 1., 2., 3.].map(|index| {
		let start = index / 4.;
		[
			along(start + 1. / 12.),
			along(start + 2. / 12.),
			along(start + 1. / 4.),
		]
	})
}

/// The angle from `a` to `b`, in radians: positive is clockwise.
fn angle_between(a: (f32, f32), b: (f32, f32)) -> f32 {
	let cross = a.0 * b.1 - a.1 * b.0;
	let dot = a.0 * b.0 + a.1 * b.1;
	cross.atan2(dot)
}
