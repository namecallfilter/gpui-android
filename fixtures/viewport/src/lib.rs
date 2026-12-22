//! A gpui-android app that shows a list of [`ROWS`] rows, each 56 dp tall, below what the list's
//! state says of where the list and its rows are: whether it is scrolled to its end, its bounds in
//! the window, those of row [`TRACKED`], and whether the first row is above it and the last below
//! it. Buttons scroll the list 100 dp down or up, make the first row twice as tall, or as tall as it
//! was, over [`GROWTH`], insert a row before the first, which the others slide down for, or
//! remove it, scroll the list [`STEP`] in each frame until it is at its end, take all its rows or
//! give them back, show or hide a banner above it, and have it glide to row [`GLIDED_TO`] and scroll
//! 100 dp as it starts to move. A list of [`TILES`] in two staggered lanes, on a page that scrolls,
//! says whether it is scrolled to its end and what its bounds are too, and a button scrolls it 100
//! dp down.

use std::time::Duration;

use gpui::android::{
	Animated, CubicBezier, ListElement, ListStateExt, SafeAreaElement, Timing, TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Bounds, Div, ListAlignment, ListOffset, ListScrollEvent, ListState, Pixels,
	Result, Stateful, Window, WindowHandle, WindowOptions, div, list, px, rgb, white,
};

/// How many rows the list has.
pub const ROWS: usize = 60;
/// The row whose bounds the app shows.
pub const TRACKED: usize = 3;
/// The row that the list glides to, unless it is scrolled meanwhile.
pub const GLIDED_TO: usize = 40;
/// How long the first row takes to grow.
pub const GROWTH: Duration = Duration::from_millis(400);
/// How far the list scrolls in each frame while it runs.
pub const STEP: Pixels = px(40.);
/// How tall each tile is, in dp. The first ends past the end of their list, and the last does not.
pub const TILES: [f32; 3] = [140., 40., 40.];

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// What scrolls the list once a button has asked for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
	None,
	/// The list scrolls [`STEP`] in each frame until it is at its end.
	Run,
	/// The list glides, and scrolls by a distance as the app hears that it has started to move.
	Glide,
}

/// The app's one screen.
#[derive(Debug)]
pub struct Viewport {
	state: ListState,
	tiles: ListState,
	grown: bool,
	motion: Motion,
	banner: bool,
}

impl Viewport {
	fn new(cx: &mut Context<Self>) -> Self {
		let state = ListState::new(ROWS, ListAlignment::Top, px(0.));
		let tiles = ListState::new(TILES.len(), ListAlignment::Top, px(0.));
		for list in [&state, &tiles] {
			list.set_scroll_handler(cx.listener(
				|viewport: &mut Self, _: &ListScrollEvent, _, cx| {
					if viewport.motion == Motion::Glide {
						viewport.motion = Motion::None;
						viewport.state.scroll_by(px(100.));
					}
					cx.notify();
				},
			));
		}
		Self {
			state,
			tiles,
			grown: false,
			motion: Motion::None,
			banner: false,
		}
	}
}

/// `bounds` as their left, top, width and height in dp, to a tenth of one.
fn describe(bounds: Bounds<Pixels>) -> String {
	let Bounds { origin, size } = bounds;
	let [x, y, width, height] = [origin.x, origin.y, size.width, size.height].map(f32::from);
	format!("{x:.1} {y:.1} {width:.1} {height:.1}")
}

fn button(
	label: &'static str, change: impl Fn(&mut Viewport, &mut Context<Viewport>) + 'static,
	cx: &Context<Viewport>,
) -> Stateful<Div> {
	div()
		.id(label)
		.p_3()
		.bg(rgb(0x58_65f2))
		.on_click(cx.listener(move |viewport: &mut Viewport, _, _, cx| change(viewport, cx)))
		.child(label)
}

/// The list of tiles on a page that scrolls past it.
fn page(tiles: &ListState) -> impl IntoElement {
	div()
		.id("page")
		.h(px(100.))
		.overflow_y_scroll()
		.child(
			list(tiles.clone(), |tile, _, _| {
				div()
					.h(px(TILES[tile]))
					.bg(rgb(0x57_f287))
					.into_any_element()
			})
			.lanes(2)
			.staggered()
			.h(px(100.)),
		)
		.child(div().h(px(100.)))
}

impl Render for Viewport {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		if self.motion == Motion::Run {
			if self.state.is_scrolled_to_end() == Some(true) {
				self.motion = Motion::None;
			} else {
				self.state.scroll_by(STEP);
				window.request_animation_frame();
			}
		}
		let Self {
			state,
			tiles,
			grown,
			banner,
			..
		} = self;
		let grown = *grown;
		let grow = |viewport: &mut Self, cx: &mut Context<Self>| {
			viewport.grown = !viewport.grown;
			cx.notify();
		};
		let insert = |viewport: &mut Self, cx: &mut Context<Self>| {
			let inserted = viewport.state.item_count() > ROWS;
			viewport
				.state
				.splice(0..usize::from(inserted), usize::from(!inserted));
			cx.notify();
		};
		let run = |viewport: &mut Self, cx: &mut Context<Self>| {
			viewport.motion = Motion::Run;
			cx.notify();
		};
		let glide = |viewport: &mut Self, _: &mut Context<Self>| {
			viewport.motion = Motion::Glide;
			viewport.state.animate_scroll_to(ListOffset {
				item_ix: GLIDED_TO,
				offset_in_item: Pixels::ZERO,
			});
		};
		let clear = |viewport: &mut Self, cx: &mut Context<Self>| {
			let state = &viewport.state;
			state.reset(if state.item_count() == 0 { ROWS } else { 0 });
			cx.notify();
		};
		let toggle_banner = |viewport: &mut Self, cx: &mut Context<Self>| {
			viewport.banner = !viewport.banner;
			cx.notify();
		};
		let tracked = state
			.bounds_for_item(TRACKED)
			.map_or_else(|| "none".to_owned(), describe);
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(format!("End {:?}", state.is_scrolled_to_end()))
			.child(format!("Viewport {}", describe(state.viewport_bounds())))
			.child(format!("Row {TRACKED} {tracked}"))
			.child(format!("First above {:?}", state.item_is_above_viewport(0)))
			.child(format!(
				"Last below {:?}",
				state.item_is_below_viewport(ROWS - 1)
			))
			.child(format!("Tiles end {:?}", tiles.is_scrolled_to_end()))
			.child(format!("Tiles {}", describe(tiles.viewport_bounds())))
			.child(
				div()
					.flex()
					.flex_wrap()
					.p_4()
					.child(button("Down", |v, _| v.state.scroll_by(px(100.)), cx))
					.child(button("Up", |v, _| v.state.scroll_by(px(-100.)), cx))
					.child(button("Grow", grow, cx))
					.child(button("Insert", insert, cx))
					.child(button("Run", run, cx))
					.child(button("Clear", clear, cx))
					.child(button("Banner", toggle_banner, cx))
					.child(button("Glide", glide, cx))
					.child(button("Tiles down", |v, _| v.tiles.scroll_by(px(100.)), cx)),
			)
			.when(*banner, |column| column.child(div().h(px(48.))))
			.child(page(tiles))
			.child(
				list(state.clone(), move |row, _, _| {
					div()
						.h(px(if row == 0 && grown { 112. } else { 56. }))
						.transition(Animated::Size, Timing::tween(GROWTH, CubicBezier::LINEAR))
						.px_4()
						.child(format!("Line {row}"))
						.into_any_element()
				})
				.animated()
				.h(px(300.)),
			)
	}
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Viewport>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Viewport::new))
}
