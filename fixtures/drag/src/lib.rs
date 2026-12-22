//! Exercises host-driven `Drag` and `DrivenValue` interactions: a bottom sheet with
//! Compose-matching snap thresholds and a nested scrolling list, swipe-to-dismiss rows with a
//! pull-to-refresh header, nested horizontal and vertical drags, position and stepped sliders with
//! press-dimming, scaled coordinates, animated value glides, and the start of each drag, where it
//! was let go to settle and which values a finger drags.

use std::thread;
use std::time::Duration;

use gpui::android::{
	Bound, CubicBezier, Drag, DragBound, DragEnded, DragReleased, DragStarted, DrivenElement,
	DrivenValue, SafeAreaElement, StyledExt, Timing,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Axis, Div, Entity, ListAlignment, ListState, MouseButton, Result,
	ScrollHandle, Stateful, Window, WindowHandle, WindowOptions, black, div, list, point, px,
	relative, rgb, transparent_black, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const RED: u32 = 0xc0_3030;
const BLUE: u32 = 0x3b_6ea5;
const SHEET: f32 = 320.;
const PEEK: f32 = 64.;

// Match Compose's bottom-sheet velocity (dp/s) and positional (dp) snap thresholds.
const SHEET_VELOCITY_THRESHOLD: f32 = 125.;
const SHEET_POSITIONAL_THRESHOLD: f32 = 56.;

const ROWS: usize = 20;
const ITEMS: usize = 100;
const ITEMS_HEIGHT: f32 = 120.;
const ITEM: f32 = 48.;
const HEADER: f32 = 96.;
const SWIPED_LEFT: usize = 0;
const SWIPED_RIGHT: usize = 2;
const PRESSED_OPACITY: f32 = 0.6;
const GLIDE: Duration = Duration::from_secs(4);
const SHRUNK: f32 = 0.5;

/// The app's one screen.
#[derive(Debug)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "dims, shrunk, pinned, locked and slow are each set by buttons of their own, in any \
	          combination"
)]
pub struct Screen {
	sheet: Entity<DrivenValue>,
	note: Entity<DrivenValue>,
	level: Entity<DrivenValue>,
	/// The level's number and whether a finger dragged it, as the app last heard them.
	level_heard: Option<(f32, bool)>,
	level_repeats: u32,
	volume: Entity<DrivenValue>,
	brightness: Entity<DrivenValue>,
	zoom: Entity<DrivenValue>,
	volume_pressed: Entity<DrivenValue>,
	brightness_pressed: Entity<DrivenValue>,
	zoom_pressed: Entity<DrivenValue>,
	dims: bool,
	shrunk: bool,
	pinned: bool,
	locked: bool,
	/// Whether the sheet settles as slowly as a glide, so that it is let go long before it rests.
	slow: bool,
	rows: Vec<Row>,
	scroll: ScrollHandle,
	header: Entity<DrivenValue>,
	refreshes: u32,
	items: Vec<Entity<DrivenValue>>,
	item_list: ListState,
	resets: u32,
	ends: u32,
	ended: Option<(String, DragEnded)>,
	releases: u32,
	released: Option<(&'static str, DragReleased)>,
	starts: u32,
	started: Option<&'static str>,
	clicked: Option<usize>,
	lifted: Option<usize>,
}

#[derive(Debug)]
struct Row {
	number: usize,
	swiped: Entity<DrivenValue>,
}

impl Screen {
	fn new(cx: &mut Context<Self>) -> Self {
		let sheet = cx.new(|cx| DrivenValue::free(0., cx));
		let note = cx.new(|cx| DrivenValue::free(0., cx));
		let level = cx.new(|cx| DrivenValue::free(0., cx));
		let volume = cx.new(|cx| DrivenValue::free(0., cx));
		let brightness = cx.new(|cx| DrivenValue::free(0., cx));
		let zoom = cx.new(|cx| DrivenValue::free(0., cx));
		for (value, what) in [
			(&sheet, "Sheet"),
			(&note, "Note"),
			(&level, "Level"),
			(&volume, "Volume"),
			(&brightness, "Brightness"),
			(&zoom, "Zoom"),
		] {
			cx.subscribe(value, move |screen: &mut Self, _, ended: &DragEnded, cx| {
				screen.ended(what.to_owned(), *ended, cx);
			})
			.detach();
			cx.subscribe(value, move |screen: &mut Self, _, _: &DragStarted, cx| {
				screen.starts += 1;
				screen.started = Some(what);
				cx.notify();
			})
			.detach();
			cx.subscribe(
				value,
				move |screen: &mut Self, _, released: &DragReleased, cx| {
					screen.releases += 1;
					screen.released = Some((what, *released));
					cx.notify();
				},
			)
			.detach();
		}
		cx.observe(&level, |screen: &mut Self, level, cx| {
			let level = level.read(cx);
			let heard = (level.number(), level.is_dragging());
			if screen.level_heard == Some(heard) {
				screen.level_repeats += 1;
			}
			screen.level_heard = Some(heard);
		})
		.detach();
		let rows = Self::new_rows(cx);
		let header = cx.new(|cx| DrivenValue::free(0., cx));
		cx.subscribe(&header, |screen: &mut Self, _, ended, cx| {
			if let DragEnded::Settled { snap: Some(1), .. } = ended {
				screen.refreshes += 1;
			}
			screen.ended("Header".to_owned(), *ended, cx);
		})
		.detach();
		let items = (1..=ITEMS)
			.map(|number| {
				let swiped = cx.new(|cx| DrivenValue::free(0., cx));
				cx.subscribe(&swiped, move |screen: &mut Self, _, ended, cx| {
					screen.ended(format!("Item {number}"), *ended, cx);
				})
				.detach();
				swiped
			})
			.collect();
		Self {
			sheet,
			note,
			level,
			level_heard: None,
			level_repeats: 0,
			volume,
			brightness,
			zoom,
			volume_pressed: Self::new_pressed(cx),
			brightness_pressed: Self::new_pressed(cx),
			zoom_pressed: Self::new_pressed(cx),
			dims: true,
			shrunk: false,
			pinned: false,
			locked: false,
			slow: false,
			rows,
			scroll: ScrollHandle::new(),
			header,
			refreshes: 0,
			items,
			item_list: ListState::new(ITEMS, ListAlignment::Top, px(0.)),
			resets: 0,
			ends: 0,
			ended: None,
			releases: 0,
			released: None,
			starts: 0,
			started: None,
			clicked: None,
			lifted: None,
		}
	}

