use std::fmt::{self, Debug, Formatter};

use crate::blend_mode::BlendMode;
use crate::brush::Brush;
use crate::color_matrix::ColorMatrix;
use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::reader::Reader;
use crate::value::{ObjectFit, Rgba, Value, wire_enum, wire_struct};

wire_enum! {
	/// Which command of a display list follows.
	pub(crate) enum CommandTag {
		Fill = 0,
		Stroke = 1,
		Clip = 2,
		Transform = 3,
		End = 4,
		Quad = 5,
		Text = 6,
		Image = 7,
		ClipPath = 8,
		Layer = 9,
		Custom = 10,
		Blend = 11,
		Content = 12,
		StyledQuad = 13,
		DropShadow = 14,
		InsetShadow = 15,
	}
}

wire_enum! {
	/// Which points are inside a filled outline.
	pub enum FillRule {
		/// A point is inside if a ray from it crosses the outline an odd number of times.
		EvenOdd = 0,
		/// A point is inside if the outline winds around it a number of times other than zero.
		NonZero = 1,
	}
}

wire_enum! {
	/// What a stroke ends in, at the ends of a subpath that is not closed and of each dash.
	pub enum LineCap {
		/// The stroke ends where its outline does.
		Butt = 0,
		/// The stroke goes on past the end for half its width.
		Square = 1,
		/// The stroke ends in a half circle as wide as it is.
		Round = 2,
	}
}

wire_enum! {
	/// What a stroke draws on the outside of a corner of its outline.
	pub enum LineJoin {
		/// Its edges go on until they meet, unless they meet further from the corner than the
		/// miter limit times half the width: the corner is then beveled.
		Miter = 0,
		/// A circle as wide as the stroke.
		Round = 1,
		/// A line across from the end of one edge to the start of the next.
		Bevel = 2,
	}
}

wire_enum! {
	pub(crate) enum SegmentTag {
		MoveTo = 0,
		LineTo = 1,
		QuadTo = 2,
		CubicTo = 3,
		Close = 4,
	}
}

/// A number of a drawing that means nothing below 0, such as a width or a radius: a host draws one
/// that a transition moves below 0 at 0.
pub type NonNegative = f32;

wire_struct! {
	/// How an outline is stroked, apart from the lengths of its dashes. Lengths are in dp.
	Stroke {
		width: NonNegative,
		cap: LineCap,
		join: LineJoin,
		/// How far a miter can reach from its corner, in halves of the width.
		miter_limit: NonNegative,
		/// The fraction of the outline's length, over all of its subpaths, that the stroke starts
		/// at.
		trim_start: f32,
		/// The fraction of the outline's length that the stroke ends at.
		trim_end: f32,
		/// How far into its dashes the stroke starts: the length of them that it skips.
		dash_phase: f32,
	}
}

wire_struct! {
	/// A rectangle that what is drawn is clipped to, in dp.
	ClipRect {
		x: f32,
		y: f32,
		width: NonNegative,
		height: NonNegative,
	}
}

wire_struct! {
	/// A change of the coordinates that what is drawn is in: a point is scaled about the origin,
	/// then rotated about it, then moved by the translation.
	Transform {
		/// In dp.
		translate_x: f32,
		/// In dp.
		translate_y: f32,
		/// In degrees, clockwise.
		rotation: f32,
		scale_x: f32,
		scale_y: f32,
		/// In dp.
		origin_x: f32,
		/// In dp.
		origin_y: f32,
	}
}

wire_struct! {
	/// A rectangle with rounded corners and a border, in dp, drawn as a node's box is: its
	/// background fills it to its corners, which are no rounder than half its shorter side, and its
	/// border is drawn over that, inside its edges.
	Quad {
		x: f32,
		y: f32,
		width: NonNegative,
		height: NonNegative,
		top_left_radius: NonNegative,
		top_right_radius: NonNegative,
		bottom_right_radius: NonNegative,
		bottom_left_radius: NonNegative,
		background: Rgba,
		border_top_width: NonNegative,
		border_right_width: NonNegative,
		border_bottom_width: NonNegative,
		border_left_width: NonNegative,
		border_color: Rgba,
	}
}

