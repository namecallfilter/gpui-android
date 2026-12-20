//! Multi-lane list fixture exercising a horizontal card strip, a 3-lane variable-height grid, and
//! a 3-lane staggered grid using `uniform_list`. In each grid, item [`BANNER`] takes a line of the
//! lanes to itself. Its "Spaced" screen shows a grid padded and spaced along it that snaps its lines
//! to its start.

use std::ops::Range;

use gpui::android::{ListElement, SafeAreaElement, ScrollSnap};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, ListAlignment, ListState, Result, Stateful, Window,
	WindowHandle, WindowOptions, div, list, px, rgb, uniform_list, white,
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
const HEADER_HEIGHT: f32 = 306.;
const HEADER_TILE_HEIGHT: f32 = 215.;
const FOOTER_HEIGHT: f32 = 80.;
const HEADER_GRID_TILES: usize = 18;
const ALONG_START: f32 = 24.;
const ALONG_END: f32 = 40.;
const ITEM_GAP: f32 = 6.;
const SPACED_TILE: f32 = 60.;
/// At its end, the spaced grid's line nearest its start is then 20 dp above the start padding, which
/// a start snap that ignored the end would scroll back to.
const SPACED_HEIGHT: f32 = 482.;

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

#[derive(Debug)]
struct HeaderGrid {
	state: ListState,
	tall_tile: bool,
}

/// The app's one screen.
#[derive(Debug)]
pub struct Lanes {
	header_grid: Option<HeaderGrid>,
	spaced: bool,
}

impl Render for Lanes {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		if let Some(header_grid) = &self.header_grid {
			return Self::render_header_grid(header_grid, cx);
		}
		if self.spaced {
			return Self::render_spaced(cx);
		}
		let cards = |items: Range<usize>, _: &mut Window, _: &mut App| items.map(card).collect();
		let tiles = |items: Range<usize>, _: &mut Window, _: &mut App| {
			items.map(|index| tile("Tile", index)).collect()
		};
		let notes = |items: Range<usize>, _: &mut Window, _: &mut App| {
			items.map(|index| tile("Note", index)).collect()
		};
		let open_header_grid = cx.listener(|lanes: &mut Self, _, _, cx| {
			lanes.header_grid = Some(HeaderGrid {
				state: ListState::new(2, ListAlignment::Top, px(0.)),
				tall_tile: false,
			});
			cx.notify();
		});
		let open_spaced = cx.listener(|lanes: &mut Self, _, _, cx| {
			lanes.spaced = true;
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(button("header-grid", "Header grid", open_header_grid))
			.child(button("spaced", "Spaced", open_spaced))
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

impl Lanes {
	fn render_spaced(cx: &mut Context<Self>) -> Div {
		let back = cx.listener(|lanes: &mut Self, _, _, cx| {
			lanes.spaced = false;
			cx.notify();
		});
		let tiles = |items: Range<usize>, _: &mut Window, _: &mut App| {
			items
				.map(|index| {
					div()
						.h(px(SPACED_TILE))
						.my(px(TILE_MARGIN))
						.p(px(8.))
						.bg(rgb(0x3b_3d44))
						.child(format!("Tile {index}"))
				})
				.collect()
		};
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(button("back", "Back", back))
			.child(
				uniform_list("spaced", TILES, tiles)
					.lanes(LANES)
					.content_padding_along(px(ALONG_START), px(ALONG_END))
					.item_gap(px(ITEM_GAP))
					.full_span_items([BANNER])
					.scroll_snap(ScrollSnap::Start)
					.flex_none()
					.h(px(SPACED_HEIGHT)),
			)
	}

	fn render_header_grid(grid: &HeaderGrid, cx: &mut Context<Self>) -> Div {
		let count = grid.state.item_count();
		let tall_tile = grid.tall_tile;
		let populate = cx.listener(|lanes: &mut Self, _, _, cx| {
			if let Some(grid) = &lanes.header_grid
				&& grid.state.item_count() == 2
			{
				grid.state.splice(1..1, HEADER_GRID_TILES);
				cx.notify();
			}
		});
		let resize = cx.listener(|lanes: &mut Self, _, _, cx| {
			if let Some(grid) = &mut lanes.header_grid {
				grid.tall_tile = !grid.tall_tile;
				cx.notify();
			}
		});
		let back = cx.listener(|lanes: &mut Self, _, _, cx| {
			lanes.header_grid = None;
			cx.notify();
		});
		let items = list(grid.state.clone(), move |index, _, _| {
			if index == 0 {
				div()
					.h(px(HEADER_HEIGHT))
					.p(px(8.))
					.bg(rgb(0x58_65f2))
					.child("Header")
					.into_any_element()
			} else if index + 1 == count {
				div()
					.h(px(FOOTER_HEIGHT))
					.p(px(8.))
					.bg(rgb(0x3b_3d44))
					.child("Footer")
					.into_any_element()
			} else {
				let height = if index == 3 && tall_tile {
					HEADER_HEIGHT
				} else {
					HEADER_TILE_HEIGHT
				};
				div()
					.h(px(height))
					.p(px(8.))
					.bg(rgb(0x3b_3d44))
					.child(format!("Item {index}"))
					.into_any_element()
			}
		})
		.lanes(LANES)
		.full_span_items([0, count - 1])
		.flex_grow_1();
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.flex()
					.gap_2()
					.child(button("back", "Back", back))
					.child(button("populate", "Populate", populate))
					.child(button("resize-tile", "Resize tile", resize)),
			)
			.child(items)
	}
}

fn button(
	id: &'static str, label: &'static str,
	click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
	div()
		.id(id)
		.px(px(8.))
		.py(px(4.))
		.bg(rgb(0x58_65f2))
		.on_click(click)
		.child(label)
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
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Lanes {
			header_grid: None,
			spaced: false,
		})
	})
}