	fn new_pressed(cx: &mut Context<Self>) -> Entity<DrivenValue> {
		let jump = Timing::tween(Duration::ZERO, CubicBezier::LINEAR);
		cx.new(|cx| DrivenValue::pressed(jump, jump, cx))
	}

	fn new_rows(cx: &mut Context<Self>) -> Vec<Row> {
		(1..=ROWS)
			.map(|number| {
				let swiped = cx.new(|cx| DrivenValue::free(0., cx));
				cx.subscribe(&swiped, move |screen: &mut Self, _, ended, cx| {
					if let DragEnded::Settled {
						snap: Some(SWIPED_LEFT | SWIPED_RIGHT),
						..
					} = ended
					{
						screen.rows.retain(|row| row.number != number);
					}
					screen.ended(format!("Row {number}"), *ended, cx);
				})
				.detach();
				Row { number, swiped }
			})
			.collect()
	}

	fn reset(&mut self, cx: &mut Context<Self>) {
		for value in [
			&self.sheet,
			&self.note,
			&self.level,
			&self.volume,
			&self.brightness,
			&self.zoom,
			&self.header,
		] {
			value.update(cx, |value, cx| value.set(0., cx));
		}
		self.rows = Self::new_rows(cx);
		self.item_list.reset(ITEMS);
		self.scroll.set_offset(point(px(0.), px(0.)));
		self.clicked = None;
		self.lifted = None;
		self.level_heard = None;
		self.level_repeats = 0;
		self.shrunk = false;
		self.pinned = false;
		self.locked = false;
		self.slow = false;
		self.resets += 1;
		cx.notify();
	}

	fn glide(&self, cx: &mut Context<Self>) {
		let timing = Timing::tween(GLIDE, CubicBezier::LINEAR);
		self.level
			.update(cx, |level, cx| level.animate_to(1., timing, cx))
			.detach();
	}

	fn ended(&mut self, what: String, ended: DragEnded, cx: &mut Context<Self>) {
		self.ends += 1;
		self.ended = Some((what, ended));
		cx.notify();
	}

	fn open_sheet(&mut self, number: f32, cx: &mut Context<Self>) {
		self.sheet.update(cx, |sheet, cx| sheet.set(number, cx));
	}

