use std::fmt::{self, Debug, Formatter};

use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::reader::Reader;

/// A type with one fixed encoding, so a value on the wire needs no type tag.
pub(crate) trait Value<'text>: Sized {
	/// Encoded byte length when every value of this type has the same size on the wire.
	const FIXED_SIZE: Option<u32> = None;

	fn write(&self, out: &mut Vec<u8>);
	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError>;

	/// Advances `reader` past one encoded value without decoding or UTF-8 validating its payload.
	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError>;
}

pub(crate) const fn sum_fixed(sizes: &[Option<u32>]) -> Option<u32> {
	let mut total = 0_u32;
	let mut i = 0;
	while i < sizes.len() {
		match sizes[i] {
			Some(size) => total += size,
			None => return None,
		}
		i += 1;
	}
	Some(total)
}

/// Defines an enum sent as its one-byte code.
macro_rules! wire_enum {
	($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $code:literal,)+ }) => {
		$(#[$meta])*
		#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
		#[repr(u8)]
		$vis enum $name {
			$($(#[$variant_meta])* $variant = $code,)+
		}

		#[cfg(test)]
		impl $name {
			pub(crate) const VARIANTS: &[(&str, u16)] = &[$((stringify!($variant), $code),)+];
		}

		impl $crate::value::Value<'_> for $name {
			const FIXED_SIZE: Option<u32> = Some(1);

			fn write(&self, out: &mut Vec<u8>) {
				out.push(*self as u8);
			}

			fn read(
				reader: &mut $crate::reader::Reader<'_>,
			) -> Result<Self, $crate::decode_error::DecodeError> {
				let offset = reader.position();
				match reader.u8()? {
					$($code => Ok(Self::$variant),)+
					code => Err($crate::decode_error::DecodeError {
						offset,
						kind: $crate::decode_error::DecodeErrorKind::UnknownCode {
							type_name: stringify!($name),
							code: u16::from(code),
						},
					}),
				}
			}

			fn skip(
				reader: &mut $crate::reader::Reader<'_>,
			) -> Result<(), $crate::decode_error::DecodeError> {
				reader.skip(1)
			}
		}
	};
}
pub(crate) use wire_enum;

/// Declares the fields of a struct that crosses the wire once: the struct, how it is encoded,
/// which is each field in the order they are declared, and the names and types that the Kotlin
/// host's copy is generated from. A struct that borrows text from the batch is declared with the
/// lifetime `'text`.
macro_rules! wire_struct {
	(
		$(#[$struct_meta:meta])*
		$name:ident $(<$text:lifetime>)? { $($(#[$meta:meta])* $field:ident: $value:ty,)+ }
	) => {
		$(#[$struct_meta])*
		#[derive(Debug, Clone, Copy, PartialEq)]
		pub struct $name $(<$text>)? {
			$($(#[$meta])* pub $field: $value,)+
		}

		#[cfg(test)]
		impl $(<$text>)? $name $(<$text>)? {
			pub(crate) const FIELDS: &'static [(&'static str, &'static str)] =
				&[$((stringify!($field), stringify!($value)),)+];
		}

		impl<'text> $crate::value::Value<'text> for $name $(<$text>)? {
			const FIXED_SIZE: Option<u32> =
				$crate::value::sum_fixed(&[$(<$value as $crate::value::Value>::FIXED_SIZE,)+]);

			fn write(&self, out: &mut Vec<u8>) {
				$(self.$field.write(out);)+
			}

			fn read(
				reader: &mut $crate::reader::Reader<'text>,
			) -> Result<Self, $crate::decode_error::DecodeError> {
				Ok(Self {
					$($field: $crate::value::Value::read(reader)?,)+
				})
			}

			fn skip(
				reader: &mut $crate::reader::Reader<'_>,
			) -> Result<(), $crate::decode_error::DecodeError> {
				if let Some(size) = Self::FIXED_SIZE {
					return reader.skip(usize::try_from(size).expect("wire struct size fits in usize"));
				}
				$(<$value as $crate::value::Value>::skip(reader)?;)+
				Ok(())
			}
		}
	};
}
pub(crate) use wire_struct;

impl Value<'_> for bool {
	const FIXED_SIZE: Option<u32> = Some(1);

	fn write(&self, out: &mut Vec<u8>) {
		out.push(u8::from(*self));
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		match reader.u8()? {
			0 => Ok(false),
			1 => Ok(true),
			code => Err(DecodeError {
				offset,
				kind: DecodeErrorKind::UnknownCode {
					type_name: "bool",
					code: u16::from(code),
				},
			}),
		}
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(1)
	}
}

impl<'text, V: Value<'text>> Value<'text> for Option<V> {
	fn write(&self, out: &mut Vec<u8>) {
		out.push(u8::from(self.is_some()));
		if let Some(value) = self {
			value.write(out);
		}
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		if bool::read(reader)? {
			V::read(reader).map(Some)
		} else {
			Ok(None)
		}
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		if reader.u8()? != 0 {
			V::skip(reader)?;
		}
		Ok(())
	}
}

impl Value<'_> for f32 {
	const FIXED_SIZE: Option<u32> = Some(4);

	fn write(&self, out: &mut Vec<u8>) {
		out.extend_from_slice(&self.to_le_bytes());
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		reader.f32()
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(4)
	}
}

impl Value<'_> for i32 {
	const FIXED_SIZE: Option<u32> = Some(4);

	fn write(&self, out: &mut Vec<u8>) {
		out.extend_from_slice(&self.to_le_bytes());
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		reader.u32().map(u32::cast_signed)
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(4)
	}
}

impl Value<'_> for u16 {
	const FIXED_SIZE: Option<u32> = Some(2);

	fn write(&self, out: &mut Vec<u8>) {
		out.extend_from_slice(&self.to_le_bytes());
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		reader.u16()
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(2)
	}
}

impl Value<'_> for u32 {
	const FIXED_SIZE: Option<u32> = Some(4);

	fn write(&self, out: &mut Vec<u8>) {
		out.extend_from_slice(&self.to_le_bytes());
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		reader.u32()
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(4)
	}
}

impl<'text> Value<'text> for &'text str {
	fn write(&self, out: &mut Vec<u8>) {
		let len = u32::try_from(self.len()).expect("a string on the wire is shorter than 4 GiB");
		out.extend_from_slice(&len.to_le_bytes());
		out.extend_from_slice(self.as_bytes());
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		reader.str()
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip_str()
	}
}

/// A color as `0xRRGGBBAA`, with straight (not premultiplied) alpha.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba(pub u32);

impl Debug for Rgba {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(f, "Rgba({:#010x})", self.0)
	}
}

