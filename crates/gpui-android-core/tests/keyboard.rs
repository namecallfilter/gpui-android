//! An element that avoids the keyboard tells the host so, which pads it.

mod batches;
mod support;

use batches::batches;
use gpui::android::{KeyboardAvoidingElement, TestApp};
use gpui::div;
use gpui::prelude::*;

#[test]
fn an_element_that_avoids_the_keyboard_tells_the_host_so() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div().child(div().avoid_keyboard()).into_any_element()
	});
	assert!(
		batches(&mut app).concat().contains(
			&"SetProps { node: NodeId(1), props: [Set(AvoidKeyboard(true))] }".to_owned()
		),
		"the host pads the element itself"
	);

	support::show(&mut app, &screen, || div().child(div()).into_any_element());
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(AvoidKeyboard)] }"
	]);
}
