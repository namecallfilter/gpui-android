use std::collections::HashMap;

use gpui::android::{NodeId, RangeAction, TestApp};
use gpui_android_wire::{Batch, Command, Op, Paint, Prop, PropChange, Rgba, Segment, Toggled};

const ON_SURFACE: Prop<'_> = Prop::TextColor(Rgba(0x1d1b_20ff));
const PRIMARY_10: Rgba = Rgba(0x2100_5dff);
const PRIMARY_30: Rgba = Rgba(0x4f37_8bff);
const PRIMARY_40: Rgba = Rgba(0x6750_a4ff);

fn batch(app: &mut TestApp) -> Vec<u8> {
	let mut batches = app.take_batches();
	assert_eq!(batches.len(), 1, "expected one batch");
	batches.remove(0)
}

fn props(bytes: &[u8]) -> HashMap<NodeId, Vec<Prop<'_>>> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let mut nodes = HashMap::new();
	for op in batch.ops() {
		if let Op::SetProps { node, props } = op {
			let set = props.filter_map(|change| match change {
				PropChange::Set(prop) => Some(prop),
				PropChange::Reset(_) | PropChange::Bind(_) => None,
			});
			nodes.insert(node, set.collect());
		}
	}
	nodes
}

fn button(bytes: &[u8], label: &str) -> NodeId {
	parent(bytes, text(&props(bytes), label).0)
}

fn labelled(bytes: &[u8], label: &str) -> NodeId {
	props(bytes)
		.into_iter()
		.find_map(|(node, props)| {
			props
				.contains(&Prop::AccessibilityLabel(label))
				.then_some(node)
		})
		.unwrap_or_else(|| panic!("nothing is labelled {label}"))
}

fn parent(bytes: &[u8], child: NodeId) -> NodeId {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	batch
		.ops()
		.find_map(|op| match op {
			Op::SetChildren { node, mut children } => {
				children.any(|of| of == child).then_some(node)
			}
			_ => None,
		})
		.unwrap_or_else(|| panic!("{child:?} is in nothing"))
}

fn find_text<'bytes>(
	nodes: &HashMap<NodeId, Vec<Prop<'bytes>>>, text: &str,
) -> Option<(NodeId, Vec<Prop<'bytes>>)> {
	nodes
		.iter()
		.filter_map(|(node, props)| match props.split_first() {
			Some((Prop::Text(shown), style)) if *shown == text => Some((*node, style.to_vec())),
			_ => None,
		})
		.min_by_key(|(node, _)| node.0)
}

fn text<'bytes>(
	nodes: &HashMap<NodeId, Vec<Prop<'bytes>>>, text: &str,
) -> (NodeId, Vec<Prop<'bytes>>) {
	find_text(nodes, text).unwrap_or_else(|| panic!("nothing shows {text}"))
}

fn shows(bytes: &[u8], text: &str) -> bool {
	find_text(&props(bytes), text).is_some()
}

#[test]
fn choosing_a_set_in_the_row_shows_it_in_place_of_the_one_before() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	assert!(shows(&opened, "on_primary") && !shows(&opened, "display_large"));

	app.click(button(&opened, "Type styles"));
	let bytes = batch(&mut app);
	assert!(shows(&bytes, "display_large"));
	let (swatch_name, _) = text(&props(&opened), "on_primary");
	let chosen = Batch::parse(&bytes).expect("the engine writes well-formed batches");
	assert!(
		chosen
			.ops()
			.any(|op| op == Op::Delete { node: swatch_name }),
		"the colors are gone once the type styles are chosen"
	);
	// The name is in its swatch's row, which is in the set's root, which is in the body.
	let body = parent(&opened, parent(&opened, parent(&opened, swatch_name)));
	assert!(
		chosen.ops().any(|op| op == Op::Delete { node: body }),
		"a set is shown in a body of its own, which scrolls from its top"
	);

	app.click(button(&opened, "Colors"));
	assert!(shows(&batch(&mut app), "on_primary"));
}

