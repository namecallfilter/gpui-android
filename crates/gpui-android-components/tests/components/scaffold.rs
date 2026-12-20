//! A scaffold lays its top bar over the top of its content, and its navigation under the content
//! as a bar in a compact window and beside it as a rail in a wider one. Its floating action button
//! is 16 dp inside the bottom corner of the content, with the snackbars above it, and each of them
//! stays clear of the safe area and of the keyboard, which covers the bar unless the app keeps it.
//! The navigation can be a drawer or none, and the content can start behind the top bar.

use gpui::android::{AccessibleElement, Environment, NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{Edges, Entity, div, px, size, svg};
use gpui_android_components::{
	FabPosition, NavigationSuite, NavigationSuiteItem, NavigationSuiteType, Scaffold,
	SnackbarDuration, SnackbarHost, SnackbarHostState, SnackbarVisuals, TopAppBar, TopBar,
	WindowSizeClass,
};
use gpui_android_wire::{Batch, LiveRegion, NodeKind, Op, Prop};

use crate::support::{self, Icons};

const SAFE_TOP: f32 = 24.;
const SAFE_BOTTOM: f32 = 16.;

const TOP_BAR: f32 = 64.;

struct Shown {
	app: TestApp,
	snackbars: Entity<SnackbarHostState>,
	batches: Vec<Vec<u8>>,
	environment: Environment,
}

impl Shown {
	fn new(
		width: f32, height: f32, keyboard: f32,
		build: impl Fn(&Entity<SnackbarHostState>) -> Scaffold + 'static,
	) -> Self {
		let mut app = TestApp::with_assets(Icons);
		let snackbars = app.update(|cx| cx.new(|_| SnackbarHostState::default()));
		let state = snackbars.clone();
		// A scaffold fills the window, which the root view does on a device.
		support::open(&mut app, move || {
			div()
				.w(px(width))
				.h(px(height))
				.child(build(&state))
				.into_any_element()
		});
		let environment = {
			let mut environment = Environment::default();
			environment.viewport_size = size(px(width), px(height));
			environment.safe_area = Edges {
				top: px(SAFE_TOP),
				right: px(0.),
				bottom: px(SAFE_BOTTOM),
				left: px(0.),
			};
			environment.window_insets.ime.bottom = px(keyboard);
			environment
		};
		app.environment_changed(environment.clone());
		let batches = app.take_batches();
		Self {
			app,
			snackbars,
			batches,
			environment,
		}
	}

	fn show_snackbar(&mut self) {
		let snackbars = self.snackbars.clone();
		let visuals =
			SnackbarVisuals::new("Message archived").duration(SnackbarDuration::Indefinite);
		self.app.update(|cx| {
			snackbars
				.update(cx, |snackbars, cx| snackbars.show(visuals, cx))
				.detach();
		});
		self.batches.extend(self.app.take_batches());
	}

	fn cut_out_left(&mut self, left: f32) {
		self.environment.safe_area.left = px(left);
		self.app.environment_changed(self.environment.clone());
		self.batches.extend(self.app.take_batches());
	}

	fn frame(&self, node: NodeId) -> [f32; 4] {
		support::window_frames(&self.batches, 40., &self.environment)[&node]
	}

	fn tagged(&self, tag: &str) -> [f32; 4] {
		self.frame(support::tagged(&self.batches, tag))
	}

	fn items(&self) -> Vec<NodeId> {
		support::live_with(&self.batches, &Prop::AccessibilityRole(Some(Role::Tab)))
	}
}

fn scaffold(snackbars: &Entity<SnackbarHostState>) -> Scaffold {
	Scaffold::new()
		.top_bar(TopAppBar::small("Mail"))
		.floating_action_button(div().test_tag("fab").size(px(56.)))
		.snackbar_host(
			SnackbarHost::new("snackbars", snackbars.clone()).dismiss_icon(svg().path("add.svg")),
		)
		.child(div().test_tag("content").size_full())
}

fn navigation() -> NavigationSuite {
	NavigationSuite::new("navigation").items(["Inbox", "Sent"].map(|label| {
		NavigationSuiteItem::new(label, label, svg().path("add.svg"), label == "Inbox")
	}))
}

#[test]
fn material_recommends_a_bar_in_a_compact_window_and_a_rail_in_a_wider_one_unless_it_is_short() {
	let at = |width: f32, height: f32| {
		NavigationSuiteType::recommended(WindowSizeClass::from_size(size(px(width), px(height))))
	};
	assert_eq!(
		at(412., 915.),
		NavigationSuiteType::ShortNavigationBarCompact
	);
	assert_eq!(
		at(915., 412.),
		NavigationSuiteType::ShortNavigationBarMedium
	);
	assert_eq!(
		at(700., 900.),
		NavigationSuiteType::WideNavigationRailCollapsed
	);
	assert_eq!(
		at(1000., 700.),
		NavigationSuiteType::WideNavigationRailCollapsed
	);
}

#[test]
fn in_a_compact_window_the_navigation_is_a_bar_under_the_content_with_the_button_over_its_corner() {
	let shown = Shown::new(400., 800., 0., |snackbars| {
		scaffold(snackbars).navigation(navigation())
	});
	let items = shown.items();
	assert_eq!(items.len(), 2, "the bar has both items");
	// The bar is as tall as an item, its indicator above its 20 dp label with the space around
	// them, over the bottom of the safe area, and shares its width between its items.
	let bar = 6. + 32. + 4. + 20. + 6.;
	let bar_top = 800. - SAFE_BOTTOM - bar;
	assert_eq!(shown.frame(items[0]), [0., bar_top, 200., bar]);
	assert_eq!(shown.frame(items[1]), [200., bar_top, 200., bar]);
	assert_eq!(
		shown.tagged("content"),
		[0., SAFE_TOP + TOP_BAR, 400., bar_top - SAFE_TOP - TOP_BAR],
		"the content is under the top bar and over the navigation bar"
	);
	assert_eq!(shown.tagged("fab"), [
		400. - 16. - 56.,
		bar_top - 16. - 56.,
		56.,
		56.
	]);
}

#[test]
fn in_a_wider_window_the_navigation_is_a_rail_beside_the_content() {
	let mut shown = Shown::new(1000., 700., 0., |snackbars| {
		scaffold(snackbars).navigation(navigation())
	});
	let cutout = 48.;
	shown.cut_out_left(cutout);
	let items = shown.items();
	assert_eq!(items.len(), 2, "the rail has both items");
	let [x, _, width, _] = shown.frame(items[0]);
	assert!(
		x >= cutout && x + width <= cutout + 96.,
		"the items are in the 96 dp rail, which the cutout pads at the left"
	);
	assert_eq!(
		shown.tagged("content"),
		[
			cutout + 96.,
			SAFE_TOP + TOP_BAR,
			1000. - cutout - 96.,
			700. - SAFE_TOP - TOP_BAR - SAFE_BOTTOM
		],
		"the content is beside the rail, which takes the cutout, and reaches the bottom of the safe \
		 area"
	);
	assert_eq!(shown.tagged("fab"), [
		1000. - 16. - 56.,
		700. - SAFE_BOTTOM - 16. - 56.,
		56.,
		56.
	]);
}

#[test]
fn while_the_keyboard_is_up_the_bar_is_left_out_and_the_content_and_button_stay_above_it() {
	let keyboard = 300.;
	let shown = Shown::new(400., 800., keyboard, |snackbars| {
		scaffold(snackbars).navigation(navigation())
	});
	assert!(shown.items().is_empty(), "the bar is left out");
	assert_eq!(shown.tagged("content"), [
		0.,
		SAFE_TOP + TOP_BAR,
		400.,
		800. - keyboard - SAFE_TOP - TOP_BAR
	]);
	assert_eq!(shown.tagged("fab")[1], 800. - keyboard - 16. - 56.);
}

#[test]
fn a_bottom_bar_is_under_the_content_in_place_of_the_navigation() {
	let shown = Shown::new(400., 800., 0., |snackbars| {
		scaffold(snackbars)
			.navigation(navigation())
			.bottom_bar(div().test_tag("bottom bar").w_full().h(px(80.)))
	});
	assert!(
		shown.items().is_empty(),
		"the bottom bar replaces the navigation"
	);
	assert_eq!(shown.tagged("bottom bar"), [0., 720., 400., 80.]);
	assert_eq!(shown.tagged("content"), [
		0.,
		SAFE_TOP + TOP_BAR,
		400.,
		720. - SAFE_TOP - TOP_BAR
	]);
	assert_eq!(shown.tagged("fab")[1], 720. - 16. - 56.);
}

#[test]
fn without_a_button_a_snackbar_is_12_dp_above_the_bottom_bar() {
	let mut shown = Shown::new(400., 800., 0., |snackbars| {
		Scaffold::new()
			.bottom_bar(div().test_tag("bottom bar").w_full().h(px(80.)))
			.snackbar_host(
				SnackbarHost::new("snackbars", snackbars.clone())
					.dismiss_icon(svg().path("add.svg")),
			)
	});
	shown.show_snackbar();
	let snackbars = support::live_with(&shown.batches, &Prop::LiveRegion(LiveRegion::Polite));
	let [snackbar] = snackbars[..] else {
		panic!("one snackbar is shown: {snackbars:?}");
	};
	let bar = shown.tagged("bottom bar");
	assert_eq!(shown.frame(snackbar), [12., bar[1] - 12. - 48., 376., 48.]);
}

#[test]
fn the_button_is_at_the_start_in_the_middle_or_at_the_end_of_the_content() {
	let at = |position: FabPosition| {
		let shown = Shown::new(400., 800., 0., move |snackbars| {
			scaffold(snackbars).floating_action_button_position(position)
		});
		shown.tagged("fab")[0]
	};
	assert_eq!(at(FabPosition::Start), 16.);
	assert_eq!(at(FabPosition::Center), (400. - 56.) / 2.);
	assert_eq!(at(FabPosition::End), 400. - 16. - 56.);
}

#[test]
fn a_snackbar_is_12_dp_above_the_button_in_the_scaffold_and_not_in_an_overlay() {
	let mut shown = Shown::new(400., 800., 0., scaffold);
	shown.show_snackbar();
	let snackbars = support::live_with(&shown.batches, &Prop::LiveRegion(LiveRegion::Polite));
	let [snackbar] = snackbars[..] else {
		panic!("one snackbar is shown: {snackbars:?}");
	};
	let [x, y, width, height] = shown.frame(snackbar);
	let fab = shown.tagged("fab");
	assert_eq!(y + height, fab[1] - 12., "the snackbar's bottom");
	assert_eq!(
		[x, width],
		[12., 400. - 24.],
		"the snackbar is 12 dp inside the content"
	);
	let overlays = shown.batches.iter().any(|bytes| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		batch.ops().any(|op| {
			matches!(op, Op::Create {
				kind: NodeKind::Overlay,
				..
			})
		})
	});
	assert!(!overlays, "the scaffold places the host itself");
}

