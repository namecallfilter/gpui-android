//! Exercises desktop and tablet keyboard/pointer features: `tab_group`/`tab_index`/`tab_stop`
//! focus traversal across buttons, inputs, `uniform_list`, and scroll containers, programmatic
//! `focus_next`/`focus_prev`, scoped and multi-chord `KeyBinding` actions, raw `on_key_down`, and
//! hover and `focus_visible` styles, and the mouse pointer's icon.

use gpui::android::{SafeAreaElement, TextInput, TextInputState, text_input};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Entity, KeyBinding, KeyDownEvent, Result, Stateful, Window,
	WindowHandle, WindowOptions, actions, div, px, rgb, uniform_list, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

actions!(mail, [Archive, Discard, Send]);

const FILES: [&str; 2] = ["File 1", "File 2"];
const DRAFTS: [&str; 5] = ["Draft 1", "Draft 2", "Draft 3", "Draft 4", "Draft 5"];
const LOCKED_DRAFT: usize = 1;

/// The app's one screen.
#[derive(Debug)]
pub struct Mail {
	note: Entity<TextInputState>,
	status: String,
	says_keys: bool,
	shows_help: bool,
}

impl Mail {
	fn say(&mut self, status: impl Into<String>, cx: &mut Context<Self>) {
		self.status = status.into();
		cx.notify();
	}
}

impl Render for Mail {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let buttons = row()
			.tab_group()
			.tab_index(1)
			.tab_stop(false)
			.child(
				item("Send")
					.tab_index(0)
					.on_click(|_, window, cx| window.dispatch_action(Box::new(Send), cx)),
			)
			.child(
				item("Discard")
					.tab_index(0)
					.on_click(|_, window, cx| window.dispatch_action(Box::new(Discard), cx)),
			)
			.child(
				item("Help")
					.on_click(|_, _, _| {})
					.tab_stop(false)
					.on_hover(cx.listener(|mail, hovered: &bool, _, cx| {
						mail.shows_help = *hovered;
						cx.notify();
					})),
			);
		let fields = row()
			.child(item("To").tab_index(0))
			.child(item("Subject").tab_index(0).cursor_text());
		let files = uniform_list("files", FILES.len(), |range, _, _| {
			let file = |name: &&'static str| row().child(item(name).tab_index(0));
			FILES[range].iter().map(file).collect()
		});
		let drafts = DRAFTS.iter().enumerate().map(|(at, name)| {
			let archive = cx.listener(move |mail, _: &Archive, _, cx| {
				mail.say(format!("Archived {name}"), cx);
			});
			let draft = item(name).tab_index(0);
			let draft = draft.key_context("Draft").on_action(archive);
			draft.when(at == LOCKED_DRAFT, |draft| draft.tab_stop(false))
		});
		let drafts = div()
			.id("drafts")
			.flex()
			.flex_col()
			.items_start()
			.gap_2()
			.h(px(160.))
			.overflow_y_scroll()
			.cursor_grab()
			.children(drafts);
		let moves = row()
			.child(
				item("Next stop")
					.tab_stop(false)
					.on_click(|_, window, cx| window.focus_next(cx)),
			)
			.child(
				item("Previous stop")
					.tab_stop(false)
					.on_click(|_, window, cx| window.focus_prev(cx)),
			)
			.child(
				item("Say keys")
					.tab_stop(false)
					.on_click(cx.listener(|mail, _, _, cx| {
						mail.says_keys = !mail.says_keys;
						let status = if mail.says_keys {
							"Saying keys"
						} else {
							"Not saying keys"
						};
						mail.say(status, cx);
					})),
			);
		let says_key = cx.listener(|mail, event: &KeyDownEvent, _, cx| {
			mail.say(
				format!("Key {}", event.keystroke.unparse(cx.platform_info().os)),
				cx,
			);
		});
		div()
			.flex()
			.flex_col()
			.gap_4()
			.size_full()
			.safe_area_padding()
			.p_4()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.on_action(cx.listener(|mail, _: &Send, _, cx| mail.say("Sent", cx)))
			.on_action(cx.listener(|mail, _: &Discard, _, cx| mail.say("Discarded", cx)))
			.when(self.says_keys, |screen| screen.on_key_down(says_key))
			.child(buttons)
			.when(self.shows_help, |screen| {
				screen.child("Ctrl+Enter sends, Ctrl+K Ctrl+D discards, X archives a draft")
			})
			.child(fields)
			.child(files.flex_none().h(px(112.)))
			.child(drafts)
			.child(moves)
			.child(note(&self.note))
			.child(self.status.clone())
	}
}

fn row() -> Div {
	div().flex().gap_2()
}

fn note(state: &Entity<TextInputState>) -> TextInput {
	text_input(state)
		.bg(rgb(0x3b_3d44))
		.tab_stop(false)
		.cursor_crosshair()
}

fn item(label: &'static str) -> Stateful<Div> {
	div()
		.id(label)
		.flex_none()
		.p_3()
		.bg(rgb(0x3b_3d44))
		.hover(|style| style.bg(rgb(0x52_555d)))
		.focus_visible(|style| style.bg(rgb(0x6d_6f78)))
		.cursor_pointer()
		.child(label)
}

/// Opens the app's window, with nothing focused.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Mail>> {
	cx.bind_keys([
		KeyBinding::new("ctrl-enter", Send, None),
		KeyBinding::new("ctrl-k ctrl-d", Discard, None),
		KeyBinding::new("x", Archive, Some("Draft")),
	]);
	cx.open_window(WindowOptions::default(), |_, cx| {
		let note = cx.new(TextInputState::new);
		cx.new(|_| Mail {
			note,
			status: "Not sent".to_owned(),
			says_keys: false,
			shows_help: false,
		})
	})
}
