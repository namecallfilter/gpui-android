//! Exercises Android back handling and predictive back gestures across stacked pages, a
//! confirmation guard, hidden views, `uniform_list` rows, and `DrivenValue`-bound sheets, veiled
//! pages, and sliding cards.

use std::ops::Range;
use std::time::Duration;

use gpui::android::{
	BackEvent, BackHandlingElement, Bound, CubicBezier, DrivenElement, DrivenValue,
	SafeAreaElement, Settled, Timing, WindowExt,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, Entity, Result, SharedString, Stateful, Window,
	WindowHandle, WindowOptions, black, div, px, relative, rgb, uniform_list, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GREEN: u32 = 0x30_a050;
const PAGE: u32 = 0xdd_e4ee;
const SLIDE: Duration = Duration::from_millis(400);
const PUSH: Duration = Duration::from_secs(2);

// At least the 48 dp uniform_list placeholder height so the initial batch fills the viewport.
const ROW_HEIGHT: f32 = 64.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Guard {
	Off,
	On,
	Asked,
}

/// The app's one screen.
#[derive(Debug)]
pub struct Pages {
	open: u32,
	guard: Guard,
	hidden_page: bool,
	row_list: bool,
	sheet: bool,
	slid: Entity<DrivenValue>,
	last_back: SharedString,
	veiled: VeiledPage,
	card: Option<Entity<DrivenValue>>,
}

#[derive(Debug)]
struct VeiledPage {
	open: bool,
	slid: Entity<DrivenValue>,
	veil: Entity<DrivenValue>,
}

impl Pages {
	fn sheet(&self, cx: &mut Context<Self>) -> Stateful<Div> {
		let close = cx.listener(|pages: &mut Self, event: &BackEvent, _, cx| {
			pages.close_sheet(cx);
			pages.last_back = format!("sheet {}", how(*event)).into();
		});
		div()
			.id("sheet")
			.p(px(8.))
			.bg(rgb(PAGE))
			.child("Sheet that back slides off")
			.on_back(close)
			.back_value(&self.slid)
			.bind(
				&self.slid,
				Bound::translate_x([(-1., relative(-1.)), (1., relative(1.))]),
			)
	}

	fn veiled_page(&self, cx: &mut Context<Self>) -> Div {
		let close = cx.listener(|pages: &mut Self, event: &BackEvent, _, cx| {
			pages.veiled.open = false;
			pages.veiled.slid.update(cx, |slid, cx| slid.set(0., cx));
			pages.last_back = format!("veiled page {}", how(*event)).into();
			cx.notify();
		});
		let VeiledPage { slid, veil, .. } = &self.veiled;
		let page = div()
			.id("veiled page")
			.p(px(8.))
			.bg(rgb(PAGE))
			.child("Page behind the veil")
			.on_back(close)
			.back_value(slid)
			.bind(
				slid,
				Bound::translate_x([(-1., relative(-1.)), (1., relative(1.))]),
			)
			.bind(slid, Bound::hidden_at(1.));
		div().child(page).bind(veil, Bound::hidden_at(1.))
	}

	fn move_veil(&mut self, number: f32, cx: &mut Context<Self>) {
		self.veiled
			.veil
			.update(cx, |veil, cx| veil.animate_to(number, slide(), cx))
			.detach();
	}

	fn buttons(cx: &mut Context<Self>) -> Div {
		let open_page = cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| {
			pages.open += 1;
			cx.notify();
		});
		let toggle_guard = cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| {
			pages.guard = if pages.guard == Guard::Off {
				Guard::On
			} else {
				Guard::Off
			};
			cx.notify();
		});
		let toggle_hidden_page = cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| {
			pages.hidden_page = !pages.hidden_page;
			cx.notify();
		});
		let toggle_row_list = cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| {
			pages.row_list = !pages.row_list;
			cx.notify();
		});
		let toggle_sheet = cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| {
			pages.sheet = !pages.sheet;
			cx.notify();
		});
		let slide_sheet =
			cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| pages.slide_sheet(cx));
		let leave = |_: &ClickEvent, window: &mut Window, _: &mut App| window.finish_activity();
		let toggle_veiled_page = cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| {
			pages.veiled.open = !pages.veiled.open;
			if pages.veiled.open {
				pages.veiled.veil.update(cx, |veil, cx| veil.set(0., cx));
			}
			cx.notify();
		});
		let veil = cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| pages.move_veil(1., cx));
		let unveil = cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| pages.move_veil(0., cx));
		let toggle_card =
			cx.listener(|pages: &mut Self, _: &ClickEvent, _, cx| pages.toggle_card(cx));
		div()
			.flex()
			.flex_wrap()
			.gap(px(8.))
			.child(button("open", "Open page").on_click(open_page))
			.child(button("guard", "Guard").on_click(toggle_guard))
			.child(button("hidden", "Hidden page").on_click(toggle_hidden_page))
			.child(button("row-list", "Row list").on_click(toggle_row_list))
			.child(button("sheet-button", "Sheet").on_click(toggle_sheet))
			.child(button("slide-sheet", "Slide sheet").on_click(slide_sheet))
			.child(button("leave", "Leave").on_click(leave))
			.child(button("veiled-page", "Veiled page").on_click(toggle_veiled_page))
			.child(button("veil", "Veil").on_click(veil))
			.child(button("unveil", "Unveil").on_click(unveil))
			.child(button("card-button", "Card").on_click(toggle_card))
	}

	fn slide_sheet(&mut self, cx: &mut Context<Self>) {
		let slid = self
			.slid
			.update(cx, |slid, cx| slid.animate_to(1., slide(), cx));
		cx.spawn(async move |pages, cx| {
			if let Settled::Completed(_) = slid.await {
				// Nothing is changed once the window is gone.
				pages.update(cx, Self::close_sheet).ok();
			}
		})
		.detach();
	}

	fn close_sheet(&mut self, cx: &mut Context<Self>) {
		self.sheet = false;
		self.slid.update(cx, |slid, cx| slid.set(0., cx));
		cx.notify();
	}

	fn card(slid: &Entity<DrivenValue>, cx: &mut Context<Self>) -> Stateful<Div> {
		let close = cx.listener(|pages: &mut Self, event: &BackEvent, _, cx| {
			if !event.settled {
				pages.last_back = format!("card {}", how(*event)).into();
				pages.slide_card_off(cx);
			} else if let Some(slid) = pages.card.take() {
				pages.last_back = format!("card settled at {:.2}", slid.read(cx).number()).into();
			}
			cx.notify();
		});
		div()
			.id("card")
			.p(px(8.))
			.bg(rgb(PAGE))
			.child("Card that slides in")
			.on_back(close)
			.back_value(slid)
			.bind(
				slid,
				Bound::translate_x([(-1., relative(-1.)), (1., relative(1.))]),
			)
	}

	fn toggle_card(&mut self, cx: &mut Context<Self>) {
		if self.card.take().is_none() {
			let slid = cx.new(|cx| DrivenValue::back(slide(), cx));
			slid.update(cx, |slid, cx| {
				slid.set(1., cx);
				slid.animate_to(0., push(), cx).detach();
			});
			self.card = Some(slid);
		}
		cx.notify();
	}

	fn slide_card_off(&mut self, cx: &mut Context<Self>) {
		let Some(slid) = &self.card else {
			return;
		};
		let slid = slid.update(cx, |slid, cx| slid.animate_to(1., slide(), cx));
		cx.spawn(async move |pages, cx| {
			if let Settled::Completed(_) = slid.await {
				// Nothing is changed once the window is gone.
				pages
					.update(cx, |pages, cx| {
						pages.card = None;
						cx.notify();
					})
					.ok();
			}
		})
		.detach();
	}
}