impl Value<'_> for Rgba {
	const FIXED_SIZE: Option<u32> = Some(4);

	fn write(&self, out: &mut Vec<u8>) {
		out.extend_from_slice(&self.0.to_le_bytes());
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		reader.u32().map(Self)
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(4)
	}
}

/// A length along one axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
	Auto,
	/// Density-independent pixels.
	Dp(f32),
	/// A fraction of the parent's size, where 1.0 is all of it.
	Fraction(f32),
}

/// A length that is never automatic, encoded as the [`Length`] of the same value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DefiniteLength {
	/// Density-independent pixels.
	Dp(f32),
	/// A fraction of the parent's size, where 1.0 is all of it.
	Fraction(f32),
}

impl Length {
	/// The length `value` in the unit whose code on the wire is `tag`, if there is one. An auto
	/// length has no value, so `value` is not read for one.
	#[must_use]
	pub fn from_code(tag: u8, value: f32) -> Option<Self> {
		Some(match LengthTag::read(&mut Reader::new(&[tag])).ok()? {
			LengthTag::Auto => Self::Auto,
			LengthTag::Dp => Self::Dp(value),
			LengthTag::Fraction => Self::Fraction(value),
		})
	}
}

impl From<DefiniteLength> for Length {
	fn from(length: DefiniteLength) -> Self {
		match length {
			DefiniteLength::Dp(dp) => Self::Dp(dp),
			DefiniteLength::Fraction(fraction) => Self::Fraction(fraction),
		}
	}
}

wire_enum! {
	pub(crate) enum LengthTag {
		Auto = 0,
		Dp = 1,
		Fraction = 2,
	}
}