#[test]
fn a_custom_top_bar_lies_over_the_top_and_takes_its_touches_and_the_content_starts_its_height_down()
{
	let shown = Shown::new(400., 800., 0., |_| {
		Scaffold::new()
			.top_bar(TopBar::custom(
				div().test_tag("bar").h(px(SAFE_TOP + 40.)),
				px(40.),
			))
			.child(div().test_tag("content").size_full())
	});
	assert_eq!(shown.tagged("bar"), [0., 0., 400., SAFE_TOP + 40.]);
	let [occluding] = support::live_with(&shown.batches, &Prop::Occlude(true))[..] else {
		panic!("one node takes the touches on the bar");
	};
	assert_eq!(shown.frame(occluding), shown.tagged("bar"));
	assert_eq!(shown.tagged("content"), [
		0.,
		SAFE_TOP + 40.,
		400.,
		800. - SAFE_TOP - 40. - SAFE_BOTTOM
	]);
}

#[test]
fn content_behind_the_top_bar_starts_at_the_top_of_the_window() {
	let shown = Shown::new(400., 800., 0., |snackbars| {
		scaffold(snackbars).content_behind_top_bar(true)
	});
	assert_eq!(shown.tagged("content"), [0., 0., 400., 800. - SAFE_BOTTOM]);
}

