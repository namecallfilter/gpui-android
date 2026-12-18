//! Exercises `text_input` properties and focus interactions: input types, read-only and disabled
//! states, letter spacing, cursor/selection/hint and translucent text colors, programmatic
//! text/focus updates, and hiding an input via visibility, a `DrivenValue` veil, or concurrent
//! focus transfer.

use std::time::Duration;

use gpui::android::{
	Bound, CubicBezier, DrivenElement, DrivenValue, InputType, KeyboardAvoidingElement,
	SafeAreaElement, StyledExt, TextInput, TextInputState, Timing, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, Entity, Result, Stateful, Window, WindowHandle,
	WindowOptions, div, relative, rgb, rgba,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const KINDS: [InputType; 6] = [
	InputType::Text,
	InputType::Password,
	InputType::Email,
	InputType::Number,
	InputType::Phone,
	InputType::Uri,
];

/// The input's cursor color while it has the app's colors.
pub const CURSOR: u32 = 0x23_a55a;

/// The input's selection color, `0xRRGGBBAA`, while it has the app's colors.
pub const SELECTION: u32 = 0x5865_f266;

/// The input's selection color, `0xRRGGBBAA`, once "Mark" has marked it, which gives it the app's
/// other colors, so that from "Colored" it changes only the selection's color.
pub const MARK: u32 = 0xfee7_5c66;

/// The input's hint color while it has the app's colors.
pub const HINT: u32 = 0x94_9ba4;

/// The color of the app's text, which an input without colors of its own draws its cursor and
/// handles in, and its hint and selection in, fainter.
pub const TEXT: u32 = 0xdb_dee1;

/// The other input's text color, `0xRRGGBBAA`, which is translucent, so its hint and selection
/// are in it at a fraction of its own opacity.
pub const OTHER_TEXT: u32 = 0xdbde_e1cc;

/// The app's one screen.
pub struct Fields {
	code: Entity<TextInputState>,
	other: Entity<TextInputState>,
	veil: Entity<DrivenValue>,
	hidden: bool,
	settings: Settings,
}

struct Settings {
	kind: usize,
	read_only: bool,
	disabled: bool,
	colors: Colors,
}

enum Colors {
	Text,
	App,
	Marked,
}

const START: Settings = Settings {
	kind: 0,
	read_only: false,
	disabled: false,
	colors: Colors::App,
};

impl Settings {
	fn input(&self, code: &Entity<TextInputState>) -> TextInput {
		let input = text_input(code)
			.hint("Code")
			.input_type(KINDS[self.kind])
			.read_only(self.read_only)
			.disabled(self.disabled)
			.letter_spacing(relative(0.1))
			.mt_4()
			.p_2()
			.bg(rgb(0x2b_2d31));
		let selection = match self.colors {
			Colors::Text => return input,
			Colors::App => SELECTION,
			Colors::Marked => MARK,
		};
		input
			.cursor_color(rgb(CURSOR))
			.selection_color(rgba(selection))
			.hint_color(rgb(HINT))
	}
}

impl Render for Fields {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let state = self.code.read(cx);
		let focus = if state.focus_handle().is_focused(window) {
			"Focused"
		} else {
			"Not focused"
		};
		let settings = &self.settings;
		let kind = KINDS[settings.kind];
		let edits = if settings.read_only {
			"Read only"
		} else {
			"Editable"
		};
		let touches = if settings.disabled {
			"Disabled"
		} else {
			"Enabled"
		};
		let colors = match settings.colors {
			Colors::Text => "Uncolored",
			Colors::App => "Colored",
			Colors::Marked => "Colored, marked",
		};
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.avoid_keyboard()
			.p_4()
			.bg(rgb(0x1e_1f22))
			.text_color(rgb(TEXT))
			.child(format!("Code: {}", state.text()))
			.child(format!("Kind: {kind:?}, {edits}, {touches}, {colors}"))
			.child(focus)
			.child(
				div().when(self.hidden, Styled::invisible).child(
					div()
						.bind(&self.veil, Bound::hidden_at(1.))
						.child(settings.input(&self.code)),
				),
			)
			.child(
				text_input(&self.other)
					.hint("Other")
					.text_color(rgba(OTHER_TEXT))
					.mt_4()
					.p_2()
					.bg(rgb(0x2b_2d31)),
			)
			.child(Self::buttons(cx))
	}
}