wire_struct! {
	/// A shadow of a rectangle with rounded corners, in dp, as a [`BoxShadow`](crate::BoxShadow) is
	/// one of a node's box.
	QuadShadow {
		x: f32,
		y: f32,
		width: NonNegative,
		height: NonNegative,
		top_left_radius: NonNegative,
		top_right_radius: NonNegative,
		bottom_right_radius: NonNegative,
		bottom_left_radius: NonNegative,
		color: Rgba,
		offset_x: f32,
		offset_y: f32,
		blur: NonNegative,
		spread: f32,
	}
}

wire_struct! {
	/// How a line of text is drawn. The host lays it out, so the letters' places are not on the
	/// wire.
	TextLine {
		/// In dp, the point on the line that `anchor` places.
		x: f32,
		/// In dp, where the middle of the font's height is, halfway between its ascent and its
		/// descent.
		y: f32,
		/// The fraction of the line's width that is left of `x`: 0 starts the line at `x`, and 1
		/// ends it there.
		anchor: f32,
		/// In sp, which follows the system font scale.
		size: NonNegative,
		/// From 1 to 1000, where 400 is normal. A host holds it to that range.
		weight: f32,
		/// In ems.
		letter_spacing: f32,
		color: Rgba,
		italic: bool,
		underline: bool,
		strikethrough: bool,
	}
}

wire_struct! {
	/// A rectangle, in dp, that an image is fitted to as `fit` says and cut to the corners of,
	/// which are no rounder than half its shorter side.
	ImageRect {
		x: f32,
		y: f32,
		width: NonNegative,
		height: NonNegative,
		top_left_radius: NonNegative,
		top_right_radius: NonNegative,
		bottom_right_radius: NonNegative,
		bottom_left_radius: NonNegative,
		fit: ObjectFit,
		grayscale: bool,
	}
}

wire_struct! {
	/// A rectangle, in dp, that a command the app's own code on the host registered draws in.
	CommandRect {
		x: f32,
		y: f32,
		width: NonNegative,
		height: NonNegative,
	}
}

/// A part of an outline, from the point the part before it ends at. Points are in dp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
	/// Starts a subpath at the point.
	MoveTo {
		x: f32,
		y: f32,
	},
	LineTo {
		x: f32,
		y: f32,
	},
	/// A quadratic Bézier curve to the point.
	QuadTo {
		control_x: f32,
		control_y: f32,
		x: f32,
		y: f32,
	},
	/// A cubic Bézier curve to the point.
	CubicTo {
		control_a_x: f32,
		control_a_y: f32,
		control_b_x: f32,
		control_b_y: f32,
		x: f32,
		y: f32,
	},
	/// A line back to where the subpath started, which ends it.
	Close,
}

