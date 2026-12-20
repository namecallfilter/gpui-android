//! A dialog is shown in a modal overlay, over a scrim, in the middle of the window, drawn with
//! Compose's tokens and the theme's colors. Accessibility services are told it is a pane, and a
//! touch outside it or back asks the app to dismiss it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::android::{Environment, NodeId, TestApp, TextInputState};
use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Edges, Entity, div, px, size, svg};
use gpui_android_components::{AlertDialog, BasicAlertDialog, DismissRequest, TextField};
use gpui_android_wire::{DefiniteLength, Length, Overflow, Prop, Rgba, Sides};

use crate::support::{self, Icons, frames_in};

fn window(width: f32) -> Environment {
	let mut environment = Environment::default();
	environment.viewport_size = size(px(width), px(800.));
	environment
}

fn shown_in(environment: &Environment, build: impl Fn() -> AnyElement + 'static) -> Vec<u8> {
	let mut app = TestApp::with_assets(Icons);
	app.environment_changed(environment.clone());
	support::open(&mut app, build);
	support::batch(&mut app)
}

fn frames(environment: &Environment, build: impl Fn() -> AnyElement + 'static) -> Vec<[f32; 4]> {
	frames_in(&shown_in(environment, build), 50., environment)
}

fn node_with<'bytes>(bytes: &'bytes [u8], prop: &Prop<'_>) -> (NodeId, Vec<Prop<'bytes>>) {
	let mut nodes = support::props(bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(prop));
	let node = nodes
		.next()
		.unwrap_or_else(|| panic!("no node has {prop:?}"));
	assert!(nodes.next().is_none(), "one node has {prop:?}");
	node
}

fn assert_has(props: &[Prop<'_>], wanted: &[Prop<'_>]) {
	for prop in wanted {
		assert!(props.contains(prop), "{prop:?} is not in {props:#?}");
	}
}

fn alert_dialog() -> AlertDialog {
	AlertDialog::new(|_, _, _| {}, "Confirm")
		.icon(svg().path("add.svg"))
		.title("Title")
		.text("Text")
		.dismiss_button("Dismiss")
}

#[test]
fn an_alert_dialog_is_drawn_with_compose_s_tokens_over_a_scrim() {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, || alert_dialog().into_any_element());
	let bytes = support::batch(&mut app);

	let (_, overlay) = node_with(&bytes, &Prop::OverlayModal(true));
	// `scrim` at 0.32.
	assert_has(&overlay, &[
		Prop::Background(Rgba(0x0000_0052)),
		Prop::SafeAreaPadding(Sides::ALL),
		Prop::AvoidKeyboard(true),
	]);
	// `surfaceContainerHigh`, `CornerExtraLarge` and 24 dp of padding.
	let (_, content) = node_with(&bytes, &Prop::Background(Rgba(0xece6_f0ff)));
	assert_has(&content, &[
		Prop::TopLeftRadius(28.),
		Prop::TopRightRadius(28.),
		Prop::BottomRightRadius(28.),
		Prop::BottomLeftRadius(28.),
		Prop::PaddingTop(DefiniteLength::Dp(24.)),
		Prop::PaddingLeft(DefiniteLength::Dp(24.)),
	]);
	assert!(
		!content
			.iter()
			.any(|prop| matches!(prop, Prop::Elevation(_))),
		"a dialog casts no shadow: {content:#?}"
	);
	// `secondary`, 24 dp square.
	let (_, icon) = node_with(&bytes, &Prop::TextColor(Rgba(0x625b_71ff)));
	assert_has(&icon, &[
		Prop::Width(Length::Dp(24.)),
		Prop::Height(Length::Dp(24.)),
	]);
	// `onSurface` in `HeadlineSmall`, `onSurfaceVariant` in `BodyMedium`, and `primary` in
	// `LabelLarge`.
	let (_, title) = node_with(&bytes, &Prop::Text("Title"));
	assert_has(&title, &[
		Prop::TextColor(Rgba(0x1d1b_20ff)),
		Prop::TextSize(24.),
	]);
	let (_, text) = node_with(&bytes, &Prop::Text("Text"));
	assert_has(&text, &[
		Prop::TextColor(Rgba(0x4945_4fff)),
		Prop::TextSize(14.),
	]);
	for button in ["Confirm", "Dismiss"] {
		let (_, label) = node_with(&bytes, &Prop::Text(button));
		assert_has(&label, &[
			Prop::TextColor(Rgba(0x6750_a4ff)),
			Prop::TextSize(14.),
			Prop::FontWeight(500.),
		]);
	}
}

