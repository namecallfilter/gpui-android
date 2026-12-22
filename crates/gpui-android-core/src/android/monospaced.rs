use std::f32::consts::GOLDEN_RATIO;

use gpui_android_wire::{
	self as wire, LaidCharacter, LaidCharactersBuf, LaidLine, LaidLinesBuf, Prop, PropChange,
	TextAlign, TextLayoutRequest,
};

use super::TextLayouts;
use crate::text_layout::{device_pixels_f32, whole_device_pixels};

/// How wide a character is and how far one is above and below its baseline, in ems, as on GPUI's
/// test platform.
const ADVANCE: f32 = 0.6;
const ASCENT: f32 = 1.025;
const DESCENT: f32 = 0.275;

/// Lays texts out for a host that draws none.
///
/// Each character is as wide as every other, but one of two UTF-16 code units, such as an emoji, is
/// twice as wide, and each comes after the one before it from the edge that the layout direction
/// starts at. Runs and inline images change nothing, and a text is cut only at its end.
pub(super) struct Monospaced;

/// What of a text's props it is laid out by here.
struct Style<'text> {
	text: &'text str,
	size: f32,
	line_height: f32,
	letter_spacing: f32,
	align: TextAlign,
	wrap: bool,
	ellipsis: Option<&'text str>,
	line_clamp: Option<u32>,
}

#[derive(Clone, Copy)]
struct Letter {
	char: char,
	start: u32,
	end: u32,
	width: f32,
}

impl TextLayouts for Monospaced {
	fn lay_out(&self, request: &[u8]) -> Vec<u8> {
		let (request, props) = TextLayoutRequest::decode(request)
			.unwrap_or_else(|error| panic!("the app asked for no text layout: {error}"));
		let style = Style::new(props, request.font_scale);
		style.lay_out(&request)
	}
}

impl<'text> Style<'text> {
	fn new(props: wire::Props<'text>, font_scale: f32) -> Self {
		let mut style = Self {
			text: "",
			size: 16. * font_scale,
			line_height: GOLDEN_RATIO,
			letter_spacing: 0.,
			align: TextAlign::Start,
			wrap: true,
			ellipsis: None,
			line_clamp: None,
		};
		let mut ellipsis = "…";
		let mut cut = false;
		for change in props {
			match change {
				PropChange::Set(Prop::Text(text)) => style.text = text,
				PropChange::Set(Prop::TextSize(size)) => style.size = size * font_scale,
				PropChange::Set(Prop::LineHeight(height)) => style.line_height = height,
				PropChange::Set(Prop::LetterSpacing(spacing)) => style.letter_spacing = spacing,
				PropChange::Set(Prop::TextAlign(align)) => style.align = align,
				PropChange::Set(Prop::TextWrap(wrap)) => style.wrap = wrap,
				PropChange::Set(Prop::TextEllipsis(cuts)) => cut = cuts,
				PropChange::Set(Prop::EllipsisText(text)) => ellipsis = text,
				PropChange::Set(Prop::LineClamp(lines)) => style.line_clamp = lines,
				_ => {}
			}
		}
		style.ellipsis = cut.then_some(ellipsis);
		style
	}

	fn advance(&self, char: char) -> f32 {
		let units = if char.len_utf16() == 2 { 2. } else { 1. };
		(ADVANCE * units + self.letter_spacing) * self.size
	}

	fn letters(&self) -> Vec<Letter> {
		let mut end = 0;
		self.text
			.chars()
			.map(|char| {
				let start = end;
				end += if char.len_utf16() == 2 { 2 } else { 1 };
				let width = if char == '\n' { 0. } else { self.advance(char) };
				Letter {
					char,
					start,
					end,
					width,
				}
			})
			.collect()
	}

