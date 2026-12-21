use gpui_android_wire as wire;

use crate::node_props::rgba;
use crate::{Hsla, Pixels, Point};

/// A shadow that the letters of a part of a text cast, as one of CSS's `text-shadow`s is, which
/// [`HighlightStyle::shadows`](crate::HighlightStyle::shadows) gives a highlight, and which the
/// [`highlights`](super::TextInput::highlights) of a text input cast too.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TextShadow {
	/// What color the shadow is.
	pub color: Hsla,
	/// How far right of and below the letters the shadow is.
	pub offset: Point<Pixels>,
	/// How much the shadow is blurred, as a [`BoxShadow`](crate::BoxShadow)'s blur radius is.
	pub blur_radius: Pixels,
}

/// `shadows` as a run sends them.
pub(crate) fn wire_shadows(shadows: &[TextShadow]) -> wire::TextShadowsBuf {
	let mut sent = wire::TextShadowsBuf::default();
	for shadow in shadows {
		sent.push(&wire::TextShadow {
			color: rgba(shadow.color),
			offset_x: shadow.offset.x.into(),
			offset_y: shadow.offset.y.into(),
			blur: shadow.blur_radius.into(),
		});
	}
	sent
}
