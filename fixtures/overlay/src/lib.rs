//! Exercises `overlay` windows: a modal dialog with scrim, focus/back/outside-click handling,
//! keyboard avoidance, and scale transitions; anchored menus in scroll/list containers and near
//! screen edges with margin clamping and group focus; a non-modal snackbar with outside-touch
//! pass-through, stacked above the dialog by its z-index; a box's overlay that a button raises
//! above the snackbar; a picker that traps focus and blocks nothing, as wide as its button and
//! moved off it, and a shield that blocks what is beneath it and traps no focus; and
//! visibility-coupled nested overlays.

use std::ops::Range;
use std::time::Duration;

use gpui::android::{
	AnchorAlign, AnchorSide, Animated, BackHandlingElement, CubicBezier, DismissEvent,
	FrameElement, FrameHandle, GroupFocusElement, KeyboardAvoidingElement, OverlayBehavior,
	SafeAreaElement, StyledExt, TextInputState, Timing, TransitionElement, overlay, text_input,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, ClickEvent, Div, Entity, MouseButton, Result, SharedString,
	Stateful, Window, WindowHandle, WindowOptions, black, div, px, rgb, rgba, uniform_list, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GREEN: u32 = 0x30_a050;
const PAGE: u32 = 0xdd_e4ee;
const FIELD: u32 = 0xc8_d0dc;
const SCRIM: u32 = 0x0000_0080;
const DIALOG_SCALING: Duration = Duration::from_millis(500);
const ROWS: u32 = 20;
const MENU_ROW: u32 = 2;
const LIST_ROWS: usize = 5;
const LIST_MENU_ROW: usize = 1;
const PICKER_ALONG: f32 = 8.;
const PICKER_AWAY: f32 = 4.;
const PLACEMENTS: [(AnchorSide, AnchorAlign, &str); 4] = [
	(AnchorSide::Bottom, AnchorAlign::Start, "bottom start"),
	(AnchorSide::Right, AnchorAlign::Center, "right center"),
	(AnchorSide::Top, AnchorAlign::End, "top end"),
	(AnchorSide::Left, AnchorAlign::Start, "left start"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
	Dialog,
	Menu,
	Snackbar,
	Box,
	ListMenu,
	LowMenu,
	Picker,
	Shield,
}

/// The app's one screen.
pub struct Screen {
	name: Entity<TextInputState>,
	note: Entity<TextInputState>,
	open: Vec<Part>,
	closed_by: SharedString,
	picked: u32,
	beneath: u32,
	pressed_beneath: u32,
	box_overlay_pressed: u32,
	box_raised: bool,
	outside_snackbar: u32,
	placement: usize,
	picker_button: FrameHandle,
}

impl Render for Screen {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let toggle = |part: Part| {
			cx.listener(move |screen: &mut Self, _: &ClickEvent, _, cx| screen.toggle(part, cx))
		};
		let list_rows =
			cx.processor(|screen: &mut Self, rows: Range<usize>, _, cx| screen.list_rows(rows, cx));
		let placed = if self.is_open(Part::ListMenu) {
			PLACEMENTS[self.placement].2
		} else {
			"closed"
		};
		let count_box_overlay_pressed = cx.listener(|screen: &mut Self, _, _, cx| {
			screen.box_overlay_pressed += 1;
			cx.notify();
		});
		let note = self.note.read(cx).text().clone();
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(black())
			.child(format!("Dialog: {}", self.open_or_closed(Part::Dialog)))
			.child(format!("Closed by: {}", self.closed_by))
			.child(format!("Menu: {}", self.open_or_closed(Part::Menu)))
			.child(format!("Picked: {}", self.picked))
			.child(format!("Note: {note}"))
			.child(text_input(&self.name).hint("Name").p(px(8.)).bg(rgb(FIELD)))
			.child(
				div()
					.flex()
					.gap_x(px(8.))
					.child(button("dialog", "Open dialog").on_click(toggle(Part::Dialog)))
					.child(button("snackbar", "Snackbar").on_click(toggle(Part::Snackbar)))
					.child(button("box", "Box").on_click(toggle(Part::Box))),
			)
			.child(
				div()
					.id("rows")
					.overflow_y_scroll()
					.h(px(120.))
					.bg(rgb(PAGE))
					.children((1..=ROWS).map(|row| self.row(row, cx))),
			)
			.child(
				div()
					.when(!self.is_open(Part::Box), Styled::invisible)
					.child("Box")
					.child(format!("Box overlay pressed: {}", self.box_overlay_pressed))
					.child(
						overlay()
							.z_index(if self.box_raised { 2 } else { 0 })
							.safe_area_padding()
							.p(px(16.))
							.flex()
							.flex_col()
							.items_end()
							.child(
								div()
									.p(px(8.))
									.bg(rgb(GREEN))
									.on_mouse_down(MouseButton::Left, count_box_overlay_pressed)
									.child("Box overlay"),
							),
					),
			)
			.child(format!("List menu: {placed}"))
			.child(
				uniform_list("list", LIST_ROWS, list_rows)
					.h(px(100.))
					.bg(rgb(PAGE)),
			)
			.child(self.beneath(cx))
			.child(format!("Pressed beneath: {}", self.pressed_beneath))
			.child(format!("Outside the snackbar: {}", self.outside_snackbar))
			.child(format!("Picker: {}", self.open_or_closed(Part::Picker)))
			.child(format!("Shield: {}", self.open_or_closed(Part::Shield)))
			.child(self.bottom_buttons(cx))
			.child(overlay().modal().invisible())
			.when(self.is_open(Part::Shield), |screen| {
				screen.child(shield(cx))
			})
			.when(self.is_open(Part::Snackbar), |screen| {
				screen.child(snackbar(cx))
			})
			.when(self.is_open(Part::Dialog), |screen| {
				screen.child(self.dialog(cx))
			})
	}
}

impl Screen {
	fn is_open(&self, part: Part) -> bool {
		self.open.contains(&part)
	}

	fn open_or_closed(&self, part: Part) -> &'static str {
		if self.is_open(part) { "open" } else { "closed" }
	}

	fn toggle(&mut self, part: Part, cx: &mut Context<Self>) {
		if self.is_open(part) {
			self.shut(part, cx);
		} else {
			self.open.push(part);
			cx.notify();
		}
	}

	fn shut(&mut self, part: Part, cx: &mut Context<Self>) {
		if part == Part::ListMenu {
			self.placement = (self.placement + 1) % PLACEMENTS.len();
		}
		self.open.retain(|&open| open != part);
		cx.notify();
	}

	fn list_rows(&self, rows: Range<usize>, cx: &mut Context<Self>) -> Vec<Div> {
		rows.map(|row| {
			let row_box = div()
				.w_full()
				.h(px(48.))
				.flex()
				.items_center()
				.justify_center();
			if row != LIST_MENU_ROW {
				return row_box.child(format!("List row {row}"));
			}
			let toggle = cx.listener(|screen: &mut Self, _: &ClickEvent, _, cx| {
				screen.toggle(Part::ListMenu, cx);
			});
			let menu = self.is_open(Part::ListMenu).then(|| self.list_menu(cx));
			row_box.child(
				button("list menu", "List menu")
					.translate_x(px(8.))
					.on_click(toggle)
					.children(menu),
			)
		})
		.collect()
	}

	fn list_menu(&self, cx: &Context<Self>) -> AnyElement {
		let (side, align, _) = PLACEMENTS[self.placement];
		let close = cx.listener(|screen: &mut Self, _, _, cx| screen.shut(Part::ListMenu, cx));
		overlay()
			.anchor(side, align)
			.p(px(8.))
			.on_back(close)
			.child(
				div()
					.w(px(128.))
					.p(px(4.))
					.child(div().p(px(12.)).bg(rgb(GREEN)).child("List menu item")),
			)
			.into_any_element()
	}

	fn row(&self, row: u32, cx: &mut Context<Self>) -> Div {
		let row_box = div().h(px(48.)).px(px(16.)).flex().items_center();
		if row != MENU_ROW {
			return row_box.child(format!("Row {row}"));
		}
		let toggle =
			cx.listener(|screen: &mut Self, _: &ClickEvent, _, cx| screen.toggle(Part::Menu, cx));
		let menu = self.is_open(Part::Menu).then(|| menu(cx));
		row_box.child(button("menu", "Menu").on_click(toggle).children(menu))
	}

	fn bottom_buttons(&self, cx: &mut Context<Self>) -> Div {
		let toggle = |part: Part| {
			cx.listener(move |screen: &mut Self, _: &ClickEvent, _, cx| screen.toggle(part, cx))
		};
		let raise_box = cx.listener(|screen: &mut Self, _: &ClickEvent, _, cx| {
			screen.box_raised = !screen.box_raised;
			cx.notify();
		});
		let raise_label = if self.box_raised {
			"Lower box"
		} else {
			"Raise box"
		};
		div()
			.flex()
			.gap_x(px(8.))
			.justify_end()
			.child(button("raise", raise_label).on_click(raise_box))
			.child(
				button("picker", "Picker")
					.track_frame(&self.picker_button)
					.on_click(toggle(Part::Picker))
					.children(
						self.is_open(Part::Picker)
							.then(|| picker(self.picker_button, cx)),
					),
			)
			.child(button("shield", "Shield").on_click(toggle(Part::Shield)))
			.child(
				button("low menu", "Low menu")
					.on_click(toggle(Part::LowMenu))
					.children(self.is_open(Part::LowMenu).then(|| low_menu(cx))),
			)
	}

	fn beneath(&self, cx: &mut Context<Self>) -> Stateful<Div> {
		let count = cx.listener(|screen: &mut Self, _: &ClickEvent, _, cx| {
			screen.beneath += 1;
			cx.notify();
		});
		let count_pressed = cx.listener(|screen: &mut Self, _, _, cx| {
			screen.pressed_beneath += 1;
			cx.notify();
		});
		div()
			.id("beneath")
			.flex_1()
			.p(px(8.))
			.bg(rgb(PAGE))
			.on_click(count)
			.on_mouse_down(MouseButton::Left, count_pressed)
			.child(format!("Beneath: {}", self.beneath))
	}

	fn dialog(&self, cx: &mut Context<Self>) -> AnyElement {
		let close =
			cx.listener(|screen: &mut Self, _: &ClickEvent, _, cx| screen.close("close", cx));
		let dismissed = cx.listener(|screen: &mut Self, dismissal: &DismissEvent, _, cx| {
			let how = match dismissal {
				DismissEvent::ClickOutside => "outside",
				DismissEvent::Back => "back",
				_ => "another way",
			};
			screen.close(how, cx);
		});
		overlay()
			.behavior(
				OverlayBehavior::MODAL
					.dismiss_on_outside(true)
					.dismiss_on_back(true),
			)
			.on_dismiss(dismissed)
			.safe_area_padding()
			.avoid_keyboard()
			.p(px(16.))
			.flex()
			.flex_col()
			.justify_end()
			.bg(rgba(SCRIM))
			.transition(
				Animated::Scale,
				Timing::tween(DIALOG_SCALING, CubicBezier::LINEAR),
			)
			.entrance(|style| style.scale(0.8))
			.exit(|style| style.scale(0.8))
			.child(
				div()
					.flex()
					.flex_col()
					.gap_y(px(8.))
					.p(px(16.))
					.bg(white())
					.child("Dialog")
					.child(text_input(&self.note).hint("Note").p(px(8.)).bg(rgb(FIELD)))
					.child(button("close", "Close").on_click(close)),
			)
			.into_any_element()
	}

	fn close(&mut self, how: &'static str, cx: &mut Context<Self>) {
		self.closed_by = how.into();
		self.shut(Part::Dialog, cx);
	}
}

