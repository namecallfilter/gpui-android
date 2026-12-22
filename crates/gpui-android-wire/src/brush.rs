use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::display_list::NonNegative;
use crate::reader::Reader;
use crate::records::{Records, RecordsBuf, records};
use crate::value::{ObjectFit, Rgba, TileMode, Value, wire_enum, wire_struct};

wire_enum! {
	/// Which kind of brush follows, and so which fields it has.
	pub(crate) enum BrushTag {
		Solid = 0,
		Linear = 1,
		Radial = 2,
		Image = 3,
		LinearBetween = 4,
		Sweep = 5,
		/// The offsets of the stops of the gradient that follows, which is of another kind.
		Offsets = 6,
		Pattern = 7,
	}
}

wire_enum! {
	/// What a pattern repeats.
	pub enum PatternShape {
		/// Stripes that go up to the right at 45 degrees, each as wide along the box as the
		/// pattern's `size`, with the pattern's `gap` between them.
		Slash = 0,
		/// Squares with sides of the pattern's `size`, of which every other one is filled and the
		/// one at the box's top left is not.
		Checkerboard = 1,
	}
}

wire_enum! {
	/// The shape of a radial gradient.
	pub enum RadialShape {
		/// A circle with equal horizontal and vertical radii.
		Circle = 0,
		/// An ellipse whose horizontal and vertical radii scale with the brush's box.
		Ellipse = 1,
	}
}

wire_enum! {
	/// How the ending radii of a radial gradient are measured from the brush's box.
	pub enum RadialSize {
		/// Scales the box's shorter side (for [`RadialShape::Circle`]) or its width and height
		/// (for [`RadialShape::Ellipse`]) by `radius`.
		Box = 0,
		/// Reaches from the center to the farthest corner of the box (CSS `farthest-corner`),
		/// scaled by `radius`.
		FarthestCorner = 1,
	}
}

wire_struct! {
	/// A color at a place along a gradient.
	ColorStop {
		/// Where the color is, from 0 at the gradient's start to 1 at its end.
		at: f32,
		color: Rgba,
	}
}

/// The stops of a gradient, in the order they are along it.
pub type ColorStops<'text> = Records<'text, ColorStop>;

/// [`ColorStops`] as an engine keeps them, which is as it sends them.
pub type ColorStopsBuf = RecordsBuf<ColorStop>;

records!(ColorStop);

/// How far past its place each stop of a gradient is, in dp, in the order of the stops, or none if
/// each is at its place.
pub type StopOffsets<'text> = Records<'text, f32>;

/// [`StopOffsets`] as an engine keeps them, which is as it sends them.
pub type StopOffsetsBuf = RecordsBuf<f32>;

wire_struct! {
	/// The box that a brush fills, in dp, in the coordinates of what it is drawn in, in the place
	/// of the box that what it is drawn in gives it. A brush in a box of no width or height fills
	/// nothing, and one of a negative width or height is mirrored in it.
	BrushArea {
		x: f32,
		y: f32,
		width: f32,
		height: f32,
	}
}

wire_struct! {
	/// Where a radial gradient goes out from, in fractions of its box's width and height, and how
	/// far, as `shape` and `size` measure it from the box.
	BrushCircle {
		center_x: f32,
		center_y: f32,
		radius: NonNegative,
		shape: RadialShape,
		size: RadialSize,
	}
}

wire_struct! {
	/// The line that a gradient goes along, from its start at 0 to its end at 1, in fractions of
	/// its box's width and height.
	BrushLine {
		start_x: f32,
		start_y: f32,
		end_x: f32,
		end_y: f32,
	}
}

wire_struct! {
	/// Where a sweep gradient turns about, in fractions of its box's width and height, and the
	/// angle it starts at, in degrees as in CSS: 0 is up, and it turns clockwise.
	BrushSweep {
		center_x: f32,
		center_y: f32,
		start_angle: f32,
	}
}

wire_struct! {
	/// What a pattern brush repeats from the top left of its box, over what has no color. Lengths
	/// are in dp.
	BrushPattern {
		shape: PatternShape,
		color: Rgba,
		size: NonNegative,
		/// The gap between the stripes of a [`PatternShape::Slash`], and 0 for another shape.
		gap: NonNegative,
	}
}

