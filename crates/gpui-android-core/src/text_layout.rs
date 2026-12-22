// `TextLayout`'s first methods are gpui 0.3.0's, from `src/elements/text.rs`. The rest is written for
// this engine, whose host lays texts out.

use std::cell::{Cell, OnceCell, RefCell};
use std::fmt::{self, Debug, Formatter};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_android_wire::{self as wire, RowIndicesBuf, TextLayoutRequest};

use crate::android::{
	Environment, LayoutDirection, ReportedMetrics, TextLayouts, TextMetrics, byte_at,
};
use crate::{Bounds, Pixels, Point, SharedString, point, px, size};

/// Where the characters of a text are, which maps an index into the text to a position and back.
///
/// [`StyledText::layout`](crate::StyledText::layout) gives the layout of a text on screen, and
/// [`WindowExt::measure_text`](crate::android::WindowExt::measure_text) that of a text that isn't.
/// Indices are in bytes. Positions are in pixels from the top of the window and the edge that a line
/// of text starts at, as those of pointer events are, or from the text's own corner for a text that
/// was measured.
///
/// The host lays a text on screen out after the render that shows it, so its layout has no lines yet
/// in that render, and has them in a listener once the text is on screen. A render that leaves the
/// text and its style as they were gives a layout that has them from the start.
///
/// A text that a scale or a transition draws larger or smaller is where it is drawn, if it is scaled
/// alike both ways. One that is rotated is not.
#[derive(Clone)]
pub struct TextLayout(Rc<Handle>);

struct Handle {
	text: SharedString,
	/// Set once the text is rendered.
	laid: OnceCell<Rc<LaidText>>,
}

/// A line that a text is laid out in, as [`TextLayout::lines`] gives it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextLine {
	/// The part of the text that is on the line, in bytes, with the line break that ends it.
	pub range: Range<usize>,
	/// The box of the line's letters, which is as high as the line.
	pub bounds: Bounds<Pixels>,
	/// Where the letters of the line stand, measured as the top of `bounds` is.
	pub baseline: Pixels,
}

impl TextLayout {
	pub(crate) fn new(text: SharedString) -> Self {
		Self(Rc::new(Handle {
			text,
			laid: OnceCell::new(),
		}))
	}

	/// Makes this the layout of `laid`, which shows the text from now on.
	pub(crate) fn shows(&self, laid: Rc<LaidText>) {
		assert!(
			self.0.laid.set(laid).is_ok(),
			"an element, which has a layout of its own, is rendered once"
		);
	}

	/// Get the byte index into the input of the pixel position: that of the character at
	/// `position`.
	///
	/// # Errors
	///
	/// Returns the index of the end of a line or of the character boundary that is closest to
	/// `position` if no character is there, and 0 if the text has no lines yet.
	pub fn index_for_position(&self, position: Point<Pixels>) -> Result<usize, usize> {
		let Some((laid, lines)) = self.laid() else {
			return Err(0);
		};
		let position = laid.place().inside(position);
		if position.y < px(0.) {
			return Err(0);
		}
		let Some(at) = lines
			.lines
			.iter()
			.position(|line| position.y < line.bottom())
		else {
			return Err(lines.visible_end);
		};
		let characters = laid.characters(&lines, at);
		if let Some(under) = characters
			.iter()
			.find(|character| character.holds(position.x))
		{
			return Ok(under.range.start);
		}
		let edges = characters.iter().flat_map(|character| {
			[
				(character.from, character.range.start),
				(character.to, character.range.end),
			]
		});
		let closest = edges.min_by_key(|(edge, _)| (*edge - position.x).abs());
		Err(closest.map_or(lines.lines[at].range.start, |(_, index)| index))
	}

