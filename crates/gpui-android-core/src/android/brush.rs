use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::{iter, mem};

use gpui_android_wire as wire;
use serde::{Deserialize, Serialize};

use super::{BrushStop, TileMode};
use crate::color::BackgroundTag;
use crate::node_props::{channel, object_fit, rgba, tile_mode};
use crate::{Background, Bounds, Hsla, ImageSource, ObjectFit, Pixels, Point, Rgba, px, size};

/// What a background, a border, a text or a path is filled with: a color, a gradient, an image or
/// one of GPUI's patterns, which [`pattern_slash`](crate::pattern_slash) and
/// [`checkerboard`](crate::checkerboard) make, as Compose's `Brush` is.
///
/// All but a color fill a box that the place they are drawn in gives them:
///
/// - [`bg`](crate::Styled::bg) fills an element, and
///   [`StyledExt::border_brush`](super::StyledExt::border_brush) its border, each over the
///   element's box with its border. [`StyledExt::mask_brush`](super::StyledExt::mask_brush) keeps
///   an element only as opaque as the brush is over that box.
/// - [`HighlightStyle::brush`](crate::HighlightStyle::brush) and
///   [`TextRun::brush`](crate::TextRun::brush) fill the letters of a part of a text, as CSS's
///   `background-clip: text` fills them, over the box that the part takes on its lines, which is
///   as high as the lines and as wide as the letters on them. The part is drawn at the opacity of
///   its color. The [`highlights`](super::TextInput::highlights) of a text input are filled too,
///   each over the box that it takes as the user types.
/// - [`StyledExt::text_brush`](super::StyledExt::text_brush) fills the letters of whole texts, each
///   over the width that it is laid out in and the height of its lines.
/// - [`BrushDrawing::paint_path_brush`](super::BrushDrawing::paint_path_brush) fills a path in a
///   [`canvas`](crate::canvas) over the path's bounds.
///
/// [`relative_to`](Self::relative_to) gives a brush a box of its own in the place of that one,
/// such as one that a gradient spans across several paths in.
///
/// Angles are CSS's: 0 is up, and they turn clockwise. Points and radii are fractions of the box:
/// `point(0., 0.)` is its top left and `point(1., 1.)` its bottom right. A gradient is mixed in
/// sRGB, whatever color space its colors are in. Cloning a gradient or an image shares it. A
/// brush with a number that is not finite draws nothing.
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Brush {
	fill: Fill,
}

/// What a [`Brush`] was called before it filled paths as well as texts.
#[deprecated(note = "use `Brush`, which has the same constructors")]
pub type TextPaint = Brush;

/// The shape of a radial [`Brush`] gradient.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RadialShape {
	/// A circle with equal horizontal and vertical radii.
	#[default]
	Circle,
	/// An ellipse whose horizontal and vertical radii scale independently with the brush's box.
	Ellipse,
}

