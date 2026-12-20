//! A symbol's elements send the host Google's vector path and view box for the symbol, outlined
//! or filled, or the paths and view box of a symbol that the app makes. A component that takes an
//! icon shows a symbol unfilled.

use gpui::prelude::*;
use gpui::{AnyElement, Svg, rgb};
use gpui_android_components::IconButton;
use gpui_android_components::material_symbols::{ADD, CHROME_MINIMIZE, HOME, PUSH_PIN, Symbol};
use gpui_android_wire::Prop;

use crate::support;

fn path(build: fn() -> Svg) -> ([f32; 4], String) {
	shown_path(move || build().text_color(rgb(0x00_0000)).into_any_element())
}

fn shown_path(build: impl Fn() -> AnyElement + 'static) -> ([f32; 4], String) {
	let bytes = support::shown(build);
	let mut paths: Vec<([f32; 4], String)> = support::props(&bytes)
		.into_values()
		.flatten()
		.filter_map(|prop| match prop {
			Prop::SvgPath(Some(svg_path)) => Some((
				[
					svg_path.min_x,
					svg_path.min_y,
					svg_path.width,
					svg_path.height,
				],
				svg_path.data.to_owned(),
			)),
			_ => None,
		})
		.collect();
	assert_eq!(paths.len(), 1, "one vector path in {paths:?}");
	paths.remove(0)
}

#[test]
fn a_symbol_is_sent_google_s_vector_paths() {
	assert_eq!(
		path(|| HOME.svg()),
		(
			[0., -960., 960., 960.],
			"M240-200h120v-240h240v240h120v-360L480-740 240-560v360Zm-80 80v-480l320-240 320 240v480H520v-240h-80v240H160Zm320-350Z".to_owned(),
		)
	);
	assert_eq!(
		path(|| HOME.svg_filled()),
		(
			[0., -960., 960., 960.],
			"M160-120v-480l320-240 320 240v480H560v-280H400v280H160Z".to_owned(),
		)
	);
}

#[test]
fn a_symbol_with_nothing_to_fill_is_filled_as_it_is_outlined() {
	assert_eq!(path(|| ADD.svg_filled()), path(|| ADD.svg()));
}

#[test]
fn a_symbol_that_google_drew_in_another_view_box_is_sent_in_that_view_box() {
	assert_eq!(
		path(|| CHROME_MINIMIZE.svg()),
		([0., 96., 960., 960.], "M160 896v-80h640v80H160Z".to_owned(),)
	);
	assert_eq!(
		path(|| PUSH_PIN.svg_filled()),
		(
			[0., 0., 24., 24.],
			"m16 12 2 2v2h-5v6l-1 1-1-1v-6H6v-2l2-2V5H7V3h10v2h-1Z".to_owned(),
		)
	);
}

#[test]
fn a_symbol_that_the_app_makes_is_sent_its_paths_in_its_view_box() {
	const DOT: Symbol = Symbol::new("dot", [0, 0, 24, 24], "M11 11h2v2h-2Z", None);
	assert_eq!(
		path(|| DOT.svg_filled()),
		([0., 0., 24., 24.], "M11 11h2v2h-2Z".to_owned())
	);
	assert_eq!(path(|| Svg::from(HOME)), path(|| HOME.svg()));
}

#[test]
fn a_component_given_a_symbol_shows_it_unfilled() {
	assert_eq!(
		shown_path(|| IconButton::standard("home", "Home", HOME).into_any_element()),
		path(|| HOME.svg())
	);
}