/// A command of a display list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command<'list> {
	/// Fills the outline.
	Fill {
		rule: FillRule,
		brush: Brush<'list>,
		segments: Segments<'list>,
	},
	/// Strokes the outline, solid or in dashes: lengths in dp that are drawn and left out in
	/// turn, starting with one that is drawn, and over again. A host holds each dash at 0 as it
	/// does a [`NonNegative`].
	Stroke {
		stroke: Stroke,
		dashes: Floats<'list>,
		brush: Brush<'list>,
		segments: Segments<'list>,
	},
	/// Clips what is drawn up to the matching [`End`](Self::End) to the rectangle, in the
	/// coordinates it is in.
	Clip(ClipRect),
	/// Draws what is up to the matching [`End`](Self::End) in other coordinates.
	Transform(Transform),
	/// Clips what is drawn up to the matching [`End`](Self::End) to the inside of the outline, by
	/// the rule, in the coordinates it is in.
	ClipPath {
		rule: FillRule,
		segments: Segments<'list>,
	},
	/// Draws what is up to the matching [`End`](Self::End) on a layer of its own, which is then
	/// drawn at `opacity`, held from 0 to 1, with each of its colors multiplied by
	/// `color_matrix`: either none, or 20 numbers that are a 4 by 5 matrix row by row, as
	/// Android's `ColorMatrix` has them, with its offsets from 0 to 255.
	Layer {
		opacity: f32,
		color_matrix: ColorMatrix<'list>,
	},
	/// Combines each thing drawn up to the matching [`End`](Self::End) with what is under it by the
	/// mode: a layer as one picture, inside of which the mode is `SourceOver` again.
	Blend(BlendMode),
	/// Draws what the node shows that the list is a
	/// [`ContentDrawing`](crate::Prop::ContentDrawing) of, at the node's own size whatever size the
	/// list was recorded for, as one picture where a blend mode combines it. A canvas has nothing to
	/// draw for it.
	Content,
	/// Ends the innermost clip, transform, layer or blend.
	End,
	/// Draws the quad.
	Quad(Quad),
	/// Draws the quad, filled with `brush` in place of its `background`, and with its border in
	/// dashes if `dashed`, as a node's [`BorderDashed`](crate::Prop::BorderDashed) has it.
	StyledQuad {
		dashed: bool,
		brush: Brush<'list>,
		quad: Quad,
	},
	/// Draws the shadow that the rectangle casts, as [`BoxShadows`](crate::Prop::BoxShadows) are
	/// drawn.
	DropShadow(QuadShadow),
	/// Draws the shadow inside the rectangle, as [`InsetShadows`](crate::Prop::InsetShadows) are
	/// drawn.
	InsetShadow(QuadShadow),
	/// Draws `text` on one line in the font family `family`, as `line` says.
	Text {
		line: TextLine,
		family: &'list str,
		text: &'list str,
	},
	/// Draws the image at the URI `source` in `rect` once the host has loaded it, and nothing if
	/// `source` is empty or the host cannot load it.
	Image { rect: ImageRect, source: &'list str },
	/// Has the command that the app's own code on the host registered as `name` draw in `rect`,
	/// with `numbers` and with `arguments`, the text of a JSON object.
	Custom {
		rect: CommandRect,
		numbers: Floats<'list>,
		name: &'list str,
		arguments: &'list str,
	},
}

/// What a canvas draws, as commands in the order they are drawn, in the coordinates of a canvas
/// of the size the list was recorded for: dp from its top left corner. A host that lays the
/// canvas out at another size scales the list to it.
///
/// A brush that fills or strokes an outline and is not solid has its own area, in the
/// coordinates of the outline's points, and so has a quad's, from the quad's top left corner.
///
/// Two lists match when their commands are of the same variants, with the same rules, caps,
/// joins, fits, flags, blend modes, kinds of brush, tile modes, numbers of dashes and stops,
/// numbers in a color matrix and in a command the host registered, variants of segments and
/// strings: each number and each color of one is then where a number or a color of the other is.
#[derive(Clone, Copy, PartialEq)]
pub struct DisplayList<'list> {
	width: f32,
	height: f32,
	count: u32,
	/// Each command as it is on the wire, one after another.
	encoded: &'list [u8],
}

impl<'list> DisplayList<'list> {
	/// A list of no commands, for a canvas of no size.
	pub const NONE: Self = Self {
		width: 0.,
		height: 0.,
		count: 0,
		encoded: &[],
	};

	/// The width of the canvas the list was recorded for, in dp.
	#[must_use]
	pub fn width(&self) -> f32 {
		self.width
	}

	/// The height of the canvas the list was recorded for, in dp.
	#[must_use]
	pub fn height(&self) -> f32 {
		self.height
	}

	/// The commands, in the order they are drawn.
	#[expect(
		clippy::missing_panics_doc,
		reason = "a list is checked when it is read or written, so reading it again cannot fail"
	)]
	pub fn commands(&self) -> impl ExactSizeIterator<Item = Command<'list>> {
		let mut reader = Reader::new(self.encoded);
		(0..self.count).map(move |_| {
			Command::read(&mut reader)
				.expect("each command was checked when it was read or written")
		})
	}
}

impl Debug for DisplayList<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("DisplayList")
			.field("width", &self.width)
			.field("height", &self.height)
			.field("commands", &self.commands().collect::<Vec<_>>())
			.finish()
	}
}

