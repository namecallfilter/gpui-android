use std::fmt::{self, Formatter, Write};

use gpui_android_layout::Frame;
use gpui_android_wire::{BlendMode, Display, NodeId, Prop, PropId, Rgba};

/// About the average advance of a character of Roboto, Android's default font, as a share of its
/// size.
const ADVANCE: f32 = 0.55;

pub(crate) struct Look {
	displayed: bool,
	hidden: bool,
	blend_mode: BlendMode,
	opacity: f32,
	background: Rgba,
	/// Top, right, bottom and left.
	border_widths: [f32; 4],
	border_color: Rgba,
	/// Top left, top right, bottom right and bottom left.
	radii: [f32; 4],
	text: String,
	text_color: Rgba,
	text_size: f32,
	font_weight: f32,
	font_family: String,
	line_height: f32,
	wraps: bool,
	/// The text of the SVG document that an SVG node shows, which is empty if it shows none.
	svg_document: String,
	svg_path: Option<Path>,
}

impl Default for Look {
	fn default() -> Self {
		let mut look = Self {
			displayed: true,
			hidden: false,
			blend_mode: BlendMode::SourceOver,
			opacity: 1.,
			background: Rgba(0),
			border_widths: [0.; 4],
			border_color: Rgba(0),
			radii: [0.; 4],
			text: String::new(),
			text_color: Rgba(0),
			text_size: 0.,
			font_weight: 0.,
			font_family: String::new(),
			line_height: 0.,
			wraps: true,
			svg_document: String::new(),
			svg_path: None,
		};
		for &id in PropId::ALL {
			look.set(id.default_value());
		}
		look
	}
}

impl Look {
	pub(crate) fn set(&mut self, prop: Prop<'_>) {
		match prop {
			Prop::Display(display) => self.displayed = !matches!(display, Display::None),
			Prop::Hidden(hidden) => self.hidden = hidden,
			Prop::BlendMode(mode) => self.blend_mode = mode,
			Prop::Opacity(opacity) => self.opacity = opacity,
			Prop::Background(color) => self.background = color,
			Prop::BorderTopWidth(width) => self.border_widths[0] = width,
			Prop::BorderRightWidth(width) => self.border_widths[1] = width,
			Prop::BorderBottomWidth(width) => self.border_widths[2] = width,
			Prop::BorderLeftWidth(width) => self.border_widths[3] = width,
			Prop::BorderColor(color) => self.border_color = color,
			Prop::TopLeftRadius(radius) => self.radii[0] = radius,
			Prop::TopRightRadius(radius) => self.radii[1] = radius,
			Prop::BottomRightRadius(radius) => self.radii[2] = radius,
			Prop::BottomLeftRadius(radius) => self.radii[3] = radius,
			Prop::Text(text) => text.clone_into(&mut self.text),
			Prop::TextColor(color) => self.text_color = color,
			Prop::TextSize(size) => self.text_size = size,
			Prop::FontWeight(weight) => self.font_weight = weight,
			Prop::FontFamily(family) => family.clone_into(&mut self.font_family),
			Prop::LineHeight(height) => self.line_height = height,
			Prop::TextWrap(wraps) => self.wraps = wraps,
			Prop::SvgDocument(document) => document.clone_into(&mut self.svg_document),
			Prop::SvgPath(path) => {
				self.svg_path = path.map(|path| Path {
					view_box: [path.min_x, path.min_y, path.width, path.height],
					data: path.data.to_owned(),
				});
			}
			_ => {}
		}
	}

	pub(crate) fn is_drawn(&self) -> bool {
		self.displayed && !self.hidden
	}

	/// Whether its blend mode has it show none of its own colors, but only cut what is under it.
	pub(crate) fn only_cuts(&self) -> bool {
		matches!(
			self.blend_mode,
			BlendMode::Clear | BlendMode::DestinationIn | BlendMode::DestinationOut
		)
	}

	pub(crate) fn text(&self) -> &str {
		&self.text
	}

