use gpui::android::{ImageLayer, InlineImage, StyledTextExt};
use gpui::prelude::*;
use gpui::{Anchor, App, SharedUri, StyledText, Window, point, px, size};

/// A line whose avatar has a status dot that a ring cuts out of it, and whose map pin has the flag of
/// where it is.
#[derive(IntoElement)]
pub struct Appointment;

impl RenderOnce for Appointment {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let asset = |name: &str| SharedUri::from(format!("file:///android_asset/{name}.svg"));
		let online = ImageLayer::new(asset("online"), size(px(10.), px(10.)))
			.anchor(Anchor::BottomRight)
			.offset(point(px(2.), px(2.)));
		let ada = InlineImage::new(asset("ada"), size(px(24.), px(24.)))
			.layer(online)
			.fit_layers();
		let flag = ImageLayer::with_height(asset("flag"), px(12.))
			.anchor(Anchor::TopLeft)
			.offset(point(px(9.), px(3.)));
		let pin = InlineImage::with_height(asset("pin"), px(24.))
			.layer(flag)
			.fit_layers();
		StyledText::new("Lunch with Ada in Rome").with_inline_images([(11..14, ada), (18..22, pin)])
	}
}
