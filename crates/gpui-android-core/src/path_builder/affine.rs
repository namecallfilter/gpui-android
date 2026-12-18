use gpui_android_wire::Segment;

use crate::{Pixels, Point};

/// A transform of the plane that keeps lines straight: a point (x, y) goes to (`xx` x + `xy` y +
/// `x0`, `yx` x + `yy` y + `y0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Affine {
	xx: f32,
	yx: f32,
	xy: f32,
	yy: f32,
	x0: f32,
	y0: f32,
}

impl Affine {
	pub(super) const IDENTITY: Self = Self {
		xx: 1.,
		yx: 0.,
		xy: 0.,
		yy: 1.,
		x0: 0.,
		y0: 0.,
	};

	pub(super) fn translation(by: Point<Pixels>) -> Self {
		Self {
			x0: by.x.into(),
			y0: by.y.into(),
			..Self::IDENTITY
		}
	}

	pub(super) fn scale(factor: f32) -> Self {
		Self {
			xx: factor,
			yy: factor,
			..Self::IDENTITY
		}
	}

	/// A turn of `degrees` clockwise about the origin.
	pub(super) fn rotation(degrees: f32) -> Self {
		let (sin, cos) = degrees.to_radians().sin_cos();
		Self {
			xx: cos,
			yx: sin,
			xy: -sin,
			yy: cos,
			..Self::IDENTITY
		}
	}

	/// This transform, then `next`.
	pub(super) fn then(self, next: Self) -> Self {
		let (x0, y0) = next.apply(self.x0, self.y0);
		Self {
			xx: next.xx * self.xx + next.xy * self.yx,
			yx: next.yx * self.xx + next.yy * self.yx,
			xy: next.xx * self.xy + next.xy * self.yy,
			yy: next.yx * self.xy + next.yy * self.yy,
			x0,
			y0,
		}
	}

	fn apply(self, x: f32, y: f32) -> (f32, f32) {
		(
			self.xx * x + self.xy * y + self.x0,
			self.yx * x + self.yy * y + self.y0,
		)
	}

	pub(super) fn segment(self, segment: Segment) -> Segment {
		match segment {
			Segment::MoveTo { x, y } => {
				let (x, y) = self.apply(x, y);
				Segment::MoveTo { x, y }
			}
			Segment::LineTo { x, y } => {
				let (x, y) = self.apply(x, y);
				Segment::LineTo { x, y }
			}
			Segment::QuadTo {
				control_x,
				control_y,
				x,
				y,
			} => {
				let (control_x, control_y) = self.apply(control_x, control_y);
				let (x, y) = self.apply(x, y);
				Segment::QuadTo {
					control_x,
					control_y,
					x,
					y,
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
				let control_a = self.apply(control_a_x, control_a_y);
				let control_b = self.apply(control_b_x, control_b_y);
				let (x, y) = self.apply(x, y);
				Segment::CubicTo {
					control_a_x: control_a.0,
					control_a_y: control_a.1,
					control_b_x: control_b.0,
					control_b_y: control_b.1,
					x,
					y,
				}
			}
			Segment::Close => Segment::Close,
		}
	}
}