impl<'list> Value<'list> for DisplayList<'list> {
	fn write(&self, out: &mut Vec<u8>) {
		self.width.write(out);
		self.height.write(out);
		self.count.write(out);
		let len = u32::try_from(self.encoded.len()).expect("a display list is shorter than 4 GiB");
		len.write(out);
		out.extend_from_slice(self.encoded);
	}

	fn read(reader: &mut Reader<'list>) -> Result<Self, DecodeError> {
		let width = reader.f32()?;
		let height = reader.f32()?;
		let count = reader.u32()?;
		let len = reader.u32()?;
		let start = reader.position();
		let encoded = reader.take_items(len, 1)?;
		let mut commands = Reader::new(encoded);
		let mut open = 0_u32;
		for _ in 0..count {
			let offset = start + commands.position();
			let command = Command::read(&mut commands).map_err(|error| DecodeError {
				offset: start + error.offset,
				..error
			})?;
			match command {
				Command::Clip(_)
				| Command::Transform(_)
				| Command::ClipPath { .. }
				| Command::Layer { .. }
				| Command::Blend(_) => open += 1,
				Command::End => {
					open = open
						.checked_sub(1)
						.ok_or(malformed(offset, "DisplayList"))?;
				}
				Command::Fill { .. }
				| Command::Stroke { .. }
				| Command::Quad(_)
				| Command::StyledQuad { .. }
				| Command::DropShadow(_)
				| Command::InsetShadow(_)
				| Command::Text { .. }
				| Command::Image { .. }
				| Command::Custom { .. }
				| Command::Content => {}
			}
		}
		if open != 0 || !commands.is_at_end() {
			return Err(malformed(start, "DisplayList"));
		}
		Ok(Self {
			width,
			height,
			count,
			encoded,
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(12)?;
		let len = reader.u32()?;
		reader.skip_items(len, 1)
	}
}

/// A display list as an engine records it, which is as it sends it.
#[derive(Clone, Default, PartialEq)]
pub struct DisplayListBuf {
	width: f32,
	height: f32,
	count: u32,
	encoded: Vec<u8>,
	/// How many clips, transforms, layers and blends are not ended yet.
	open: u32,
}

impl DisplayListBuf {
	/// A list of no commands yet, for a canvas `width` by `height` dp.
	#[must_use]
	pub fn new(width: f32, height: f32) -> Self {
		Self {
			width,
			height,
			..Self::default()
		}
	}

	/// Adds a command that fills the outline `segments` with `brush`.
	pub fn fill(&mut self, rule: FillRule, brush: Brush<'_>, segments: &[Segment]) {
		CommandTag::Fill.write(&mut self.encoded);
		rule.write(&mut self.encoded);
		brush.write(&mut self.encoded);
		write_segments(segments, &mut self.encoded);
		self.count += 1;
	}

	/// Adds a command that strokes the outline `segments` with `brush`, with `dashes` as
	/// [`Command::Stroke`] has them.
	pub fn stroke(
		&mut self, stroke: &Stroke, dashes: &[f32], brush: Brush<'_>, segments: &[Segment],
	) {
		CommandTag::Stroke.write(&mut self.encoded);
		stroke.write(&mut self.encoded);
		count(dashes).write(&mut self.encoded);
		for dash in dashes {
			dash.write(&mut self.encoded);
		}
		brush.write(&mut self.encoded);
		write_segments(segments, &mut self.encoded);
		self.count += 1;
	}

	/// Adds a command that draws `quad`.
	pub fn quad(&mut self, quad: &Quad) {
		CommandTag::Quad.write(&mut self.encoded);
		quad.write(&mut self.encoded);
		self.count += 1;
	}

	/// Adds a command that draws `quad` filled with `brush`, and with its border in dashes if
	/// `dashed`.
	pub fn styled_quad(&mut self, brush: Brush<'_>, dashed: bool, quad: &Quad) {
		CommandTag::StyledQuad.write(&mut self.encoded);
		dashed.write(&mut self.encoded);
		brush.write(&mut self.encoded);
		quad.write(&mut self.encoded);
		self.count += 1;
	}

	/// Adds a command that draws the shadow that a rectangle casts.
	pub fn drop_shadow(&mut self, shadow: &QuadShadow) {
		self.tagged_shadow(CommandTag::DropShadow, shadow);
	}

	/// Adds a command that draws the shadow inside a rectangle.
	pub fn inset_shadow(&mut self, shadow: &QuadShadow) {
		self.tagged_shadow(CommandTag::InsetShadow, shadow);
	}

	fn tagged_shadow(&mut self, tag: CommandTag, shadow: &QuadShadow) {
		tag.write(&mut self.encoded);
		shadow.write(&mut self.encoded);
		self.count += 1;
	}

	/// Adds a command that draws `text` on one line in the font family `family`.
	pub fn text(&mut self, line: &TextLine, family: &str, text: &str) {
		CommandTag::Text.write(&mut self.encoded);
		line.write(&mut self.encoded);
		family.write(&mut self.encoded);
		text.write(&mut self.encoded);
		self.count += 1;
	}

	/// Adds a command that draws the image at the URI `source` in `rect`.
	pub fn image(&mut self, rect: &ImageRect, source: &str) {
		CommandTag::Image.write(&mut self.encoded);
		rect.write(&mut self.encoded);
		source.write(&mut self.encoded);
		self.count += 1;
	}

	/// Adds a command that the app's own code on the host registered as `name`, which draws in
	/// `rect` with `numbers` and with `arguments`, the text of a JSON object.
	pub fn custom(&mut self, rect: &CommandRect, numbers: &[f32], name: &str, arguments: &str) {
		CommandTag::Custom.write(&mut self.encoded);
		rect.write(&mut self.encoded);
		count(numbers).write(&mut self.encoded);
		for number in numbers {
			number.write(&mut self.encoded);
		}
		name.write(&mut self.encoded);
		arguments.write(&mut self.encoded);
		self.count += 1;
	}

	/// Adds a command that clips what is drawn to `rect` until [`end`](Self::end).
	pub fn clip(&mut self, rect: &ClipRect) {
		CommandTag::Clip.write(&mut self.encoded);
		rect.write(&mut self.encoded);
		self.count += 1;
		self.open += 1;
	}

	/// Adds a command that draws what is added until [`end`](Self::end) in other coordinates.
	pub fn transform(&mut self, transform: &Transform) {
		CommandTag::Transform.write(&mut self.encoded);
		transform.write(&mut self.encoded);
		self.count += 1;
		self.open += 1;
	}

	/// Adds a command that clips what is drawn to the inside of the outline `segments` until
	/// [`end`](Self::end).
	pub fn clip_path(&mut self, rule: FillRule, segments: &[Segment]) {
		CommandTag::ClipPath.write(&mut self.encoded);
		rule.write(&mut self.encoded);
		write_segments(segments, &mut self.encoded);
		self.count += 1;
		self.open += 1;
	}

	/// Adds a command that draws what is added until [`end`](Self::end) on a layer, as
	/// [`Command::Layer`] has it.
	pub fn layer(&mut self, opacity: f32, color_matrix: Option<&[f32; 20]>) {
		CommandTag::Layer.write(&mut self.encoded);
		opacity.write(&mut self.encoded);
		let numbers = color_matrix.map_or(&[][..], |matrix| matrix);
		count(numbers).write(&mut self.encoded);
		for number in numbers {
			number.write(&mut self.encoded);
		}
		self.count += 1;
		self.open += 1;
	}

	/// Adds a command that combines each thing added until [`end`](Self::end) with what is under it
	/// by `mode`, as [`Command::Blend`] has it.
	pub fn blend(&mut self, mode: BlendMode) {
		CommandTag::Blend.write(&mut self.encoded);
		mode.write(&mut self.encoded);
		self.count += 1;
		self.open += 1;
	}

	/// Adds a command that draws what the node shows that the list is drawn around.
	pub fn content(&mut self) {
		CommandTag::Content.write(&mut self.encoded);
		self.count += 1;
	}

	/// Adds the commands of `list`, whatever size it was recorded for.
	///
	/// # Panics
	///
	/// Panics if a clip, a transform, a layer or a blend of `list` is not ended.
	pub fn append(&mut self, list: &Self) {
		let list = list.as_list();
		self.encoded.extend_from_slice(list.encoded);
		self.count += list.count;
	}

	/// Whether the next command added is combined with what is under it by another blend mode than
	/// `SourceOver`.
	#[must_use]
	pub fn is_blending(&self) -> bool {
		let mut open = Vec::new();
		for command in self.list().commands() {
			match command {
				Command::Clip(_) | Command::Transform(_) | Command::ClipPath { .. } => {
					open.push(None);
				}
				Command::Layer { .. } => open.push(Some(BlendMode::SourceOver)),
				Command::Blend(mode) => open.push(Some(mode)),
				Command::End => {
					open.pop();
				}
				_ => {}
			}
		}
		let mode = open.into_iter().rev().flatten().next();
		mode.is_some_and(|mode| mode != BlendMode::SourceOver)
	}

	/// Adds the command that ends the innermost clip, transform, layer or blend.
	///
	/// # Panics
	///
	/// Panics if every clip, transform, layer and blend is ended.
	pub fn end(&mut self) {
		self.open = self
			.open
			.checked_sub(1)
			.expect("a list ends only a clip, a transform, a layer or a blend that it has");
		CommandTag::End.write(&mut self.encoded);
		self.count += 1;
	}

	/// The list as a prop takes it.
	///
	/// # Panics
	///
	/// Panics if a clip, a transform, a layer or a blend is not ended.
	#[must_use]
	pub fn as_list(&self) -> DisplayList<'_> {
		assert_eq!(
			self.open, 0,
			"a list is sent with each clip, transform, layer and blend ended"
		);
		self.list()
	}

	fn list(&self) -> DisplayList<'_> {
		DisplayList {
			width: self.width,
			height: self.height,
			count: self.count,
			encoded: &self.encoded,
		}
	}
}