	fn ended_line(&self) -> String {
		let ends = self.ends;
		match &self.ended {
			None => format!("Ended {ends}: nothing"),
			Some((
				what,
				DragEnded::Settled {
					snap: Some(snap),
					number,
				},
			)) => {
				format!("Ended {ends}: {what} settled on {snap} at {number:.2}")
			}
			Some((what, DragEnded::Settled { snap: None, number })) => {
				format!("Ended {ends}: {what} settled at {number:.2}")
			}
			Some((what, DragEnded::Cancelled(number))) => {
				format!("Ended {ends}: {what} cancelled at {number:.2}")
			}
		}
	}

	fn released_line(&self) -> String {
		let count = self.releases;
		let Some((what, released)) = self.released else {
			return format!("Released {count}: nothing");
		};
		let snap = released
			.snap
			.map_or_else(String::new, |snap| format!(" to {snap}"));
		let target = released.target;
		let cancelled = if released.cancelled {
			", cancelled"
		} else {
			""
		};
		format!("Released {count}: {what}{snap} at {target:.2}{cancelled}")
	}

	fn started_line(&self) -> String {
		format!(
			"Started {}: {}",
			self.starts,
			self.started.unwrap_or("nothing")
		)
	}

	fn dragging_line(&self, cx: &App) -> String {
		let dragged: Vec<_> = [
			("Sheet", &self.sheet),
			("Note", &self.note),
			("Level", &self.level),
			("Volume", &self.volume),
			("Brightness", &self.brightness),
			("Zoom", &self.zoom),
		]
		.into_iter()
		.filter(|(_, value)| value.read(cx).is_dragging())
		.map(|(what, _)| what)
		.collect();
		if dragged.is_empty() {
			"Dragging: nothing".to_owned()
		} else {
			format!("Dragging: {}", dragged.join(", "))
		}
	}

	fn few(&mut self, cx: &mut Context<Self>) {
		self.rows.truncate(3);
		self.item_list.reset(1);
		cx.notify();
	}

	fn rows(&self, cx: &mut Context<Self>) -> Div {
		let rows = self.rows.iter().map(|row| {
			let number = row.number;
			div()
				.id(("row", number))
				.h(px(64.))
				.px(px(16.))
				.flex()
				.items_center()
				.bg(rgb(GRAY))
				.border_b_1()
				.border_color(white())
				.child(format!("Row {number}"))
				.bind(
					&row.swiped,
					Bound::translate_x([(-1., relative(-1.)), (1., relative(1.))]),
				)
				.drag(
					Drag::new(Axis::Horizontal, &row.swiped)
						.bounds(-1.0..=1.)
						.travel(relative(2.))
						.snap_points([-1., 0., 1.]),
				)
				.on_click(cx.listener(move |screen: &mut Self, _, _, cx| {
					screen.clicked = Some(number);
					cx.notify();
				}))
				.on_mouse_up(
					MouseButton::Left,
					cx.listener(move |screen: &mut Self, _, _, cx| {
						screen.lifted = Some(number);
						cx.notify();
					}),
				)
		});
		let scroll = div()
			.id("rows")
			.size_full()
			.overflow_y_scroll()
			.track_scroll(&self.scroll)
			.child(
				div()
					.h(px(48.))
					.px(px(16.))
					.flex()
					.items_center()
					.justify_between()
					.child("Pull down to refresh")
					.child(button("Shrink").on_click(cx.listener(
						|screen: &mut Self, _, _, cx| {
							screen.shrunk = true;
							cx.notify();
						},
					))),
			)
			.children(rows)
			.bind(
				&self.header,
				Bound::translate_y([(0., px(0.)), (1., px(HEADER))]),
			);
		let header = div()
			.absolute()
			.top_0()
			.left_0()
			.w_full()
			.h(px(HEADER))
			.flex()
			.items_center()
			.justify_center()
			.child("Header");
		div()
			.relative()
			.size_full()
			.child(header)
			.child(scroll)
			.drag(
				Drag::new(Axis::Vertical, &self.header)
					.travel(px(HEADER))
					.snap_points([0., 1.])
					.scrolls_content_at(DragBound::Start),
			)
	}

	fn item(&self, index: usize) -> Stateful<Div> {
		let swiped = &self.items[index];
		div()
			.id(("item", index))
			.w_full()
			.h(px(ITEM))
			.px(px(16.))
			.flex()
			.items_center()
			.bg(white())
			.border_b_1()
			.border_color(rgb(GRAY))
			.child(format!("Item {}", index + 1))
			.bind(
				swiped,
				Bound::translate_x([(-1., relative(-1.)), (1., relative(1.))]),
			)
			.drag(
				Drag::new(Axis::Horizontal, swiped)
					.bounds(-1.0..=1.)
					.travel(relative(2.))
					.snap_points([0.]),
			)
	}

