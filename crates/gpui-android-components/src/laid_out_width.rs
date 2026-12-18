//! How wide the host lays out an element, for a component whose render follows it.

use gpui::{App, Bounds, Entity, Pixels, Window};

/// How wide the host last laid out an element, once it has.
pub(crate) struct LaidOutWidth(pub(crate) Option<f32>);

/// A listener of the frame of an element that keeps its width in `width`, and renders the window
/// again when it changes.
pub(crate) fn keep_width(
	width: Entity<LaidOutWidth>,
) -> impl Fn(&Bounds<Pixels>, &mut Window, &mut App) + 'static {
	move |bounds, _, cx| {
		let laid_out = f32::from(bounds.size.width);
		width.update(cx, |width, cx| {
			if width.0 != Some(laid_out) {
				width.0 = Some(laid_out);
				cx.notify();
			}
		});
	}
}
