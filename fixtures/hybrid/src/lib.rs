//! Hybrid layout fixture embedding a Jetpack Compose view (registered on Android under `"compose"`)
//! between two native text views, with two more windows for host views of their own, one whose
//! panel a drag slides and a pinch scales around two more native views, and one with a list that is
//! as tall as its rows, most of which are Compose views, the last one empty at first.
//!
//! Verifies that the Compose view takes the padded width and shifts trailing content as its
//! measured height changes, that it keeps its view as a button moves it into a box under the texts
//! and back, that the host shows each window in its own view, that the drag and the pinch leave a
//! touch to a native view that scrolls or keeps its touches, that the host disposes of a native view once
//! its element leaves or its host view does, and that the list grows with the Compose views in it.

use gpui::android::{
	Bound, Drag, DragBound, DrivenElement, DrivenValue, Pinch, SafeAreaElement, native_view,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Axis, Entity, ListAlignment, ListSizingBehavior, ListState, Result, Window,
	WindowHandle, WindowOptions, div, list, px, rgb, white,
};
use serde::Serialize;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
		open_panes(cx).expect("the app has no window of a pane's name yet");
		open_sheet(cx).expect("the app has no window called sheet yet");
		open_rows(cx).expect("the app has no window called rows yet");
	});
}

/// The text above the Compose view.
pub const ABOVE: &str = "Above the Compose view";
/// The text under the Compose view.
pub const BELOW: &str = "Below the Compose view";
/// The room between the Compose view and each text, in dp.
pub const GAP: f32 = 16.;
/// The label of the button that moves the Compose view into a box under the texts, or back.
pub const MOVE: &str = "Move the Compose view";

/// The names of the windows that show a [`Pane`].
pub const PANES: [&str; 2] = ["left", "right"];

/// The screen of the window that has no name.
#[derive(Debug)]
pub struct Hybrid {
	/// Whether the Compose view is in the box under the texts, rather than between them.
	moved: bool,
}

impl Render for Hybrid {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let compose = || native_view("compose").key("compose").w_full();
		div()
			.flex()
			.flex_col()
			.gap_y(px(GAP))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(rgb(0x1e_1f22))
			.child(ABOVE)
			.when(!self.moved, |screen| screen.child(compose()))
			.child(BELOW)
			.child(
				div()
					.id("move")
					.p(px(12.))
					.bg(rgb(0x58_65f2))
					.text_color(white())
					.on_click(cx.listener(|hybrid: &mut Self, _, _, cx| {
						hybrid.moved = !hybrid.moved;
						cx.notify();
					}))
					.child(MOVE),
			)
			.when(self.moved, |screen| {
				screen.child(div().p(px(GAP)).bg(rgb(0xe8_def8)).child(compose()))
			})
	}
}

/// What a window with a name shows: that name, and how many taps the window has taken.
#[derive(Debug)]
pub struct Pane {
	name: &'static str,
	taps: u32,
}

impl Render for Pane {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id(self.name)
			.flex()
			.items_center()
			.justify_center()
			.size_full()
			.bg(rgb(0xe8_def8))
			.text_color(rgb(0x1e_1f22))
			.on_click(cx.listener(|pane, _, _, cx| {
				pane.taps += 1;
				cx.notify();
			}))
			.child(format!("{}: {} taps", self.name, self.taps))
	}
}

/// Opens the window that has no name.
///
/// # Errors
///
/// Returns an error if that window is already open.
pub fn open(cx: &mut App) -> Result<WindowHandle<Hybrid>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Hybrid { moved: false })
	})
}

/// Opens a window for each of [`PANES`].
///
/// # Errors
///
/// Returns an error if one of those windows is already open.
pub fn open_panes(cx: &mut App) -> Result<()> {
	for name in PANES {
		let options = WindowOptions {
			name: Some(name.into()),
		};
		cx.open_window(options, |_, cx| cx.new(|_| Pane { name, taps: 0 }))?;
	}
	Ok(())
}

