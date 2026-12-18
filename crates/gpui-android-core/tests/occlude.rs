//! An element that occludes tells the host so, which has its view take what reaches it.

mod batches;
mod support;

use batches::batches;
use gpui::android::TestApp;
use gpui::div;
use gpui::prelude::*;

#[test]
fn an_element_that_occludes_tells_the_host_so() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || div().child(div().occlude()).into_any_element());
	assert!(
		batches(&mut app)
			.concat()
			.contains(&"SetProps { node: NodeId(1), props: [Set(Occlude(true))] }".to_owned()),
		"the host has the element's view take what reaches it"
	);

	support::show(&mut app, &screen, || div().child(div()).into_any_element());
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(Occlude)] }"
	]);
}
