//! What the app's code on the host does to an element's view reaches the host as props of the
//! element's node: the decorators the view is given to, by name, and the effect it is drawn
//! through, each with the arguments as JSON.

mod batches;
mod support;

use gpui::android::{HostViewElement, TestApp};
use gpui::div;
use gpui::prelude::*;
use serde_json::json;

#[test]
fn an_element_sends_its_decorators_by_name_and_its_last_effect_until_they_are_taken_away() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.id("decorated")
			.decorate("app.outline", &json!({ "inset": 2 }))
			.decorate("app.tag", &json!({ "tag": "first" }))
			.decorate("app.tag", &json!({ "tag": "card" }))
			.render_effect("app.grain", &json!({ "amount": 1 }))
			.render_effect("app.wave", &json!({ "speed": 0.5 }))
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		r#"SetProps { node: NodeId(0), props: [Set(ViewDecorators("{\"app.outline\":{\"inset\":2},\"app.tag\":{\"tag\":\"card\"}}")), Set(RenderEffect("{\"arguments\":{\"speed\":0.5},\"name\":\"app.wave\"}"))] }"#,
		"SetRoot { node: NodeId(0) }",
	]);

	support::show(&mut app, &screen, || {
		div().id("decorated").into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(ViewDecorators), Reset(RenderEffect)] }"
	]);
}

#[test]
#[should_panic = "the arguments of a decorator are a JSON object"]
fn a_decorator_whose_arguments_are_not_an_object_panics() {
	let _ = div().decorate("app.outline", &2);
}

#[test]
#[should_panic = "the arguments of a render effect are a JSON object"]
fn a_render_effect_whose_arguments_are_not_an_object_panics() {
	let _ = div().render_effect("app.wave", &[0.5]);
}
