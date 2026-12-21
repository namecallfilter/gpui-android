use std::hash::{Hash, Hasher};
use std::mem;
use std::sync::Arc;

use gpui_android_wire as wire;

use super::TileMode;
use crate::color::BackgroundTag;
use crate::node_props::{rgba, tile_mode};
use crate::{Background, Hsla, ImageSource, LinearColorStop, Point, Rgba, transparent_black};

/// What a text or a path is filled with: a color, a gradient or an image, as Compose's `Brush` is.
///
/// A gradient or an image fills a box that the place it is drawn in gives it:
///
/// - [`HighlightStyle::brush`](crate::HighlightStyle::brush) and
///   [`TextRun::brush`](crate::TextRun::brush) fill the letters of a part of a text, as CSS's
///   `background-clip: text` fills them, over the box that the part takes on its lines, which is
///   as high as the lines and as wide as the letters on them. The part is drawn at the opacity of
///   its color. The [`highlights`](super::TextInput::highlights) of a text input are filled too,
///   each over the box that it takes as the user types.
/// - [`BrushDrawing::paint_path_brush`](super::BrushDrawing::paint_path_brush) fills a path in a
///   [`canvas`](crate::canvas) over the path's bounds.
///
/// Angles are CSS's: 0 is up, and they turn clockwise. Points and radii are fractions of the box:
/// `point(0., 0.)` is its top left and `point(1., 1.)` its bottom right. A gradient is mixed in
/// sRGB, whatever color space its colors are in. Cloning a gradient or an image shares it.
///
/// # Examples
///
/// ```
/// use gpui::android::Brush;
/// use gpui::{HighlightStyle, StyledText, blue, linear_color_stop, red};
///
/// let stops = [linear_color_stop(red(), 0.), linear_color_stop(blue(), 1.)];
/// let painted = HighlightStyle {
/// 	brush: Some(Brush::linear_gradient(90., stops)),
/// 	..HighlightStyle::default()
/// };
/// let line = StyledText::new("username: hi").with_highlights([(0..8, painted)]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Brush {
	fill: Fill,
}

/// What a [`Brush`] was called before it filled paths as well as texts.
#[deprecated(note = "use `Brush`, which has the same constructors")]
pub type TextPaint = Brush;

/// The shape of a radial [`Brush`] gradient.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RadialShape {
	/// A circle with equal horizontal and vertical radii.
	#[default]
	Circle,
	/// An ellipse whose horizontal and vertical radii scale independently with the brush's box.
	Ellipse,
}

/// How the ending radii of a radial [`Brush`] gradient are measured from the brush's box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RadialSize {
	/// Scales the box's shorter side (for [`RadialShape::Circle`]) or its width and height (for
	/// [`RadialShape::Ellipse`]) by `radius`.
	#[default]
	Box,
	/// Reaches from `center` to the farthest corner of the box (CSS `farthest-corner`), scaled by
	/// `radius` (so `1.0` matches CSS `farthest-corner`).
	FarthestCorner,
}

#[derive(Debug, Clone, PartialEq)]
enum Fill {
	Solid(Hsla),
	Gradient(Arc<Gradient>),
	Image(ImageSource),
}

#[derive(Debug, Clone, PartialEq)]
struct Gradient {
	shape: GradientShape,
	tile: TileMode,
	stops: wire::ColorStopsBuf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum GradientShape {
	Linear {
		angle: f32,
	},
	Radial {
		center: Point<f32>,
		radius: f32,
		shape: RadialShape,
		size: RadialSize,
	},
}

impl Brush {
	/// A gradient along a line at `angle`, in degrees as in CSS and
	/// [`linear_gradient`](crate::linear_gradient): 0 is up, and it turns clockwise. The direction
	/// is turned as the box is stretched from a square, and the gradient spans the box along
	/// whichever of its sides the direction is then closer to, as GPUI's are.
	///
	/// It goes through `stops`, whose percentages are fractions of the way from its start, at 0,
	/// to its end, at 1, or before or past them, and has the nearer end stop's color before the
	/// first and past the last. A stop before the one before it is where that one is.
	///
	/// # Panics
	///
	/// Panics if there are fewer than two stops.
	#[must_use]
	pub fn linear_gradient(angle: f32, stops: impl IntoIterator<Item = LinearColorStop>) -> Self {
		Self::gradient(GradientShape::Linear { angle }, stops)
	}