#[test]
fn a_bottom_bar_kept_for_the_keyboard_stays_above_it_with_the_content() {
	let keyboard = 300.;
	let shown = Shown::new(400., 800., keyboard, |snackbars| {
		scaffold(snackbars)
			.navigation(navigation())
			.hide_bottom_bar_for_keyboard(false)
	});
	let items = shown.items();
	assert_eq!(items.len(), 2, "the bar is kept");
	let [_, bar_top, _, bar] = shown.frame(items[0]);
	assert_eq!(
		bar_top + bar,
		800. - keyboard,
		"the bar is right above the keyboard"
	);
	let [_, content_top, _, content] = shown.tagged("content");
	assert_eq!(
		content_top + content,
		bar_top,
		"the content is over the bar"
	);
}

#[test]
fn a_drawer_suite_is_a_sheet_beside_the_content_and_none_leaves_the_content_alone() {
	let shown = Shown::new(1000., 700., 0., |snackbars| {
		scaffold(snackbars)
			.navigation(navigation().suite_type(NavigationSuiteType::NavigationDrawer))
	});
	assert_eq!(shown.items().len(), 2, "the drawer has both items");
	assert_eq!(shown.tagged("content"), [
		360.,
		SAFE_TOP + TOP_BAR,
		1000. - 360.,
		700. - SAFE_TOP - TOP_BAR - SAFE_BOTTOM
	]);

	let shown = Shown::new(1000., 700., 0., |snackbars| {
		scaffold(snackbars).navigation(navigation().suite_type(NavigationSuiteType::None))
	});
	assert!(shown.items().is_empty(), "there is no navigation");
	assert_eq!(shown.tagged("content"), [
		0.,
		SAFE_TOP + TOP_BAR,
		1000.,
		700. - SAFE_TOP - TOP_BAR - SAFE_BOTTOM
	]);
}
