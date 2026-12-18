use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::fontdb::{Database, Source};
use resvg::usvg::{Options, Tree};

/// Roboto, Android's default font, from <https://github.com/googlefonts/roboto-2> under the
/// Apache License 2.0.
static ROBOTO: &[u8] = include_bytes!("../fonts/Roboto-Regular.ttf");

/// Draws `svg`, a document that the preview wrote, as a PNG image with `scale` pixels to each of
/// its units, and its text in Roboto.
///
/// # Panics
///
/// Panics if `scale` is not above 0, or the image is too large to draw at it.
pub(crate) fn encode(svg: &str, scale: f32) -> Vec<u8> {
	let mut fonts = Database::new();
	fonts.load_font_source(Source::Binary(Arc::new(ROBOTO)));
	fonts.set_sans_serif_family("Roboto");
	let options = Options {
		fontdb: Arc::new(fonts),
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