	/// A gradient out from `center` in a circle by default, as
	/// [`android::radial_gradient`](super::radial_gradient) is: `center` is in fractions of the
	/// width and the height of the box it fills, `radius` is a fraction of the box's shorter side,
	/// and a stop's percentage is how far out from the center it is, where 1 is at the radius. A
	/// gradient of no radius has its last stop's color.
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
		let shape = GradientShape::Radial {
			center,
			radius,
			shape: RadialShape::Circle,
			size: RadialSize::Box,
		};
		Self::gradient(shape, stops)
	}

	/// The image loaded from `source`, as [`img`](crate::img) loads one, covering the box it
	/// fills, keeping its ratio, with its middle at the box's middle. An animated image plays.
	/// A text is drawn in its color until the image is loaded, and if it cannot be, and a path
	/// is not painted with an image.
	#[must_use]
	pub fn image(source: impl Into<ImageSource>) -> Self {
		Self {
			fill: Fill::Image(source.into()),
		}
	}

	/// Uses an elliptical shape for a radial gradient, scaling its horizontal and vertical radii
	/// independently to the brush's box. Has no effect on another brush.
	#[must_use]
	pub fn ellipse(self) -> Self {
		self.radial_shape(RadialShape::Ellipse)
	}

	/// Sizes a radial gradient to reach the farthest corner of the brush's box (CSS
	/// `farthest-corner`), scaled by its `radius` (so `1.0` matches CSS `farthest-corner`). Has
	/// no effect on another brush.
	#[must_use]
	pub fn farthest_corner(self) -> Self {
		self.radial_size(RadialSize::FarthestCorner)
	}

	/// Sets the shape of a radial gradient. Has no effect on another brush.
	#[must_use]
	pub fn radial_shape(mut self, shape: RadialShape) -> Self {
		if let Some(GradientShape::Radial { shape: current, .. }) = self.gradient_shape() {
			*current = shape;
		}
		self
	}

	/// Sets how the ending radii of a radial gradient are measured from the brush's box. Has no
	/// effect on another brush.
	#[must_use]
	pub fn radial_size(mut self, size: RadialSize) -> Self {
		if let Some(GradientShape::Radial { size: current, .. }) = self.gradient_shape() {
			*current = size;
		}
		self
	}

	/// Has a gradient repeat its stops, from the first to the last, before and past them, as
	/// CSS's `repeating-linear-gradient` and `repeating-radial-gradient` do. Has no effect on
	/// another brush.
	#[must_use]
	pub fn repeating(mut self) -> Self {
		if let Fill::Gradient(gradient) = &mut self.fill {
			Arc::make_mut(gradient).tile = TileMode::Repeat;
		}
		self
	}

	/// The color of a solid brush.
	pub(crate) fn solid(&self) -> Option<Hsla> {
		match &self.fill {
			Fill::Solid(color) => Some(*color),
			Fill::Gradient(_) | Fill::Image(_) => None,
		}
	}

	/// The image that the brush is, which the props that send it keep the location of.
	pub(crate) fn image_source(&self) -> Option<&ImageSource> {
		match &self.fill {
			Fill::Image(source) => Some(source),
			Fill::Solid(_) | Fill::Gradient(_) => None,
		}
	}