	/// Get the pixel position for the given byte index: the top of its line, and the edge of its
	/// character that is read first. Returns `None` if the character is hidden or the text has no
	/// lines yet.
	#[must_use]
	pub fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
		let (laid, lines) = self.laid()?;
		let at = lines
			.lines
			.iter()
			.rposition(|line| line.range.start <= index)?;
		let line = &lines.lines[at];
		let characters = laid.characters(&lines, at);
		let x = match characters.iter().find(|one| one.range.contains(&index)) {
			Some(character) => character.from,
			None if index == lines.visible_end => {
				characters.last().map_or(line.bounds.left(), |last| last.to)
			}
			None => return None,
		};
		Some(laid.place().outside(point(x, line.bounds.top())))
	}

	/// The bounds of this layout: the box of the text's element, which can be wider than its lines.
	#[must_use]
	pub fn bounds(&self) -> Bounds<Pixels> {
		self.0
			.laid
			.get()
			.map_or_else(Bounds::default, |laid| laid.place().bounds)
	}

	/// The line height for this layout, or 0 if the text has no lines yet. A line that an image is
	/// higher than is higher.
	#[must_use]
	pub fn line_height(&self) -> Pixels {
		self.laid().map_or(px(0.), |(laid, lines)| {
			lines.line_height * laid.place().scale
		})
	}

	/// The UTF-8 length of the underlying text.
	#[expect(
		clippy::len_without_is_empty,
		reason = "GPUI's `TextLayout` has no `is_empty`"
	)]
	#[must_use]
	pub fn len(&self) -> usize {
		self.0.text.len()
	}

	/// The text for this layout.
	#[must_use]
	pub fn text(&self) -> String {
		self.0.text.to_string()
	}

	/// The text for this layout, with line breaks where its lines end, as far as it is shown.
	#[must_use]
	pub fn wrapped_text(&self) -> String {
		let Some((_, lines)) = self.laid() else {
			return String::new();
		};
		let lines: Vec<_> = lines
			.lines
			.iter()
			.map(|line| self.0.text[line.range.clone()].trim_end_matches('\n'))
			.collect();
		lines.join("\n")
	}

	/// How the text is laid out, as
	/// [`on_text_layout`](crate::android::StyledTextExt::on_text_layout) reports it, or no lines if it
	/// has none yet. Its size does not follow a scale that the text is drawn at.
	#[must_use]
	pub fn metrics(&self) -> TextMetrics {
		let reported = self.0.laid.get().and_then(|laid| {
			let reported = laid.reported.borrow();
			reported.as_ref().map(|reported| reported.metrics)
		});
		reported.unwrap_or_default()
	}

	/// The lines that are shown, from the first to the last.
	#[must_use]
	pub fn lines(&self) -> Vec<TextLine> {
		let Some((laid, lines)) = self.laid() else {
			return Vec::new();
		};
		let place = laid.place();
		lines
			.lines
			.iter()
			.map(|line| TextLine {
				range: line.range.clone(),
				bounds: place.around(line.bounds),
				baseline: place.outside(point(px(0.), line.baseline)).y,
			})
			.collect()
	}

	/// The boxes around the characters of `range`, a range of bytes, that are shown: one on each line,
	/// or more on a line where parts that are read from left to right and from right to left meet, as
	/// a highlight or a selection of the range is drawn.
	#[must_use]
	pub fn bounds_for_range(&self, range: Range<usize>) -> Vec<Bounds<Pixels>> {
		let Some((laid, lines)) = self.laid() else {
			return Vec::new();
		};
		let place = laid.place();
		let mut boxes = Vec::new();
		for (at, line) in lines.lines.iter().enumerate() {
			if line.range.end <= range.start || range.end <= line.range.start {
				continue;
			}
			let whole = range.start <= line.range.start && line.range.end <= range.end;
			let parts = if whole {
				vec![(line.bounds.left(), line.bounds.right())]
			} else {
				joined(laid.characters(&lines, at), &range)
			};
			let on_line = parts.into_iter().filter(|(left, right)| left < right);
			boxes.extend(on_line.map(|(left, right)| {
				place.around(Bounds::new(
					point(left, line.bounds.top()),
					size(right - left, line.bounds.size.height),
				))
			}));
		}
		boxes
	}

	fn laid(&self) -> Option<(&LaidText, Rc<Shown>)> {
		let laid = self.0.laid.get()?;
		Some((laid, laid.lines()?))
	}
}

