use std::hash::{Hash, Hasher};

use gpui_android_wire as wire;

use crate::node_props::rgba;
use crate::{Hsla, ImageSource, LinearColorStop, Pixels, Point};

/// What the letters of a part of a text are filled with in the place of its color, as CSS's
/// `background-clip: text` fills them, which
/// [`HighlightStyle::paint`](crate::HighlightStyle::paint) gives a highlight.
///
/// A paint fills the box that its part of the text takes on its lines, which is as high as the
/// lines and as wide as the letters on them, and is drawn at the opacity of the part's color. The
/// [`highlights`](super::TextInput::highlights) of a text input are painted too, each in the box
/// that it takes as the user types.
///
/// # Examples
///
/// ```
/// use gpui::android::TextPaint;
/// use gpui::{HighlightStyle, StyledText, blue, linear_color_stop, red};
///
/// let stops = [linear_color_stop(red(), 0.), linear_color_stop(blue(), 1.)];
/// let painted = HighlightStyle {
/// 	paint: Some(TextPaint::linear_gradient(90., stops)),
/// 	..HighlightStyle::default()
/// };
/// let line = StyledText::new("username: hi").with_highlights([(0..8, painted)]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct TextPaint {
	fill: Fill,
	repeat: bool,
}

/// The shape of a radial [`TextPaint`] gradient.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RadialShape {
	/// A circle with equal horizontal and vertical radii.
	#[default]
	Circle,
	/// An ellipse whose horizontal and vertical radii scale independently with the run's box.
	Ellipse,
}

/// How the ending radii of a radial [`TextPaint`] gradient are measured from the run's box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RadialSize {
	/// Scales the box's shorter side (for [`RadialShape::Circle`]) or its width and height (for
	/// [`RadialShape::Ellipse`]) by `radius`.
	#[default]
	Box,
	/// Reaches from `center` to the farthest corner of the run's box (CSS `farthest-corner`),
	/// scaled by `radius` (so `1.0` matches CSS `farthest-corner`).
	FarthestCorner,
}

#[derive(Debug, Clone, PartialEq)]
enum Fill {
	Linear {
		angle: f32,
		stops: Vec<LinearColorStop>,
	},
	Radial {
		center: Point<f32>,
		radius: f32,
		shape: RadialShape,
		size: RadialSize,
		stops: Vec<LinearColorStop>,
	},
	Image(ImageSource),
}

impl TextPaint {
	/// A gradient along a line at `angle`, in degrees as in CSS and
	/// [`linear_gradient`](crate::linear_gradient): 0 is up, and it turns clockwise. It goes
	/// through `stops`, whose percentages are fractions of the way from its start, at 0, to its
	/// end, at 1, and has the nearer stop's color before the first and past the last.
	///
	/// # Panics
	///
	/// Panics if there are fewer than two stops.
	#[must_use]
	pub fn linear_gradient(angle: f32, stops: impl IntoIterator<Item = LinearColorStop>) -> Self {
		let stops = gradient_stops(stops);
		Self {
			fill: Fill::Linear { angle, stops },
			repeat: false,
		}
	}

	/// A gradient out from `center` in a circle by default, as
	/// [`android::radial_gradient`](super::radial_gradient) is: `center` is in fractions of the
	/// width and the height of the box it fills, `radius` is a fraction of the box's shorter
	/// side, and a stop's percentage is how far out from the center it is, where 1 is at the
	/// radius.
	///
	/// Chain [`ellipse`](Self::ellipse) and/or [`farthest_corner`](Self::farthest_corner) (or
	/// [`radial_shape`](Self::radial_shape) / [`radial_size`](Self::radial_size)) for CSS
	/// elliptical or `farthest-corner` sizing.
	///
	/// # Panics
	///
	/// Panics if there are fewer than two stops.
	#[must_use]
	pub fn radial_gradient(
		center: Point<f32>, radius: f32, stops: impl IntoIterator<Item = LinearColorStop>,
	) -> Self {
		let stops = gradient_stops(stops);
		Self {
			fill: Fill::Radial {
				center,
				radius,
				shape: RadialShape::Circle,
				size: RadialSize::Box,
				stops,
			},
			repeat: false,
		}
	}

	/// Uses an elliptical shape for a radial gradient, scaling its horizontal and vertical radii
	/// independently to the run's box. Has no effect on a linear gradient or image.
	#[must_use]
	pub fn ellipse(self) -> Self {
		self.radial_shape(RadialShape::Ellipse)
	}

	/// Sizes a radial gradient to reach the farthest corner of the run's box (CSS
	/// `farthest-corner`), scaled by its `radius` (so `1.0` matches CSS `farthest-corner`). Has
	/// no effect on a linear gradient or image.
	#[must_use]
	pub fn farthest_corner(self) -> Self {
		self.radial_size(RadialSize::FarthestCorner)
	}

	/// Sets the shape of a radial gradient. Has no effect on a linear gradient or image.
	#[must_use]
	pub fn radial_shape(mut self, shape: RadialShape) -> Self {
		if let Fill::Radial {
			shape: ref mut current,
			..
		} = self.fill
		{
			*current = shape;
		}
		self
	}

	/// Sets how the ending radii of a radial gradient are measured from the run's box. Has no
	/// effect on a linear gradient or image.
	#[must_use]
	pub fn radial_size(mut self, size: RadialSize) -> Self {
		if let Fill::Radial {
			size: ref mut current,
			..
		} = self.fill
		{
			*current = size;
		}
		self
	}