/// What a gradient goes through, and what it has before its first stop and past its last.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrushGradient<'text> {
	/// Before its first stop and past its last: `Clamp` has the nearer end stop's color there,
	/// `Repeat` repeats its stops from the first to the last, `Mirror` repeats them turning back
	/// at each end, and `Decal` has nothing there.
	pub tile: TileMode,
	/// At least two, in the order they are along it: a stop before the one before it is where that
	/// one is. A color between two stops is mixed in sRGB.
	pub stops: ColorStops<'text>,
	/// As many as `stops`, or none: along the line of a linear gradient, and out from the center of
	/// a radial one, along its width. A sweep has no length, so its offsets change nothing.
	pub offsets: StopOffsets<'text>,
	/// Its own box, or none for the box of what it is drawn in.
	pub area: Option<BrushArea>,
}

impl<'text> BrushGradient<'text> {
	/// Its offsets are written in front of the kind of its brush.
	fn write(&self, out: &mut Vec<u8>) {
		self.tile.write(out);
		self.stops.write(out);
		self.area.write(out);
	}

	fn read(reader: &mut Reader<'text>, offsets: StopOffsets<'text>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		let gradient = Self {
			tile: Value::read(reader)?,
			stops: Value::read(reader)?,
			offsets,
			area: Value::read(reader)?,
		};
		if gradient.stops.count < 2 || ![0, gradient.stops.count].contains(&offsets.count) {
			return Err(malformed(offset));
		}
		Ok(gradient)
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		TileMode::skip(reader)?;
		ColorStops::skip(reader)?;
		Option::<BrushArea>::skip(reader)
	}
}

fn malformed(offset: usize) -> DecodeError {
	DecodeError {
		offset,
		kind: DecodeErrorKind::Malformed { type_name: "Brush" },
	}
}

wire_struct! {
	/// How an image brush draws its image in its box.
	BrushImage {
		/// How the image is fitted to the box, as an image node's is.
		fit: ObjectFit,
		/// What is past the image's edges: `Decal` has nothing there, `Clamp` the color at the
		/// nearer edge, and `Repeat` and `Mirror` the image again, as it is or mirrored.
		tile: TileMode,
		/// How opaque the image is, from 0 to 1.
		opacity: f32,
	}
}

/// What fills a shape, a text or a box: a color, a gradient, an image or a pattern.
///
/// All but a color fill a box: its own area if it has one, or else the box that what it
/// is drawn in gives it, which a host knows once it has laid that out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Brush<'text> {
	Solid(Rgba),
	/// A gradient along a line at `angle`, in degrees as in CSS: 0 is up, and it turns clockwise.
	/// The direction is turned as the box is stretched from a square, and the gradient spans the
	/// box along whichever of its sides the direction is then closer to, as in GPUI.
	Linear {
		angle: f32,
		gradient: BrushGradient<'text>,
	},
	/// A gradient out from a point, where a stop's place is how far out from it it is.
	Radial {
		circle: BrushCircle,
		gradient: BrushGradient<'text>,
	},
	/// A gradient along a line between two points.
	LinearBetween {
		line: BrushLine,
		gradient: BrushGradient<'text>,
	},
	/// A gradient around a point, as CSS's `conic-gradient`, where a stop's place is a fraction
	/// of a turn from where it starts.
	Sweep {
		sweep: BrushSweep,
		gradient: BrushGradient<'text>,
	},
	/// The image that a host loads from the URI `source`, as an image node's `ImageSource`, or
	/// nothing if that is empty or the host cannot load it, drawn in the box as `image` says.
	Image {
		image: BrushImage,
		source: &'text str,
		/// Its own box, or none for the box of what it is drawn in.
		area: Option<BrushArea>,
	},
	Pattern {
		pattern: BrushPattern,
		/// Its own box, or none for the box of what it is drawn in.
		area: Option<BrushArea>,
	},
}

impl Brush<'_> {
	/// The brush's own box, which a solid brush has none of.
	#[must_use]
	pub fn area(&self) -> Option<BrushArea> {
		match self {
			Self::Solid(_) => None,
			Self::Linear { gradient, .. }
			| Self::Radial { gradient, .. }
			| Self::LinearBetween { gradient, .. }
			| Self::Sweep { gradient, .. } => gradient.area,
			Self::Image { area, .. } | Self::Pattern { area, .. } => *area,
		}
	}
}