impl Debug for TextLayout {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("TextLayout")
			.field("text", &self.0.text)
			.field("metrics", &self.metrics())
			.finish_non_exhaustive()
	}
}

/// The left and the right edges of the boxes that the characters of `range` among `characters` fill
/// together, from left to right.
fn joined(characters: &[Character], range: &Range<usize>) -> Vec<(Pixels, Pixels)> {
	/// How far apart the edges of neighbours can be, as sums of widths are not exact.
	const ROUNDING: Pixels = px(0.01);

	let mut edges: Vec<_> = characters
		.iter()
		.filter(|one| one.range.start < range.end && range.start < one.range.end)
		.map(|one| (one.from.min(one.to), one.from.max(one.to)))
		.filter(|(left, right)| left < right)
		.collect();
	edges.sort_unstable();
	let mut joined: Vec<(Pixels, Pixels)> = Vec::new();
	for (left, right) in edges {
		match joined.last_mut() {
			Some((_, end)) if left <= *end + ROUNDING => *end = right.max(*end),
			_ => joined.push((left, right)),
		}
	}
	joined
}

/// One version of a text that its host reports the layout of or measured. The renders of a node's
/// text that change neither the text nor how it is laid out share one.
pub(crate) struct LaidText {
	text: SharedString,
	/// The props that the text is laid out by, as a request has them.
	props: Vec<u8>,
	host: Arc<dyn TextLayouts>,
	laid_in: Cell<LaidIn>,
	/// Where the text's node is in its window once the host has drawn it, which its versions share.
	place: Rc<Cell<Option<Bounds<Pixels>>>>,
	/// How the host said last that the text is laid out.
	reported: RefCell<Option<Reported>>,
	/// What the host answered about that layout.
	lines: RefCell<Option<Rc<Shown>>>,
}

/// What of its window's environment a text is laid out by.
#[derive(Clone, Copy)]
struct LaidIn {
	scale_factor: f32,
	font_scale: f32,
	right_to_left: bool,
}

impl LaidIn {
	fn new(environment: &Environment) -> Self {
		Self {
			scale_factor: environment.scale_factor,
			font_scale: environment.font_scale,
			right_to_left: environment.layout_direction == LayoutDirection::RightToLeft,
		}
	}

	fn dp(self, device_pixels: u32) -> Pixels {
		px(device_pixels_f32(device_pixels) / self.scale_factor)
	}

	fn request(self, width: Option<u32>, image_widths: &RowIndicesBuf) -> TextLayoutRequest<'_> {
		TextLayoutRequest {
			scale_factor: self.scale_factor,
			font_scale: self.font_scale,
			right_to_left: self.right_to_left,
			width,
			max_width: None,
			image_widths: image_widths.as_records(),
			line: None,
		}
	}
}

struct Reported {
	metrics: TextMetrics,
	/// The width of the text's node, in device pixels.
	width: u32,
	/// The width in device pixels of each inline image that has none of its own.
	image_widths: RowIndicesBuf,
}

struct Shown {
	line_height: Pixels,
	visible_end: usize,
	lines: Vec<Line>,
}

/// A line, whose place is measured from the text's own corner before anything scales it.
struct Line {
	range: Range<usize>,
	/// Where the line starts in the text, in UTF-16 code units.
	units: u32,
	bounds: Bounds<Pixels>,
	baseline: Pixels,
	characters: OnceCell<Vec<Character>>,
}

impl Line {
	fn bottom(&self) -> Pixels {
		self.bounds.bottom()
	}
}

/// What a reader takes for one character, from its first edge to its last.
struct Character {
	range: Range<usize>,
	from: Pixels,
	to: Pixels,
}

impl Character {
	fn holds(&self, x: Pixels) -> bool {
		self.from.min(self.to) <= x && x < self.from.max(self.to)
	}
}

