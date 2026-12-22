use crate::decode_error::DecodeError;
use crate::prop::{self, PropId, Props};
use crate::reader::Reader;
use crate::records::{Records, RecordsBuf, records};
use crate::rows::RowIndices;
use crate::value::{Value, wire_struct};

wire_struct! {
	/// Asks a host how it lays a text out, which it answers with a [`TextLayout`].
	///
	/// The text's props come after it, those of [`PropId::LAYS_OUT_TEXT`] that are not at their
	/// default, as the entries of a [`SetProps`](crate::Op::SetProps) op.
	TextLayoutRequest<'text> {
		/// The number of device pixels to a dp.
		scale_factor: f32,
		font_scale: f32,
		right_to_left: bool,
		/// How wide the text's node is, in device pixels, or `None` for a text that is only
		/// measured.
		width: Option<u32>,
		/// The room that a text is measured in, in dp, or `None` for all it takes. Only a request
		/// that has no `width` reads it.
		max_width: Option<f32>,
		/// The width in device pixels of each inline image and layer of one that has none of its own,
		/// in the order they are in the text, an image before its layers. One that is missing is 0.
		image_widths: RowIndices<'text>,
		/// The line whose characters the answer has, counted from 0.
		line: Option<u32>,
	}
}

impl<'text> TextLayoutRequest<'text> {
	/// The request, of a text whose props are `props`, each as
	/// [`Prop::write_entry`](crate::Prop::write_entry) writes it.
	#[must_use]
	pub fn encode(&self, props: &[u8]) -> Vec<u8> {
		let mut out = Vec::new();
		self.write(&mut out);
		out.extend_from_slice(props);
		prop::write_end(&mut out);
		out
	}

	/// The request that `bytes` encode, and the props of its text.
	///
	/// # Errors
	///
	/// Returns an error if `bytes` do not encode one.
	pub fn decode(bytes: &'text [u8]) -> Result<(Self, Props<'text>), DecodeError> {
		let mut reader = Reader::new(bytes);
		Ok((Self::read(&mut reader)?, Props::read(&mut reader)?))
	}
}

wire_struct! {
	/// How a host lays a text out, with its lengths in dp and its x coordinates from the edge that
	/// the layout direction starts at.
	TextLayout<'text> {
		/// How wide the text's node is, in device pixels.
		width: u32,
		/// The width of the widest line that is shown.
		text_width: f32,
		/// The height of the lines that are shown.
		height: f32,
		line_height: f32,
		/// Where the shown part of the text ends, in UTF-16 code units.
		visible_end: u32,
		/// Whether a line clamp or an ellipsis hides a part of the text.
		truncated: bool,
		/// The lines that are shown.
		lines: LaidLines<'text>,
		/// The characters of the line that the request names, in the order of the text, without
		/// those that are hidden.
		characters: LaidCharacters<'text>,
	}
}

impl<'text> TextLayout<'text> {
	#[must_use]
	pub fn encode(&self) -> Vec<u8> {
		let mut out = Vec::new();
		self.write(&mut out);
		out
	}

	/// The layout that `bytes` encode.
	///
	/// # Errors
	///
	/// Returns an error if `bytes` do not encode one.
	pub fn decode(bytes: &'text [u8]) -> Result<Self, DecodeError> {
		Self::read(&mut Reader::new(bytes))
	}
}

wire_struct! {
	/// A line that a text is laid out in, from `start` to `end` in UTF-16 code units.
	LaidLine {
		start: u32,
		end: u32,
		x: f32,
		y: f32,
		width: f32,
		height: f32,
		/// How far the baseline is below the top of the text.
		baseline: f32,
	}
}

wire_struct! {
	/// What a reader takes for one character of a text, from `start` to `end` in UTF-16 code units:
	/// a letter with its accents, an emoji or an inline image.
	LaidCharacter {
		start: u32,
		end: u32,
		/// The edge that a reader comes to first, which is the right one of a letter that is read
		/// from right to left.
		from: f32,
		to: f32,
	}
}

/// The lines of a text, first line first.
pub type LaidLines<'text> = Records<'text, LaidLine>;

/// [`LaidLines`] as a host keeps them.
pub type LaidLinesBuf = RecordsBuf<LaidLine>;

/// Characters of a text, in its order.
pub type LaidCharacters<'text> = Records<'text, LaidCharacter>;

/// [`LaidCharacters`] as a host keeps them.
pub type LaidCharactersBuf = RecordsBuf<LaidCharacter>;

records!(LaidLine);
records!(LaidCharacter);

impl PropId {
	/// The props of a text that its layout depends on, in id order.
	pub const LAYS_OUT_TEXT: &[Self] = &[
		Self::Text,
		Self::TextSize,
		Self::FontWeight,
		Self::FontItalic,
		Self::FontFamily,
		Self::LineHeight,
		Self::TextAlign,
		Self::TextWrap,
		Self::TextEllipsis,
		Self::LineClamp,
		Self::TextRuns,
		Self::LetterSpacing,
		Self::EllipsisPlace,
		Self::FontFeatureSettings,
		Self::FontVariationSettings,
		Self::EllipsisText,
		Self::TextDirection,
		Self::TextHyphens,
		Self::TextLineBreak,
	];
}