impl Value<'_> for Length {
	fn write(&self, out: &mut Vec<u8>) {
		match self {
			Self::Auto => LengthTag::Auto.write(out),
			Self::Dp(dp) => {
				LengthTag::Dp.write(out);
				dp.write(out);
			}
			Self::Fraction(fraction) => {
				LengthTag::Fraction.write(out);
				fraction.write(out);
			}
		}
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		Ok(match LengthTag::read(reader)? {
			LengthTag::Auto => Self::Auto,
			LengthTag::Dp => Self::Dp(reader.f32()?),
			LengthTag::Fraction => Self::Fraction(reader.f32()?),
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		match LengthTag::read(reader)? {
			LengthTag::Auto => Ok(()),
			LengthTag::Dp | LengthTag::Fraction => reader.skip(4),
		}
	}
}

impl Value<'_> for DefiniteLength {
	const FIXED_SIZE: Option<u32> = Some(5);

	fn write(&self, out: &mut Vec<u8>) {
		Length::from(*self).write(out);
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		match Length::read(reader)? {
			Length::Dp(dp) => Ok(Self::Dp(dp)),
			Length::Fraction(fraction) => Ok(Self::Fraction(fraction)),
			Length::Auto => Err(DecodeError {
				offset,
				kind: DecodeErrorKind::UnknownCode {
					type_name: "DefiniteLength",
					code: u16::from(LengthTag::Auto as u8),
				},
			}),
		}
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(5)
	}
}

wire_enum! {
	/// How a node lays out its children.
	pub enum Display {
		/// Children stack down the block axis, each as wide as the node, as in CSS.
		Block = 0,
		Flex = 1,
		/// The node and its subtree take no space and are not shown.
		None = 2,
		/// Children are placed in the cells of a grid, as in CSS.
		Grid = 3,
	}
}

/// Where a child of a grid node starts or ends along the grid's columns or its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GridPlacement {
	/// Where the grid's auto-placement puts the child, one track from its other end.
	Auto,
	/// At the grid line of this index, counted from 1 at the grid's start, or back from -1 at the
	/// end of its explicit tracks if it is negative. 0 is `Auto`.
	Line(i16),
	/// This many tracks from the child's other end.
	Span(u16),
}

wire_enum! {
	pub(crate) enum GridPlacementTag {
		Auto = 0,
		Line = 1,
		Span = 2,
	}
}