#[test]
fn each_style_of_the_type_scale_reaches_its_text() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Type styles"));
	let bytes = batch(&mut app);
	let nodes = props(&bytes);

	// Defaults omitted on the wire: 16 sp text size, 400 font weight, and 0 letter spacing.
	// Line height and letter spacing are sent as multiples of the text size.
	assert_eq!(text(&nodes, "display_large").1, [
		ON_SURFACE,
		Prop::TextSize(57.),
		Prop::LineHeight(64. / 57.),
		Prop::LetterSpacing(-0.2 / 57.),
	]);
	assert_eq!(text(&nodes, "display_medium").1, [
		ON_SURFACE,
		Prop::TextSize(45.),
		Prop::LineHeight(52. / 45.),
	]);
	assert_eq!(text(&nodes, "body_large").1, [
		ON_SURFACE,
		Prop::LineHeight(24. / 16.),
		Prop::LetterSpacing(0.5 / 16.),
	]);
	assert_eq!(text(&nodes, "label_small").1, [
		ON_SURFACE,
		Prop::TextSize(11.),
		Prop::FontWeight(500.),
		Prop::LineHeight(16. / 11.),
		Prop::LetterSpacing(0.5 / 11.),
	]);
	assert_eq!(text(&nodes, "title_medium_emphasized").1, [
		ON_SURFACE,
		Prop::FontWeight(700.),
		Prop::LineHeight(24. / 16.),
		Prop::LetterSpacing(0.15 / 16.),
	]);
}

#[test]
fn the_buttons_give_the_app_material_s_baseline_colors_or_the_system_s() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	// A swatch is the node before its name's.
	let (name, _) = text(&props(&opened), "on_primary_container");
	let swatch = NodeId(name.0 - 1);
	// With no system palette, the system's colors are Material's expressive baseline, whose
	// `on_primary_container` is primary's tone 30 where the baseline's is its tone 10.
	assert!(props(&opened)[&swatch].contains(&Prop::Background(PRIMARY_30)));

	app.click(button(&opened, "Baseline colors"));
	let bytes = batch(&mut app);
	assert_eq!(props(&bytes)[&swatch], [Prop::Background(PRIMARY_10)]);

	app.click(button(&opened, "System colors"));
	let bytes = batch(&mut app);
	assert_eq!(props(&bytes)[&swatch], [Prop::Background(PRIMARY_30)]);
}

#[test]
fn a_click_on_a_button_of_the_buttons_set_says_which_it_was() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Buttons"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Clicks: 0"));

	app.click(parent(&chosen, button(&chosen, "Tonal with icon")));
	assert!(shows(
		&batch(&mut app),
		"Clicks: 1, the last on Tonal with icon"
	));
}

#[test]
fn a_click_on_a_button_of_the_button_groups_set_says_which_it_was() {
	let mut app = TestApp::with_assets(fixture_gallery::Icons);
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Button groups"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Clicks: 0"));

	// A group's button holds its label in its content, which is in the element that its next
	// neighbor narrows.
	let content = parent(&chosen, button(&chosen, "Share"));
	app.click(parent(&chosen, parent(&chosen, content)));
	assert!(shows(&batch(&mut app), "Clicks: 1, the last on Share"));
}

#[test]
fn a_click_on_a_split_button_of_the_split_buttons_set_says_which_it_was_or_opens_it() {
	let mut app = TestApp::with_assets(fixture_gallery::Icons);
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Split buttons"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Clicks: 0") && shows(&chosen, "Open: none"));

	// A leading button holds its label in an element of its own.
	app.click(parent(&chosen, button(&chosen, "Share")));
	assert!(shows(&batch(&mut app), "Clicks: 1, the last on Share"));
	app.click(labelled(&chosen, "Edit options"));
	assert!(shows(&batch(&mut app), "Open: Edit"));
	app.click(labelled(&chosen, "Save options"));
	assert!(shows(&batch(&mut app), "Open: Save, Edit"));
	app.click(labelled(&chosen, "Edit options"));
	assert!(shows(&batch(&mut app), "Open: Save"));
}