impl<'text> Value<'text> for Brush<'text> {
	fn write(&self, out: &mut Vec<u8>) {
		if let Self::Linear { gradient, .. }
		| Self::Radial { gradient, .. }
		| Self::LinearBetween { gradient, .. }
		| Self::Sweep { gradient, .. } = self
			&& gradient.offsets.count > 0
		{
			BrushTag::Offsets.write(out);
			gradient.offsets.write(out);
		}
		match self {
			Self::Solid(color) => {
				BrushTag::Solid.write(out);
				color.write(out);
			}
			Self::Linear { angle, gradient } => {
				BrushTag::Linear.write(out);
				angle.write(out);
				gradient.write(out);
			}
			Self::Radial { circle, gradient } => {
				BrushTag::Radial.write(out);
				circle.write(out);
				gradient.write(out);
			}
			Self::LinearBetween { line, gradient } => {
				BrushTag::LinearBetween.write(out);
				line.write(out);
				gradient.write(out);
			}
			Self::Sweep { sweep, gradient } => {
				BrushTag::Sweep.write(out);
				sweep.write(out);
				gradient.write(out);
			}
			Self::Image {
				image,
				source,
				area,
			} => {
				BrushTag::Image.write(out);
				image.write(out);
				source.write(out);
				area.write(out);
			}
			Self::Pattern { pattern, area } => {
				BrushTag::Pattern.write(out);
				pattern.write(out);
				area.write(out);
			}
		}
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let mut offset = reader.position();
		let mut tag = BrushTag::read(reader)?;
		let mut offsets = StopOffsets::NONE;
		if tag == BrushTag::Offsets {
			offsets = Value::read(reader)?;
			offset = reader.position();
			tag = BrushTag::read(reader)?;
			if matches!(tag, BrushTag::Solid | BrushTag::Image | BrushTag::Pattern) {
				return Err(malformed(offset));
			}
		}
		let gradient = |reader: &mut Reader<'text>| BrushGradient::read(reader, offsets);
		Ok(match tag {
			BrushTag::Offsets => return Err(malformed(offset)),
			BrushTag::Solid => Self::Solid(Value::read(reader)?),
			BrushTag::Linear => Self::Linear {
				angle: Value::read(reader)?,
				gradient: gradient(reader)?,
			},
			BrushTag::Radial => Self::Radial {
				circle: Value::read(reader)?,
				gradient: gradient(reader)?,
			},
			BrushTag::LinearBetween => Self::LinearBetween {
				line: Value::read(reader)?,
				gradient: gradient(reader)?,
			},
			BrushTag::Sweep => Self::Sweep {
				sweep: Value::read(reader)?,
				gradient: gradient(reader)?,
			},
			BrushTag::Image => Self::Image {
				image: Value::read(reader)?,
				source: Value::read(reader)?,
				area: Value::read(reader)?,
			},
			BrushTag::Pattern => Self::Pattern {
				pattern: Value::read(reader)?,
				area: Value::read(reader)?,
			},
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		match BrushTag::read(reader)? {
			BrushTag::Offsets => {
				StopOffsets::skip(reader)?;
				Self::skip(reader)
			}
			BrushTag::Solid => Rgba::skip(reader),
			BrushTag::Linear => {
				f32::skip(reader)?;
				BrushGradient::skip(reader)
			}
			BrushTag::Radial => {
				BrushCircle::skip(reader)?;
				BrushGradient::skip(reader)
			}
			BrushTag::LinearBetween => {
				BrushLine::skip(reader)?;
				BrushGradient::skip(reader)
			}
			BrushTag::Sweep => {
				BrushSweep::skip(reader)?;
				BrushGradient::skip(reader)
			}
			BrushTag::Image => {
				BrushImage::skip(reader)?;
				reader.skip_str()?;
				Option::<BrushArea>::skip(reader)
			}
			BrushTag::Pattern => {
				BrushPattern::skip(reader)?;
				Option::<BrushArea>::skip(reader)
			}
		}
	}
}
