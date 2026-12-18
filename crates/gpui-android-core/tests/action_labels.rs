//! An element labels its click and its long press for accessibility services, and a click target
//! whose long presses go to an element around it has that element's label for its long press.

mod batches;

use batches::batches;
use gpui::android::{AccessibleElement, GestureElement, TestApp, overlay};
use gpui::prelude::*;
use gpui::{Entity, SharedString, Window, WindowOptions, div};

/// An element that takes long presses with the label `label`, around a view of a button and
/// beside the button, a box that occludes a button and an overlay of a button.
struct Screen {
	label: SharedString,
	button: Entity<Button>,
}

struct Button;

impl Render for Button {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id("in view")
			.on_click(|_, _, _| {})
			.accessibility(|a| a.click_label("Open"))
	}
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let label = self.label.clone();
		div()
			.id("outer")
			.on_long_press(|_, _, _| {})
			.accessibility(|a| a.long_press_label(label))
			.child(self.button.clone())
			.child(
				div()
					.id("own")
					.on_click(|_, _, _| {})
					.on_long_press(|_, _, _| {})
					.accessibility(|a| a.long_press_label("Pin")),
			)
			.child(
				div()
					.id("scrim")
					.occlude()
					.child(div().id("occluded").on_click(|_, _, _| {})),
			)
			.child(overlay().child(div().id("overlaid").on_click(|_, _, _| {})))
	}
}

fn open(app: &mut TestApp) -> Entity<Screen> {
	app.update(|cx| {
		let button = cx.new(|_| Button);
		let screen = cx.new(|_| Screen {
			label: "Show tip".into(),
			button,
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	})
}

#[test]
fn a_button_whose_long_press_goes_to_an_element_around_it_has_that_elements_label_for_it() {
	let mut app = TestApp::new();
	open(&mut app);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Clickable(true)), Set(LongPressable(true)), Set(LongPressLabel(\"Show tip\"))] }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Clickable(true)), Set(LongPressable(true)), Set(ClickLabel(\"Open\")), Set(LongPressLabel(\"Show tip\"))] }",
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(Clickable(true)), Set(LongPressable(true)), Set(LongPressLabel(\"Pin\"))] }",
		"Create { node: NodeId(3), kind: Container }",
		"SetProps { node: NodeId(3), props: [Set(Occlude(true))] }",
		"Create { node: NodeId(4), kind: Container }",
		"SetProps { node: NodeId(4), props: [Set(Clickable(true))] }",
		"SetChildren { node: NodeId(3), children: [NodeId(4)] }",
		"Create { node: NodeId(5), kind: Overlay }",
		"SetProps { node: NodeId(5), props: [Set(OverlayOrder(1))] }",
		"Create { node: NodeId(6), kind: Container }",
		"SetProps { node: NodeId(6), props: [Set(Clickable(true))] }",
		"SetChildren { node: NodeId(5), children: [NodeId(6)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2), NodeId(3), NodeId(5)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_button_in_a_view_that_is_kept_takes_the_new_label_of_the_element_around_it() {
	let mut app = TestApp::new();
	let screen = open(&mut app);
	batches(&mut app);

	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.label = "Show more".into();
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(LongPressLabel(\"Show more\"))] }",
		"SetProps { node: NodeId(1), props: [Set(LongPressLabel(\"Show more\"))] }",
	]]);
}