fn menu(cx: &Context<Screen>) -> AnyElement {
	let pick = cx.listener(|screen: &mut Screen, _: &ClickEvent, _, cx| {
		screen.picked += 1;
		screen.shut(Part::Menu, cx);
	});
	let close = cx.listener(|screen: &mut Screen, _, _, cx| screen.shut(Part::Menu, cx));
	overlay()
		.anchor(AnchorSide::Bottom, AnchorAlign::Start)
		.edge_margin(px(8.), px(48.))
		.on_back(close)
		.child(
			div()
				.id("menu item")
				.w(px(160.))
				.p(px(12.))
				.bg(rgb(GREEN))
				.on_click(pick)
				.child("Menu item"),
		)
		.into_any_element()
}

fn low_menu(cx: &Context<Screen>) -> AnyElement {
	let click = cx.listener(|screen: &mut Screen, _: &ClickEvent, _, cx| {
		screen.shut(Part::LowMenu, cx);
	});
	let back = cx.listener(|screen: &mut Screen, _, _, cx| screen.shut(Part::LowMenu, cx));
	overlay()
		.anchor(AnchorSide::Bottom, AnchorAlign::Start)
		.edge_margin(px(8.), px(48.))
		.id("low menu items")
		.group("low menu items")
		.on_click(click)
		.on_back(back)
		.child(
			div()
				.w(px(160.))
				.p(px(12.))
				.bg(rgb(GREEN))
				.group_focus("low menu items", |style| style.bg(white()))
				.child("Low menu item"),
		)
		.into_any_element()
}