#[test]
fn a_click_on_a_toggle_button_of_the_toggle_buttons_set_checks_it_or_chooses_it() {
	let mut app = TestApp::with_assets(fixture_gallery::Icons);
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Toggle buttons"));
	let chosen = batch(&mut app);
	assert!(
		shows(&chosen, "Checked: none")
			&& shows(&chosen, "View: Day")
			&& shows(&chosen, "Filters: none")
	);

	// A toggle button holds its label in an element of its own.
	let toggle = |label| parent(&chosen, button(&chosen, label));
	app.click(toggle("Italic"));
	assert!(shows(&batch(&mut app), "Checked: Italic"));
	app.click(toggle("Month"));
	assert!(shows(&batch(&mut app), "View: Month"));
	app.click(toggle("Gym"));
	assert!(shows(&batch(&mut app), "Filters: Gym"));
	app.click(toggle("Work"));
	assert!(shows(&batch(&mut app), "Filters: Work, Gym"));
	app.click(toggle("Gym"));
	assert!(shows(&batch(&mut app), "Filters: Work"));
}

#[test]
fn a_click_on_the_toggle_button_of_the_button_sizes_set_unchecks_it() {
	let mut app = TestApp::with_assets(fixture_gallery::Icons);
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Button sizes"));
	let chosen = batch(&mut app);
	let toggle = parent(&chosen, button(&chosen, "Checked"));
	assert!(props(&chosen)[&toggle].contains(&Prop::Checked(Some(Toggled::True))));

	app.click(toggle);
	assert!(props(&batch(&mut app))[&toggle].contains(&Prop::Checked(Some(Toggled::False))));
}

#[test]
fn a_click_on_an_icon_button_of_the_icon_buttons_set_says_which_it_was() {
	let mut app = TestApp::with_assets(fixture_gallery::Icons);
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Icon buttons"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Clicks: 0"));

	app.click(labelled(&chosen, "Tonal"));
	assert!(shows(&batch(&mut app), "Clicks: 1, the last on Tonal"));
}

#[test]
fn a_click_on_a_fab_or_an_extended_fab_of_the_fabs_set_says_which_it_was() {
	let mut app = TestApp::with_assets(fixture_gallery::Icons);
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "FABs"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Clicks: 0"));

	app.click(labelled(&chosen, "Medium FAB"));
	assert!(shows(&batch(&mut app), "Clicks: 1, the last on Medium FAB"));
	app.click(labelled(&chosen, "Small extended"));
	assert!(shows(
		&batch(&mut app),
		"Clicks: 2, the last on Small extended"
	));
}

#[test]
fn a_click_on_a_checkbox_or_the_list_item_of_the_checkboxes_set_says_what_it_changed() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Checkboxes"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Changes: 0"));

	app.click(labelled(&chosen, "Checked checkbox"));
	assert!(shows(
		&batch(&mut app),
		"Changes: 1, the last to unchecked on Checked checkbox"
	));
	app.click(parent(&chosen, button(&chosen, "Item with a checkbox")));
	assert!(shows(
		&batch(&mut app),
		"Changes: 2, the last to checked on Item with a checkbox"
	));
}

#[test]
fn a_click_on_a_radio_button_or_a_list_item_of_the_radio_buttons_set_says_which_it_was() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Radio buttons"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Clicks: 0"));

	app.click(labelled(&chosen, "Green"));
	assert!(shows(&batch(&mut app), "Clicks: 1, the last on Green"));
	app.click(parent(&chosen, button(&chosen, "Second item")));
	assert!(shows(
		&batch(&mut app),
		"Clicks: 2, the last on Second item"
	));
}

#[test]
fn a_click_on_a_switch_or_the_list_item_of_the_switches_set_says_what_it_changed() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Switches"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Changes: 0"));

	app.click(labelled(&chosen, "Switch"));
	assert!(shows(
		&batch(&mut app),
		"Changes: 1, the last to checked on Switch"
	));
	app.click(parent(&chosen, button(&chosen, "Item with a switch")));
	assert!(shows(
		&batch(&mut app),
		"Changes: 2, the last to checked on Item with a switch"
	));
}