/// How the ending radii of a radial [`Brush`] gradient are measured from the brush's box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RadialSize {
	/// Scales the box's shorter side (for [`RadialShape::Circle`]) or its width and height (for
	/// [`RadialShape::Ellipse`]) by `radius`.
	#[default]
	Box,
	/// Reaches from `center` to the farthest corner of the box (CSS `farthest-corner`), scaled by
	/// `radius` (so `1.0` matches CSS `farthest-corner`).
	FarthestCorner,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Fill {
	Solid(Hsla),
	Gradient(Arc<Gradient>),
	Image(Arc<Image>),
	Pattern(Arc<Pattern>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Gradient {
	shape: GradientShape,
	tile: TileMode,
	#[serde(with = "serde_stops")]
	stops: Stops,
	area: Option<Bounds<Pixels>>,
}

/// The stops of a gradient, as the wire has them.
#[derive(Debug, Clone, PartialEq)]
struct Stops {
	places: wire::ColorStopsBuf,
	/// Empty if no stop has an offset.
	offsets: wire::StopOffsetsBuf,
}

impl Stops {
	fn new(stops: impl IntoIterator<Item = (wire::ColorStop, Option<f32>)>) -> Self {
		let mut places = wire::ColorStopsBuf::default();
		let mut offsets = wire::StopOffsetsBuf::default();
		let mut any_offset = false;
		for (stop, offset) in stops {
			places.push(&stop);
			offsets.push(&offset.unwrap_or_default());
			any_offset |= offset.is_some();
		}
		if !any_offset {
			offsets = wire::StopOffsetsBuf::default();
		}
		Self { places, offsets }
	}

	/// Each stop, with its offset.
	fn to_vec(&self) -> Vec<(wire::ColorStop, Option<f32>)> {
		let offsets = self.offsets.as_records();
		let offsets = offsets.iter().map(Some).chain(iter::repeat(None));
		self.places.as_records().iter().zip(offsets).collect()
	}
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Image {
	#[serde(with = "serde_source")]
	source: ImageSource,
	fit: ObjectFit,
	tile: TileMode,
	opacity: f32,
	area: Option<Bounds<Pixels>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Pattern {
	shape: PatternShape,
	color: Hsla,
	area: Option<Bounds<Pixels>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum PatternShape {
	Slash { width: f32, interval: f32 },
	Checkerboard { size: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
	LinearBetween {
		start: Point<f32>,
		end: Point<f32>,
	},
	Sweep {
		center: Point<f32>,
		start_angle: f32,
	},
}

impl Pattern {
	/// The pattern as the wire has it, filling its own box, or `area` if it has none.
	fn to_wire(&self, area: Option<&Bounds<Pixels>>) -> Option<wire::Brush<'static>> {
		let area = self.area.as_ref().or(area).map(brush_area);
		let (shape, size, gap) = match self.shape {
			PatternShape::Slash { width, interval } => (wire::PatternShape::Slash, width, interval),
			PatternShape::Checkerboard { size } => (wire::PatternShape::Checkerboard, size, 0.),
		};
		let pattern = wire::BrushPattern {
			shape,
			color: rgba(self.color),
			size,
			gap,
		};
		(size.is_finite() && gap.is_finite() && area.is_none_or(finite))
			.then_some(wire::Brush::Pattern { pattern, area })
	}
}

impl Brush {
	/// A gradient along a line at `angle`, in degrees as in CSS and
	/// [`linear_gradient`](crate::linear_gradient): 0 is up, and it turns clockwise. The direction
	/// is turned as the box is stretched from a square, and the gradient spans the box along
	/// whichever of its sides the direction is then closer to, as GPUI's are.
	///
	/// It goes through `stops`, each a [`BrushStop`] or GPUI's
	/// [`LinearColorStop`](crate::LinearColorStop), whose percentage is a fraction of the way from
	/// its start, at 0, to its end, at 1, or before or past them, and has the nearer end stop's color
	/// before the first and past the last. A stop before the one before it is where that one is.
	///
	/// # Panics
	///
	/// Panics if there are fewer than two stops.
	#[must_use]
	pub fn linear_gradient(
		angle: f32, stops: impl IntoIterator<Item = impl Into<BrushStop>>,
	) -> Self {
		Self::gradient(GradientShape::Linear { angle }, stops)
	}

	/// A gradient along the line from `start`, at 0, to `end`, at 1, which are in fractions of the
	/// width and the height of the box it fills, as `center` is in
	/// [`radial_gradient`](Self::radial_gradient), or in pixels after
	/// [`in_pixels`](Self::in_pixels). Its stops are as
	/// [`linear_gradient`](Self::linear_gradient)'s are along its line. A line of no length has its
	/// last stop's color.
	///
	/// # Panics
	///
	/// Panics if there are fewer than two stops.
	#[must_use]
	pub fn linear_gradient_between(
		start: Point<f32>, end: Point<f32>, stops: impl IntoIterator<Item = impl Into<BrushStop>>,
	) -> Self {
		Self::gradient(GradientShape::LinearBetween { start, end }, stops)
	}

	/// A gradient around `center`, as CSS's `conic-gradient`: it starts at `start_angle`, in
	/// degrees as in [`linear_gradient`](Self::linear_gradient), and turns clockwise, and a stop's
	/// percentage is how far round the turn it is, where 1 is a whole turn. `center` is in
	/// fractions of the width and the height of the box it fills, and the turn is in the box as it
	/// is, not stretched to a square.
	///
	/// [`tile`](Self::tile) says what it has before its first stop and past its last within the
	/// turn. A repeat shorter than a 256th of a turn is drawn that long.
	///
	/// # Panics
	///
	/// Panics if there are fewer than two stops.
	#[must_use]
	pub fn sweep_gradient(
		center: Point<f32>, start_angle: f32, stops: impl IntoIterator<Item = impl Into<BrushStop>>,
	) -> Self {
		Self::gradient(
			GradientShape::Sweep {
				center,
				start_angle,
			},
			stops,
		)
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
		center: Point<f32>, radius: f32, stops: impl IntoIterator<Item = impl Into<BrushStop>>,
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
	/// fills, keeping its ratio, with its middle at the box's middle, and the colors of its edges
	/// past them, where a letter or the tip of a stroke reaches past the box.
	/// [`fit`](Self::fit) and [`tile`](Self::tile) change these. An animated image plays. Until
	/// the image is loaded, and if it cannot be, a text is drawn in its color and a path is not
	/// painted.
	#[must_use]
	pub fn image(source: impl Into<ImageSource>) -> Self {
		let image = Image {
			source: source.into(),
			fit: ObjectFit::Cover,
			tile: TileMode::Clamp,
			opacity: 1.,
			area: None,
		};
		Self {
			fill: Fill::Image(Arc::new(image)),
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

	/// Fits an image brush's image in its box as [`object_fit`](crate::StyledImage::object_fit)
	/// fits an [`img`](crate::img)'s: [`ObjectFit::Cover`] unless this says otherwise. Has no
	/// effect on another brush.
	#[must_use]
	pub fn fit(mut self, fit: ObjectFit) -> Self {
		if let Fill::Image(image) = &mut self.fill {
			Arc::make_mut(image).fit = fit;
		}
		self
	}

	/// Sets what a gradient has before its first stop and past its last, or an image past its
	/// edges: [`TileMode::Clamp`] unless this says otherwise. A gradient repeats its stops from
	/// the first to the last, and an image itself as it is fitted. Has no effect on another brush.
	#[must_use]
	pub fn tile(mut self, mode: TileMode) -> Self {
		match &mut self.fill {
			Fill::Solid(_) | Fill::Pattern(_) => {}
			Fill::Gradient(gradient) => Arc::make_mut(gradient).tile = mode,
			Fill::Image(image) => Arc::make_mut(image).tile = mode,
		}
		self
	}

	/// Has a gradient repeat its stops, from the first to the last, before and past them, as
	/// CSS's `repeating-linear-gradient` and `repeating-radial-gradient` do, or an image repeat
	/// itself: [`tile`](Self::tile) with [`TileMode::Repeat`].
	#[must_use]
	pub fn repeating(self) -> Self {
		self.tile(TileMode::Repeat)
	}

	/// Fills `bounds` in the place of the box that what the brush is drawn in gives it. `bounds`
	/// is in the coordinates of that: a canvas's, as the points of a path are, or a text's, from
	/// its top left. A negative width or height mirrors the brush in it, and no width or height
	/// paints a path with nothing and draws a text in its color. Has no effect on a color.
	#[must_use]
	pub fn relative_to(mut self, bounds: Bounds<Pixels>) -> Self {
		match &mut self.fill {
			Fill::Solid(_) => {}
			Fill::Gradient(gradient) => Arc::make_mut(gradient).area = Some(bounds),
			Fill::Image(image) => Arc::make_mut(image).area = Some(bounds),
			Fill::Pattern(pattern) => Arc::make_mut(pattern).area = Some(bounds),
		}
		self
	}

	/// Has the brush's points and radii in pixels, in the coordinates that
	/// [`relative_to`](Self::relative_to) takes, which it is relative to a box 1 pixel square at
	/// the origin of.
	#[must_use]
	pub fn in_pixels(self) -> Self {
		self.relative_to(Bounds::new(Point::default(), size(px(1.), px(1.))))
	}

	/// The brush with its opacity multiplied by `factor`, held to 0 through 1, as
	/// [`Background::opacity`] does: the alpha of its color or of each of its gradient's colors,
	/// or how opaque its image is.
	#[must_use]
	pub fn opacity(&self, factor: f32) -> Self {
		let mut brush = self.clone();
		match &mut brush.fill {
			Fill::Solid(color) => *color = color.opacity(factor),
			Fill::Gradient(gradient) => {
				let gradient = Arc::make_mut(gradient);
				let stops = gradient.stops.to_vec().into_iter();
				gradient.stops = Stops::new(stops.map(|(stop, offset)| {
					let [r, g, b, a] = stop.color.0.to_be_bytes();
					let a = channel(f32::from(a) / 255. * factor.clamp(0., 1.));
					let color = wire::Rgba(u32::from_be_bytes([r, g, b, a]));
					(wire::ColorStop { color, ..stop }, offset)
				}));
			}
			Fill::Image(image) => Arc::make_mut(image).opacity *= factor.clamp(0., 1.),
			Fill::Pattern(pattern) => {
				let pattern = Arc::make_mut(pattern);
				pattern.color = pattern.color.opacity(factor);
			}
		}
		brush
	}

	/// The color of a solid brush.
	pub(crate) fn solid(&self) -> Option<Hsla> {
		match &self.fill {
			Fill::Solid(color) => Some(*color),
			Fill::Gradient(_) | Fill::Image(_) | Fill::Pattern(_) => None,
		}
	}

	/// The image that the brush is, which the props that send it keep the location of.
	pub(crate) fn image_source(&self) -> Option<&ImageSource> {
		match &self.fill {
			Fill::Image(image) => Some(&image.source),
			Fill::Solid(_) | Fill::Gradient(_) | Fill::Pattern(_) => None,
		}
	}

	/// The brush as the wire has it, filling its own box, or `area` if it has none, or the box of
	/// what it is drawn in if that is none too, with `source` where its image is loaded from. It
	/// is `None` if a number of it is not finite, which Android throws on.
	pub(crate) fn to_wire<'brush>(
		&'brush self, source: &'brush str, area: Option<&Bounds<Pixels>>,
	) -> Option<wire::Brush<'brush>> {
		let gradient = match &self.fill {
			Fill::Solid(color) => return Some(wire::Brush::Solid(rgba(*color))),
			Fill::Image(image) => {
				let area = image.area.as_ref().or(area).map(brush_area);
				let image_brush = wire::BrushImage {
					fit: object_fit(image.fit),
					tile: tile_mode(image.tile),
					opacity: image.opacity,
				};
				return (image.opacity.is_finite() && area.is_none_or(finite)).then_some(
					wire::Brush::Image {
						image: image_brush,
						source,
						area,
					},
				);
			}
			Fill::Pattern(pattern) => return pattern.to_wire(area),
			Fill::Gradient(gradient) => gradient,
		};
		let area = gradient.area.as_ref().or(area).map(brush_area);
		let stops = gradient.stops.places.as_records();
		let offsets = gradient.stops.offsets.as_records();
		if !stops.iter().all(|stop| stop.at.is_finite())
			|| !offsets.iter().all(f32::is_finite)
			|| !area.is_none_or(finite)
		{
			return None;
		}
		let sent = wire::BrushGradient {
			tile: tile_mode(gradient.tile),
			stops,
			offsets,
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
			GradientShape::LinearBetween { start, end } => {
				let line = wire::BrushLine {
					start_x: start.x,
					start_y: start.y,
					end_x: end.x,
					end_y: end.y,
				};
				[start.x, start.y, end.x, end.y]
					.into_iter()
					.all(f32::is_finite)
					.then_some(wire::Brush::LinearBetween {
						line,
						gradient: sent,
					})
			}
			GradientShape::Sweep {
				center,
				start_angle,
			} => {
				let sweep = wire::BrushSweep {
					center_x: center.x,
					center_y: center.y,
					start_angle,
				};
				[center.x, center.y, start_angle]
					.into_iter()
					.all(f32::is_finite)
					.then_some(wire::Brush::Sweep {
						sweep,
						gradient: sent,
					})
			}
		}
	}

	fn pattern(color: Hsla, shape: PatternShape) -> Self {
		let pattern = Pattern {
			shape,
			color,
			area: None,
		};
		Self {
			fill: Fill::Pattern(Arc::new(pattern)),
		}
	}

	fn gradient(
		shape: GradientShape, stops: impl IntoIterator<Item = impl Into<BrushStop>>,
	) -> Self {
		let stops = Stops::new(stops.into_iter().map(|stop| {
			let stop: BrushStop = stop.into();
			let place = wire::ColorStop {
				at: stop.fraction,
				color: rgba(stop.color),
			};
			(place, stop.offset.map(f32::from))
		}));
		let count = stops.places.as_records().iter().len();
		assert!(count >= 2, "a gradient has at least two stops, not {count}");
		let gradient = Gradient {
			shape,
			tile: TileMode::Clamp,
			stops,
			area: None,
		};
		Self {
			fill: Fill::Gradient(Arc::new(gradient)),
		}
	}

	fn gradient_shape(&mut self) -> Option<&mut GradientShape> {
		match &mut self.fill {
			Fill::Gradient(gradient) => Some(&mut Arc::make_mut(gradient).shape),
			Fill::Solid(_) | Fill::Image(_) | Fill::Pattern(_) => None,
		}
	}
}

fn brush_area(bounds: &Bounds<Pixels>) -> wire::BrushArea {
	wire::BrushArea {
		x: bounds.origin.x.into(),
		y: bounds.origin.y.into(),
		width: bounds.size.width.into(),
		height: bounds.size.height.into(),
	}
}

fn finite(area: wire::BrushArea) -> bool {
	[area.x, area.y, area.width, area.height]
		.into_iter()
		.all(f32::is_finite)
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

/// GPUI's gradients, with the stop nearer the start first, and its patterns.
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
			BackgroundTag::PatternSlash => {
				let (width, interval) = background.slash_lengths();
				Self::pattern(background.solid, PatternShape::Slash { width, interval })
			}
			BackgroundTag::Checkerboard => {
				Self::pattern(background.solid, PatternShape::Checkerboard {
					size: angle_or_radius,
				})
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
					GradientShape::LinearBetween { start, end } => {
						for number in [start.x, start.y, end.x, end.y] {
							number.to_bits().hash(state);
						}
					}
					GradientShape::Sweep {
						center,
						start_angle,
					} => {
						for number in [center.x, center.y, start_angle] {
							number.to_bits().hash(state);
						}
					}
				}
				gradient.tile.hash(state);
				for (stop, offset) in gradient.stops.to_vec() {
					stop.at.to_bits().hash(state);
					stop.color.hash(state);
					offset.map(f32::to_bits).hash(state);
				}
				gradient.area.hash(state);
			}
			Fill::Image(image) => {
				image.source.hash(state);
				object_fit(image.fit).hash(state);
				image.tile.hash(state);
				image.opacity.to_bits().hash(state);
				image.area.hash(state);
			}
			Fill::Pattern(pattern) => {
				pattern.color.hash(state);
				match pattern.shape {
					PatternShape::Slash { width, interval } => {
						width.to_bits().hash(state);
						interval.to_bits().hash(state);
					}
					PatternShape::Checkerboard { size } => size.to_bits().hash(state),
				}
				pattern.area.hash(state);
			}
		}
	}
}

mod serde_stops {
	use gpui_android_wire::{ColorStop, Rgba};
	use serde::de::Error;
	use serde::{Deserialize, Deserializer, Serializer};

	use super::Stops;

	pub(super) fn serialize<S: Serializer>(
		stops: &Stops, serializer: S,
	) -> Result<S::Ok, S::Error> {
		let stops = stops.to_vec().into_iter();
		serializer.collect_seq(stops.map(|(stop, offset)| (stop.at, offset, stop.color.0)))
	}

	pub(super) fn deserialize<'de, D: Deserializer<'de>>(
		deserializer: D,
	) -> Result<Stops, D::Error> {
		let stops = Vec::<(f32, Option<f32>, u32)>::deserialize(deserializer)?;
		if stops.len() < 2 {
			return Err(D::Error::invalid_length(stops.len(), &"at least two stops"));
		}
		Ok(Stops::new(stops.into_iter().map(|(at, offset, color)| {
			let color = Rgba(color);
			(ColorStop { at, color }, offset)
		})))
	}
}

mod serde_source {
	use serde::ser::Error;
	use serde::{Deserialize, Deserializer, Serialize, Serializer};

	use crate::{ImageSource, Resource};

	pub(super) fn serialize<S: Serializer>(
		source: &ImageSource, serializer: S,
	) -> Result<S::Ok, S::Error> {
		match source {
			ImageSource::Resource(resource) => resource.serialize(serializer),
			ImageSource::Render(_) | ImageSource::Image(_) => Err(S::Error::custom(
				"a brush of an image in memory has no location to serialize",
			)),
		}
	}

	pub(super) fn deserialize<'de, D: Deserializer<'de>>(
		deserializer: D,
	) -> Result<ImageSource, D::Error> {
		Resource::deserialize(deserializer).map(ImageSource::Resource)
	}
}
