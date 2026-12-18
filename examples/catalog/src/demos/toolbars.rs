use gpui::android::{
	BackHandlingElement, DrivenValue, SafeAreaElement, Sides, StyledExt, WindowExt,
};
use gpui::components::{
	Button, FlexibleBottomAppBar, FloatingActionButton, FloatingToolbar,
	FloatingToolbarExitDirection, IconButton, ListItem, Switch,
};
use gpui::material_symbols::{self as symbols, Symbol};
use gpui::prelude::*;
use gpui::{AnyView, App, Axis, Entity, ScrollHandle, SharedString, Window, div, px};

use crate::ui::Ui;

const ACTIONS: [(&str, Symbol); 4] = [
	("Bold", symbols::EDIT),
	("Attach", symbols::ATTACH_FILE),
	("Photo", symbols::IMAGE),
	("Link", symbols::LINK),
];

const OFFSET: f32 = 16.;

const FLOATING_EXIT: f32 = 64. + OFFSET;

const DOCKED_HEIGHT: f32 = 64.;

pub(crate) fn view(window: &mut Window, cx: &mut App) -> AnyView {
	let docked_exit = DOCKED_HEIGHT + f32::from(window.safe_area_insets().bottom);
	cx.new(|cx| {
		let list = ScrollHandle::new();
		let screen = ScrollHandle::new();
		Toolbars {
			expanded: true,
			vibrant: false,
			docked: false,
			heard: None,
			floating_exit: cx.new(|cx| {
				DrivenValue::scroll_movement(&list, Axis::Vertical, 0.0..=FLOATING_EXIT, cx)
			}),
			docked_exit: cx.new(|cx| {
				DrivenValue::scroll_movement(&screen, Axis::Vertical, 0.0..=docked_exit, cx)
			}),
			list,
			screen,
		}
	})
	.into()
}

struct Toolbars {
	expanded: bool,
	vibrant: bool,
	docked: bool,
	heard: Option<SharedString>,
	list: ScrollHandle,
	floating_exit: Entity<DrivenValue>,
	screen: ScrollHandle,
	docked_exit: Entity<DrivenValue>,
}

impl Toolbars {
	fn actions(cx: &Context<Self>) -> [IconButton; ACTIONS.len()] {
		ACTIONS.map(|(label, icon)| {
			IconButton::standard(label, label, icon.svg()).on_click(cx.listener(
				move |toolbars, _, _, cx| {
					toolbars.heard = Some(label.into());
					cx.notify();
				},
			))
		})
	}

	fn fab(id: &'static str, cx: &Context<Self>) -> FloatingActionButton {
		FloatingActionButton::new(id, "Compose", symbols::ADD.svg()).on_click(cx.listener(
			|toolbars, _, _, cx| {
				toolbars.heard = Some("Compose".into());
				cx.notify();
			},
		))
	}

	fn show_docked(&mut self, docked: bool, cx: &mut Context<Self>) {
		self.docked = docked;
		cx.notify();
	}

	fn floating(&self, ui: &Ui, cx: &Context<Self>) -> impl IntoElement {
		let toolbar = FloatingToolbar::horizontal("floating")
			.expanded(self.expanded)
			.when(self.vibrant, FloatingToolbar::vibrant)
			.items(Self::actions(cx))
			.fab(Self::fab("floating fab", cx))
			.exit_always(&self.floating_exit, FloatingToolbarExitDirection::Bottom);
		ui.frame(px(320.))
			.child(
				div()
					.id("list")
					.size_full()
					.overflow_y_scroll()
					.track_scroll(&self.list)
					.children(ui.rows(12)),
			)
			.child(
				div()
					.absolute()
					.left_0()
					.right_0()
					.bottom(px(OFFSET))
					.flex()
					.justify_center()
					.child(toolbar),
			)
	}

	fn docked_screen(&self, ui: &Ui, cx: &Context<Self>) -> impl IntoElement {
		let bar = FlexibleBottomAppBar::new()
			.when(self.vibrant, FlexibleBottomAppBar::vibrant)
			.item(
				IconButton::standard("close", "Close", symbols::ARROW_BACK.svg().auto_mirrored())
					.on_click(cx.listener(|toolbars, _, _, cx| toolbars.show_docked(false, cx))),
			)
			.items(Self::actions(cx))
			.exit_always(&self.docked_exit);
		ui.full_screen()
			.on_back(cx.listener(|toolbars, _, _, cx| toolbars.show_docked(false, cx)))
			.child(
				div()
					.size_full()
					.flex()
					.flex_col()
					.child(
						div()
							.id("screen")
							.flex_1()
							.min_h_0()
							.overflow_y_scroll()
							.track_scroll(&self.screen)
							.safe_area_padding_at(Sides::TOP)
							.children(ui.rows(24)),
					)
					.child(bar),
			)
	}
}

impl Render for Toolbars {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let switch =
			|id: &'static str, label: &'static str, checked: bool, set: fn(&mut Self, bool)| {
				ListItem::toggleable(id, label, checked)
					.trailing(Switch::new(label, label, checked))
					.on_change(cx.listener(move |toolbars, checked: &bool, _, cx| {
						set(toolbars, *checked);
						cx.notify();
					}))
			};
		let vertical = FloatingToolbar::vertical("vertical")
			.expanded(self.expanded)
			.when(!self.vibrant, FloatingToolbar::vibrant)
			.items(Self::actions(cx).into_iter().take(3))
			.fab(Self::fab("vertical fab", cx));
		let heard = self.heard.as_ref().map_or_else(
			|| "Tap an action".to_owned(),
			|action| format!("Tapped {action}"),
		);
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(
				div()
					.flex()
					.flex_col()
					.mx(px(-16.))
					.child(switch(
						"expanded",
						"Expanded",
						self.expanded,
						|toolbars, on| toolbars.expanded = on,
					))
					.child(switch(
						"vibrant",
						"Vibrant colors",
						self.vibrant,
						|toolbars, on| toolbars.vibrant = on,
					)),
			)
			.child(
				ui.sample(
					"Floating",
					"Floats over content, and leaves as the content scrolls up.",
					div()
						.flex()
						.flex_col()
						.gap_y(px(12.))
						.child(self.floating(&ui, cx))
						.child(ui.status(heard)),
				),
			)
			.child(
				ui.sample(
					"Vertical",
					"A vertical toolbar beside its content, in the other color style.",
					div()
						.flex()
						.items_center()
						.gap_x(px(16.))
						.child(Ui::full_width().flex_1().min_w_0().children(ui.rows(3)))
						.child(vertical),
				),
			)
			.child(
				ui.sample(
					"Docked",
					"Spans the bottom of a screen, over the system's navigation.",
					div().flex().child(
						Button::tonal("docked", "Open screen")
							.icon(symbols::OPEN_IN_NEW.svg())
							.on_click(
								cx.listener(|toolbars, _, _, cx| toolbars.show_docked(true, cx)),
							),
					),
				),
			)
			.when(self.docked, |column| {
				column.child(self.docked_screen(&ui, cx))
			})
	}
}
