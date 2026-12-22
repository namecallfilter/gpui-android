use crate::{Hsla, LinearColorStop, Pixels};

/// A color along a gradient [`Brush`](super::Brush): at `fraction` of the way from its start to its
/// end, and `offset` past that, as CSS's `calc(100% - 24px)` is. GPUI's [`LinearColorStop`] is one
/// with no offset.
///
/// # Examples
///
/// A mask that fades the first and the last 24 pixels of a list, however high the list is:
///
/// ```
/// use gpui::android::prelude::*;
/// use gpui::android::{Brush, BrushStop};
/// use gpui::prelude::*;
/// use gpui::{black, div, px, transparent_black, uniform_list};
///
/// let edges = Brush::linear_gradient(180., [
/// 	BrushStop::from_start(transparent_black(), px(0.)),
/// 	BrushStop::from_start(black(), px(24.)),
/// 	BrushStop::from_end(black(), px(24.)),
/// 	BrushStop::from_end(transparent_black(), px(0.)),
/// ]);
/// let list = uniform_list("rows", 100, |range, _, _| {
/// 	range.map(|row| div().child(format!("Row {row}"))).collect()
/// });
/// let faded = list.size_full().mask_brush(edges);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrushStop {
	/// The color there.
	pub color: Hsla,
	/// How far along the gradient the color is, from 0 at its start to 1 at its end, or before or
	/// past them.
	pub fraction: f32,
	/// How much further it is, along the line of a linear gradient, or out from the center of a
	/// radial one, along its width. A sweep has no length, and uses only `fraction`.
	///
	/// No offset is drawn as one of 0 is, but a canvas moves only from one gradient with offsets to
	/// another, so a distance that grows from nothing starts at `Some(px(0.))`.
	pub offset: Option<Pixels>,
}

impl BrushStop {
	/// A color `offset` past the start of a gradient.
	#[must_use]
	pub fn from_start(color: impl Into<Hsla>, offset: Pixels) -> Self {
		Self {
			color: color.into(),
			fraction: 0.,
			offset: Some(offset),
		}
	}

	/// A color `offset` before the end of a gradient.
	#[must_use]
	pub fn from_end(color: impl Into<Hsla>, offset: Pixels) -> Self {
		Self {
			color: color.into(),
			fraction: 1.,
			offset: Some(-offset),
		}
	}
}

impl From<LinearColorStop> for BrushStop {
	fn from(stop: LinearColorStop) -> Self {
		Self {
			color: stop.color,
			fraction: stop.percentage,
			offset: None,
		}
	}
}