impl Value<'_> for GridPlacement {
	fn write(&self, out: &mut Vec<u8>) {
		match self {
			Self::Auto => GridPlacementTag::Auto.write(out),
			Self::Line(line) => {
				GridPlacementTag::Line.write(out);
				line.cast_unsigned().write(out);
			}
			Self::Span(span) => {
				GridPlacementTag::Span.write(out);
				span.write(out);
			}
		}
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		Ok(match GridPlacementTag::read(reader)? {
			GridPlacementTag::Auto => Self::Auto,
			GridPlacementTag::Line => Self::Line(reader.u16()?.cast_signed()),
			GridPlacementTag::Span => Self::Span(reader.u16()?),
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		match GridPlacementTag::read(reader)? {
			GridPlacementTag::Auto => Ok(()),
			GridPlacementTag::Line | GridPlacementTag::Span => reader.skip(2),
		}
	}
}

wire_enum! {
	pub enum FlexDirection {
		Row = 0,
		Column = 1,
		RowReverse = 2,
		ColumnReverse = 3,
	}
}

wire_enum! {
	/// Whether a flex node puts its children on more lines when one line is too short for them.
	pub enum FlexWrap {
		NoWrap = 0,
		/// Each line comes after the one before it along the cross axis.
		Wrap = 1,
		/// Each line comes before the one before it along the cross axis.
		WrapReverse = 2,
	}
}

wire_enum! {
	/// Where a node is put across the line of its flex parent, as CSS's `align-items` and
	/// `align-self` say. `Start` and `End` are the start and the end of the axis, and the flex
	/// variants those of the flex direction, which are the other way around for a reversed one.
	pub enum AlignItems {
		Start = 0,
		End = 1,
		FlexStart = 2,
		FlexEnd = 3,
		Center = 4,
		/// Lines up the nodes' first baselines. A node that has none has its bottom edge as one.
		Baseline = 5,
		/// The node is as long as its line, unless its own style gives it a length.
		Stretch = 6,
	}
}

wire_enum! {
	/// How the room along an axis of a flex node is shared among its children or its lines, as
	/// CSS's `justify-content` and `align-content` say.
	pub enum AlignContent {
		Start = 0,
		End = 1,
		FlexStart = 2,
		FlexEnd = 3,
		Center = 4,
		/// The lines grow to fill the room.
		Stretch = 5,
		SpaceBetween = 6,
		SpaceEvenly = 7,
		SpaceAround = 8,
	}
}

wire_enum! {
	/// What a node does along an axis with what is in it past its bounds, as GPUI's `Overflow`
	/// does.
	pub enum Overflow {
		/// Draws it, and the node is no smaller than its children along the axis as a flex item.
		Visible = 0,
		/// Cuts it off where the node ends, and the node is no smaller than its children along the
		/// axis as a flex item.
		Clip = 1,
		/// Cuts it off where the node ends, and the node can be smaller than its children along the
		/// axis as a flex item.
		Hidden = 2,
		/// Does what `Hidden` does, and leaves the node's [`ScrollbarWidth`](crate::Prop::ScrollbarWidth)
		/// free for a bar along the axis. The node's kind is what has it scroll.
		Scroll = 3,
	}
}

wire_enum! {
	/// An edge of a node's box.
	pub enum Edge {
		Top = 0,
		Right = 1,
		Bottom = 2,
		Left = 3,
	}
}

wire_enum! {
	/// How a node is placed in its parent.
	pub enum Position {
		/// Where its parent lays it out, moved by its insets.
		Relative = 0,
		/// Out of its parent's layout, by its insets from the edges of its parent's padding box.
		Absolute = 1,
	}
}

wire_enum! {
	/// Which end of a list its rows are laid out from, which is where the list starts. A list
	/// that is at its start stays there when rows come before it or after it.
	pub enum ListAlignment {
		/// The rows are laid out from the top of the list down, and the list starts at its first
		/// row.
		Top = 0,
		/// The rows are laid out from the bottom of the list up, and the list starts at its last
		/// row.
		Bottom = 1,
	}
}

wire_enum! {
	/// Where a list settles a row once a finger lets it go, along the list, past its content
	/// padding.
	pub enum ListSnap {
		/// Wherever it stops.
		None = 0,
		/// With the start of the row nearest the start of the list at the start.
		Start = 1,
		/// With the center of the row nearest the center of the list at the center.
		Center = 2,
		/// With the end of the row nearest the end of the list at the end.
		End = 3,
	}
}

wire_enum! {
	/// Where a `ListReveal` or `ListAnimateReveal` op has a list put the row that it brings into
	/// full sight, and a `ScrollToNode` op has a node that scrolls put the node inside it.
	pub enum RevealAt {
		/// At the start if what is brought into sight comes before what is there, is cut off at
		/// the start or is longer than what scrolls, and at the end otherwise.
		Nearest = 0,
		/// At the start of what scrolls.
		Start = 1,
		/// In the middle of what scrolls.
		Center = 2,
		/// At the end of what scrolls.
		End = 3,
	}
}

wire_enum! {
	/// Which side of its node the lines of a text are drawn against.
	pub enum TextAlign {
		/// The side its paragraph starts from: the left of text that is read left to right.
		Start = 0,
		Center = 1,
		/// The side its paragraph ends at.
		End = 2,
		/// As `Start`, with the spaces of each line but the last of a paragraph widened so that it
		/// ends at the other side of the node.
		Justify = 3,
	}
}

wire_enum! {
	/// Which way the paragraphs of a text are read.
	pub enum TextDirection {
		/// Each as its first letter with a direction is, and one without any as the window is.
		Content = 0,
		LeftToRight = 1,
		RightToLeft = 2,
		/// As the window is.
		Layout = 3,
	}
}

wire_enum! {
	/// How the lines of a paragraph are chosen.
	pub enum LineBreak {
		/// Each line has as many words as fit.
		Simple = 0,
		/// The lines of the whole paragraph are chosen together.
		HighQuality = 1,
		/// The lines are about as long as each other.
		Balanced = 2,
	}
}

wire_enum! {
	/// How an image is fitted to its node when the two are not one size. An image that does not
	/// fill its node is in the middle of it, unless it is fitted as `None`.
	pub enum ObjectFit {
		/// The image is stretched to the size of the node.
		Fill = 0,
		/// The image is as large as fits in the node with nothing cut off and its proportions
		/// kept.
		Contain = 1,
		/// The image is as small as covers the node with its proportions kept, and what is
		/// outside the node is cut off.
		Cover = 2,
		/// As `Contain` for an image that is larger than the node, and the image at its own
		/// size for any other.
		ScaleDown = 3,
		/// The image is its own size from the top left corner of the node, and what is outside
		/// the node is cut off.
		None = 4,
	}
}

wire_enum! {
	/// What a blur reads past the edges of what it blurs, as Android's `Shader.TileMode` says.
	pub enum TileMode {
		/// Transparency, so what is blurred fades out toward its edges.
		Decal = 0,
		/// The color at the nearest edge.
		Clamp = 1,
		/// What is blurred, again beside itself.
		Repeat = 2,
		/// What is blurred, again beside itself and mirrored.
		Mirror = 3,
	}
}

wire_enum! {
	/// Where a text that is cut short is cut, and ends or starts in an ellipsis there.
	pub enum EllipsisPlace {
		/// At its end.
		End = 0,
		/// At its start, so its end is shown.
		Start = 1,
		/// In its middle, so its start and end are shown.
		Middle = 2,
	}
}

wire_enum! {
	/// Where an inline image is on its line, which is as tall as its tallest image and text.
	pub enum InlineAlignment {
		/// Its middle at the middle of the line.
		Center = 0,
		/// Its bottom on the line's baseline, as the letters sit, or its top at the line's top if
		/// it is taller than the line above its baseline, as the line grows evenly above and below
		/// its text.
		Baseline = 1,
		/// Its top at the top of the line.
		Top = 2,
		/// Its bottom at the bottom of the line.
		Bottom = 3,
	}
}

wire_enum! {
	/// Where a host keeps the image of an image node once it is loaded, and looks for it before it
	/// loads it. What it keeps on disk is the images that come from the network.
	pub enum ImageCachePolicy {
		/// In memory and on disk.
		MemoryAndDisk = 0,
		/// In memory only.
		Memory = 1,
		/// On disk only.
		Disk = 2,
		/// Nowhere: the image is loaded anew each time.
		None = 3,
	}
}

wire_enum! {
	/// What is typed in a text input, which the on-screen keyboard offers keys for.
	pub enum InputType {
		Text = 0,
		/// A password, which the input hides.
		Password = 1,
		/// An email address.
		Email = 2,
		/// A whole number of digits.
		Number = 3,
		/// A phone number.
		Phone = 4,
		/// A web address.
		Uri = 5,
	}
}

wire_enum! {
	/// A bit of a text input's `KeyboardFlags`, which is set at `1 << flag`: how the on-screen
	/// keyboard helps with what is typed, beside the input's `InputType`.
	pub enum KeyboardFlag {
		/// A number input takes a decimal point.
		DecimalNumbers = 0,
		/// A number input takes a sign.
		SignedNumbers = 1,
		/// The keyboard capitalizes each character.
		CapitalizeCharacters = 2,
		/// The keyboard capitalizes the first character of each word.
		CapitalizeWords = 3,
		/// The keyboard capitalizes the first character of each sentence.
		CapitalizeSentences = 4,
		/// The keyboard corrects the words that it finds misspelled.
		Autocorrect = 5,
		/// The keyboard offers no words to complete what is typed.
		NoSuggestions = 6,
		/// The text is a password that the input shows, which the keyboard learns nothing of.
		VisiblePassword = 7,
		/// The keyboard learns nothing of what is typed, as in an incognito tab.
		NoPersonalizedLearning = 8,
	}
}

wire_enum! {
	/// The action key of the on-screen keyboard, which submits the text. As well as that, `Done`
	/// hides the keyboard, and `Next` and `Previous` move input focus on to the next view or
	/// back to the one before.
	pub enum ImeAction {
		Done = 0,
		Go = 1,
		Next = 2,
		Previous = 3,
		Search = 4,
		Send = 5,
	}
}

wire_enum! {
	/// Which events of a pointer over a node's view the host reports as on that node. A variant
	/// reports what those of a lower code report, which is how a host compares them.
	pub enum PointerEvents {
		None = 0,
		/// The pointer going down and coming up.
		Edges = 1,
		/// The edges, and the pointer's moves while it is down.
		All = 2,
	}
}

wire_enum! {
	/// Which side of the node it is declared in an anchored overlay's content is placed against.
	pub enum AnchorSide {
		Top = 0,
		Right = 1,
		Bottom = 2,
		Left = 3,
	}
}

wire_enum! {
	/// How an anchored overlay's content lines up with the node it is declared in, along that
	/// node's side: by their left edges, their middles or their right edges above or below it,
	/// and by their top edges, their middles or their bottom edges beside it.
	pub enum AnchorAlign {
		Start = 0,
		Center = 1,
		End = 2,
	}
}