	/// The brush as the wire has it, filling `area`, or the box of what it is drawn in if that is
	/// none, with `source` where its image is loaded from. It is `None` if a number of it is not
	/// finite, which Android throws on.
	pub(crate) fn to_wire<'brush>(
		&'brush self, source: &'brush str, area: Option<wire::BrushArea>,
	) -> Option<wire::Brush<'brush>> {
		let gradient = match &self.fill {
			Fill::Solid(color) => return Some(wire::Brush::Solid(rgba(*color))),
			Fill::Image(_) => return Some(wire::Brush::Image { source, area }),
			Fill::Gradient(gradient) => gradient,
		};
		let stops = gradient.stops.as_records();
		if !stops.iter().all(|stop| stop.at.is_finite()) {
			return None;
		}
		let sent = wire::BrushGradient {
			tile: tile_mode(gradient.tile),
			stops,
			area,
		};
		match gradient.shape {
			GradientShape::Linear { angle } => angle.is_finite().then_some(wire::Brush::Linear {
				angle,
				gradient: sent,
			}),
			GradientShape::Radial {
				center,
				radius,
				shape,
				size,
			} => {
				let circle = wire::BrushCircle {
					center_x: center.x,
					center_y: center.y,
					radius,
					shape: match shape {
						RadialShape::Circle => wire::RadialShape::Circle,
						RadialShape::Ellipse => wire::RadialShape::Ellipse,
					},
					size: match size {
						RadialSize::Box => wire::RadialSize::Box,
						RadialSize::FarthestCorner => wire::RadialSize::FarthestCorner,
					},
				};
				[center.x, center.y, radius]
					.into_iter()
					.all(f32::is_finite)
					.then_some(wire::Brush::Radial {
						circle,
						gradient: sent,
					})
			}
		}
	}

	fn gradient(shape: GradientShape, stops: impl IntoIterator<Item = LinearColorStop>) -> Self {
		let mut sent = wire::ColorStopsBuf::default();
		for stop in stops {
			sent.push(&wire::ColorStop {
				at: stop.percentage,
				color: rgba(stop.color),
			});
		}
		let count = sent.as_records().iter().len();
		assert!(count >= 2, "a gradient has at least two stops, not {count}");
		let gradient = Gradient {
			shape,
			tile: TileMode::Clamp,
			stops: sent,
		};
		Self {
			fill: Fill::Gradient(Arc::new(gradient)),
		}
	}

	fn gradient_shape(&mut self) -> Option<&mut GradientShape> {
		match &mut self.fill {
			Fill::Gradient(gradient) => Some(&mut Arc::make_mut(gradient).shape),
			Fill::Solid(_) | Fill::Image(_) => None,
		}
	}
}

impl From<Hsla> for Brush {
	fn from(color: Hsla) -> Self {
		Self {
			fill: Fill::Solid(color),
		}
	}
}

impl From<Rgba> for Brush {
	fn from(color: Rgba) -> Self {
		Self::from(Hsla::from(color))
	}
}

/// GPUI's gradients, with the stop nearer the start first. A pattern is clear, as it is drawn.
impl From<Background> for Brush {
	fn from(background: Background) -> Self {
		let [from, to] = background.colors;
		let stops = if from.percentage <= to.percentage {
			[from, to]
		} else {
			[to, from]
		};
		let angle_or_radius = background.gradient_angle_or_pattern_height;
		match background.tag {
			BackgroundTag::Solid => Self::from(background.solid),
			BackgroundTag::LinearGradient => Self::linear_gradient(angle_or_radius, stops),
			BackgroundTag::RadialGradient => {
				Self::radial_gradient(background.gradient_center, angle_or_radius, stops)
			}
			BackgroundTag::PatternSlash | BackgroundTag::Checkerboard => {
				Self::from(transparent_black())
			}
		}
	}
}

impl Eq for Brush {}

impl Hash for Brush {
	fn hash<H: Hasher>(&self, state: &mut H) {
		mem::discriminant(&self.fill).hash(state);
		match &self.fill {
			Fill::Solid(color) => color.hash(state),
			Fill::Gradient(gradient) => {
				match gradient.shape {
					GradientShape::Linear { angle } => angle.to_bits().hash(state),
					GradientShape::Radial {
						center,
						radius,
						shape,
						size,
					} => {
						center.x.to_bits().hash(state);
						center.y.to_bits().hash(state);
						radius.to_bits().hash(state);
						shape.hash(state);
						size.hash(state);
					}
				}
				gradient.tile.hash(state);
				for stop in gradient.stops.as_records().iter() {
					stop.at.to_bits().hash(state);
					stop.color.hash(state);
				}
			}
			Fill::Image(source) => source.hash(state),
		}
	}
}
