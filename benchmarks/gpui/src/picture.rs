use gpui::android::{ImageCachePolicy, ImageElement};
use gpui::components::ColorScheme;
use gpui::prelude::*;
use gpui::{Div, Img, ObjectFit, div, img};

use crate::content::Story;

// Assets are bundled in the APK, so cache in memory only.
pub fn picture(story: &Story, scheme: &ColorScheme) -> Img {
	img(story.image())
		.object_fit(ObjectFit::Cover)
		.cache_policy(ImageCachePolicy::Memory)
		.bg(scheme.surface_container_highest)
}

// Image height follows intrinsic aspect; wrap in an aspect-ratio box and fill it.
pub fn framed(story: &Story, aspect: f32, scheme: &ColorScheme) -> Div {
	let mut frame = div()
		.relative()
		.overflow_hidden()
		.child(picture(story, scheme).absolute().inset_0().size_full());
	frame.style().aspect_ratio = Some(aspect);
	frame
}
