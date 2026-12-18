//! A divider is a line of the theme's outline variant color, 1 dp thick, across its parent or down
//! it, which keeps its thickness in a parent too small for its children, and which the app's style
//! sizes.

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{AnyElement, div, px};
use gpui_android_components::Divider;
use gpui_android_wire::{Prop, Rgba};

use crate::support;

const OUTLINE_VARIANT: Rgba = Rgba(0xcac4_d0ff);

fn laid_out(build: fn() -> AnyElement) -> Vec<[f32; 4]> {
	let mut app = TestApp::new();
	support::open(&mut app, build);
	let added = support::batch(&mut app);
	let mut props = support::props(&added).into_values();
	assert!(
		props.any(|props| props.contains(&Prop::Background(OUTLINE_VARIANT))),
		"a node is the dividers' color"
	);
	support::frames(&added, 50.)
}

#[test]
fn a_horizontal_divider_is_1_dp_tall_and_as_wide_as_its_parent() {
	let column = laid_out(|| {
		div()
			.w(px(200.))
			.flex()
			.flex_col()
			.child(Divider::horizontal())
			.into_any_element()
	});
	assert_eq!(column[1], [0., 0., 200., 1.]);
	let block = laid_out(|| {
		div()
			.w(px(200.))
			.child(Divider::horizontal())
			.into_any_element()
	});
	assert_eq!(block[1], [0., 0., 200., 1.]);
	let centering = laid_out(|| {
		div()
			.flex()
			.flex_col()
			.items_center()
			.child("Above")
			.child(Divider::horizontal())
			.into_any_element()
	});
	assert_eq!(centering[2], [0., 20., 50., 1.]);
}

#[test]
fn a_vertical_divider_is_1_dp_wide_and_stretches_down_a_row() {
	let centering = laid_out(|| {
		div()
			.h(px(40.))
			.flex()
			.items_center()
			.child(Divider::vertical())
			.into_any_element()
	});
	assert_eq!(centering[1], [0., 0., 1., 40.]);
	let texts = laid_out(|| {
		div()
			.flex()
			.items_center()
			.child("Left")
			.child(Divider::vertical())
			.child("Right")
			.into_any_element()
	});
	assert_eq!(texts[2], [50., 0., 1., 20.]);
}

#[test]
fn a_parent_aligns_a_divider_whose_line_it_does_not_stretch() {
	// Two horizontal dividers that share a row with a text, through its middle, which the layout
	// rounds to a whole dp.
	let row = laid_out(|| {
		div()
			.w(px(200.))
			.flex()
			.items_center()
			.child(Divider::horizontal().flex_1())
			.child("Or")
			.child(Divider::horizontal().flex_1())
			.into_any_element()
	});
	assert_eq!((row[1], row[3]), ([0., 10., 75., 1.], [125., 10., 75., 1.]));
	let short = laid_out(|| {
		div()
			.h(px(40.))
			.flex()
			.items_center()
			.child(Divider::vertical().h(px(24.)))
			.into_any_element()
	});
	assert_eq!(short[1], [0., 8., 1., 24.]);
}

#[test]
fn a_divider_keeps_its_thickness_in_a_parent_too_small_for_its_children() {
	let frames = laid_out(|| {
		div()
			.w(px(200.))
			.h(px(30.))
			.flex()
			.flex_col()
			.child("Above")
			.child(Divider::horizontal())
			.child("Below")
			.into_any_element()
	});
	assert_eq!(frames[2], [0., 20., 200., 1.]);
}

#[test]
fn the_app_s_style_sizes_a_divider() {
	let frames = laid_out(|| {
		div()
			.w(px(200.))
			.child(Divider::horizontal().w(px(100.)).h(px(2.)))
			.into_any_element()
	});
	assert_eq!(frames[1], [0., 0., 100., 2.]);
	let frames = laid_out(|| {
		div()
			.h(px(40.))
			.flex()
			.child(Divider::vertical().w(px(3.)).h(px(10.)))
			.into_any_element()
	});
	assert_eq!(frames[1], [0., 0., 3., 10.]);
}