impl Debug for DisplayListBuf {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(&self.list(), f)
	}
}

/// Lengths in dp, as they are on the wire.
#[derive(Clone, Copy, PartialEq)]
pub struct Floats<'list> {
	count: u32,
	encoded: &'list [u8],
}

impl Floats<'_> {
	/// The lengths, in order.
	pub fn iter(&self) -> impl ExactSizeIterator<Item = f32> {
		let (lengths, _) = self.encoded.as_chunks();
		lengths.iter().map(|&bytes| f32::from_le_bytes(bytes))
	}
}

impl Debug for Floats<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_list().entries(self.iter()).finish()
	}
}

impl<'list> Value<'list> for Floats<'list> {
	fn write(&self, out: &mut Vec<u8>) {
		self.count.write(out);
		out.extend_from_slice(self.encoded);
	}

	fn read(reader: &mut Reader<'list>) -> Result<Self, DecodeError> {
		let count = reader.u32()?;
		let encoded = reader.take_items(count, 4)?;
		Ok(Self { count, encoded })
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		let count = reader.u32()?;
		reader.skip_items(count, 4)
	}
}

/// The segments of an outline, as they are on the wire.
#[derive(Clone, Copy, PartialEq)]
pub struct Segments<'list> {
	count: u32,
	encoded: &'list [u8],
}