	fn slider(
		&self, label: &'static str, value: &Entity<DrivenValue>, pressed: &Entity<DrivenValue>,
		axis: Axis, drag: Drag, cx: &App,
	) -> Div {
		let (track, drag) = if self.dims {
			(div().presses(pressed), drag.presses(pressed))
		} else {
			(div(), drag)
		};
		let stops = [(0., relative(-1.)), (1., relative(0.))];
		let (track, filled) = match axis {
			Axis::Horizontal => (track.h(px(32.)), Bound::translate_x(stops)),
			Axis::Vertical => (track.w(px(32.)).h(px(80.)), Bound::translate_y(stops)),
		};
		let track = track.bg(rgb(GRAY)).overflow_hidden().drag(drag).child(
			div()
				.size_full()
				.bg(rgb(RED))
				.text_color(transparent_black())
				.child(label)
				.bind(value, filled)
				.bind(pressed, Bound::opacity([(0., 1.), (1., PRESSED_OPACITY)])),
		);
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.child(format!("{label}: {:.2}", value.read(cx).number()))
			.child(track)
	}

	fn dim_and_glide(&self, cx: &mut Context<Self>) -> Div {
		let level = format!(
			"Level: {:.2}, told again {}",
			self.level.read(cx).number(),
			self.level_repeats
		);
		div()
			.flex()
			.items_center()
			.gap_x(px(16.))
			.child(
				button(if self.dims { "Undim" } else { "Dim" }).on_click(cx.listener(
					|screen: &mut Self, _, _, cx| {
						screen.dims = !screen.dims;
						cx.notify();
					},
				)),
			)
			.child(
				button("Glide")
					.on_click(cx.listener(|screen: &mut Self, _, _, cx| screen.glide(cx))),
			)
			.child(level)
	}

	fn resets_pin_and_lock(&self, cx: &mut Context<Self>) -> Div {
		div()
			.flex()
			.gap_x(px(16.))
			.child(format!("Resets: {}", self.resets))
			.child(
				button(if self.pinned { "Unpin" } else { "Pin" })
					.py(px(0.))
					.on_click(cx.listener(|screen: &mut Self, _, _, cx| {
						screen.pinned = !screen.pinned;
						cx.notify();
					})),
			)
			.child(
				button(if self.locked { "Unlock" } else { "Lock" })
					.py(px(0.))
					.on_click(cx.listener(|screen: &mut Self, _, _, cx| {
						screen.locked = !screen.locked;
						cx.notify();
					})),
			)
			.child(
				button(if self.slow { "Fast" } else { "Slow" })
					.py(px(0.))
					.on_click(cx.listener(|screen: &mut Self, _, _, cx| {
						screen.slow = !screen.slow;
						cx.notify();
					})),
			)
	}

	fn sliders(&self, cx: &App) -> Div {
		div()
			.flex()
			.gap_x(px(16.))
			.child(
				self.slider(
					"Zoom",
					&self.zoom,
					&self.zoom_pressed,
					Axis::Vertical,
					Drag::position(Axis::Vertical, &self.zoom)
						.snap_points((0..=10_u8).map(|tenth| f32::from(tenth) / 10.)),
					cx,
				),
			)
			.child(
				div()
					.flex_1()
					.flex()
					.flex_col()
					.gap_y(px(8.))
					.child(
						self.slider(
							"Volume",
							&self.volume,
							&self.volume_pressed,
							Axis::Horizontal,
							Drag::position(Axis::Horizontal, &self.volume)
								.snap_points((0..=10_u8).map(|tenth| f32::from(tenth) / 10.)),
							cx,
						),
					)
					.child(self.slider(
						"Brightness",
						&self.brightness,
						&self.brightness_pressed,
						Axis::Horizontal,
						Drag::steps(
							Axis::Horizontal,
							&self.brightness,
							(0..=4_u8).map(|quarter| f32::from(quarter) / 4.),
						),
						cx,
					)),
			)
	}

