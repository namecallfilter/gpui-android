//! `gpui::android::prelude` brings the methods of each of the engine's extension traits into scope
//! beside `gpui::prelude`, without naming a trait, and none of them is ambiguous with GPUI's.

use gpui::android::prelude::*;
use gpui::android::{
	DrivenValue, FrameHandle, ImageCachePolicy, PointerOptions, TestApp, Timing, Transform,
};
use gpui::prelude::*;
use gpui::{
	Corners, Entity, ListAlignment, ListState, ObjectFit, PathBuilder, ScrollHandle, StyledText,
	TextStyle, Window, WindowOptions, canvas, div, img, list, point, px, size, white,
};

struct Screen {
	pressed: Entity<DrivenValue>,
	frame: FrameHandle,
	list: ListState,
}

impl Render for Screen {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let mut clip = PathBuilder::fill();
		clip.move_to(point(px(0.), px(0.)));
		clip.line_to(point(px(1.), px(0.)));
		clip.line_to(point(px(0.), px(1.)));
		let clip = clip.build().expect("a triangle is a path");
		let drawing = canvas(
			|_, _, _| {},
			|bounds, (), window, _| {
				window.with_transform(Transform::default(), |window| {
					window.paint_text(bounds, "text", &TextStyle::default());
					window.paint_image_source(
						bounds,
						Corners::default(),
						"image.png",
						ObjectFit::Fill,
						false,
					);
					let mut line = PathBuilder::stroke(px(1.)).trim(0., 1.);
					line.move_to(bounds.origin);
					line.line_to(bounds.bottom_right());
					window.paint_path(line.build().expect("a line is a path"), white());
				});
			},
		);
		div()
			.id("screen")
			.test_tag("screen")
			.on_back(|_, _, _| {})
			.clip_path(&clip, size(px(1.), px(1.)))
			.presses(&self.pressed)
			.on_focus_within(|_, _, _| {})
			.track_frame(&self.frame)
			.on_long_press(|_, _, _| {})
			.group_focus("group", |style| style)
			.avoid_keyboard()
			.on_layout(|_, _, _| {})
			.ripple(white())
			.safe_area_padding()
			.overflow_x_scroll()
			.snap_offsets([0.])
			.blur(px(1.))
			.touch_target(px(48.))
			.on_pointer_event(PointerOptions::default(), |_, _, _| {})
			.entrance(|style| style)
			.child(img("image.png").cache_policy(ImageCachePolicy::Memory))
			.child(StyledText::new("text").selectable())
			.child(list(self.list.clone(), |_, _, _| div().into_any_element()).horizontal())
			.child(drawing)
			.child(format!("{:?}", window.safe_area_insets()))
			.child(format!("{}", cx.last_renders().len()))
	}
}

#[test]
fn the_native_prelude_brings_every_extension_traits_methods_into_scope_beside_gpuis() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |window, cx| {
			cx.new(|cx| {
				cx.observe_activity_start(window, |_, _, _| {}).detach();
				ScrollHandle::new().animate_to(point(px(0.), px(0.)), Timing::spring(1_500., 1.));
				let list = ListState::new(2, ListAlignment::Top, px(0.));
				list.move_item(0, 1);
				Screen {
					pressed: cx.new(|cx| {
						DrivenValue::pressed(
							Timing::spring(1_500., 1.),
							Timing::spring(1_500., 1.),
							cx,
						)
					}),
					frame: FrameHandle::new(cx),
					list,
				}
			})
		})
		.expect("the app has no window yet");
	});
	assert!(app.find_tag("screen").is_some(), "the screen is rendered");
}
