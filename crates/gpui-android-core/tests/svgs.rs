//! An SVG reaches the host as an SVG node with the text of its asset and the color it is shown in,
//! its own or the one that an element around it gives.

mod batches;
mod support;

use std::borrow::Cow;

use gpui::android::{StyledExt, TestApp};
use gpui::prelude::*;
use gpui::{AnyElement, AssetSource, Result, SharedString, div, px, rgb, svg};

const STAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"/>"#;

struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok((path == "icons/star.svg").then_some(Cow::Borrowed(STAR.as_bytes())))
	}

	fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
		Ok(vec![])
	}
}

/// The ops of each batch that shows `build`'s tree and then each of `then`'s.
fn shown(build: fn() -> AnyElement, then: &[fn() -> AnyElement]) -> Vec<Vec<String>> {
	let mut app = TestApp::with_assets(Icons);
	let screen = support::open(&mut app, build);
	let mut shown = vec![batches::batches(&mut app).concat()];
	for build in then {
		support::show(&mut app, &screen, *build);
		shown.push(batches::batches(&mut app).concat());
	}
	shown
}

#[test]
fn an_svg_is_an_svg_node_with_its_document_in_its_text_color() {
	let shown = shown(
		|| {
			svg()
				.path("icons/star.svg")
				.text_color(rgb(0xff_0000))
				.into_any_element()
		},
		&[],
	);
	assert_eq!(shown, [[
		"Create { node: NodeId(0), kind: Svg }".to_owned(),
		format!(
			"SetProps {{ node: NodeId(0), props: [Set(TextColor(Rgba(0xff0000ff))), \
			 Set(SvgDocument({STAR:?}))] }}"
		),
		"SetRoot { node: NodeId(0) }".to_owned(),
	]]);
}

#[test]
fn an_svg_shows_the_data_it_is_given_and_nothing_for_data_that_is_not_text() {
	let shown = shown(
		|| {
			svg()
				.data(STAR.as_bytes())
				.text_color(rgb(0xff_0000))
				.into_any_element()
		},
		&[|| {
			svg()
				.data(&[0x1f, 0x8b, 0xff])
				.text_color(rgb(0xff_0000))
				.into_any_element()
		}],
	);
	let document = format!("Set(SvgDocument({STAR:?}))");
	assert!(shown[0][1].contains(&document), "{shown:#?}");
	assert_eq!(shown[1], [
		"SetProps { node: NodeId(0), props: [Reset(TextColor), Reset(SvgDocument)] }"
	]);
}

#[test]
fn an_svg_that_is_mirrored_where_the_window_is_tells_the_host_so() {
	let shown = shown(|| svg().auto_mirrored().into_any_element(), &[|| {
		svg().into_any_element()
	}]);
	assert_eq!(shown, [
		vec![
			"Create { node: NodeId(0), kind: Svg }",
			"SetProps { node: NodeId(0), props: [Set(AutoMirrored(true))] }",
			"SetRoot { node: NodeId(0) }",
		],
		vec!["SetProps { node: NodeId(0), props: [Reset(AutoMirrored)] }"],
	]);
}

#[test]
fn an_svg_with_no_text_color_of_its_own_takes_the_one_around_it() {
	let shown = shown(
		|| {
			div()
				.text_color(rgb(0xff_0000))
				.child(svg().path("icons/star.svg"))
				.child(svg().path("icons/star.svg").text_color(rgb(0x00_00ff)))
				.into_any_element()
		},
		&[],
	);
	let svg = |node: u32, color: &str| {
		format!(
			"SetProps {{ node: NodeId({node}), props: [Set(TextColor(Rgba({color}))), \
			 Set(SvgDocument({STAR:?}))] }}"
		)
	};
	for wanted in [svg(1, "0xff0000ff"), svg(2, "0x0000ffff")] {
		assert!(shown[0].contains(&wanted), "{wanted} is not in {shown:#?}");
	}
}

#[test]
fn an_svg_with_no_text_color_or_no_asset_shows_nothing() {
	let builds: [fn() -> AnyElement; 3] = [
		|| {
			div()
				.text_size(px(20.))
				.child(svg().path("icons/star.svg"))
				.into_any_element()
		},
		|| svg().text_color(rgb(0xff_0000)).into_any_element(),
		|| {
			svg()
				.path("icons/moon.svg")
				.text_color(rgb(0xff_0000))
				.into_any_element()
		},
	];
	for build in builds {
		let ops = shown(build, &[]).concat();
		assert!(ops.iter().all(|op| !op.contains("SvgDocument")), "{ops:#?}");
	}
}

#[test]
fn an_svg_that_changes_color_is_sent_only_its_color() {
	let shown = shown(
		|| {
			svg()
				.path("icons/star.svg")
				.text_color(rgb(0xff_0000))
				.into_any_element()
		},
		&[
			|| {
				svg()
					.path("icons/star.svg")
					.text_color(rgb(0x00_00ff))
					.into_any_element()
			},
			|| svg().path("icons/star.svg").into_any_element(),
		],
	);
	assert_eq!(shown[1], [
		"SetProps { node: NodeId(0), props: [Set(TextColor(Rgba(0x0000ffff)))] }"
	]);
	assert_eq!(
		shown[2],
		["SetProps { node: NodeId(0), props: [Reset(TextColor), Reset(SvgDocument)] }"],
		"an SVG that loses its color shows nothing"
	);
}
