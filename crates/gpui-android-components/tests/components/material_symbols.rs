//! A symbol's elements send the host Google's document of the symbol, outlined or filled, in a view
//! box that draws it whole.

use gpui::prelude::*;
use gpui::{Svg, rgb};
use gpui_android_components::material_symbols::{ADD, CHROME_MINIMIZE, HOME, PUSH_PIN};
use gpui_android_wire::Prop;

use crate::support;

fn document(build: fn() -> Svg) -> String {
	let bytes = support::shown(move || build().text_color(rgb(0x00_0000)));
	let mut documents: Vec<String> = support::props(&bytes)
		.into_values()
		.flatten()
		.filter_map(|prop| match prop {
			Prop::SvgDocument(document) => Some(document.to_owned()),
			_ => None,
		})
		.collect();
	assert_eq!(documents.len(), 1, "one document in {documents:?}");
	documents.remove(0)
}

#[test]
fn a_symbol_is_sent_google_s_documents() {
	assert_eq!(
		document(|| HOME.svg()),
		r#"<svg xmlns="http://www.w3.org/2000/svg" height="24" viewBox="0 -960 960 960" width="24"><path d="M240-200h120v-240h240v240h120v-360L480-740 240-560v360Zm-80 80v-480l320-240 320 240v480H520v-240h-80v240H160Zm320-350Z"/></svg>"#
	);
	assert_eq!(
		document(|| HOME.filled()),
		r#"<svg xmlns="http://www.w3.org/2000/svg" height="24" viewBox="0 -960 960 960" width="24"><path d="M160-120v-480l320-240 320 240v480H560v-280H400v280H160Z"/></svg>"#
	);
}

#[test]
fn a_symbol_with_nothing_to_fill_is_filled_as_it_is_outlined() {
	assert_eq!(document(|| ADD.filled()), document(|| ADD.svg()));
}

#[test]
fn a_symbol_that_google_drew_in_another_view_box_is_sent_in_that_view_box() {
	assert_eq!(
		document(|| CHROME_MINIMIZE.svg()),
		r#"<svg xmlns="http://www.w3.org/2000/svg" height="24" viewBox="0 96 960 960" width="24"><path d="M160 896v-80h640v80H160Z"/></svg>"#
	);
	assert_eq!(
		document(|| PUSH_PIN.filled()),
		r#"<svg xmlns="http://www.w3.org/2000/svg" height="24" viewBox="0 0 24 24" width="24"><path d="m16 12 2 2v2h-5v6l-1 1-1-1v-6H6v-2l2-2V5H7V3h10v2h-1Z"/></svg>"#
	);
}
