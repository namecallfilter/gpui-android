//! An element that is invisible reaches the host hidden.

mod batches;
mod support;

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{div, px};

#[test]
fn an_invisible_element_is_hidden_until_it_is_visible_again() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.child(div().size(px(10.)).invisible())
			.into_any_element()
	});
	let shown = batches::batches(&mut app).concat();
	assert!(
		shown.contains(&"SetProps { node: NodeId(1), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0))), Set(Hidden(true))] }".to_owned()),
		"the invisible element is hidden: {shown:#?}"
	);

	support::show(&mut app, &screen, || {
		div()
			.child(div().size(px(10.)).visible())
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(Hidden)] }"
	]);
}
