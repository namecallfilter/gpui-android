use std::collections::BTreeSet;

use gpui::android::{AccessibleElement, ClickSource, Role};
use gpui::prelude::*;
use gpui::{
	ClickEvent, FocusHandle, FocusOutEvent, KeyDownEvent, MouseDownEvent, Subscription, Window,
	div, px, rgb,
};

use crate::{BLUE, TRACK};

const EXTRAS: [&str; 3] = ["Milk", "Honey", "Lemon"];

/// A menu of what goes in the tea, whose rows are under it while it is open. A tap adds a row or
/// takes it away, and a click picks it alone unless Ctrl is held, as in a list on a desktop. The
/// menu closes as a finger comes down elsewhere, as a keyboard moves on from it and on Escape,
/// after which a keyboard goes on from the menu.
#[derive(Debug)]
pub struct ExtrasMenu {
	chosen: BTreeSet<usize>,
	open: bool,
	menu: FocusHandle,
	rows: [FocusHandle; EXTRAS.len()],
	_focus: [Subscription; 2],
}

impl ExtrasMenu {
	pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let menu = cx.focus_handle();
		let focus = [
			cx.on_focus_out(&menu, window, |menu, _: FocusOutEvent, _, cx| {
				menu.close(cx);
			}),
			cx.on_focus_lost(window, |menu, window, cx| {
				if window.focus_lost_restore_target(cx).as_ref() == Some(&menu.menu) {
					menu.menu.focus(window, cx);
				}
			}),
		];
		Self {
			chosen: BTreeSet::new(),
			open: false,
			menu,
			rows: EXTRAS.map(|_| cx.focus_handle()),
			_focus: focus,
		}
	}

	fn close(&mut self, cx: &mut Context<Self>) {
		if self.open {
			self.open = false;
			cx.notify();
		}
	}

	fn choose(&mut self, extra: usize, click: &ClickEvent, cx: &mut Context<Self>) {
		if click.source() == ClickSource::Mouse && !click.modifiers().control {
			self.chosen = BTreeSet::from([extra]);
		} else if !self.chosen.remove(&extra) {
			self.chosen.insert(extra);
		}
		cx.notify();
	}
}

impl Render for ExtrasMenu {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let chosen: Vec<_> = self.chosen.iter().map(|&extra| EXTRAS[extra]).collect();
		let chosen = if chosen.is_empty() {
			"none".to_owned()
		} else {
			chosen.join(", ")
		};
		let menu = div()
			.id("extras")
			.test_tag("extras")
			.track_focus(&self.menu)
			.p_2()
			.rounded_lg()
			.border_1()
			.border_color(rgb(TRACK))
			.focus(|menu| menu.border_color(rgb(BLUE)))
			.accessibility(|a| a.role(Role::Button).expanded(self.open))
			.on_click(cx.listener(|menu, _: &ClickEvent, _, cx| {
				menu.open = !menu.open;
				cx.notify();
			}))
			.child(format!("Extras: {chosen}"));
		if !self.open {
			return menu;
		}
		menu.on_mouse_down_out(cx.listener(|menu, _: &MouseDownEvent, _, cx| menu.close(cx)))
			.on_key_down(cx.listener(|menu, event: &KeyDownEvent, _, cx| {
				if event.keystroke.key == "escape" {
					cx.stop_propagation();
					menu.close(cx);
				}
			}))
			.children(
				EXTRAS
					.iter()
					.zip(&self.rows)
					.enumerate()
					.map(|(extra, (&name, row))| {
						let chosen = self.chosen.contains(&extra);
						div()
							.id(extra)
							.test_tag(format!("extra-{extra}"))
							.track_focus(row)
							.mt(px(4.))
							.p_2()
							.rounded_md()
							.when(chosen, |row| row.bg(rgb(TRACK)))
							.in_focus(|row| row.text_color(rgb(BLUE)))
							.focus(|row| row.border_2().border_color(rgb(BLUE)))
							.accessibility(|a| a.role(Role::Checkbox).checked(chosen))
							.on_click(cx.listener(move |menu, click: &ClickEvent, _, cx| {
								cx.stop_propagation();
								menu.choose(extra, click, cx);
							}))
							.child(name)
					}),
			)
	}
}