#[test]
fn an_accessibility_service_moving_a_slider_of_the_sliders_set_says_what_it_changed() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Sliders"));
	let chosen = app.take_batches().remove(0);
	assert!(shows(&chosen, "Changes: 0"));

	app.range_action(labelled(&chosen, "Slider"), RangeAction::Set(0.25));
	assert!(shows(
		&app.take_batches().remove(0),
		"Changes: 1, the last to 0.25 on Slider"
	));
	app.range_action(
		labelled(&chosen, "Slider with stops"),
		RangeAction::Increment,
	);
	assert!(shows(
		&batch(&mut app),
		"Changes: 2, the last to 60.00 on Slider with stops"
	));
	app.range_action(labelled(&chosen, "Unmoved slider"), RangeAction::Increment);
	assert!(shows(
		&batch(&mut app),
		"Changes: 3, the last to 0.35 on Unmoved slider"
	));
}

#[test]
fn a_click_on_a_tab_of_the_tabs_set_selects_it_and_says_which_it_was() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Tabs"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Clicks: 0"));

	// The text is in the tab's content, which is in the tab.
	let trips = parent(&chosen, button(&chosen, "Trips"));
	app.click(trips);
	let bytes = batch(&mut app);
	assert!(shows(&bytes, "Clicks: 1, the last on Trips"));
	assert!(props(&bytes)[&trips].contains(&Prop::Selected(Some(true))));
}

#[test]
fn a_button_of_a_dialog_of_the_dialogs_set_a_tap_outside_it_or_back_says_it_closed_it() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Dialogs"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Closed by: nothing yet"));
	let show = parent(&chosen, button(&chosen, "Show alert dialog"));

	app.click(show);
	let shown = batch(&mut app);
	app.click(parent(&shown, button(&shown, "Cancel")));
	assert!(shows(&batch(&mut app), "Closed by: Cancel"));
	app.click(show);
	let dialog = overlay(&batch(&mut app));
	app.click_outside(dialog);
	assert!(shows(&batch(&mut app), "Closed by: a tap outside"));
	app.click(show);
	let dialog = overlay(&batch(&mut app));
	app.back(dialog, false);
	assert!(shows(&batch(&mut app), "Closed by: back"));
}

#[test]
fn the_toggle_fab_of_the_fab_menus_set_expands_its_menu_and_an_item_or_back_collapses_it() {
	let mut app = TestApp::with_assets(fixture_gallery::Icons);
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "FAB menus"));
	let chosen = batch(&mut app);
	assert!(
		props(&chosen)
			.values()
			.any(|props| props.contains(&Prop::Hidden(true))),
		"the items are hidden"
	);
	let set = button(&chosen, "Clicked: nothing yet");
	let toggle = labelled(&chosen, "Menu");
	let checked = |bytes: &[u8]| {
		props(bytes)[&toggle].iter().find_map(|prop| match prop {
			Prop::Checked(Some(checked)) => Some(*checked),
			_ => None,
		})
	};
	assert_eq!(checked(&chosen), Some(Toggled::False));

	app.click(toggle);
	let expanded = batch(&mut app);
	assert_eq!(checked(&expanded), Some(Toggled::True));
	app.click(parent(&chosen, button(&chosen, "Download")));
	let clicked = batch(&mut app);
	assert!(shows(&clicked, "Clicked: Download"));
	assert_eq!(checked(&clicked), Some(Toggled::False));
	app.click(toggle);
	assert_eq!(checked(&batch(&mut app)), Some(Toggled::True));
	app.back(set, false);
	assert_eq!(checked(&batch(&mut app)), Some(Toggled::False));
}

#[test]
fn a_screen_of_the_navigator_set_pushes_and_replaces_through_the_navigator_that_it_holds() {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Navigator"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Screen 1"));

	app.click(parent(&chosen, button(&chosen, "Push screen 2")));
	let pushed = batch(&mut app);
	assert!(shows(&pushed, "Screen 2"));
	app.click(parent(&pushed, button(&pushed, "Replace with screen 3")));
	assert!(shows(&batch(&mut app), "Screen 3"));
}

