//! A transform moves, scales and turns where an element is drawn, and reaches the host as props of
//! its node that leave its layout as it is.

mod batches;
mod support;

use gpui::android::{StyledExt, TestApp};
use gpui::prelude::*;
use gpui::{div, px, relative, rems};

#[test]
fn an_element_sends_its_transform_and_a_transform_taken_away_is_reset() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.size(px(10.))
			.translate_x(rems(1.))
			.translate_y(relative(-0.5))
			.scale(2.)
			.rotate(45.)
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0))), \
		 Set(TranslateX(Dp(16.0))), Set(TranslateY(Fraction(-0.5))), Set(ScaleX(2.0)), \
		 Set(ScaleY(2.0)), Set(Rotation(45.0))] }",
		"SetRoot { node: NodeId(0) }",
	]);

	support::show(&mut app, &screen, || {
		div().size(px(10.)).scale_y(0.5).into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(TranslateX), Reset(TranslateY), Reset(ScaleX), \
		 Set(ScaleY(0.5)), Reset(Rotation)] }"
	]);
}

#[test]
fn a_scale_that_is_not_a_finite_number_draws_nothing() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.scale_x(f32::INFINITY)
			.scale_y(f32::NAN)
			.into_any_element()
	});
	let props: Vec<String> = batches::batches(&mut app)
		.concat()
		.into_iter()
		.filter(|op| op.starts_with("SetProps"))
		.collect();
	assert_eq!(props, [
		"SetProps { node: NodeId(0), props: [Set(ScaleX(0.0)), Set(ScaleY(0.0))] }"
	]);
}
