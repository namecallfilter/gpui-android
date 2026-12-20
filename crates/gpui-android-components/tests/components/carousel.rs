//! A carousel's state puts the carousel at an item, at once or with Compose's spring, once the
//! carousel is laid out, and tells the item that it is nearest to settling with focal as the host
//! scrolls it.

use gpui::android::{NodeId, TestApp};
use gpui::prelude::*;
use gpui::{Bounds, Entity, div, point, px, size};
use gpui_android_components::{Carousel, CarouselState};
use gpui_android_wire::Prop;

use crate::support;

struct Shown {
	app: TestApp,
	state: Entity<CarouselState>,
	carousel: NodeId,
}

impl Shown {
	fn open(initial_item: usize) -> (Self, Vec<String>) {
		let mut app = TestApp::new();
		let state = app.update(|cx| cx.new(|cx| CarouselState::new(initial_item, cx)));
		let carousel = state.clone();
		support::open(&mut app, move || {
			Carousel::multi_browse("carousel", px(186.))
				.state(&carousel)
				.item_spacing(px(8.))
				.h(px(200.))
				.children((0..10).map(|_| div()))
				.into_any_element()
		});
		let batches = app.take_batches();
		let [carousel] = support::live_with(&batches, &Prop::ReportsLayout(true))[..] else {
			panic!("the carousel alone reports its layout");
		};
		let mut shown = Self {
			app,
			state,
			carousel,
		};
		assert_eq!(shown.current_item(), initial_item);
		shown.app.laid_out(carousel, Bounds {
			origin: point(px(0.), px(0.)),
			size: size(px(412.), px(200.)),
		});
		let ops = support::ops(&mut shown.app);
		(shown, ops)
	}

	fn command(
		&mut self, command: impl FnOnce(&mut CarouselState, &mut Context<CarouselState>),
	) -> Vec<String> {
		let state = self.state.clone();
		self.app.update(|cx| state.update(cx, command));
		support::ops(&mut self.app)
	}

	fn current_item(&mut self) -> usize {
		let state = self.state.clone();
		self.app.update(|cx| state.read(cx).current_item())
	}
}

/// How far the op that starts with `op` scrolls the carousel, if one does.
fn scrolled(ops: &[String], op: &str) -> Option<f32> {
	let prefix = format!("{op} {{ node: ");
	ops.iter().find_map(|found| {
		let rest = found.strip_prefix(&prefix)?;
		let x = &rest[rest.find("x: ")? + 3..];
		x[..x.find(',')?].parse().ok()
	})
}

#[test]
fn a_state_puts_its_carousel_at_its_initial_item_once_it_is_laid_out() {
	let (mut shown, ops) = Shown::open(2);
	let at = scrolled(&ops, "ScrollTo").expect("the carousel scrolls once it is laid out");
	assert!(at > 0., "{ops:#?}");
	assert_eq!(shown.current_item(), 2);

	let (_, ops) = Shown::open(0);
	assert_eq!(scrolled(&ops, "ScrollTo"), None, "{ops:#?}");
}

#[test]
fn a_state_scrolls_its_carousel_to_an_item_and_tells_the_item_it_settles_nearest_to() {
	let (mut shown, _) = Shown::open(0);
	let ops = shown.command(|state, cx| state.scroll_to_item(3, cx));
	let third = scrolled(&ops, "ScrollTo").expect("the carousel scrolls at once");
	assert_eq!(shown.current_item(), 3);

	let ops = shown.command(|state, cx| state.animate_scroll_to_item(1, cx));
	assert!(
		ops.iter().any(|op| op.starts_with("AnimateScrollTo")
			&& op.contains("stiffness: 1500.0, damping_ratio: 1.0, delay: 0.0 }")),
		"the carousel scrolls with Compose's default spring: {ops:#?}"
	);
	let first = scrolled(&ops, "AnimateScrollTo").expect("the carousel scrolls");
	assert!(0. < first && first < third, "{first} is before {third}");
	assert_eq!(
		shown.current_item(),
		3,
		"the carousel is where it was until the host scrolls it"
	);
	shown.app.scroll(shown.carousel, first + 10., 0.);
	assert_eq!(shown.current_item(), 1);

	let ops = shown.command(|state, cx| state.scroll_to_item(99, cx));
	let last = scrolled(&ops, "ScrollTo").expect("the carousel scrolls at once");
	assert!(last > third, "{last} is past {third}");
	assert!(shown.current_item() > 3);
}