impl Segments<'_> {
	/// The segments, in order.
	#[expect(
		clippy::missing_panics_doc,
		reason = "segments are checked when they are read or written, so reading them again cannot fail"
	)]
	pub fn iter(&self) -> impl ExactSizeIterator<Item = Segment> {
		let mut reader = Reader::new(self.encoded);
		(0..self.count).map(move |_| {
			Segment::read(&mut reader)
				.expect("each segment was checked when it was read or written")
		})
	}
}

impl Debug for Segments<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_list().entries(self.iter()).finish()
	}
}

impl<'list> Value<'list> for Segments<'list> {
	fn write(&self, out: &mut Vec<u8>) {
		self.count.write(out);
		out.extend_from_slice(self.encoded);
	}

	fn read(reader: &mut Reader<'list>) -> Result<Self, DecodeError> {
		let count = reader.u32()?;
		let start = reader.position();
		for _ in 0..count {
			Segment::read(reader)?;
		}
		Ok(Self {
			count,
			encoded: reader.since(start),
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		let count = reader.u32()?;
		for _ in 0..count {
			Segment::skip(reader)?;
		}
		Ok(())
	}
}

pub(crate) fn write_segments(segments: &[Segment], out: &mut Vec<u8>) {
	count(segments).write(out);
	for segment in segments {
		segment.write(out);
	}
}

fn count<T>(items: &[T]) -> u32 {
	u32::try_from(items.len()).expect("a display list has fewer than 2^32 of anything")
}

impl<'list> Value<'list> for Command<'list> {
	fn write(&self, out: &mut Vec<u8>) {
		match self {
			Self::Fill {
				rule,
				brush,
				segments,
			} => {
				CommandTag::Fill.write(out);
				rule.write(out);
				brush.write(out);
				segments.write(out);
			}
			Self::Stroke {
				stroke,
				dashes,
				brush,
				segments,
			} => {
				CommandTag::Stroke.write(out);
				stroke.write(out);
				dashes.write(out);
				brush.write(out);
				segments.write(out);
			}
			Self::Clip(rect) => {
				CommandTag::Clip.write(out);
				rect.write(out);
			}
			Self::Transform(transform) => {
				CommandTag::Transform.write(out);
				transform.write(out);
			}
			Self::ClipPath { rule, segments } => {
				CommandTag::ClipPath.write(out);
				rule.write(out);
				segments.write(out);
			}
			Self::Layer {
				opacity,
				color_matrix,
			} => {
				CommandTag::Layer.write(out);
				opacity.write(out);
				color_matrix.write(out);
			}
			Self::Content => CommandTag::Content.write(out),
			Self::Blend(mode) => {
				CommandTag::Blend.write(out);
				mode.write(out);
			}
			Self::End => CommandTag::End.write(out),
			Self::Quad(quad) => {
				CommandTag::Quad.write(out);
				quad.write(out);
			}
			Self::StyledQuad {
				dashed,
				brush,
				quad,
			} => {
				CommandTag::StyledQuad.write(out);
				dashed.write(out);
				brush.write(out);
				quad.write(out);
			}
			Self::DropShadow(shadow) => {
				CommandTag::DropShadow.write(out);
				shadow.write(out);
			}
			Self::InsetShadow(shadow) => {
				CommandTag::InsetShadow.write(out);
				shadow.write(out);
			}
			Self::Text { line, family, text } => {
				CommandTag::Text.write(out);
				line.write(out);
				family.write(out);
				text.write(out);
			}
			Self::Image { rect, source } => {
				CommandTag::Image.write(out);
				rect.write(out);
				source.write(out);
			}
			Self::Custom {
				rect,
				numbers,
				name,
				arguments,
			} => {
				CommandTag::Custom.write(out);
				rect.write(out);
				numbers.write(out);
				name.write(out);
				arguments.write(out);
			}
		}
	}

	fn read(reader: &mut Reader<'list>) -> Result<Self, DecodeError> {
		Ok(match CommandTag::read(reader)? {
			CommandTag::Fill => Self::Fill {
				rule: Value::read(reader)?,
				brush: placed_brush(reader)?,
				segments: Value::read(reader)?,
			},
			CommandTag::Stroke => Self::Stroke {
				stroke: Value::read(reader)?,
				dashes: Value::read(reader)?,
				brush: placed_brush(reader)?,
				segments: Value::read(reader)?,
			},
			CommandTag::Clip => Self::Clip(Value::read(reader)?),
			CommandTag::Transform => Self::Transform(Value::read(reader)?),
			CommandTag::ClipPath => Self::ClipPath {
				rule: Value::read(reader)?,
				segments: Value::read(reader)?,
			},
			CommandTag::Layer => Self::Layer {
				opacity: Value::read(reader)?,
				color_matrix: Value::read(reader)?,
			},
			CommandTag::Blend => Self::Blend(Value::read(reader)?),
			CommandTag::Content => Self::Content,
			CommandTag::End => Self::End,
			CommandTag::Quad => Self::Quad(Value::read(reader)?),
			CommandTag::StyledQuad => Self::StyledQuad {
				dashed: Value::read(reader)?,
				brush: placed_brush(reader)?,
				quad: Value::read(reader)?,
			},
			CommandTag::DropShadow => Self::DropShadow(Value::read(reader)?),
			CommandTag::InsetShadow => Self::InsetShadow(Value::read(reader)?),
			CommandTag::Text => Self::Text {
				line: Value::read(reader)?,
				family: Value::read(reader)?,
				text: Value::read(reader)?,
			},
			CommandTag::Image => Self::Image {
				rect: Value::read(reader)?,
				source: Value::read(reader)?,
			},
			CommandTag::Custom => Self::Custom {
				rect: Value::read(reader)?,
				numbers: Value::read(reader)?,
				name: Value::read(reader)?,
				arguments: Value::read(reader)?,
			},
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		match CommandTag::read(reader)? {
			CommandTag::Fill => {
				FillRule::skip(reader)?;
				Brush::skip(reader)?;
				Segments::skip(reader)
			}
			CommandTag::Stroke => {
				Stroke::skip(reader)?;
				Floats::skip(reader)?;
				Brush::skip(reader)?;
				Segments::skip(reader)
			}
			CommandTag::Clip => ClipRect::skip(reader),
			CommandTag::Transform => Transform::skip(reader),
			CommandTag::ClipPath => {
				FillRule::skip(reader)?;
				Segments::skip(reader)
			}
			CommandTag::Layer => {
				f32::skip(reader)?;
				ColorMatrix::skip(reader)
			}
			CommandTag::Blend => BlendMode::skip(reader),
			CommandTag::Content | CommandTag::End => Ok(()),
			CommandTag::Quad => Quad::skip(reader),
			CommandTag::StyledQuad => {
				bool::skip(reader)?;
				Brush::skip(reader)?;
				Quad::skip(reader)
			}
			CommandTag::DropShadow | CommandTag::InsetShadow => QuadShadow::skip(reader),
			CommandTag::Text => {
				TextLine::skip(reader)?;
				reader.skip_str()?;
				reader.skip_str()
			}
			CommandTag::Image => {
				ImageRect::skip(reader)?;
				reader.skip_str()
			}
			CommandTag::Custom => {
				CommandRect::skip(reader)?;
				Floats::skip(reader)?;
				reader.skip_str()?;
				reader.skip_str()
			}
		}
	}
}

/// Reads a brush that has its own area unless it is solid.
fn placed_brush<'list>(reader: &mut Reader<'list>) -> Result<Brush<'list>, DecodeError> {
	let offset = reader.position();
	let brush: Brush<'list> = Value::read(reader)?;
	if !matches!(brush, Brush::Solid(_)) && brush.area().is_none() {
		return Err(malformed(offset, "Command"));
	}
	Ok(brush)
}

