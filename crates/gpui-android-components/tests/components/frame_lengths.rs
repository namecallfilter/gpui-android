//! The headless host lays a width that takes its length from a frame out at that length.

use gpui::android::{FrameElement, FrameHandle, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{div, px};

use crate::support::{batch, node_frames, open};

#[test]
fn a_width_that_follows_a_frame_is_laid_out_at_its_length_and_moves_no_other_frame() {
	let mut app = TestApp::new();
	let tab = app.update(FrameHandle::new);
	open(&mut app, move || {
		div()
			.flex()
			.child(div().w(px(60.)).h(px(20.)))
			.child(div().w(px(100.)).h(px(20.)).track_frame(&tab))
			.child(
				div()
					.absolute()
					.h(px(3.))
					.w_frame(tab.width().times(0.5) + px(8.)),
			)
			.into_any_element()
	});
	let frames = node_frames(&[&batch(&mut app)], 0., []);
	assert_eq!(frames[&NodeId(2)], [0., 0., 60., 20.]);
	assert_eq!(frames[&NodeId(3)], [60., 0., 100., 20.]);
	assert_eq!(frames[&NodeId(4)][2..], [58., 3.]);
}
