//! A type style's font family reaches the host, and `Typography::with_fonts` gives Material's
//! brand family to the display, headline and large title styles and its plain one to the rest.

use gpui::div;
use gpui::prelude::*;
use gpui_android_components::{TypeStyle, TypeStyleExt, Typography};
use gpui_android_wire::Prop;

use crate::support;

#[test]
fn with_fonts_gives_the_brand_family_to_the_large_styles_and_the_plain_one_to_the_rest() {
	let default = Typography::default();
	let fonts = Typography::default().with_fonts("serif", "monospace");

	assert_eq!(
		[
			fonts.display_large.font_family,
			fonts.headline_small.font_family,
			fonts.title_large.font_family,
			fonts.title_large_emphasized.font_family
		],
		[Some("serif"); 4]
	);
	assert_eq!(
		[
			fonts.title_medium.font_family,
			fonts.body_large.font_family,
			fonts.label_small_emphasized.font_family
		],
		[Some("monospace"); 3]
	);
	assert_eq!(
		TypeStyle {
			font_family: None,
			..fonts.body_large
		},
		default.body_large,
		"only the family changes"
	);
}

#[test]
fn a_type_style_s_font_family_reaches_the_host() {
	let serif = Typography::default()
		.with_fonts("serif", "serif")
		.body_large;
	let bytes = support::shown(move || div().type_style(serif).child("Serif"));

	assert!(
		support::props(&bytes)
			.values()
			.flatten()
			.any(|prop| *prop == Prop::FontFamily("serif")),
		"the text is in the style's family"
	);
}