	/// The lines that the text is broken into: one for each of its own, each broken again where
	/// a word would pass `wrap_width` if the text wraps and that is given. A word longer than
	/// that has a line of its own.
	pub(crate) fn lines(&self, wrap_width: Option<f32>) -> Vec<&str> {
		let mut lines = Vec::new();
		for paragraph in self.text.split('\n') {
			let Some(wrap_width) = wrap_width.filter(|_| self.wraps) else {
				lines.push(paragraph);
				continue;
			};
			let mut start = 0;
			let mut end = 0;
			let word_ends = paragraph.match_indices(' ').map(|(index, _)| index);
			for index in word_ends.chain([paragraph.len()]) {
				if end > start && self.width_of(&paragraph[start..index]) > wrap_width {
					lines.push(&paragraph[start..end]);
					start = end + 1;
				}
				end = index;
			}
			lines.push(&paragraph[start..]);
		}
		lines
	}

	pub(crate) fn width_of(&self, line: &str) -> f32 {
		line.chars().map(|_| ADVANCE * self.text_size).sum()
	}

	#[expect(
		clippy::cast_precision_loss,
		reason = "a text has fewer lines than an f32 counts exactly"
	)]
	pub(crate) fn height_of(&self, lines: usize) -> f32 {
		lines as f32 * self.line_height * self.text_size
	}

	pub(crate) fn open(&self, frame: &Frame, svg: &mut impl Write) -> fmt::Result {
		write!(svg, r#"<g transform="translate({} {})""#, frame.x, frame.y)?;
		if self.opacity < 1. {
			write!(svg, r#" opacity="{}""#, self.opacity)?;
		}
		svg.write_char('>')?;
		if Color(self.background).is_clear() {
			return Ok(());
		}
		let shape = Shape::new(0., 0., frame.width, frame.height, self.radii);
		write!(svg, r#"{shape} fill="{}"/>"#, Color(self.background))
	}

	pub(crate) fn draw_text(&self, width: f32, svg: &mut impl Write) -> fmt::Result {
		let line_height = self.line_height * self.text_size;
		let mut middle = line_height / 2.;
		for line in self.lines(Some(width)) {
			write!(
				svg,
				r#"<text y="{middle}" dominant-baseline="central" font-size="{}" font-weight="{}" fill="{}""#,
				self.text_size,
				self.font_weight,
				Color(self.text_color),
			)?;
			if self.font_family != "sans-serif" {
				let family = Escaped(&self.font_family);
				write!(svg, r#" font-family="'{family}', sans-serif""#)?;
			}
			write!(svg, ">{}</text>", Escaped(line))?;
			middle += line_height;
		}
		Ok(())
	}

	/// Draws the SVG path of the SVG node `node` in its view box or, as the host does where it has
	/// none, its SVG document as a mask, in the node's text color and fit to `frame` as an image is
	/// contained in it.
	pub(crate) fn draw_svg(
		&self, node: NodeId, frame: &Frame, svg: &mut impl Write,
	) -> fmt::Result {
		let Frame { width, height, .. } = *frame;
		if let Some(Path {
			view_box: [x, y, view_width, view_height],
			data,
		}) = &self.svg_path
		{
			return write!(
				svg,
				r#"<svg width="{width}" height="{height}" viewBox="{x} {y} {view_width} {view_height}"><path d="{}" fill="{}"/></svg>"#,
				Escaped(data),
				Color(self.text_color)
			);
		}
		if !self.svg_document.is_empty() {
			let mask = format!("svg-{}", node.0);
			write!(
				svg,
				r#"<mask id="{mask}" mask-type="alpha"><image width="{width}" height="{height}" href="data:image/svg+xml,{}"/></mask>"#,
				PercentEncoded(&self.svg_document)
			)?;
			write!(
				svg,
				r#"<rect width="{width}" height="{height}" fill="{}" mask="url(#{mask})"/>"#,
				Color(self.text_color)
			)?;
		}
		Ok(())
	}

	pub(crate) fn close(&self, frame: &Frame, svg: &mut impl Write) -> fmt::Result {
		if !Color(self.border_color).is_clear() {
			self.draw_border(frame, svg)?;
		}
		svg.write_str("</g>")
	}

	/// Draws a border of one width as a line along the edge of the node's shape, and one whose
	/// sides differ as a rectangle along each side.
	fn draw_border(&self, frame: &Frame, svg: &mut impl Write) -> fmt::Result {
		let color = Color(self.border_color);
		let [top, right, bottom, left] = self.border_widths;
		if [right, bottom, left]
			.iter()
			.all(|width| width.total_cmp(&top).is_eq())
		{
			if top <= 0. {
				return Ok(());
			}
			let half = top / 2.;
			let radii = self.radii.map(|radius| (radius - half).max(0.));
			let shape = Shape::new(half, half, frame.width - top, frame.height - top, radii);
			return write!(
				svg,
				r#"{shape} fill="none" stroke="{color}" stroke-width="{top}"/>"#
			);
		}
		let Frame { width, height, .. } = *frame;
		let sides = [
			(0., 0., width, top),
			(width - right, 0., right, height),
			(0., height - bottom, width, bottom),
			(0., 0., left, height),
		];
		for (x, y, width, height) in sides {
			if width > 0. && height > 0. {
				let shape = Shape::new(x, y, width, height, [0.; 4]);
				write!(svg, r#"{shape} fill="{color}"/>"#)?;
			}
		}
		Ok(())
	}
}

/// The SVG path of an SVG node.
struct Path {
	/// Its view box's left, top, width and height.
	view_box: [f32; 4],
	data: String,
}

/// A rectangle with rounded corners, written as the start of an SVG element that the caller ends.
struct Shape {
	x: f32,
	y: f32,
	width: f32,
	height: f32,
	radii: [f32; 4],
}

impl Shape {
	/// A shape whose radii are no larger than fits it, as Android draws them.
	fn new(x: f32, y: f32, width: f32, height: f32, radii: [f32; 4]) -> Self {
		let largest = width.min(height) / 2.;
		Self {
			x,
			y,
			width,
			height,
			radii: radii.map(|radius| radius.min(largest)),
		}
	}
}

impl fmt::Display for Shape {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		let &Self {
			x,
			y,
			width,
			height,
			radii,
		} = self;
		if radii.iter().all(|&radius| radius <= 0.) {
			return write!(
				f,
				r#"<rect x="{x}" y="{y}" width="{width}" height="{height}""#
			);
		}
		let [top_left, top_right, bottom_right, bottom_left] = radii;
		let (right, bottom) = (x + width, y + height);
		write!(
			f,
			r#"<path d="M{} {y}H{}A{top_right} {top_right} 0 0 1 {right} {}V{}A{bottom_right} {bottom_right} 0 0 1 {} {bottom}H{}A{bottom_left} {bottom_left} 0 0 1 {x} {}V{}A{top_left} {top_left} 0 0 1 {} {y}Z""#,
			x + top_left,
			right - top_right,
			y + top_right,
			bottom - bottom_right,
			right - bottom_right,
			x + bottom_left,
			bottom - bottom_left,
			y + top_left,
			x + top_left,
		)
	}
}

#[derive(Clone, Copy)]
struct Color(Rgba);

impl Color {
	fn is_clear(self) -> bool {
		let [.., alpha] = self.0.0.to_be_bytes();
		alpha == 0
	}
}

impl fmt::Display for Color {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(f, "#{:08x}", self.0.0)
	}
}

struct Escaped<'a>(&'a str);

impl fmt::Display for Escaped<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		for char in self.0.chars() {
			match char {
				'&' => f.write_str("&amp;")?,
				'<' => f.write_str("&lt;")?,
				'>' => f.write_str("&gt;")?,
				'"' => f.write_str("&quot;")?,
				_ => f.write_char(char)?,
			}
		}
		Ok(())
	}
}

/// Text as a data URL has it, every byte but a letter or a digit percent-encoded, which leaves
/// nothing that an SVG attribute would have to escape.
struct PercentEncoded<'a>(&'a str);

impl fmt::Display for PercentEncoded<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		for byte in self.0.bytes() {
			if byte.is_ascii_alphanumeric() {
				f.write_char(char::from(byte))?;
			} else {
				write!(f, "%{byte:02X}")?;
			}
		}
		Ok(())
	}
}
