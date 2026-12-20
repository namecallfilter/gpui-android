//! A horizontal pager slides its pages without a tab row, and the app binds its own elements to the
//! page in sight, as to the content offset that a top app bar follows.

use gpui::android::{Bound, DrivenElement, TestApp};
use gpui::prelude::*;
use gpui::{ScrollHandle, div, px};
use gpui_android_components::{HorizontalPager, PagerState, TopAppBar, TopAppBarScroll};

use crate::navigation_drawer::values_of;
use crate::support::{self, Icons};

#[test]
fn a_pager_alone_slides_its_pages_and_an_indicator_follows_the_page_in_sight() {
	let mut app = TestApp::new();
	let state = app.update(|cx| cx.new(|cx| PagerState::new(0, cx)));
	let position = app.update(|cx| state.read(cx).position().clone());
	support::open(&mut app, move || {
		div()
			.child(
				HorizontalPager::new("pager", &state)
					.w(px(300.))
					.h(px(400.))
					.children(["First", "Second"].map(|text| div().size_full().child(text))),
			)
			.child(div().bind(&position, Bound::opacity([(0., 1.), (1., 0.4)])))
			.into_any_element()
	});
	let ops = support::ops(&mut app);
	let [value] = values_of(&ops, "Free").collect::<Vec<_>>()[..] else {
		panic!("the page in sight is the one value: {ops:#?}");
	};

	assert!(
		ops.iter().any(|op| op.contains(&format!(
			"axis: Horizontal, value: {value:?}, min: 0.0, max: 1.0"
		))),
		"{ops:#?}"
	);
	assert!(
		ops.iter().any(|op| op.contains(&format!(
			"Bind(Binding {{ value: {value:?}, mapping: Stops([(0.0, Opacity(1.0)), (1.0, \
			 Opacity(0.4))]) }})"
		))),
		"the indicator follows the pages' value: {ops:#?}"
	);
}

#[test]
fn an_app_binds_its_own_elements_to_the_offset_that_a_top_app_bar_follows() {
	let mut app = TestApp::with_assets(Icons);
	let handle = ScrollHandle::new();
	let scroll = app.update(|cx| cx.new(|cx| TopAppBarScroll::pinned(&handle, cx)));
	let offset = app.update(|cx| scroll.read(cx).offset().clone());
	support::open(&mut app, move || {
		div()
			.child(
				div()
					.id("page")
					.size_full()
					.overflow_y_scroll()
					.track_scroll(&handle),
			)
			.child(TopAppBar::small("Title").scroll(&scroll))
			.child(div().bind(&offset, Bound::opacity([(0., 0.), (64., 1.)])))
			.into_any_element()
	});
	let ops = support::ops(&mut app);
	let [value] = values_of(&ops, "ScrollOffset").collect::<Vec<_>>()[..] else {
		panic!("the bar and the app share one offset: {ops:#?}");
	};

	assert!(
		ops.iter().any(|op| op.contains(&format!(
			"Bind(Binding {{ value: {value:?}, mapping: Stops([(0.0, Opacity(0.0)), (64.0, \
			 Opacity(1.0))]) }})"
		))),
		"{ops:#?}"
	);
}
