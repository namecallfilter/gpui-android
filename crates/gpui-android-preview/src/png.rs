use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::fontdb::{Database, Source};
use resvg::usvg::{Options, Tree};

/// Roboto, Android's default font, from <https://github.com/googlefonts/roboto-2> under the
/// Apache License 2.0.
static ROBOTO: &[u8] = include_bytes!("../fonts/Roboto-Regular.ttf");

/// The fonts that a PNG draws text in: Roboto, as the sans-serif family, and those added.
pub(crate) struct Fonts(Arc<Database>);

impl Default for Fonts {
	fn default() -> Self {
		let mut fonts = Database::new();
		fonts.load_font_source(Source::Binary(Arc::new(ROBOTO)));
		fonts.set_sans_serif_family("Roboto");
		Self(Arc::new(fonts))
	}
}

impl Fonts {
	/// Adds the faces of `font`.
	///
	/// # Panics
	///
	/// Panics if `font` has no face that can be read.
	pub(crate) fn add(&mut self, font: Vec<u8>) {
		let fonts = Arc::make_mut(&mut self.0);
		let before = fonts.len();
		fonts.load_font_data(font);
		assert!(fonts.len() > before, "a font that is added has a face");
	}

	/// Draws `svg`, a document that the preview wrote, as a PNG image with `scale` pixels to each
	/// of its units.
	///
	/// # Panics
	///
	/// Panics if `scale` is not above 0, or the image is too large to draw at it.
	pub(crate) fn encode(&self, svg: &str, scale: f32) -> Vec<u8> {
		let options = Options {
			fontdb: Arc::clone(&self.0),
			..Options::default()
		};
		let tree = Tree::from_str(svg, &options).expect("the preview writes a well-formed SVG");
		let size = tree
			.size()
			.scale_by(scale)
			.expect("a preview is drawn at a scale above 0")
			.to_int_size();
		let mut pixmap = Pixmap::new(size.width(), size.height())
			.expect("a preview is drawn no larger than an image can be");
		resvg::render(
			&tree,
			Transform::from_scale(scale, scale),
			&mut pixmap.as_mut(),
		);
		pixmap
			.encode_png()
			.expect("encoding an image to memory does not fail")
	}
}