#[test]
fn a_dialog_is_a_pane_titled_with_its_title_or_the_pane_title_the_app_gives_it() {
	let titles = |build: fn() -> AnyElement| {
		let bytes = support::shown(build);
		support::props(&bytes)
			.into_values()
			.flatten()
			.filter_map(|prop| match prop {
				Prop::PaneTitle(title) => Some(title.to_owned()),
				_ => None,
			})
			.collect::<Vec<_>>()
	};
	assert_eq!(titles(|| alert_dialog().into_any_element()), ["Title"]);
	assert_eq!(
		titles(|| alert_dialog().pane_title("Delete").into_any_element()),
		["Delete"]
	);
	assert_eq!(
		titles(|| {
			AlertDialog::new(|_, _, _| {}, "Confirm")
				.text("Text")
				.pane_title("Delete")
				.into_any_element()
		}),
		["Delete"]
	);
	assert_eq!(
		titles(|| {
			BasicAlertDialog::new("Pick a color", |_, _, _| {})
				.child("Red")
				.into_any_element()
		}),
		["Pick a color"]
	);
}

fn button(width: f32) -> Div {
	div().w(px(width)).h(px(40.))
}

#[test]
fn a_dialog_is_in_the_middle_of_the_window_at_least_280_dp_wide() {
	let frames = frames(&window(400.), || {
		AlertDialog::new(|_, _, _| {}, button(60.))
			.title("Title")
			.text("Text")
			.dismiss_button(button(50.))
			.into_any_element()
	});
	// The overlay, the dialog, its container, the title and its text, the text and its text, the
	// buttons' box and row, and the confirm and dismiss buttons.
	assert_eq!(frames, [
		[0., 0., 400., 800.],
		[60., 316., 280., 168.],
		[0., 0., 280., 168.],
		[24., 24., 50., 36.],
		[0., 0., 50., 20.],
		[24., 60., 50., 20.],
		[0., 0., 50., 20.],
		[138., 104., 118., 40.],
		[0., 0., 118., 40.],
		[58., 0., 60., 40.],
		[0., 0., 50., 40.],
	]);
}

#[test]
fn a_dialog_is_at_most_560_dp_wide_and_no_wider_than_the_preferred_dialog_width_or_the_safe_area() {
	let wide = || {
		AlertDialog::new(|_, _, _| {}, button(60.))
			.text(div().w(px(700.)).h(px(20.)))
			.into_any_element()
	};
	let narrow = || AlertDialog::new(|_, _, _| {}, button(60.)).into_any_element();
	let preferring = |width: f32| {
		let mut environment = window(800.);
		environment.preferred_dialog_width = px(width);
		environment
	};
	assert_eq!(frames(&preferring(600.), wide)[1], [120., 334., 560., 132.]);
	assert_eq!(frames(&preferring(320.), wide)[1], [240., 334., 320., 132.]);
	assert_eq!(
		frames(&preferring(240.), narrow)[1][2],
		240.,
		"a preferred width under 280 dp is the dialog's width"
	);
	// The bars cover 180 dp of the window's 400, which leaves the dialog 220.
	let barred = {
		let mut environment = window(400.);
		environment.safe_area = Edges {
			left: px(80.),
			right: px(100.),
			..Edges::default()
		};
		environment
	};
	assert_eq!(frames(&barred, narrow)[1], [80., 356., 220., 88.]);
}

#[test]
fn text_that_does_not_fit_is_cut_off_24_dp_over_the_buttons() {
	let tall = || {
		AlertDialog::new(|_, _, _| {}, button(60.))
			.text(div().w(px(50.)).h(px(1000.)))
			.into_any_element()
	};
	let bytes = shown_in(&window(400.), tall);
	// The dialog, its container, the text's box and the text, and the buttons' box, which the
	// text's box ends 24 dp over.
	assert_eq!(frames_in(&bytes, 50., &window(400.))[1..6], [
		[60., 0., 280., 800.],
		[0., 0., 280., 800.],
		[24., 24., 50., 688.],
		[0., 0., 50., 1000.],
		[196., 736., 60., 40.],
	]);
	let (_, text) = node_with(&bytes, &Prop::OverflowY(Overflow::Hidden));
	assert!(
		text.contains(&Prop::MarginBottom(Length::Dp(24.))),
		"the text's box cuts it off: {text:#?}"
	);
}

#[test]
fn an_icon_centers_itself_and_the_title_over_the_text() {
	let frames = frames(&window(400.), || {
		AlertDialog::new(|_, _, _| {}, button(60.))
			.icon(svg().path("add.svg"))
			.title("Title")
			.text("Text")
			.into_any_element()
	});
	// The icon's box and the icon, 16 dp over the title, and the title's box, 16 dp over the
	// text, which stays at the start.
	assert_eq!(frames[3..9], [
		[128., 24., 24., 40.],
		[0., 0., 24., 24.],
		[115., 64., 50., 36.],
		[0., 0., 50., 20.],
		[24., 100., 50., 20.],
		[0., 0., 50., 20.],
	]);
}

#[test]
fn buttons_that_do_not_fit_side_by_side_wrap_with_the_confirm_button_on_top() {
	let frames = frames(&window(400.), || {
		AlertDialog::new(|_, _, _| {}, button(200.))
			.dismiss_button(button(180.))
			.into_any_element()
	});
	// The dialog is as wide as the preferred dialog width, 320 dp. The buttons' row is as wide as
	// its 272 dp container, and each line is at its end.
	assert_eq!(frames[1..], [
		[40., 336., 320., 128.],
		[0., 0., 320., 128.],
		[24., 24., 272., 80.],
		[0., 0., 272., 80.],
		[72., 0., 200., 40.],
		[92., 40., 180., 40.],
	]);
}