impl Fields {
	fn buttons(cx: &mut Context<Self>) -> Div {
		div()
			.flex()
			.flex_wrap()
			.gap_2()
			.mt_4()
			.child(button("kind", "Kind").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, _, cx| {
					fields.settings.kind = (fields.settings.kind + 1) % KINDS.len();
					cx.notify();
				},
			)))
			.child(button("read-only", "Read only").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, _, cx| {
					fields.settings.read_only = !fields.settings.read_only;
					cx.notify();
				},
			)))
			.child(button("disabled", "Disabled").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, _, cx| {
					fields.settings.disabled = !fields.settings.disabled;
					cx.notify();
				},
			)))
			.child(button("colors", "Colors").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, _, cx| {
					fields.settings.colors = match fields.settings.colors {
						Colors::Text => Colors::App,
						Colors::App | Colors::Marked => Colors::Text,
					};
					cx.notify();
				},
			)))
			.child(button("mark", "Mark").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, _, cx| {
					fields.settings.colors = match fields.settings.colors {
						Colors::Text | Colors::App => Colors::Marked,
						Colors::Marked => Colors::App,
					};
					cx.notify();
				},
			)))
			.child(button("set-code", "Set code").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, _, cx| {
					fields
						.code
						.update(cx, |code, cx| code.replace_text("12345", cx));
				},
			)))
			.child(button("start-over", "Start over").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, window, cx| {
					fields.code.update(cx, |code, cx| code.replace_text("", cx));
					fields.veil.update(cx, |veil, cx| veil.set(0., cx));
					fields.hidden = false;
					fields.settings = START;
					window.blur(cx);
					cx.notify();
				},
			)))
			.child(button("focus", "Focus").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, window, cx| {
					let code = fields.code.read(cx).focus_handle().clone();
					code.focus(window, cx);
				},
			)))
			.child(button("hide", "Hide").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, _, cx| {
					fields.hidden = true;
					cx.notify();
				},
			)))
			.child(
				button("hide-by-value", "Hide by value").on_click(cx.listener(
					|fields: &mut Self, _: &ClickEvent, _, cx| {
						let timing = Timing::tween(Duration::from_millis(150), CubicBezier::LINEAR);
						let hidden = fields
							.veil
							.update(cx, |veil, cx| veil.animate_to(1., timing, cx));
						hidden.detach();
					},
				)),
			)
			.children(Self::buttons_that_move_focus(cx))
	}

	fn buttons_that_move_focus(cx: &mut Context<Self>) -> [Stateful<Div>; 4] {
		[
			button("hide-focus-other", "Hide and focus other").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, window, cx| {
					fields.hidden = true;
					let other = fields.other.read(cx).focus_handle().clone();
					other.focus(window, cx);
					cx.notify();
				},
			)),
			button("read-only-focus-other", "Read only and focus other").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, window, cx| {
					fields.settings.read_only = true;
					let other = fields.other.read(cx).focus_handle().clone();
					other.focus(window, cx);
					cx.notify();
				},
			)),
			button("disable-focus-other", "Disable and focus other").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, window, cx| {
					fields.settings.disabled = true;
					let other = fields.other.read(cx).focus_handle().clone();
					other.focus(window, cx);
					cx.notify();
				},
			)),
			button("disable-refocus", "Disable and refocus").on_click(cx.listener(
				|fields: &mut Self, _: &ClickEvent, window, cx| {
					fields.settings.disabled = true;
					// Focusing the handle that has focus asks nothing of the host.
					window.blur(cx);
					let code = fields.code.read(cx).focus_handle().clone();
					code.focus(window, cx);
					cx.notify();
				},
			)),
		]
	}
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.p_3()
		.bg(rgb(0x3b_3d44))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.child(label)
}

/// Opens the app's window, with an empty code in an input of text that has the app's colors.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Fields>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx: &mut Context<Fields>| Fields {
			code: cx.new(TextInputState::new),
			other: cx.new(TextInputState::new),
			veil: cx.new(|cx| DrivenValue::free(0., cx)),
			hidden: false,
			settings: START,
		})
	})
}
