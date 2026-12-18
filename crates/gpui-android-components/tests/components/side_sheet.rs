//! A modal side sheet waits hidden at the right edge in a layer that takes no input until it
//! opens, and a standard one grows beside the content as it opens. A finger closes either by
//! dragging it right, and a back gesture from the right edge widens it and narrows it back as it
//! closes it.

use gpui::android::Settled;
use gpui::{Bounds, point, px, size};
use gpui_android_components::DrawerState;

use crate::navigation_drawer::{
	BACK_SETTLE, CLOSE, HEIGHT, Kind, Showing, drag, node, props_of, values_of,
};
use crate::support;

const PANE: &str = "PaneTitle(\"Side Sheet\")";

#[test]
fn a_closed_modal_side_sheet_waits_hidden_at_the_right_edge_in_a_layer_that_takes_no_input() {
	let shown = Showing::open(Kind::ModalSideSheet);
	let ops = &shown.opened;
	let overlay = node(ops, &["OverlayOrder("]);
	assert!(
		!props_of(ops, overlay).contains("OverlayModal(true)"),
		"{ops:#?}"
	);
	// Only the layer takes the drag, which closes the sheet toward the right: nothing opens it.
	let drag = drag(shown.value(), -256.);
	assert_eq!(
		ops.iter().filter(|op| op.contains(&drag)).count(),
		1,
		"{ops:#?}"
	);
	let slid = props_of(
		ops,
		node(ops, &[
			"Stops([(0.0, TranslateX(Fraction(1.0))), (1.0, TranslateX(Fraction(0.0)))])",
		]),
	);
	for prop in [
		"Set(InsetRight(Dp(0.0)))",
		"Set(Width(Dp(256.0)))",
		"Set(MaxWidth(Fraction(1.0)))",
		"HiddenAt(0.0)",
	] {
		assert!(slid.contains(prop), "{prop} is not in {slid}");
	}
	// `surfaceContainerLow`, `shapeAppearanceCornerLarge` at the left, raised `level1`.
	let container = props_of(ops, node(ops, &[PANE]));
	for prop in [
		"Set(Background(Rgba(0xf7f2faff)))",
		"Set(TopLeftRadius(16.0))",
		"Set(BottomLeftRadius(16.0))",
		"Set(Elevation(1.0))",
	] {
		assert!(container.contains(prop), "{prop} is not in {container}");
	}
	assert!(!container.contains("TopRightRadius"), "{container}");
	assert!(
		ops.iter()
			.any(|op| op.contains("Set(SafeAreaPadding({TOP, RIGHT, BOTTOM}))")),
		"{ops:#?}"
	);
}

#[test]
fn a_tap_on_the_scrim_and_back_close_an_open_modal_side_sheet() {
	let mut shown = Showing::open(Kind::ModalSideSheet);
	let ops = shown.command(DrawerState::open);
	let overlay = node(&shown.opened, &["OverlayOrder("]);
	assert!(
		props_of(&ops, overlay).contains("OverlayModal(true)"),
		"an opening sheet takes all input: {ops:#?}"
	);
	let opened = shown.settle(&ops, Settled::Completed);
	let scrim = node(&shown.opened, &["Set(Background(Rgba(0x00000052)))"]);
	assert!(
		props_of(&opened, scrim).contains("Clickable(true)"),
		"{opened:#?}"
	);
	shown.app.click(scrim);
	let ops = support::ops(&mut shown.app);
	assert!(shown.moves_to(&ops, "0.0", CLOSE), "{ops:#?}");
	shown.settle(&ops, Settled::Completed);

	let ops = shown.command(DrawerState::open);
	shown.settle(&ops, Settled::Completed);
	shown.app.back(node(&shown.opened, &[PANE]), false);
	let ops = support::ops(&mut shown.app);
	assert!(shown.moves_to(&ops, "0.0", CLOSE), "{ops:#?}");
}

#[test]
fn a_back_gesture_from_the_right_edge_widens_a_side_sheet_about_it_and_narrows_it_back_as_it_closes()
 {
	let mut shown = Showing::open(Kind::ModalSideSheet);
	let opening = shown.command(DrawerState::open);
	shown.settle(&opening, Settled::Completed);
	let container = node(&shown.opened, &[PANE]);
	shown.app.laid_out(container, Bounds {
		origin: point(px(144.), px(0.)),
		size: size(px(256.), px(HEIGHT)),
	});
	let ops = support::ops(&mut shown.app);
	let scaled = props_of(&ops, container);
	// A gesture from the right edge is below 0: 12 dp wider, of 256, drawn 6 dp left so that the
	// right edge stays, and one from the left 24 dp narrower, drawn 12 dp right.
	for prop in [
		"(-1.0, ScaleX(1.046875))",
		"(-1.0, TranslateX(Fraction(-0.0234375)))",
		"(1.0, ScaleX(0.90625))",
		"(1.0, TranslateX(Fraction(0.046875)))",
		"(1.0, ScaleY(0.94))",
	] {
		assert!(scaled.contains(prop), "{prop} is not in {scaled}");
	}

	let back = values_of(&opening, "Back")
		.next()
		.expect("an opening side sheet takes back");
	shown.app.value_changed(back, -1.);
	shown.app.settled_back(container);
	let ops = support::ops(&mut shown.app);
	assert!(shown.moves_to(&ops, "0.0", CLOSE), "{ops:#?}");
	assert!(
		Showing::motion(&ops, back)
			.is_some_and(|motion| motion.contains("target: 0.0, ") && motion.contains(BACK_SETTLE)),
		"{ops:#?}"
	);
}

#[test]
fn a_standard_side_sheet_grows_beside_the_content_as_it_opens() {
	let shown = Showing::open(Kind::StandardSideSheet);
	let ops = &shown.opened;
	let value = shown.value();
	let grown = props_of(
		ops,
		node(ops, &[
			"Stops([(0.0, Width(Dp(0.0))), (1.0, Width(Dp(256.0)))])",
		]),
	);
	for prop in [
		format!("{value:?}, mapping: HiddenAt(0.0)"),
		"Set(OverflowX(Hidden))".to_owned(),
		drag(value, -256.),
	] {
		assert!(grown.contains(&prop), "{prop} is not in {grown}");
	}
	assert!(
		!ops.iter().any(|op| op.contains("OverlayOrder(")),
		"a standard sheet is in the layout: {ops:#?}"
	);
	// `surface`, with square corners and no elevation.
	let container = props_of(ops, node(ops, &[PANE]));
	assert!(
		container.contains("Set(Background(Rgba(0xfef7ffff)))")
			&& !container.contains("Radius")
			&& !container.contains("Elevation"),
		"{container}"
	);
}
