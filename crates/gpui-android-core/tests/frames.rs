//! An element tells the host which frame it tracks, and another which of its props take their
//! lengths from that frame and how.

mod batches;

use batches::batches;
use gpui::android::{Bound, DrivenElement, DrivenValue, FrameElement, FrameHandle, TestApp};
use gpui::prelude::*;
use gpui::{AnyElement, Entity, Window, WindowOptions, div, px};

/// Two tabs that track `first` and `second`, then the element that `indicator` makes.
struct Tabs {
	first: FrameHandle,
	second: FrameHandle,
	indicator: fn(&Tabs) -> AnyElement,
}

impl Render for Tabs {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.child(div().track_frame(&self.first))
			.child(div().track_frame(&self.second))
			.child((self.indicator)(self))
	}
}

/// What the host is sent for the first render of [`Tabs`].
fn sent(indicator: fn(&Tabs) -> AnyElement) -> Vec<String> {
	let mut app = TestApp::new();
	app.update(|cx| {
		let tabs = cx.new(|cx| Tabs {
			first: FrameHandle::new(cx),
			second: FrameHandle::new(cx),
			indicator,
		});
		cx.open_window(WindowOptions::default(), |_, _| tabs)
			.expect("the app has no window yet");
	});
	batches(&mut app).concat()
}

#[test]
fn each_handle_names_its_own_frame_and_each_length_is_its_prop_quantity_scale_and_offset() {
	let sent = sent(|tabs| {
		div()
			.translate_x_frame(tabs.first.left())
			.border_gap_length_frame((tabs.second.width() + px(4.)).times(0.5))
			.into_any_element()
	});
	for tracked in [
		"SetProps { node: NodeId(1), props: [Set(TrackedFrame(Some(FrameId(0))))] }",
		"SetProps { node: NodeId(2), props: [Set(TrackedFrame(Some(FrameId(1))))] }",
		"SetProps { node: NodeId(3), props: [Set(FrameLengths([FrameLength { prop: TranslateX, \
		 frame: FrameId(0), quantity: Left, scale: 1.0, offset: 0.0 }, FrameLength { prop: \
		 BorderGapLength, frame: FrameId(1), quantity: Width, scale: 0.5, offset: 2.0 }]))] }",
	] {
		assert!(
			sent.iter().any(|line| line == tracked),
			"{tracked} in {sent:#?}"
		);
	}
}

#[test]
fn a_height_and_a_translation_down_take_their_lengths_from_a_frame_s_height() {
	let sent = sent(|tabs| {
		div()
			.h_frame(tabs.first.height())
			.translate_y_frame(tabs.second.height() + px(8.))
			.into_any_element()
	});
	let followed = "SetProps { node: NodeId(3), props: [Set(FrameLengths([FrameLength { prop: \
	                Height, frame: FrameId(0), quantity: Height, scale: 1.0, offset: 0.0 }, \
	                FrameLength { prop: TranslateY, frame: FrameId(1), quantity: Height, scale: \
	                1.0, offset: 8.0 }]))] }";
	assert!(
		sent.iter().any(|line| line == followed),
		"{followed} in {sent:#?}"
	);
}

#[test]
fn a_later_length_for_a_prop_replaces_the_earlier_one() {
	let sent = sent(|tabs| {
		div()
			.w_frame(tabs.first.width())
			.w_frame(tabs.second.width())
			.into_any_element()
	});
	let followed = "SetProps { node: NodeId(3), props: [Set(FrameLengths([FrameLength { prop: \
	                Width, frame: FrameId(1), quantity: Width, scale: 1.0, offset: 0.0 }]))] }";
	assert!(
		sent.iter().any(|line| line == followed),
		"{followed} in {sent:#?}"
	);
}

#[test]
#[should_panic = "a frame length is scaled by a finite number"]
fn a_frame_length_scaled_by_a_number_that_is_not_finite_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let _ = FrameHandle::new(cx).width().times(f32::NAN);
	});
}

/// A tab that tracks `frame`, and an element whose translation is bound to `value` and follows
/// that frame.
struct BoundAndFollowing {
	frame: FrameHandle,
	value: Entity<DrivenValue>,
}

impl Render for BoundAndFollowing {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let slide = Bound::translate_x([(0., px(0.)), (1., px(10.))]);
		div().child(div().track_frame(&self.frame)).child(
			div()
				.translate_x_frame(self.frame.left())
				.bind(&self.value, slide),
		)
	}
}

#[cfg(debug_assertions)]
#[test]
#[should_panic = "the element's TranslateX is bound to a value, so it takes no length from a frame"]
fn a_debug_build_panics_on_a_bound_prop_that_takes_a_length_from_a_frame() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let shown = cx.new(|cx| BoundAndFollowing {
			frame: FrameHandle::new(cx),
			value: cx.new(|cx| DrivenValue::free(0., cx)),
		});
		cx.open_window(WindowOptions::default(), |_, _| shown)
			.expect("the app has no window yet");
	});
}