/// Where a text is drawn: its bounds, and how much larger than it is laid out.
struct Place {
	bounds: Bounds<Pixels>,
	scale: f32,
}

impl Place {
	fn inside(&self, position: Point<Pixels>) -> Point<Pixels> {
		let from_corner = position - self.bounds.origin;
		point(from_corner.x / self.scale, from_corner.y / self.scale)
	}

	fn outside(&self, position: Point<Pixels>) -> Point<Pixels> {
		self.bounds.origin + point(position.x * self.scale, position.y * self.scale)
	}

	fn around(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
		Bounds::new(
			self.outside(bounds.origin),
			size(
				bounds.size.width * self.scale,
				bounds.size.height * self.scale,
			),
		)
	}
}

impl Debug for LaidText {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("LaidText")
			.field("text", &self.text)
			.finish_non_exhaustive()
	}
}

impl LaidText {
	/// The next version of the text of a node, whose last is `before` if it has one: `before` itself
	/// if it has the same `text` and `props`.
	pub(crate) fn after(
		before: Option<&Rc<Self>>, text: SharedString, props: Vec<u8>, host: &Arc<dyn TextLayouts>,
		environment: &Environment,
	) -> Rc<Self> {
		let laid_in = LaidIn::new(environment);
		if let Some(before) = before
			&& before.text == text
			&& before.props == props
		{
			before.laid_in.set(laid_in);
			return Rc::clone(before);
		}
		Rc::new(Self {
			text,
			props,
			host: Arc::clone(host),
			laid_in: Cell::new(laid_in),
			place: before.map_or_else(Rc::default, |before| Rc::clone(&before.place)),
			reported: RefCell::default(),
			lines: RefCell::default(),
		})
	}

	/// `text`, whose props are `props`, as `host` measures it in `max_width` in `environment`.
	pub(crate) fn measured(
		text: SharedString, props: Vec<u8>, max_width: Option<Pixels>, host: &Arc<dyn TextLayouts>,
		environment: &Environment,
	) -> Rc<Self> {
		let laid = Self::after(None, text, props, host, environment);
		let laid_in = laid.laid_in.get();
		let image_widths = RowIndicesBuf::default();
		let answer = laid.ask(&TextLayoutRequest {
			max_width: max_width.map(Pixels::as_f32),
			..laid_in.request(None, &image_widths)
		});
		let layout = decoded(&answer);
		laid.report(&ReportedMetrics {
			size: size(px(layout.text_width), px(layout.height)),
			line_count: u32::try_from(layout.lines.iter().len())
				.expect("a line has its number on the wire"),
			visible_end: layout.visible_end,
			truncated: layout.truncated,
			width: layout.width,
			image_widths: Vec::new(),
		});
		laid.lines.replace(Some(Rc::new(laid.lines_of(&layout))));
		laid.placed(Bounds::new(
			Point::default(),
			size(laid_in.dp(layout.width), px(layout.height)),
		));
		laid
	}

	/// Takes the host's report of how it laid the text out, and returns the [`TextMetrics`] of it
	/// unless they are those of the report before.
	pub(crate) fn report(&self, reported: &ReportedMetrics) -> Option<TextMetrics> {
		let metrics = reported.of(&self.text);
		let mut image_widths = RowIndicesBuf::default();
		for width in &reported.image_widths {
			image_widths.push(width);
		}
		self.lines.take();
		let before = self.reported.replace(Some(Reported {
			metrics,
			width: reported.width,
			image_widths,
		}));
		(before.is_none_or(|before| before.metrics != metrics)).then_some(metrics)
	}

	/// Takes the host's report of where the text is in its window.
	pub(crate) fn placed(&self, bounds: Bounds<Pixels>) {
		self.place.set(Some(bounds));
	}

	fn place(&self) -> Place {
		let bounds = self.place.get().unwrap_or_default();
		let laid_out = self
			.reported
			.borrow()
			.as_ref()
			.map_or(px(0.), |reported| self.laid_in.get().dp(reported.width));
		let scale = if laid_out > px(0.) && bounds.size.width > px(0.) {
			bounds.size.width / laid_out
		} else {
			1.
		};
		Place { bounds, scale }
	}