	fn sheet(&self, cx: &mut Context<Self>) -> Div {
		let level = div()
			.w(px(200.))
			.h(px(32.))
			.bg(rgb(GRAY))
			.drag(Drag::new(Axis::Horizontal, &self.level))
			.child(
				div()
					.size_full()
					.bg(rgb(RED))
					.text_color(transparent_black())
					.child("Level")
					.bind(
						&self.level,
						Bound::translate_x([(0., relative(-1.)), (1., relative(0.))]),
					),
			);
		let note = div()
			.m(px(16.))
			.p(px(16.))
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.bg(white())
			.child("Note")
			.child(level)
			.bind(
				&self.note,
				Bound::translate_x([(-1., relative(-1.)), (1., relative(1.))]),
			)
			.drag(
				Drag::new(Axis::Horizontal, &self.note)
					.bounds(-1.0..=1.)
					.travel(relative(2.))
					.snap_points([0.]),
			);
		let item =
			cx.processor(|screen: &mut Self, index, _, _| screen.item(index).into_any_element());
		let closed = SHEET - PEEK;
		let drag = Drag::new(Axis::Vertical, &self.sheet)
			.travel(px(-closed))
			.snap_points([0., 1.])
			.velocity_threshold(SHEET_VELOCITY_THRESHOLD)
			.positional_threshold(px(SHEET_POSITIONAL_THRESHOLD));
		let drag = if self.pinned {
			drag
		} else {
			drag.scrolls_content_at(DragBound::End)
		};
		let drag = if self.slow {
			drag.settle(Timing::tween(GLIDE, CubicBezier::LINEAR))
		} else {
			drag
		};
		div()
			.absolute()
			.bottom_0()
			.left_0()
			.w_full()
			.h(px(SHEET))
			.flex()
			.flex_col()
			.bg(rgb(BLUE))
			.occlude()
			.child(
				div()
					.h(px(PEEK))
					.flex()
					.items_center()
					.justify_center()
					.text_color(white())
					.child("Sheet"),
			)
			.child(list(self.item_list.clone(), item).h(px(ITEMS_HEIGHT)))
			.child(note)
			.bind(
				&self.sheet,
				Bound::translate_y([(0., px(closed)), (1., px(0.))]),
			)
			.when(!self.locked, |sheet| sheet.drag(drag))
	}
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let scrim = div()
			.id("scrim")
			.absolute()
			.top_0()
			.left_0()
			.size_full()
			.bg(black())
			.bind(&self.sheet, Bound::opacity([(0., 0.), (1., 0.4)]))
			.bind(&self.sheet, Bound::hidden_at(0.))
			.occlude()
			.on_click(cx.listener(|screen: &mut Self, _, _, cx| screen.open_sheet(0., cx)));
		let clicked = match self.clicked {
			None => "Clicked: nothing".to_owned(),
			Some(number) => format!("Clicked: Row {number}"),
		};
		let lifted = match self.lifted {
			None => "Lifted: nothing".to_owned(),
			Some(number) => format!("Lifted: Row {number}"),
		};
		let refreshes = format!("Refreshes: {}", self.refreshes);
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.bg(white())
			.scale(if self.shrunk { SHRUNK } else { 1. })
			.child(
				div()
					.flex()
					.flex_col()
					.gap_y(px(8.))
					.px(px(16.))
					.child(self.resets_pin_and_lock(cx))
					.child(self.ended_line())
					.child(self.released_line())
					.child(
						div()
							.flex()
							.gap_x(px(16.))
							.child(clicked)
							.child(lifted)
							.child(self.started_line()),
					)
					.child(
						div()
							.flex()
							.gap_x(px(16.))
							.child(refreshes)
							.child(self.dragging_line(cx)),
					)
					.child(
						div()
							.flex()
							.gap_x(px(16.))
							.child(
								button("Block")
									.on_click(|_, _, _| thread::sleep(Duration::from_secs(3))),
							)
							.child(button("Open").on_click(cx.listener(
								|screen: &mut Self, _, _, cx| {
									screen.open_sheet(1., cx);
								},
							)))
							.child(button("Close").on_click(cx.listener(
								|screen: &mut Self, _, _, cx| {
									screen.open_sheet(0., cx);
								},
							)))
							.child(button("Reset").on_click(
								cx.listener(|screen: &mut Self, _, _, cx| screen.reset(cx)),
							))
							.child(button("Few").on_click(
								cx.listener(|screen: &mut Self, _, _, cx| screen.few(cx)),
							)),
					)
					.child(self.dim_and_glide(cx))
					.child(self.sliders(cx)),
			)
			.child(
				div()
					.relative()
					.flex_1()
					.min_h(px(0.))
					.child(self.rows(cx))
					.child(scrim)
					.child(self.sheet(cx)),
			)
	}
}

fn button(label: &'static str) -> Stateful<Div> {
	div().id(label).p(px(12.)).bg(rgb(GRAY)).child(label)
}

/// Opens the app's window, with the sheet closed and every row in place.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Screen::new))
}