impl Render for Pages {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let guard = cx.listener(|pages: &mut Self, event: &BackEvent, window, cx| {
			if pages.guard == Guard::Asked {
				window.finish_activity();
			} else {
				pages.guard = Guard::Asked;
				pages.last_back = format!("guard {}", how(*event)).into();
				cx.notify();
			}
		});
		let guard_line = match self.guard {
			Guard::Off => "Guard: off",
			Guard::On => "Guard: on",
			Guard::Asked => "Guard: back again leaves",
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(black())
			.when(self.guard != Guard::Off, |root| root.on_back(guard))
			.child(format!("Pages: {}", self.open))
			.child(format!("Last back: {}", self.last_back))
			.child(guard_line)
			.child(line("Hidden page", self.hidden_page))
			.child(line("Row list", self.row_list))
			.child(line("Sheet", self.sheet))
			.child(format!("Slid: {:.2}", self.slid.read(cx).number()))
			.child(line("Veiled page", self.veiled.open))
			.child(line("Card", self.card.is_some()))
			.child(Self::buttons(cx))
			.when(self.row_list, |root| {
				let rows = cx.processor(|_, rows, _, cx| back_rows("Row", rows, cx));
				root.child(uniform_list("rows", 20, rows).h(px(96.)))
			})
			.children((1..=self.open).map(|page| {
				let close = cx.listener(move |pages: &mut Self, event: &BackEvent, _, cx| {
					pages.open = page - 1;
					pages.last_back = format!("page {page} {}", how(*event)).into();
					cx.notify();
				});
				div()
					.id(("page", page))
					.p(px(8.))
					.bg(rgb(PAGE))
					.child(format!("Page {page}"))
					.on_back(close)
			}))
			.when(self.hidden_page, |root| {
				let took = cx.listener(|pages: &mut Self, _: &BackEvent, _, cx| {
					pages.last_back = "hidden page".into();
					cx.notify();
				});
				let rows = cx.processor(|_, rows, _, cx| back_rows("Hidden row", rows, cx));
				root.child(
					div()
						.invisible()
						.child("Hidden")
						.child(uniform_list("hidden rows", 2, rows).h(px(96.)))
						.on_back(took),
				)
			})
			.when(self.veiled.open, |root| root.child(self.veiled_page(cx)))
			.when(self.sheet, |root| root.child(self.sheet(cx)))
			.when_some(self.card.as_ref(), |root, slid| {
				root.child(Self::card(slid, cx))
			})
	}
}

