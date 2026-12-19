//! Multi-lane list fixture exercising a horizontal card strip, a 3-lane variable-height grid, and
//! a 3-lane staggered grid using `uniform_list`. In each grid, item [`BANNER`] takes a line of the
//! lanes to itself.

use std::ops::Range;

use gpui::android::{ListElement, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Result, Window, WindowHandle, WindowOptions, div, px, rgb, uniform_list,
	white,
};

const CARDS: usize = 1_000;
const TILES: usize = 1_000;
const LANES: u16 = 3;
const CARD: f32 = 120.;
const CARD_GAP: f32 = 8.;
const STRIP: f32 = 96.;
const TILE_MARGIN: f32 = 4.;
const LANE_GAP: f32 = 10.;
const PADDING_START: f32 = 16.;
const PADDING_END: f32 = 12.;

/// The item of each grid that takes a line of its lanes to itself.
pub const BANNER: usize = 100;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

fn tile_height(index: usize) -> f32 {
	const HEIGHTS: [f32; 4] = [40., 60., 80., 100.];
	HEIGHTS[index % HEIGHTS.len()]
}

/// The app's one screen.
#[derive(Debug)]
pub struct Lanes;

impl Render for Lanes {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let cards = |items: Range<usize>, _: &mut Window, _: &mut App| items.map(card).collect();
		let tiles = |items: Range<usize>, _: &mut Window, _: &mut App| {
			items.map(|index| tile("Tile", index)).collect()
		};
		let notes = |items: Range<usize>, _: &mut Window, _: &mut App| {
			items.map(|index| tile("Note", index)).collect()
		};
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				uniform_list("cards", CARDS, cards)
					.horizontal()
					.flex_none()
					.h(px(STRIP)),
			)
			.child(
				uniform_list("tiles", TILES, tiles)
					.lanes(LANES)
					.lane_gap(px(LANE_GAP))
					.content_padding_across(px(PADDING_START), px(PADDING_END))
					.full_span_items([BANNER])
					.flex_grow_1(),
			)
			.child(
				uniform_list("notes", TILES, notes)
					.lanes(LANES)
					.lane_gap(px(LANE_GAP))
					.content_padding_across(px(PADDING_START), px(PADDING_END))
					.staggered()
					.full_span_items([BANNER])
					.flex_grow_1(),
			)
	}
}

fn card(index: usize) -> Div {
	div()
		.w(px(CARD))
		.h_full()
		.mr(px(CARD_GAP))
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.child(format!("Card {index}"))
}

fn tile(name: &str, index: usize) -> Div {
	div()
		.h(px(tile_height(index)))
		.my(px(TILE_MARGIN))
		.p(px(8.))
		.bg(rgb(0x3b_3d44))
		.child(format!("{name} {index}"))
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Lanes>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Lanes))
}