	/// The image loaded from `source`, as [`img`](crate::img) loads one, covering the box it
	/// fills, keeping its ratio, with its middle at the box's middle. An animated image plays.
	/// The letters are drawn in their color until the image is loaded, and if it cannot be.
	#[must_use]
	pub fn image(source: impl Into<ImageSource>) -> Self {
		Self {
			fill: Fill::Image(source.into()),
			repeat: false,
		}
	}

	/// Has a gradient repeat its stops, from the first to the last, before and past them, as
	/// CSS's `repeating-linear-gradient` and `repeating-radial-gradient` do. An image is drawn as
	/// it is.
	#[must_use]
	pub fn repeating(mut self) -> Self {
		self.repeat = true;
		self
	}

	/// The image that the paint is, which the props that send it keep the location of.
	pub(crate) fn image_source(&self) -> Option<&ImageSource> {
		match &self.fill {
			Fill::Image(source) => Some(source),
			Fill::Linear { .. } | Fill::Radial { .. } => None,
		}
	}

	/// The stops of the paint as a run sends them, which an image has none of.
	pub(crate) fn wire_stops(&self) -> wire::ColorStopsBuf {
		let mut sent = wire::ColorStopsBuf::default();
		if let Fill::Linear { stops, .. } | Fill::Radial { stops, .. } = &self.fill {
			for stop in stops {
				sent.push(&wire::ColorStop {
					at: stop.percentage,
					color: rgba(stop.color),
				});
			}
		}
		sent
	}

	/// The paint as a run sends it, with `stops` from [`wire_stops`](Self::wire_stops) and
	/// `source` where its image is loaded from.
	pub(crate) fn to_wire<'paint>(
		&self, stops: &'paint wire::ColorStopsBuf, source: &'paint str,
	) -> wire::TextPaint<'paint> {
		let none = wire::TextPaint {
			kind: wire::TextPaintKind::Image,
			angle: 0.,
			center_x: 0.,
			center_y: 0.,
			radius: 0.,
			radial_shape: wire::RadialShape::Circle,
			radial_size: wire::RadialSize::Box,
			repeat: self.repeat,
			stops: stops.as_records(),
			source,
		};
		match &self.fill {
			Fill::Linear { angle, .. } => wire::TextPaint {
				kind: wire::TextPaintKind::Linear,
				angle: *angle,
				..none
			},
			Fill::Radial {
				center,
				radius,
				shape,
				size,
				..
			} => wire::TextPaint {
				kind: wire::TextPaintKind::Radial,
				center_x: center.x,
				center_y: center.y,
				radius: *radius,
				radial_shape: match shape {
					RadialShape::Circle => wire::RadialShape::Circle,
					RadialShape::Ellipse => wire::RadialShape::Ellipse,
				},
				radial_size: match size {
					RadialSize::Box => wire::RadialSize::Box,
					RadialSize::FarthestCorner => wire::RadialSize::FarthestCorner,
				},
				..none
			},
			Fill::Image(_) => wire::TextPaint {
				repeat: false,
				..none
			},
		}
	}
}

fn gradient_stops(stops: impl IntoIterator<Item = LinearColorStop>) -> Vec<LinearColorStop> {
	let stops: Vec<_> = stops.into_iter().collect();
	assert!(
		stops.len() >= 2,
		"a text's gradient has at least two stops, not {}",
		stops.len()
	);
	stops
}

impl Eq for TextPaint {}

impl Hash for TextPaint {
	fn hash<H: Hasher>(&self, state: &mut H) {
		let hash_stops = |stops: &[LinearColorStop], state: &mut H| {
			for stop in stops {
				stop.color.hash(state);
				stop.percentage.to_bits().hash(state);
			}
		};
		self.repeat.hash(state);
		match &self.fill {
			Fill::Linear { angle, stops } => {
				angle.to_bits().hash(state);
				hash_stops(stops, state);
			}
			Fill::Radial {
				center,
				radius,
				shape,
				size,
				stops,
			} => {
				center.x.to_bits().hash(state);
				center.y.to_bits().hash(state);
				radius.to_bits().hash(state);
				shape.hash(state);
				size.hash(state);
				hash_stops(stops, state);
			}
			Fill::Image(source) => source.hash(state),
		}
	}
}

/// A shadow that the letters of a part of a text cast, as one of CSS's `text-shadow`s is, which
/// [`HighlightStyle::shadows`](crate::HighlightStyle::shadows) gives a highlight, and which the
/// [`highlights`](super::TextInput::highlights) of a text input cast too.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TextShadow {
	/// What color the shadow is.
	pub color: Hsla,
	/// How far right of and below the letters the shadow is.
	pub offset: Point<Pixels>,
	/// How much the shadow is blurred, as a [`BoxShadow`](crate::BoxShadow)'s blur radius is.
	pub blur_radius: Pixels,
}

/// `shadows` as a run sends them.
pub(crate) fn wire_shadows(shadows: &[TextShadow]) -> wire::TextShadowsBuf {
	let mut sent = wire::TextShadowsBuf::default();
	for shadow in shadows {
		sent.push(&wire::TextShadow {
			color: rgba(shadow.color),
			offset_x: shadow.offset.x.into(),
			offset_y: shadow.offset.y.into(),
			blur: shadow.blur_radius.into(),
		});
	}
	sent
}