/// The name of the window whose panel a vertical drag slides down, around a native view that
/// scrolls and one that keeps the touches that start on it.
pub const SHEET: &str = "sheet";
/// The text at the top of the panel, from which a drag slides the panel.
pub const HANDLE: &str = "Drag the panel";
/// The label of the button that takes both native views off the panel, or puts them back.
pub const TOGGLE: &str = "Toggle the native views";
/// How far the drag slides the panel, in dp.
pub const SLIDE: f32 = 160.;
/// How many lines the native view that scrolls is made with, as its element's arguments say.
pub const LINES: u32 = 60;

/// The arguments of the native view that scrolls.
#[derive(Debug, Serialize)]
struct Lines {
	lines: u32,
}

/// What the window called [`SHEET`] shows.
#[derive(Debug)]
pub struct Sheet {
	slid: Entity<DrivenValue>,
	zoom: Entity<DrivenValue>,
	/// Whether the panel shows its native views.
	shown: bool,
}

impl Render for Sheet {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let native = |name: &'static str| native_view(name).w_full().h(px(200.));
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0xe8_def8))
			.text_color(rgb(0x1e_1f22))
			.child(
				div()
					.h(px(64.))
					.flex()
					.items_center()
					.justify_center()
					.child(HANDLE),
			)
			.child(
				div()
					.id("toggle")
					.p(px(12.))
					.on_click(cx.listener(|sheet: &mut Self, _, _, cx| {
						sheet.shown = !sheet.shown;
						cx.notify();
					}))
					.child(TOGGLE),
			)
			.when(self.shown, |panel| {
				panel
					.child(
						native("lines")
							.key("lines")
							.arguments(&Lines { lines: LINES }),
					)
					.child(native("strokes"))
			})
			.bind(
				&self.slid,
				Bound::translate_y([(0., px(0.)), (1., px(SLIDE))]),
			)
			.drag(
				Drag::new(Axis::Vertical, &self.slid)
					.travel(px(SLIDE))
					.snap_points([0., 1.])
					.scrolls_content_at(DragBound::Start),
			)
			.pinch(Pinch::new().scale(&self.zoom, 1.0..=2.))
	}
}

/// Opens the window called [`SHEET`].
///
/// # Errors
///
/// Returns an error if that window is already open.
pub fn open_sheet(cx: &mut App) -> Result<WindowHandle<Sheet>> {
	let options = WindowOptions {
		name: Some(SHEET.into()),
	};
	cx.open_window(options, |_, cx| {
		let slid = cx.new(|cx| DrivenValue::free(0., cx));
		let zoom = cx.new(|cx| DrivenValue::free(1., cx));
		cx.new(|_| Sheet {
			slid,
			zoom,
			shown: true,
		})
	})
}

/// The name of the window with a list that is as tall as its rows.
pub const ROWS: &str = "rows";

/// The row of the Compose view that is empty until the host gives it content, after which the list
/// has no more.
pub const LATE: usize = 7;

/// What the window called [`ROWS`] shows.
#[derive(Debug)]
pub struct Rows(ListState);

impl Render for Rows {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let rows = list(self.0.clone(), |row, _, _| match row {
			0..2 => format!("Row {row}").into_any_element(),
			2..LATE => native_view("compose").w_full().into_any_element(),
			_ => native_view("late").w_full().into_any_element(),
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(white())
			.text_color(rgb(0x1e_1f22))
			.child(rows.with_sizing_behavior(ListSizingBehavior::Infer))
	}
}

/// Opens the window called [`ROWS`].
///
/// # Errors
///
/// Returns an error if that window is already open.
pub fn open_rows(cx: &mut App) -> Result<WindowHandle<Rows>> {
	let options = WindowOptions {
		name: Some(ROWS.into()),
	};
	cx.open_window(options, |_, cx| {
		cx.new(|_| Rows(ListState::new(LATE + 1, ListAlignment::Top, px(0.))))
	})
}