#[test]
fn the_action_or_the_dismiss_button_of_a_snackbar_of_the_snackbars_set_says_it_ended_it() {
	let mut app = TestApp::with_assets(fixture_gallery::Icons);
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, "Snackbars"));
	let chosen = batch(&mut app);
	assert!(shows(&chosen, "Result: nothing yet"));
	let show = parent(&chosen, button(&chosen, "Show snackbar with action"));

	app.click(show);
	let shown = batch(&mut app);
	assert!(shows(&shown, "Draft deleted"));
	app.click(parent(&shown, button(&shown, "Undo")));
	assert!(shown_since(&mut app, "Result: Action performed"));
	app.click(show);
	let shown = batch(&mut app);
	app.click(labelled(&shown, "Dismiss"));
	assert!(shown_since(&mut app, "Result: Dismissed"));
}

fn shown_since(app: &mut TestApp, text: &str) -> bool {
	app.take_batches().iter().any(|bytes| shows(bytes, text))
}

fn overlay(bytes: &[u8]) -> NodeId {
	props(bytes)
		.into_iter()
		.find_map(|(node, props)| props.contains(&Prop::OverlayModal(true)).then_some(node))
		.expect("a dialog is shown")
}

fn chosen(set: &str) -> Vec<u8> {
	let mut app = TestApp::new();
	app.update(fixture_gallery::open)
		.expect("the app has no window yet");
	let opened = batch(&mut app);
	app.click(button(&opened, set));
	batch(&mut app)
}