fn malformed(offset: usize, type_name: &'static str) -> DecodeError {
	DecodeError {
		offset,
		kind: DecodeErrorKind::Malformed { type_name },
	}
}

impl Value<'_> for Segment {
	fn write(&self, out: &mut Vec<u8>) {
		let (tag, numbers): (_, &[f32]) = match *self {
			Self::MoveTo { x, y } => (SegmentTag::MoveTo, &[x, y]),
			Self::LineTo { x, y } => (SegmentTag::LineTo, &[x, y]),
			Self::QuadTo {
				control_x,
				control_y,
				x,
				y,
			} => (SegmentTag::QuadTo, &[control_x, control_y, x, y]),
			Self::CubicTo {
				control_a_x,
				control_a_y,
				control_b_x,
				control_b_y,
				x,
				y,
			} => (SegmentTag::CubicTo, &[
				control_a_x,
				control_a_y,
				control_b_x,
				control_b_y,
				x,
				y,
			]),
			Self::Close => (SegmentTag::Close, &[]),
		};
		tag.write(out);
		for number in numbers {
			number.write(out);
		}
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		Ok(match SegmentTag::read(reader)? {
			SegmentTag::MoveTo => Self::MoveTo {
				x: reader.f32()?,
				y: reader.f32()?,
			},
			SegmentTag::LineTo => Self::LineTo {
				x: reader.f32()?,
				y: reader.f32()?,
			},
			SegmentTag::QuadTo => Self::QuadTo {
				control_x: reader.f32()?,
				control_y: reader.f32()?,
				x: reader.f32()?,
				y: reader.f32()?,
			},
			SegmentTag::CubicTo => Self::CubicTo {
				control_a_x: reader.f32()?,
				control_a_y: reader.f32()?,
				control_b_x: reader.f32()?,
				control_b_y: reader.f32()?,
				x: reader.f32()?,
				y: reader.f32()?,
			},
			SegmentTag::Close => Self::Close,
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		match SegmentTag::read(reader)? {
			SegmentTag::MoveTo | SegmentTag::LineTo => reader.skip(8),
			SegmentTag::QuadTo => reader.skip(16),
			SegmentTag::CubicTo => reader.skip(24),
			SegmentTag::Close => Ok(()),
		}
	}
}