	/// Cuts `lines` after the last that is shown, and that one where its ellipsis fits in `room`
	/// after it. Returns the width of what the text then ends in, or `None` if nothing was cut.
	fn cut(&self, lines: &mut Vec<&[Letter]>, room: Option<f32>) -> Option<f32> {
		let most = match (self.ellipsis, self.line_clamp) {
			(Some(_), clamp) if !self.wrap || clamp.is_none() => 1,
			(_, clamp) => clamp.unwrap_or(u32::MAX),
		};
		let shown = usize::try_from(most).unwrap_or(usize::MAX);
		let hides_lines = lines.len() > shown;
		lines.truncate(shown);
		let Some(ellipsis) = self.ellipsis else {
			return hides_lines.then_some(0.);
		};
		let last = lines.last_mut()?;
		let fits =
			|line: &[Letter], after: f32| room.is_none_or(|room| width(line) + after <= room);
		if !hides_lines && fits(last, 0.) {
			return None;
		}
		let ellipsis_width = ellipsis.chars().map(|char| self.advance(char)).sum();
		while let [rest @ .., cut] = *last
			&& (cut.char == '\n' || !fits(last, ellipsis_width))
		{
			*last = rest;
		}
		Some(ellipsis_width)
	}

	fn lay_out(&self, request: &TextLayoutRequest<'_>) -> Vec<u8> {
		let letters = self.letters();
		let room = request
			.width
			.map(|width| device_pixels_f32(width) / request.scale_factor)
			.or(request.max_width);
		let mut lines = broken(&letters, room.filter(|_| self.wrap));
		let cut = self.cut(&mut lines, room);

		let line_height =
			(self.line_height * self.size * request.scale_factor).round() / request.scale_factor;
		let mut widths: Vec<_> = lines.iter().map(|line| width(line)).collect();
		if let Some(last) = widths.last_mut() {
			*last += cut.unwrap_or(0.);
		}
		let text_width = widths.iter().copied().fold(0., f32::max);
		let node_width = request.width.unwrap_or_else(|| {
			let taken = room.map_or(text_width, |room| text_width.min(room));
			whole_device_pixels(taken * request.scale_factor)
		});
		let across = device_pixels_f32(node_width) / request.scale_factor;
		let baseline = (line_height - (ASCENT + DESCENT) * self.size) / 2. + ASCENT * self.size;

		let mut laid = LaidLinesBuf::default();
		let mut characters = LaidCharactersBuf::default();
		let mut top = 0.;
		let mut at = 0;
		for ((number, line), &width) in (0..).zip(&lines).zip(&widths) {
			let start = at;
			at = line.last().map_or(start, |last| last.end);
			let x = match self.align {
				TextAlign::Start | TextAlign::Justify => 0.,
				TextAlign::Center => (across - width) / 2.,
				TextAlign::End => across - width,
			};
			laid.push(&LaidLine {
				start,
				end: at,
				x,
				y: top,
				width,
				height: line_height,
				baseline: top + baseline,
			});
			if request.line == Some(number) {
				let mut from = x;
				for letter in *line {
					// The spaces that end a line take no room on it.
					let to = (from + letter.width).min(x + width);
					characters.push(&LaidCharacter {
						start: letter.start,
						end: letter.end,
						from,
						to,
					});
					from = to;
				}
			}
			top += line_height;
		}
		wire::TextLayout {
			width: node_width,
			text_width,
			height: top,
			line_height,
			visible_end: at,
			truncated: cut.is_some(),
			lines: laid.as_records(),
			characters: characters.as_records(),
		}
		.encode()
	}
}

/// The lines of `letters`, which end after each line break and before a letter that `room` does not
/// hold, after the last space before it if the line has one. A text has at least one line.
fn broken(letters: &[Letter], room: Option<f32>) -> Vec<&[Letter]> {
	let mut lines = Vec::new();
	let mut start = 0;
	let mut after_space = None;
	for (at, letter) in letters.iter().enumerate() {
		let full = room.is_some_and(|room| width(&letters[start..=at]) > room);
		if full && start < at && !letter.char.is_whitespace() {
			let end = after_space.take().unwrap_or(at);
			lines.push(&letters[start..end]);
			start = end;
		}
		if letter.char == '\n' {
			lines.push(&letters[start..=at]);
			start = at + 1;
			after_space = None;
		} else if letter.char.is_whitespace() {
			after_space = Some(at + 1);
		}
	}
	lines.push(&letters[start..]);
	lines
}

/// The width of the letters of a line without the spaces that end it.
fn width(line: &[Letter]) -> f32 {
	let letters = line
		.iter()
		.rposition(|letter| !letter.char.is_whitespace())
		.map_or(&[][..], |last| &line[..=last]);
	letters.iter().map(|letter| letter.width).sum()
}
