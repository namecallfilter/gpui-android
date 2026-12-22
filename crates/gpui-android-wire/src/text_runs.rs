use std::fmt::{self, Debug, Formatter};
use std::ops::Range;

use crate::brush::Brush;
use crate::decode_error::DecodeError;
use crate::reader::Reader;
use crate::records::{Records, RecordsBuf, records};
use crate::text_shadow::TextShadows;
use crate::value::{AnchorAlign, InlineAlignment, Rgba, Value, wire_struct};

wire_struct! {
	/// A part of a text that is drawn in another style than the text's own, or as an image in its
	/// place.
	///
	/// A field that is `None` leaves the run what the text's prop of that name gives it.
	TextRun<'text> {
		/// Where the run starts in the text, in UTF-16 code units.
		start: u32,
		/// Where the run ends in the text, in UTF-16 code units.
		end: u32,
		text_color: Option<Rgba>,
		text_background: Option<Rgba>,
		font_weight: Option<f32>,
		font_italic: Option<bool>,
		font_family: Option<&'text str>,
		/// The line under the run's letters, which a host draws as well as the text's own.
		underline: Option<TextDecoration>,
		/// The line through the run's letters, which a host draws as well as the text's own.
		strikethrough: Option<TextDecoration>,
		/// What is drawn in the place of the run's text, which a run with an image does not
		/// style.
		image: Option<InlineImage<'text>>,
		/// What the run's letters are filled with in the place of its color, of which only the
		/// opacity is kept, over the box that the run takes on its lines. A run without one is
		/// filled with the text's `TextBrush`, over the text's box, if it has one, and a solid one
		/// draws it in that color all the same.
		brush: Option<Brush<'text>>,
		/// The shadows that the run's letters cast, the first over the others, which a text
		/// does not have of its own.
		shadows: TextShadows<'text>,
		/// As the text's `FontFeatureSettings`.
		font_features: Option<&'text str>,
		/// In sp, as the text's `TextSize`.
		text_size: Option<f32>,
		/// How far the run's letters are raised from the line's baseline, in sp, or lowered if
		/// it is negative, which a text does not have of its own.
		baseline_shift: Option<f32>,
		/// As a multiple of the run's text size, as the text's `LetterSpacing`.
		letter_spacing: Option<f32>,
	}
}

wire_struct! {
	/// A line that is drawn under or through letters.
	TextDecoration {
		/// In dp. A line that is thinner than a pixel is drawn a pixel thick.
		thickness: f32,
		/// `None` for the color of the letters that the line is under or through.
		color: Option<Rgba>,
		/// Whether the line waves up and down, as a spell checker's does, in a band three times as
		/// high as it is thick.
		wavy: bool,
	}
}

wire_struct! {
	/// An image that is drawn in the place of a part of a text.
	InlineImage<'text> {
		/// The URI that a host loads the image from, as an image node's `ImageSource`. An empty one
		/// is no image.
		source: &'text str,
		/// In dp, or `None` for the width that the loaded image's ratio gives it at `height`, and
		/// no width until it is loaded.
		width: Option<f32>,
		/// In dp.
		height: f32,
		/// Whether `width` and `height` are in sp, which follow the system font scale, and not in
		/// dp.
		font_scaled: bool,
		/// What is drawn behind the image, as large as its width and height.
		background: Option<Rgba>,
		/// Whether the image is drawn over the inline image whose run ends where its own starts,
		/// with their middles together, and takes no room on its line.
		overlay: bool,
		/// Where the image is on its line.
		alignment: InlineAlignment,
		/// What is drawn over the image, or `None` if nothing is.
		stack: Option<ImageStack<'text>>,
	}
}

wire_struct! {
	/// The images that are drawn over an inline image.
	ImageStack<'text> {
		/// The layers, each over the ones before it, and all of them over the text.
		layers: ImageLayers<'text>,
		/// Whether the inline image takes the room of the box around it and its layers, where they
		/// are drawn, and not only its own.
		fitted: bool,
	}
}