fn picker(button: FrameHandle, cx: &Context<Screen>) -> AnyElement {
	let close = cx.listener(|screen: &mut Screen, _: &DismissEvent, _, cx| {
		screen.shut(Part::Picker, cx);
	});
	overlay()
		.behavior(OverlayBehavior::NONE.trap_focus(true).dismiss_on_back(true))
		.on_dismiss(close)
		.anchor(AnchorSide::Top, AnchorAlign::Start)
		.anchor_offset(px(PICKER_ALONG), px(PICKER_AWAY))
		.edge_margin(px(8.), px(8.))
		.child(
			div()
				.w_frame(button.width())
				.p(px(12.))
				.bg(rgb(GREEN))
				.child("Picker item"),
		)
		.into_any_element()
}

fn shield(cx: &Context<Screen>) -> AnyElement {
	let close = cx.listener(|screen: &mut Screen, _: &DismissEvent, _, cx| {
		screen.shut(Part::Shield, cx);
	});
	overlay()
		.behavior(
			OverlayBehavior::MODAL
				.trap_focus(false)
				.dismiss_on_outside(true),
		)
		.on_dismiss(close)
		.safe_area_padding()
		.p(px(16.))
		.child(div().p(px(16.)).bg(white()).child("Shield over the page"))
		.into_any_element()
}

fn snackbar(cx: &Context<Screen>) -> AnyElement {
	let count_outside = cx.listener(|screen: &mut Screen, _, _, cx| {
		screen.outside_snackbar += 1;
		cx.notify();
	});
	overlay()
		.z_index(1)
		.on_click_outside(count_outside)
		.safe_area_padding()
		.p(px(16.))
		.flex()
		.flex_col()
		.justify_end()
		.child(
			div()
				.p(px(16.))
				.bg(rgb(0x1e_1f22))
				.text_color(white())
				.child("Snackbar message"),
		)
		.into_any_element()
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div().id(id).p(px(8.)).bg(rgb(GREEN)).child(label)
}

/// Opens the app's window, with nothing open and the box hidden.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		let picker_button = FrameHandle::new(cx);
		cx.new(|cx| Screen {
			name: cx.new(TextInputState::new),
			note: cx.new(TextInputState::new),
			open: Vec::new(),
			closed_by: "none".into(),
			picked: 0,
			beneath: 0,
			pressed_beneath: 0,
			box_overlay_pressed: 0,
			box_raised: false,
			outside_snackbar: 0,
			placement: 0,
			picker_button,
		})
	})
}