#[test]
fn a_text_field_in_the_text_fits_across_a_phone_s_dialog() {
	let phone = window(360.);
	let mut app = TestApp::new();
	app.environment_changed(phone.clone());
	let state: Entity<TextInputState> = app.update(|cx| cx.new(TextInputState::new));
	support::open(&mut app, move || {
		AlertDialog::new(|_, _, _| {}, button(60.))
			.text(TextField::outlined("name", &state).label("Name"))
			.into_any_element()
	});
	let frames = frames_in(&support::batch(&mut app), 50., &phone);
	// The dialog is the preferred dialog width, 320 dp, which leaves 272 dp between its 24 dp
	// paddings. The dialog, its container, the text's box and the field.
	assert_eq!(frames[1..5], [
		[20., 312., 320., 176.],
		[0., 0., 320., 176.],
		[24., 24., 272., 64.],
		[0., 0., 272., 64.],
	]);
}

#[test]
fn a_basic_dialog_stretches_its_children_across_a_column_at_least_280_dp_wide() {
	let frames = frames(&window(400.), || {
		BasicAlertDialog::new("Pick", |_, _, _| {})
			.child(div().h(px(30.)))
			.child(div().w(px(100.)).h(px(20.)))
			.into_any_element()
	});
	assert_eq!(frames[1..], [
		[60., 375., 280., 50.],
		[0., 0., 280., 30.],
		[0., 30., 100., 20.],
	]);
}

#[test]
fn a_touch_outside_the_dialog_or_back_asks_the_app_to_dismiss_it_and_its_buttons_do_not() {
	let requests: Rc<RefCell<Vec<DismissRequest>>> = Rc::default();
	let confirmed = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	let (asked, clicked) = (Rc::clone(&requests), Rc::clone(&confirmed));
	support::open(&mut app, move || {
		let asked = Rc::clone(&asked);
		let clicked = Rc::clone(&clicked);
		AlertDialog::new(
			move |request, _, _| asked.borrow_mut().push(*request),
			div()
				.id("confirm")
				.on_click(move |_, _, _| clicked.set(clicked.get() + 1))
				.child("Confirm"),
		)
		.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let (overlay, _) = node_with(&bytes, &Prop::OverlayModal(true));
	let (confirm, _) = node_with(&bytes, &Prop::Clickable(true));

	app.click(confirm);
	assert_eq!(confirmed.get(), 1);
	assert_eq!(*requests.borrow(), []);
	app.click_outside(overlay);
	app.back(overlay, false);
	assert_eq!(*requests.borrow(), [
		DismissRequest::ClickOutside,
		DismissRequest::Back
	]);
}

#[test]
fn a_dialog_fades_in_as_it_rises_20_dp_and_fades_out() {
	let shown = Rc::new(Cell::new(false));
	let mut app = TestApp::new();
	let showing = Rc::clone(&shown);
	support::open(&mut app, move || {
		div()
			.when(showing.get(), |page| page.child(alert_dialog()))
			.into_any_element()
	});
	app.take_batches();
	shown.set(true);
	app.update(App::refresh_windows);
	let ops = support::ops(&mut app);
	let enters: Vec<&String> = ops.iter().filter(|op| op.starts_with("Enter")).collect();
	assert_eq!(enters.len(), 2, "{ops:#?}");
	assert!(enters[0].contains("Opacity(0.0)"), "{enters:#?}");
	assert!(enters[1].contains("TranslateY(Dp(20.0))"), "{enters:#?}");
	// Android's `standard` easing, over 220 ms.
	let timing =
		"timing: Timing { kind: Tween, duration: 220.0, x1: 0.2, y1: 0.0, x2: 0.0, y2: 1.0,";
	let overlay = ops
		.iter()
		.find(|op| op.contains("OverlayModal(true)"))
		.expect("the dialog is shown");
	assert!(
		overlay.contains("Exit([Opacity(0.0)])")
			&& overlay.contains(&format!("prop: Opacity, {timing}")),
		"{overlay}"
	);
	let dialog = ops
		.iter()
		.find(|op| op.contains("PaneTitle"))
		.expect("the dialog is a pane");
	assert!(
		dialog.contains(&format!("prop: TranslateY, {timing}")),
		"{dialog}"
	);
}

#[test]
fn title_content_takes_the_title_s_place_and_style_and_the_dialog_keeps_its_title_as_its_pane_title()
 {
	let bytes = support::shown(|| alert_dialog().title_content("Custom"));
	let (_, title) = node_with(&bytes, &Prop::Text("Custom"));
	assert_has(&title, &[
		Prop::TextColor(Rgba(0x1d1b_20ff)),
		Prop::TextSize(24.),
	]);
	let props = support::props(&bytes);
	assert!(
		!props
			.values()
			.any(|props| props.contains(&Prop::Text("Title"))),
		"the title's text is not drawn"
	);
	assert!(
		props
			.values()
			.flatten()
			.any(|prop| *prop == Prop::PaneTitle("Title"))
	);
}