wire_struct! {
	/// An image that is drawn over an inline image. Its lengths are in sp if those of the inline
	/// image are, and in dp if not.
	ImageLayer<'text> {
		/// As the inline image's.
		source: &'text str,
		/// As the inline image's.
		width: Option<f32>,
		height: f32,
		/// What is drawn behind the layer, as large as its width and height.
		background: Option<Rgba>,
		/// How the layer and the inline image line up from side to side, from the start of a line
		/// to its end.
		across: AnchorAlign,
		/// How the layer and the inline image line up from top to bottom.
		down: AnchorAlign,
		/// How far the layer is from there toward the end of the line.
		offset_x: f32,
		/// How far the layer is below there.
		offset_y: f32,
	}
}

/// The layers of an inline image, first layer first.
pub type ImageLayers<'text> = Records<'text, ImageLayer<'text>>;

/// [`ImageLayers`] as an engine keeps them, which is as it sends them.
pub type ImageLayersBuf = RecordsBuf<ImageLayer<'static>>;

records!(ImageLayer<'_>);

wire_struct! {
	/// A part of a text, from `start` to `end` in UTF-16 code units.
	TextRange {
		start: u32,
		end: u32,
	}
}

impl From<Range<u32>> for TextRange {
	fn from(range: Range<u32>) -> Self {
		Self {
			start: range.start,
			end: range.end,
		}
	}
}

/// Parts of a text, in the order an engine gave them.
pub type TextRanges<'text> = Records<'text, TextRange>;

/// [`TextRanges`] as an engine keeps them, which is as it sends them.
pub type TextRangesBuf = RecordsBuf<TextRange>;

records!(TextRange);

impl TextRun<'_> {
	/// A run from `start` to `end` that is drawn in the text's own style.
	#[must_use]
	pub fn new(start: u32, end: u32) -> Self {
		Self {
			start,
			end,
			text_color: None,
			text_background: None,
			font_weight: None,
			font_italic: None,
			font_family: None,
			underline: None,
			strikethrough: None,
			image: None,
			brush: None,
			shadows: TextShadows::NONE,
			font_features: None,
			text_size: None,
			baseline_shift: None,
			letter_spacing: None,
		}
	}
}

/// The runs of a text. An engine gives them in the order they are in the text, and no two of them
/// that cover the same part of it.
#[derive(Clone, Copy, PartialEq)]
pub struct TextRuns<'text> {
	count: u32,
	/// Each run as it is on the wire, one after another.
	encoded: &'text [u8],
}

impl<'text> TextRuns<'text> {
	/// No runs, which leaves all of a text in its own style.
	pub const NONE: Self = Self {
		count: 0,
		encoded: &[],
	};

	/// The runs, first run first.
	#[expect(
		clippy::missing_panics_doc,
		reason = "runs are checked when they are read or written, so reading them again cannot fail"
	)]
	pub fn iter(&self) -> impl ExactSizeIterator<Item = TextRun<'text>> {
		let mut reader = Reader::new(self.encoded);
		(0..self.count).map(move |_| {
			TextRun::read(&mut reader).expect("each run was checked when it was read or written")
		})
	}
}

impl Debug for TextRuns<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_list().entries(self.iter()).finish()
	}
}

impl<'text> Value<'text> for TextRuns<'text> {
	fn write(&self, out: &mut Vec<u8>) {
		self.count.write(out);
		out.extend_from_slice(self.encoded);
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let count = reader.u32()?;
		let start = reader.position();
		for _ in 0..count {
			TextRun::read(reader)?;
		}
		Ok(Self {
			count,
			encoded: reader.since(start),
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		let count = reader.u32()?;
		for _ in 0..count {
			TextRun::skip(reader)?;
		}
		Ok(())
	}
}

/// The runs of a text as an engine keeps them, which is as it sends them.
#[derive(Clone, Default, PartialEq)]
pub struct TextRunsBuf {
	count: u32,
	encoded: Vec<u8>,
}

impl TextRunsBuf {
	/// Adds a run after the ones the text has.
	pub fn push(&mut self, run: &TextRun<'_>) {
		run.write(&mut self.encoded);
		self.count += 1;
	}

	/// The runs as a prop takes them.
	#[must_use]
	pub fn as_runs(&self) -> TextRuns<'_> {
		TextRuns {
			count: self.count,
			encoded: &self.encoded,
		}
	}
}

impl Debug for TextRunsBuf {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(&self.as_runs(), f)
	}
}