fn back_rows(
	label: &'static str, rows: Range<usize>, cx: &mut Context<Pages>,
) -> Vec<Stateful<Div>> {
	let row = |row: usize| {
		let took = cx.listener(move |pages: &mut Pages, event: &BackEvent, _, cx| {
			pages.last_back = format!("{label} {row} {}", how(*event)).into();
			cx.notify();
		});
		div()
			.id((label, row))
			.h(px(ROW_HEIGHT))
			.child(format!("{label} {row}"))
			.on_back(took)
	};
	rows.map(row).collect()
}

fn line(what: &str, open: bool) -> String {
	format!("{what}: {}", if open { "open" } else { "closed" })
}

fn slide() -> Timing {
	Timing::tween(SLIDE, CubicBezier::EASE_OUT)
}

fn push() -> Timing {
	Timing::tween(PUSH, CubicBezier::EASE_OUT)
}

fn how(event: BackEvent) -> &'static str {
	if event.settled {
		"settled"
	} else if event.gesture {
		"gesture"
	} else {
		"at once"
	}
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div().id(id).p(px(8.)).bg(rgb(GREEN)).child(label)
}

/// Opens the app's window, with no page, sheet or card open, the guard off and the veil at 0.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Pages>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Pages {
			open: 0,
			guard: Guard::Off,
			hidden_page: false,
			row_list: false,
			sheet: false,
			slid: cx.new(|cx| DrivenValue::back(slide(), cx)),
			last_back: "none".into(),
			veiled: VeiledPage {
				open: false,
				slid: cx.new(|cx| DrivenValue::back(slide(), cx)),
				veil: cx.new(|cx| DrivenValue::free(0., cx)),
			},
			card: None,
		})
	})
}