	/// The lines of the layout that the host reported last, or `None` if it reported none.
	fn lines(&self) -> Option<Rc<Shown>> {
		if let Some(lines) = &*self.lines.borrow() {
			return Some(Rc::clone(lines));
		}
		let answer = self.ask_again(None)?;
		let lines = Rc::new(self.lines_of(&decoded(&answer)));
		self.lines.replace(Some(Rc::clone(&lines)));
		Some(lines)
	}

	fn lines_of(&self, layout: &wire::TextLayout<'_>) -> Shown {
		let mut bytes = Bytes::new(&self.text);
		let lines = layout
			.lines
			.iter()
			.map(|line| Line {
				range: bytes.at(line.start)..bytes.at(line.end),
				units: line.start,
				bounds: Bounds::new(
					point(px(line.x), px(line.y)),
					size(px(line.width), px(line.height)),
				),
				baseline: px(line.baseline),
				characters: OnceCell::new(),
			})
			.collect();
		Shown {
			line_height: px(layout.line_height),
			visible_end: byte_at(&self.text, layout.visible_end),
			lines,
		}
	}

	/// The characters of the line at `at` of `lines`, in the order of the text, without those that
	/// are hidden.
	fn characters<'lines>(&self, lines: &'lines Shown, at: usize) -> &'lines [Character] {
		let line = &lines.lines[at];
		line.characters.get_or_init(|| {
			let at = u32::try_from(at).expect("a line has its number on the wire");
			let answer = self
				.ask_again(Some(at))
				.expect("the host reported the layout that has the line");
			let mut bytes = Bytes::new(&self.text[line.range.start..]);
			let mut byte = |units: u32| line.range.start + bytes.at(units - line.units);
			decoded(&answer)
				.characters
				.iter()
				.map(|character| Character {
					range: byte(character.start)..byte(character.end),
					from: px(character.from),
					to: px(character.to),
				})
				.collect()
		})
	}

	/// Asks the host for the layout that it reported last, with the characters of `line`.
	fn ask_again(&self, line: Option<u32>) -> Option<Vec<u8>> {
		let reported = self.reported.borrow();
		let reported = reported.as_ref()?;
		let request = self
			.laid_in
			.get()
			.request(Some(reported.width), &reported.image_widths);
		Some(self.ask(&TextLayoutRequest { line, ..request }))
	}

	fn ask(&self, request: &TextLayoutRequest<'_>) -> Vec<u8> {
		self.host.lay_out(&request.encode(&self.props))
	}
}

fn decoded(answer: &[u8]) -> wire::TextLayout<'_> {
	wire::TextLayout::decode(answer)
		.unwrap_or_else(|error| panic!("the host answered with no text layout: {error}"))
}

#[expect(
	clippy::cast_precision_loss,
	reason = "an `f32` counts far more device pixels exactly than a text is wide"
)]
pub(crate) fn device_pixels_f32(device_pixels: u32) -> f32 {
	device_pixels as f32
}

/// The whole device pixels that hold a text `device_pixels` wide.
#[expect(
	clippy::cast_possible_truncation,
	clippy::cast_sign_loss,
	reason = "a text is some device pixels wide, and not too many for a `u32`"
)]
pub(crate) fn whole_device_pixels(device_pixels: f32) -> u32 {
	device_pixels.ceil() as u32
}

/// Finds the bytes of a text at offsets in UTF-16 code units that only go up.
struct Bytes<'text> {
	text: &'text str,
	byte: usize,
	units: u32,
}

impl<'text> Bytes<'text> {
	fn new(text: &'text str) -> Self {
		Self {
			text,
			byte: 0,
			units: 0,
		}
	}

	fn at(&mut self, units: u32) -> usize {
		self.byte += byte_at(&self.text[self.byte..], units - self.units);
		self.units = units;
		self.byte
	}
}