fn fills(bytes: &[u8], side: f32) -> Vec<(Paint<'_>, Vec<Segment>)> {
	let mut nodes: Vec<(NodeId, Vec<Prop<'_>>)> = props(bytes).into_iter().collect();
	nodes.sort_by_key(|(node, _)| *node);
	nodes
		.iter()
		.flat_map(|(_, props)| props)
		.filter_map(|prop| match prop {
			Prop::DisplayList(list) => Some(list),
			_ => None,
		})
		.map(|list| {
			assert_eq!((list.width(), list.height()), (side, side));
			let commands: Vec<Command<'_>> = list.commands().collect();
			let [
				Command::Fill {
					paint, segments, ..
				},
			] = commands[..]
			else {
				panic!("a shape is one fill: {commands:?}");
			};
			(paint, segments.iter().collect())
		})
		.collect()
}

#[test]
fn each_material_shape_fills_its_canvas_along_its_longer_side_and_is_centered_along_the_other() {
	let shapes = chosen("Shapes");
	let fills = fills(&shapes, 56.);
	assert_eq!(fills.len(), 35, "a canvas for each shape");
	for (paint, segments) in &fills {
		assert_eq!(
			*paint,
			Paint::Solid(PRIMARY_40),
			"a shape is filled in the primary color"
		);
		assert!(
			matches!(segments[..], [Segment::MoveTo { .. }, .., Segment::Close]),
			"an outline is one closed path: {segments:?}"
		);
		let points = segments.iter().flat_map(|segment| match *segment {
			Segment::MoveTo { x, y } => vec![(x, y)],
			Segment::CubicTo {
				control_a_x,
				control_a_y,
				control_b_x,
				control_b_y,
				x,
				y,
			} => vec![
				(control_a_x, control_a_y),
				(control_b_x, control_b_y),
				(x, y),
			],
			Segment::Close => vec![],
			other => panic!("an outline is cubics, not {other:?}"),
		});
		let (mut min, mut max) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
		for (x, y) in points {
			min = (min.0.min(x), min.1.min(y));
			max = (max.0.max(x), max.1.max(y));
		}
		let (width, height) = (max.0 - min.0, max.1 - min.1);
		let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
		assert!(
			near(width.max(height), 56.) && near(min.0, 56. - max.0) && near(min.1, 56. - max.1),
			"a shape spans {min:?} to {max:?}"
		);
	}
}

#[test]
fn the_circle_s_curves_bend_along_its_circle() {
	let shapes = chosen("Shapes");
	let fills = fills(&shapes, 56.);
	let (_, segments) = &fills[0];
	let [Segment::MoveTo { x, y }, curves @ .., Segment::Close] = segments.as_slice() else {
		panic!("the circle is one closed path: {segments:?}");
	};
	let curves: Vec<[(f32, f32); 3]> = curves
		.iter()
		.map(|curve| match *curve {
			Segment::CubicTo {
				control_a_x,
				control_a_y,
				control_b_x,
				control_b_y,
				x,
				y,
			} => [
				(control_a_x, control_a_y),
				(control_b_x, control_b_y),
				(x, y),
			],
			other => panic!("the circle is cubics, not {other:?}"),
		})
		.collect();
	let [[_, _, (bx, by)], [_, _, (cx, cy)], ..] = curves[..] else {
		panic!("the circle has fewer than two curves: {curves:?}");
	};
	// Not the canvas's middle: upstream centers a shape by its curves' control points, which stand
	// out from the circle on one side, and not on the other where a curve ends.
	let center = {
		let (ax, ay) = (*x, *y);
		let d = 2. * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
		let (a, b, c) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
		(
			(a * (by - cy) + b * (cy - ay) + c * (ay - by)) / d,
			(a * (cx - bx) + b * (ax - cx) + c * (bx - ax)) / d,
		)
	};
	let distance = |(x, y): (f32, f32)| (x - center.0).hypot(y - center.1);
	let radius = distance((*x, *y));
	let mut from = (*x, *y);
	for curve in curves {
		let to = curve[2];
		for t in [0.25, 0.5, 0.75, 1.] {
			let point = on_curve(from, curve, t);
			assert!(
				(distance(point) - radius).abs() < 1e-2,
				"the curve from {from:?} to {to:?} is at {point:?} at {t}, off the circle of radius \
				 {radius} around {center:?}"
			);
		}
		from = to;
	}
}

#[test]
fn each_morph_starts_as_its_first_shape_and_ends_as_its_second() {
	let morphs = chosen("Morphs");
	let fills = fills(&morphs, 40.);
	assert_eq!(fills.len(), 21, "seven canvases for each of three morphs");
	for row in fills.chunks(7) {
		let areas: Vec<f32> = row.iter().map(|(_, segments)| area(segments)).collect();
		let near = |a: f32, b: f32| (a - b).abs() <= 1e-3 * b;
		assert!(
			near(areas[1], areas[0]) && near(areas[5], areas[6]),
			"the morph's shapes, from none to all of the way between its first and second \
			 shapes, which are first and last, cover {areas:?} dp²"
		);
	}
}

fn on_curve(from: (f32, f32), curve: [(f32, f32); 3], t: f32) -> (f32, f32) {
	let [control_a, control_b, to] = curve;
	let s = 1. - t;
	let on = |from: f32, a: f32, b: f32, to: f32| {
		s * s * s * from + 3. * s * s * t * a + 3. * s * t * t * b + t * t * t * to
	};
	(
		on(from.0, control_a.0, control_b.0, to.0),
		on(from.1, control_a.1, control_b.1, to.1),
	)
}

fn area(segments: &[Segment]) -> f32 {
	let mut points = Vec::new();
	for segment in segments {
		match *segment {
			Segment::MoveTo { x, y } => points.push((x, y)),
			Segment::CubicTo {
				control_a_x,
				control_a_y,
				control_b_x,
				control_b_y,
				x,
				y,
			} => {
				let from = *points.last().expect("an outline moves to its start first");
				let curve = [
					(control_a_x, control_a_y),
					(control_b_x, control_b_y),
					(x, y),
				];
				points.extend((1..=16_u8).map(|step| on_curve(from, curve, f32::from(step) / 16.)));
			}
			Segment::Close => {}
			other => panic!("an outline is cubics, not {other:?}"),
		}
	}
	let next = points.iter().cycle().skip(1);
	let twice: f32 = points
		.iter()
		.zip(next)
		.map(|(a, b)| a.0 * b.1 - b.0 * a.1)
		.sum();
	twice.abs() / 2.
}
