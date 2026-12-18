use gpui::android::{Animated, StyledExt, TransitionElement};
use gpui::components::{
	Button, DismissRequest, DropdownMenu, DropdownMenuItem, SplitButton, Theme,
};
use gpui::material_symbols::{self as symbols, Symbol};
use gpui::prelude::*;
use gpui::{AnyView, App, ElementId, ReadGlobal, SharedString, Window, div, px};

use crate::ui::Ui;

type Kind = fn(ElementId, SharedString) -> Button;

const SPLITS: [(&str, Kind, Option<Symbol>, [&str; 3]); 4] = [
	("Save", Button::filled, Some(symbols::SAVE), [
		"Save as",
		"Save a copy",
		"Export",
	]),
	("Share", Button::tonal, Some(symbols::SHARE), [
		"Copy link",
		"Email",
		"Message",
	]),
	("Reply", Button::elevated, None, [
		"Reply all",
		"Forward",
		"Quote",
	]),
	("Archive", Button::outlined, None, [
		"Move to", "Snooze", "Mute",
	]),
];

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| SplitButtons {
		open: None,
		picked: None,
	})
	.into()
}

struct SplitButtons {
	open: Option<usize>,
	picked: Option<SharedString>,
}

impl SplitButtons {
	fn pick(&mut self, action: impl Into<SharedString>, cx: &mut Context<Self>) {
		self.picked = Some(action.into());
		self.open = None;
		cx.notify();
	}
}

impl Render for SplitButtons {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let motion = Theme::global(cx).motion.default_effects;
		let splits = SPLITS
			.iter()
			.enumerate()
			.map(|(index, &(label, kind, icon, related))| {
				let open = self.open == Some(index);
				let leading = kind(label.into(), label.into())
					.when_some(icon, |button, icon| button.icon(icon.svg()))
					.on_click(cx.listener(move |splits, _, _, cx| splits.pick(label, cx)));
				let arrow = symbols::KEYBOARD_ARROW_DOWN
					.svg()
					.rotate(if open { 180. } else { 0. })
					.transition(Animated::Rotation, motion);
				let split = SplitButton::new(leading, format!("More {label} options"), arrow, open)
					.on_change(cx.listener(move |splits, open: &bool, _, cx| {
						splits.open = open.then_some(index);
						cx.notify();
					}));
				let items = related.map(|action| {
					DropdownMenuItem::new(action, action)
						.on_click(cx.listener(move |splits, _, _, cx| splits.pick(action, cx)))
				});
				let dismiss = cx.listener(|splits, _: &DismissRequest, _, cx| {
					splits.open = None;
					cx.notify();
				});
				div().child(split).when(open, |anchor| {
					anchor.child(DropdownMenu::new(("menu", index), dismiss).children(items))
				})
			});
		let picked = match &self.picked {
			Some(action) => format!("Picked {action}"),
			None => "Pick an action".to_owned(),
		};
		ui.sample(
			"Split buttons",
			"The leading button acts at once; the trailing one opens a menu of related actions, and turns its arrow while it is open.",
			div()
				.flex()
				.flex_col()
				.items_start()
				.gap_y(px(12.))
				.children(splits)
				.child(ui.status(picked)),
		)
	}
}
